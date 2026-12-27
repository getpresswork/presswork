#!/usr/bin/env bash
set -euo pipefail

floor="${COVERAGE_FLOOR:-95}"

cargo llvm-cov --workspace --locked \
  --ignore-filename-regex '[/\\](film|film_colleague|film_scenes|main|screens|testing)\.rs$|[/\\]third-party[/\\]' \
  --summary-only --fail-under-lines "$floor"
