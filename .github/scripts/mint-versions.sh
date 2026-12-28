#!/usr/bin/env bash
set -euo pipefail

# Writes the Linux Mint versions that the Linux Mint project maintains, for example 21.3 22.3 lmde7.
# The website of the project has the list. The versions with the same first number have the same
# packages, so only the newest of them is necessary.

curl -fsSL --retry 4 https://www.linuxmint.com/download_all.php |
  tr -d '\n' |
  sed 's|<tr|\n<tr|g' |
  sed -nE 's|^.*<td[^>]*>([0-9.]+)</td>.*<td[^>]*>(Ubuntu\|Debian) [A-Za-z]+</td>.*$|\2 \1|p' |
  sed 's/^Debian /lmde/; s/^Ubuntu //' |
  sort --version-sort --reverse |
  awk '{ split($0, part, ".") } !seen[part[1]]++' |
  sort --version-sort |
  paste -sd ' '
