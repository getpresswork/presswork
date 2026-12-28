#!/usr/bin/env bash
set -euo pipefail

# Puts the RPM repository of the newest release into the folder rpm of the website. After version
# 1.0.0, a prerelease does not go into the repository. The repository has only the data about the
# packages, and the packages are at the release on GitHub.

if [[ $# -ne 1 ]]; then
  echo "Usage: site-rpm.sh SITE" >&2
  exit 1
fi

# Reads the tags of the releases, the newest first, and writes the tag for the repository.
choose() {
  awk '
    /^v[0-9]/ && first == "" { first = $0 }
    /^v[1-9][0-9]*\.[0-9.]*$/ && release == "" { release = $0 }
    END { print release == "" ? first : release }
  '
}

site="$1"
if [[ "${site}" == "--choose" ]]; then
  choose
  exit 0
fi

repository="${GITHUB_REPOSITORY:-getpresswork/presswork}"
tag="$(gh api "repos/${repository}/releases?per_page=100" --jq '.[] | select(.draft | not) | .tag_name' | choose)"
name="presswork-${tag}-rpm-repository.tar.gz"
url="$(gh api "repos/${repository}/releases/tags/${tag}" --jq ".assets[] | select(.name == \"${name}\") | .browser_download_url")"
if [[ -z "${url}" ]]; then
  echo "Release ${tag} has no RPM repository."
  exit 0
fi
mkdir -p "${site}/rpm"
curl -fsSL --retry 4 "${url}" | tar -xz -C "${site}/rpm"
echo "The RPM repository of ${tag} is in ${site}/rpm."
