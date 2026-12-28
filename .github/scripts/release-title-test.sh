#!/usr/bin/env bash
set -euo pipefail

script="$(dirname "$0")/release-title.sh"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
printf '1 First\n2 Second Name\n12 Twelfth\n' > "${work}/names.txt"
export RELEASE_NAMES="${work}/names.txt"
failures=0

expect() {
  local description="$1"
  local expected="$2"
  shift 2
  local actual
  actual=$(bash "${script}" "$@" 2> /dev/null) || actual="error"
  if [[ "${actual}" != "${expected}" ]]; then
    echo "Failed: ${description}. Got '${actual}', not '${expected}'."
    failures=$((failures + 1))
  fi
}

expect "a release before 1.0 has no name" "Presswork 0.4.6" v0.4.6
expect "a major release has its name" "Presswork 1.0.0 “First”" v1.0.0
expect "a prerelease has the name of its major release" "Presswork 1.0.0-alpha.1 “First”" v1.0.0-alpha.1
expect "a later release keeps the name of its major release" "Presswork 1.3.2 “First”" 1.3.2
expect "a name can have more than one word" "Presswork 2.0.0 “Second Name”" 2.0.0
expect "the major version is compared as a full number" "Presswork 12.0.0 “Twelfth”" 12.0.0
expect "a major release without a name stops the release" error 3.0.0
expect "the script needs a version" error

unset RELEASE_NAMES
expect "release 1.0 has a name in the repository" "Presswork 1.0.0 “Diderot”" 1.0.0

if [[ "${failures}" -ne 0 ]]; then
  echo "${failures} title tests failed."
  exit 1
fi
echo "All title tests passed."
