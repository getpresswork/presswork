#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
site="$(mktemp -d)"
trap 'rm -rf "${site}"' EXIT

mkdir "${site}/guide" "${site}/videos"
page="${site}/guide/first-steps.html"
printf '<h1 id="first-steps">First steps</h1>\n<h2 id="make-a-project"><a href="#make-a-project">Make a project</a></h2>\n<p>Text</p>\n' > "${page}"

describe() {
  printf '{"name": "start", "title": "Start a book", "guide": "first-steps.md#%s", "length": 60000, "steps": [[1500, "Click “A & B”."]]}' \
    "$1" > "${site}/videos/start.json"
}

describe make-a-project
python3 "${here}/site-videos.py" "${site}" "${site}/videos" > /dev/null
for words in 'src="../videos/start.mp4"' 'poster="../videos/start.jpg"' '<li>Click “A &amp; B”.</li>'; do
  if ! grep -qF "${words}" "${page}"; then
    echo "The page does not have ${words}." >&2
    exit 1
  fi
done
if [[ "$(grep -n '<video' "${page}" | cut -d: -f1)" -ne 3 ]]; then
  echo "The video is not below its heading." >&2
  exit 1
fi

describe no-heading
if python3 "${here}/site-videos.py" "${site}" "${site}/videos" 2> /dev/null; then
  echo "A video without its heading is not a fault." >&2
  exit 1
fi
echo "The training videos go to their pages."
