#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 1 ]]; then
  echo "Usage: retry.sh COMMAND [ARGUMENT...]" >&2
  exit 1
fi

attempts=4
pause="${RETRY_PAUSE:-15}"
for ((attempt = 1; ; attempt++)); do
  if "$@"; then
    exit 0
  fi
  if ((attempt == attempts)); then
    echo "The command failed ${attempts} times: $*" >&2
    exit 1
  fi
  echo "Attempt ${attempt} failed. The next attempt starts in ${pause} seconds." >&2
  sleep "${pause}"
done
