# /// script
# requires-python = ">=3.12"
# ///
"""Fail when a tool the project's own mise config requests names no exact version.

Local runs and CI then resolve the same toolchain.
"""

import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

MISE = shutil.which("mise") or "mise"
EXACT_VERSION = re.compile(r"\d+\.\d+\.\d+(?:[-+.][0-9A-Za-z.]+)?|rev:[0-9a-f]{7,40}")


def loose_pins(root: Path) -> list[str]:
    """Return the tool requests in ROOT's own mise config that name no exact version."""
    listing = json.loads(
        subprocess.run(
            [MISE, "ls", "--current", "--json"],
            cwd=root,
            capture_output=True,
            text=True,
            check=True,
        ).stdout
    )
    loose = []
    for tool, installs in listing.items():
        for install in installs:
            source = Path(install.get("source", {}).get("path", "")).resolve()
            requested = str(install.get("requested_version", ""))
            if source.is_relative_to(root) and not EXACT_VERSION.fullmatch(requested):
                loose.append(f"{tool} = {requested!r} in {source.relative_to(root)}")
    return loose


def main() -> int:
    """Report the loose tool requests under the current directory."""
    loose = loose_pins(Path.cwd().resolve())
    for request in loose:
        sys.stderr.write(f"check-pins: pin an exact version: {request}\n")
    return 1 if loose else 0


if __name__ == "__main__":
    sys.exit(main())
