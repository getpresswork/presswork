#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "Usage: build-site.sh <output folder>" >&2
  exit 2
fi

root="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$1"
out="$(cd "$1" && pwd)"

for copy in docs/presswork.css guide/presswork.css; do
  if ! cmp -s "${root}/site/presswork.css" "${root}/${copy}"; then
    echo "${copy} is not equal to site/presswork.css. Copy site/presswork.css again." >&2
    exit 1
  fi
done

find "${out}" -mindepth 1 -delete
mdbook build "${root}/docs" --dest-dir "${out}/book"
mdbook build "${root}/guide" --dest-dir "${out}/guide"
cp -R "${root}/site/." "${out}/"
rm "${out}/presswork.css"

# The design book was at the root before. Each old page sends the reader to its new place.
(cd "${out}/book" && find . -name '*.html' ! -name 'index.html' ! -name 'print.html' ! -name 'toc.html' ! -name '404.html') |
  while read -r page; do
    page="${page#./}"
    target="${out}/${page}"
    if [[ -e "${target}" ]]; then
      continue
    fi
    slashes="${page//[^\/]/}"
    prefix=""
    for ((level = 0; level < ${#slashes}; level++)); do
      prefix="../${prefix}"
    done
    url="${prefix}book/${page}"
    mkdir -p "$(dirname "${target}")"
    printf '<!doctype html>\n<meta charset="utf-8">\n<title>Presswork</title>\n<meta http-equiv="refresh" content="0; url=%s">\n<link rel="canonical" href="%s">\n<p>This page moved to <a href="%s">%s</a>.</p>\n' \
      "${url}" "${url}" "${url}" "${url}" > "${target}"
  done

echo "The site is in ${out}."
