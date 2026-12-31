#!/usr/bin/env bash
set -euo pipefail

# Puts the RPM repository, the APT repository, and the Scoop manifest of the newest release into the
# folders rpm, apt, and scoop of the website. After version 1.0.0, a prerelease does not go there.
# They have only the data about the packages, and the packages are at the release on GitHub.

if [[ $# -ne 1 ]]; then
  echo "Usage: site-repositories.sh SITE" >&2
  exit 1
fi

# Reads the tags of the releases, the newest first, and writes the tag for the repositories.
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
for kind in rpm apt; do
  name="presswork-${tag}-${kind}-repository.tar.gz"
  url="$(gh api "repos/${repository}/releases/tags/${tag}" --jq ".assets[] | select(.name == \"${name}\") | .browser_download_url")"
  if [[ -z "${url}" ]]; then
    echo "Release ${tag} has no ${kind} repository."
    continue
  fi
  mkdir -p "${site}/${kind}"
  curl -fsSL --retry 4 "${url}" | tar -xz -C "${site}/${kind}"
  echo "The ${kind} repository of ${tag} is in ${site}/${kind}."
done

release="https://github.com/${repository}/releases/download/${tag}"
digests="$(mktemp)"
trap 'rm -f "${digests}"' EXIT
curl -fsSL --retry 4 --output "${digests}" "${release}/SHA256SUMS"
mkdir -p "${site}/scoop"
python3 "$(dirname "$0")/scoop-manifest.py" "${tag#v}" "${tag}" "${release}" "${digests}" > "${site}/scoop/presswork.json"
echo "The Scoop manifest of ${tag} is in ${site}/scoop."
