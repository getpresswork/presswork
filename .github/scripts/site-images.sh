#!/usr/bin/env bash
# Makes the pictures of the website and of the guide from the drawn screens.
# Needs ImageMagick. Refer to docs/src/design/delivery.md.
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Usage: site-images.sh <folder with the drawn screens>" >&2
  exit 2
fi

screens="$(cd "$1" && pwd)"
images="$(cd "$(dirname "$0")/../.." && pwd)/site/images"

# Each line has a picture and its screen. A detail also has the part of the screen, and
# it has a second picture for the dark mode.
pictures="
book-details book-details
book-index book-index
chat server-chat
corrections corrections
cover cover
cover-preview cover-preview
docs docs-page
equation math-builder
find find-replace
home home
image-dialog image
inbox inbox
join-lines join-lines
library server-library
lift lift-result
live presence
members admin-members
isbns admin-isbns
next-edition next-edition
notes server-library-notes
packages packages
packages-own packages-own
packages-team packages-team
draft draft
packages-git packages-git
page-compare history-pages
page-design page-design
page-locks page-locks
problem-marks problem-marks
picture-size picture-size
price price
proofs server-proofs
publish publish
publish-cover publish-cover
quotations server-library-quotations
settings settings
shop-data publish-shops
source source-beside
recognized-text server-library-scan
source-window source-window
source-checks source-checks
suggestions suggestions
table table-builder
task-templates task-templates
tasks server-tasks
tests python-tests
tests-examples python-tests-examples
tests-page python-tests-page
text-compare history-compare
tickets tickets
toolchains toolchains
typeset typeset-qa
versions version-changes
wiki wiki-page
wiki-link wiki-link
write project
your-tasks your-tasks
detail-breaks typeset-qa 1500x930+812+180
detail-compare history-compare 1184x502+1284+156
detail-cover cover 1912x1216+324+192
detail-docs docs-page 1160x982+1288+244
detail-export publish 1644x828+114+196
detail-library server-library-search 878x539+84+80
detail-live presence 912x350+620+156
detail-suggestions suggestions 924x350+620+156
detail-tickets tickets 1444x790+88+84
"

draw() {
  local source="${screens}/$1-tiny-skia.png"
  if [[ ! -f "${source}" ]]; then
    echo "The screen $1 is missing. Run the render_screens test." >&2
    exit 1
  fi
  convert "${source}" "${@:3}" -strip -define png:exclude-chunks=date,time "${images}/$2.png"
}

while read -r picture screen part; do
  if [[ -z "${picture}" ]]; then
    continue
  elif [[ -n "${part}" ]]; then
    draw "${screen}-light" "${picture}" -crop "${part}" +repage
    draw "${screen}-dark" "${picture}-dark" -crop "${part}" +repage
  else
    draw "${screen}-light" "${picture}" -resize 1600x1000
  fi
done <<<"${pictures}"
draw project-dark write-dark -resize 1600x1000

# A picture that is not in the list stays old. `crates/presswork/splash/draw.py` draws news.png, and
# the pictures of macOS come from a Mac.
for file in "${images}"/*.png; do
  name="$(basename "${file}" .png)"
  if [[ "${name}" == news || "${name}" == macos-* ]]; then
    continue
  elif ! grep -q "^${name%-dark} " <<<"${pictures}"; then
    echo "The picture ${name}.png is not in the list of site-images.sh." >&2
    exit 1
  fi
done
