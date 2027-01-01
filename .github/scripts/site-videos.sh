#!/usr/bin/env bash
set -euo pipefail

# Puts the training videos of the newest release that has them into the website, and shows each
# one on its page of the user guide.

if [[ $# -ne 1 ]]; then
  echo "Usage: site-videos.sh SITE" >&2
  exit 1
fi

site="$1"
repository="${GITHUB_REPOSITORY:-getpresswork/presswork}"
# The newest release comes first. While its videos are not ready, the website keeps the older ones.
urls="$(gh api "repos/${repository}/releases?per_page=100" --jq \
  '.[] | select(.draft | not) | .assets[] | select(.name | endswith("-training-videos.tar")) | .browser_download_url')"
url="${urls%%$'\n'*}"
if [[ -z "${url}" ]]; then
  echo "No release has training videos."
  exit 0
fi
mkdir -p "${site}/videos"
curl -fsSL --retry 4 "${url}" | tar -x -C "${site}/videos"
python3 "$(dirname "$0")/site-videos.py" "${site}" "${site}/videos"
