#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Usage: release-title.sh VERSION" >&2
  exit 2
fi

version="${1#v}"
major="${version%%.*}"
names="${RELEASE_NAMES:-$(dirname "$0")/../../crates/presswork/release-names.txt}"

if [[ "${major}" == "0" ]]; then
  echo "Presswork ${version}"
  exit 0
fi

name=$(sed -n "s/^${major} //p" "${names}")
if [[ -z "${name}" ]]; then
  echo "release-title.sh: The major release ${major} has no name in ${names}." >&2
  exit 1
fi
echo "Presswork ${version} “${name}”"
