# /// script
# requires-python = ">=3.12"
# ///
"""Hold a repository's default branch to its workflow's gate job.

`check RULESET` fails unless exactly one workflow job reports each check RULESET requires, and
that job gates its whole workflow: the workflow runs on every pull request, and the job runs
always, needs every other job of the workflow and reads their results. A skipped check passes a
required check on GitHub, so a gate job that a failure could skip would let the failure merge.

`apply RULESET [--dry-run]` creates the repository ruleset RULESET names, or updates the one of
that name, through `gh api`, and sets the workflow token to read by default and allowed to create
and approve pull requests; `--dry-run` prints the requests instead.
"""

import argparse
import json
import re
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

GH = shutil.which("gh") or "gh"
YQ = shutil.which("yq") or "yq"
WORKFLOWS = Path(".github", "workflows")
RESULTS = re.compile(r"needs\.\*\.result|toJSON\(\s*needs\s*\)")
UNREPORTED_FILTERS = ("paths", "paths-ignore")
WORKFLOW_PERMISSIONS = (
    "-f",
    "default_workflow_permissions=read",
    "-F",
    "can_approve_pull_request_reviews=true",
)


class GateError(Exception):
    """A request the repository or GitHub cannot satisfy."""


@dataclass(frozen=True, kw_only=True)
class Job:
    """A workflow job, as far as gating reads it."""

    id: str
    check: str
    always: bool
    matrix: bool
    needs: frozenset[str]
    reads_results: bool


@dataclass(frozen=True, kw_only=True)
class Workflow:
    """A workflow file, as far as gating reads it."""

    path: str
    on_pull_request: bool
    path_filtered: bool
    jobs: tuple[Job, ...]


def mapping(value: object) -> dict[str, object]:
    """Return VALUE when it is a mapping, else an empty one."""
    return {str(key): item for key, item in value.items()} if isinstance(value, dict) else {}


def sequence(value: object) -> list[object]:
    """Return VALUE when it is a list, else an empty one."""
    return list(value) if isinstance(value, list) else []


def parse_events(value: object) -> dict[str, object]:
    """Parse a workflow's `on` VALUE into its events and their filters."""
    if isinstance(value, str):
        return {value: None}
    if isinstance(value, list):
        return {str(event): None for event in value}
    return mapping(value)


def parse_needs(value: object) -> frozenset[str]:
    """Parse a job's `needs` VALUE into the job ids it names."""
    if isinstance(value, str):
        return frozenset({value})
    return frozenset(map(str, sequence(value)))


def step_reads_results(step: object) -> bool:
    """Tell whether STEP reads the results of the jobs its job needs."""
    fields = mapping(step)
    texts = [str(fields.get("run", "")), *map(str, mapping(fields.get("env")).values())]
    return any(RESULTS.search(text) for text in texts)


def parse_job(job_id: str, value: object) -> Job:
    """Parse JOB_ID's job VALUE."""
    fields = mapping(value)
    return Job(
        id=job_id,
        check=str(fields.get("name", job_id)),
        always="always()" in str(fields.get("if", "")),
        matrix="strategy" in fields,
        needs=parse_needs(fields.get("needs")),
        reads_results=any(map(step_reads_results, sequence(fields.get("steps")))),
    )


def parse_workflow(path: str, value: object) -> Workflow:
    """Parse the workflow VALUE read from PATH."""
    fields = mapping(value)
    events = parse_events(fields.get("on"))
    filters = mapping(events.get("pull_request"))
    return Workflow(
        path=path,
        on_pull_request="pull_request" in events,
        path_filtered=any(key in filters for key in UNREPORTED_FILTERS),
        jobs=tuple(parse_job(job_id, job) for job_id, job in mapping(fields.get("jobs")).items()),
    )


def read_yaml(path: Path) -> object:
    """Return the YAML document at PATH, read through yq as JSON."""
    result = subprocess.run(
        [YQ, "--output-format=json", ".", str(path)], capture_output=True, text=True, check=False
    )
    if result.returncode != 0:
        msg = f"yq {path}: {result.stderr.strip()}"
        raise GateError(msg)
    return json.loads(result.stdout)


def load_workflows(root: Path) -> list[Workflow]:
    """Return the workflows under ROOT."""
    directory = root / WORKFLOWS
    paths = sorted([*directory.glob("*.yml"), *directory.glob("*.yaml")])
    return [parse_workflow(str(path.relative_to(root)), read_yaml(path)) for path in paths]


def required_checks(ruleset: object) -> list[str]:
    """Return the check names RULESET requires."""
    return [
        str(mapping(check).get("context", ""))
        for rule in sequence(mapping(ruleset).get("rules"))
        if mapping(rule).get("type") == "required_status_checks"
        for check in sequence(
            mapping(mapping(rule).get("parameters")).get("required_status_checks")
        )
    ]


def gate_problems(workflow: Workflow, job: Job) -> list[str]:
    """Return why JOB does not gate WORKFLOW."""
    problems = []
    if not workflow.on_pull_request:
        problems.append("its workflow does not run on pull_request, so the check never reports")
    elif workflow.path_filtered:
        problems.append("a paths filter on pull_request leaves the check unreported")
    if not job.always:
        problems.append("it lacks `if: always()`, so a failed job skips it and the skip passes")
    if job.matrix:
        problems.append("a matrix adds its values to the check's name")
    missing = sorted({other.id for other in workflow.jobs} - {job.id} - job.needs)
    if missing:
        problems.append(f"it does not need {', '.join(missing)}")
    if not job.reads_results:
        problems.append("no step reads `needs.*.result`, so it passes whatever the jobs did")
    return problems


def check(checks: list[str], workflows: list[Workflow]) -> list[str]:
    """Return why WORKFLOWS do not report and gate each of CHECKS."""
    problems = []
    for name in checks:
        reporters = [
            (workflow, job) for workflow in workflows for job in workflow.jobs if job.check == name
        ]
        if len(reporters) != 1:
            problems.append(f"{name}: {len(reporters)} workflow jobs report it, not one")
            continue
        workflow, job = reporters[0]
        problems.extend(
            f"{workflow.path}: job {job.id!r}: {problem}"
            for problem in gate_problems(workflow, job)
        )
    return problems


def gh(*args: str) -> str:
    """Run gh with ARGS and return its output."""
    result = subprocess.run([GH, *args], capture_output=True, text=True, check=False)
    if result.returncode != 0:
        msg = f"gh {' '.join(args)}: {result.stderr.strip()}"
        raise GateError(msg)
    return result.stdout


def apply(path: Path, *, dry_run: bool) -> list[str]:
    """Apply the repository ruleset PATH holds and set the workflow token; return what was done."""
    name = str(mapping(json.loads(path.read_text())).get("name", ""))
    repo = gh("repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner").strip()
    listing = gh(
        "api",
        "--paginate",
        f"repos/{repo}/rulesets?includes_parents=false",
        "--jq",
        '.[] | select(.source_type == "Repository") | [.id, .name] | @tsv',
    )
    rows = [line.split("\t", 1) for line in listing.splitlines()]
    ids = [row[0] for row in rows if row[-1] == name]
    if len(ids) > 1:
        msg = f"{repo} has {len(ids)} rulesets named {name!r}; remove all but one"
        raise GateError(msg)
    method, endpoint = (
        ("PUT", f"repos/{repo}/rulesets/{ids[0]}") if ids else ("POST", f"repos/{repo}/rulesets")
    )
    permissions = f"repos/{repo}/actions/permissions/workflow"
    if dry_run:
        return [
            f"{method} {endpoint} < {path}",
            f"PUT {permissions} {' '.join(WORKFLOW_PERMISSIONS)}",
        ]
    gh("api", "--method", method, endpoint, "--input", str(path), "--jq", ".id")
    gh("api", "--method", "PUT", permissions, *WORKFLOW_PERMISSIONS)
    return [
        f"{'updated' if ids else 'created'} ruleset {name!r} on {repo}",
        f"set the workflow token on {repo} to read, allowed to create and approve pull requests",
    ]


def main(argv: list[str]) -> int:
    """Run the subcommand ARGV names."""
    parser = argparse.ArgumentParser(prog="github.py", description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    checking = commands.add_parser("check", help="fail unless a gate job reports each check")
    checking.add_argument("ruleset", type=Path)
    applying = commands.add_parser(
        "apply", help="create or update the repository ruleset, and set the workflow token"
    )
    applying.add_argument("ruleset", type=Path)
    applying.add_argument("--dry-run", action="store_true", help="print the requests")
    args = parser.parse_args(argv)
    try:
        if args.command == "check":
            checks = required_checks(json.loads(args.ruleset.read_text()))
            problems = check(checks, load_workflows(Path.cwd()))
            for problem in problems:
                sys.stderr.write(f"gate-job: {problem}\n")
            return 1 if problems else 0
        sys.stdout.writelines(f"{line}\n" for line in apply(args.ruleset, dry_run=args.dry_run))
    except GateError as error:
        sys.stderr.write(f"{args.command}: {error}\n")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
