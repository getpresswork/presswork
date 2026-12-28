#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
failures=0

expect() {
  local expected="$1" chosen
  shift
  chosen="$(printf '%s\n' "$@" | bash "${here}/site-repositories.sh" --choose)"
  if [[ "${chosen}" != "${expected}" ]]; then
    echo "Failed: of $*, the repositories have ${chosen}, not ${expected}" >&2
    failures=$((failures + 1))
  fi
}

# Before 1.0.0, the newest prerelease goes into the repositories.
expect v1.0.0-alpha.2 nightly v1.0.0-alpha.2 v1.0.0-alpha.1 v0.4.6
# After it, only releases go there.
expect v1.0.0 nightly v1.0.0 v1.0.0-rc.1 v0.4.6
expect v1.3.0 v2.0.0-alpha.1 nightly v1.3.0 v1.2.9
expect v10.0.0 v10.0.0 v9.1.0

if [[ "${failures}" -ne 0 ]]; then
  exit 1
fi
echo "The choice of the release for the repositories is correct."
