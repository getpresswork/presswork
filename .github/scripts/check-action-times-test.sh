#!/usr/bin/env bash
set -euo pipefail

folder="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
failures=0

fail() {
  echo "Failed: $1"
  failures=$((failures + 1))
}

check() {
  python3 "${folder}/check-action-times.py" "${work}/times" > "${work}/out"
}

printf '%s\t%s\t%s\n' 2000 16000 Save 90000 16000 Save 3000 16000 Save > "${work}/times"
check || fail "one slow run of three is not a fault"
grep -q '^ *3.00 ms  limit   16 ms      3 runs  Save$' "${work}/out" || fail "the middle time shows"

printf '%s\t%s\t%s\n' 17000 16000 'Editor Insert' >> "${work}/times"
! check || fail "an action over its limit is a fault"
grep -q 'Editor Insert  OVER THE LIMIT' "${work}/out" || fail "the slow action has a mark"
grep -q '^2 actions, 1 over the limit' "${work}/out" || fail "the first line counts the actions"

printf '%s\t%s\t%s\n' 17000 50000 'Editor Insert' > "${work}/times"
check || fail "an action with a higher limit can take longer"

: > "${work}/times"
! check || fail "a file without times is a fault"

if [[ "${failures}" -ne 0 ]]; then
  echo "${failures} tests failed."
  exit 1
fi
echo "All tests of the action times passed."
