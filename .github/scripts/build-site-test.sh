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

bash "${folder}/build-site.sh" "${work}/site" > /dev/null

for page in index.html style.css images/write.png fonts/LibertinusSerif-Semibold.otf fonts/Goussier-Regular.woff2 fonts/Goussier-Italic.woff2 guide/index.html guide/install.html book/index.html book/design/server.html; do
  [[ -f "${work}/site/${page}" ]] || fail "the site has ${page}"
done
[[ ! -e "${work}/site/presswork.css" ]] || fail "the shared book style stays out of the site root"
grep -q 'url=../book/design/server.html' "${work}/site/design/server.html" ||
  fail "an old page of the design book goes to its new place"
grep -q 'url=book/introduction.html' "${work}/site/introduction.html" ||
  fail "an old page at the root goes to its new place"
grep -q 'presswork[-0-9a-f]*\.css' "${work}/site/guide/install.html" || fail "the guide uses the shared style"
grep -q 'presswork[-0-9a-f]*\.css' "${work}/site/book/design/server.html" || fail "the design book uses the shared style"
grep -q 'workbench for Typst</title>' "${work}/site/index.html" || fail "the landing page is at the root"

grep -q '<h2>New in 1.0 alpha 5</h2>' <(python3 "${folder}/site-news.py" <(printf '%s\n' \
  '[[release]]' 'version = "1.0.0-alpha.5"' 'date = "2026-12-30"' '[[release.news]]' 'title = "A & B"' 'text = "C"')) ||
  fail "the news name the version as the app does"
title="$(grep -m1 '^title = ' "${folder}/../../crates/presswork/news/en-US.toml" | cut -d'"' -f2)"
grep -qF "<dt>${title}</dt>" "${work}/site/index.html" || fail "the front page has the newest news"
! grep -q '<!-- news -->' "${work}/site/index.html" || fail "the news are in their place"

node "${folder}/site-download-test.js" > /dev/null || fail "the download links find the files of a release"
grep -q 'src="download.js"' "${work}/site/index.html" || fail "the landing page loads the download script"

touch "${work}/site/old.txt"
bash "${folder}/build-site.sh" "${work}/site" > /dev/null
[[ ! -e "${work}/site/old.txt" ]] || fail "a new build removes the old files"

if bash "${folder}/build-site.sh" 2> /dev/null; then
  fail "the script needs the output folder"
fi

for page in "${work}/site/index.html" "${work}/site/guide/"*.html; do
  grep -o '\(src\|href\)="[^"#]*"' "${page}" | sed 's/^[a-z]*="//; s/"$//' | while read -r link; do
    case "${link}" in
      http*|mailto:*|/*|"") continue ;;
    esac
    base="$(dirname "${page}")"
    target="${base}/${link}"
    if [[ "${link}" == */ ]]; then
      target="${target}index.html"
    fi
    if [[ ! -e "${target}" ]]; then
      echo "Failed: ${page#"${work}/site/"} links to ${link}, which does not exist."
      touch "${work}/broken"
    fi
  done
done
[[ ! -e "${work}/broken" ]] || failures=$((failures + 1))

if [[ "${failures}" -ne 0 ]]; then
  echo "${failures} site tests failed."
  exit 1
fi
echo "All site tests passed."
