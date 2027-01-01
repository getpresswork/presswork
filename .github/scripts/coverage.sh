#!/usr/bin/env bash
set -euo pipefail

floor="${COVERAGE_FLOOR:-95}"

cargo llvm-cov --workspace --locked \
  --ignore-filename-regex '[/\\](film|film[/\\][a-z_]+|film_clips|film_colleague|film_proofs|film_scenes|film_sources|film_stages|film_team|main|screens|testing|training|training[/\\][a-z_]+)\.rs$|[/\\]third-party[/\\]' \
  --summary-only --fail-under-lines "$floor"
