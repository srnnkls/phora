#!/usr/bin/env bash
# Runs the CI workflow on a commit, HK_TO_REF or HEAD, in a local clone holding nothing else.
set -euo pipefail

image=buildpack-deps@sha256:f90faa09501dad2504f1a69fb3b124bb4efcf73d37d24fe812817004ec761c5c
commit=$(git rev-parse --verify "${HK_TO_REF:-HEAD}^{commit}")
clone="$(git rev-parse --path-format=absolute --git-common-dir)/loqui-ci/$commit"

rm -rf "$clone"
trap 'rm -rf "$clone"' EXIT
git clone --quiet --local --no-checkout "$(git rev-parse --show-toplevel)" "$clone"
git -C "$clone" checkout --quiet --detach "$commit"
jactionlint run -C "$clone" ci --in-place --container --image "ubuntu-latest=$image"
