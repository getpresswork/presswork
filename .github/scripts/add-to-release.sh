#!/usr/bin/env bash
set -euo pipefail

# Puts more packages into a release that is already public, and adds their digests to SHA256SUMS.

if [[ $# -ne 2 ]]; then
  echo "Usage: add-to-release.sh TAG FOLDER" >&2
  exit 1
fi

tag="$1"
cd "$2"

files=(*)
if [[ ! -e "${files[0]}" ]]; then
  echo "The folder has no packages." >&2
  exit 1
fi
gh release download "${tag}" --repo "${GITHUB_REPOSITORY}" --pattern SHA256SUMS --output known
# A second run of the job must not write a digest two times.
awk 'NR == FNR { new[$1]; next } !($2 in new)' <(printf '%s\n' "${files[@]}") known > SHA256SUMS
sha256sum "${files[@]}" >> SHA256SUMS
rm known
# The digests come last, so a digest never has an absent file.
gh release upload "${tag}" "${files[@]}" --repo "${GITHUB_REPOSITORY}" --clobber
gh release upload "${tag}" SHA256SUMS --repo "${GITHUB_REPOSITORY}" --clobber
