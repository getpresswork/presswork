#!/usr/bin/env bash
set -euo pipefail

# Writes the versions of a distribution that its project maintains, for example 44 45 for Fedora.

read_page() {
  curl -fsSL --retry 4 "$1"
}

case "${1:-}" in
  fedora)
    # Bodhi, the update system of Fedora, drops a version when its updates end.
    read_page 'https://bodhi.fedoraproject.org/releases/?rows_per_page=100&state=current' |
      jq -r '.releases[] | select(.id_prefix == "FEDORA") | .version'
    ;;
  almalinux)
    # The versions with the same first number have the same packages.
    read_page https://repo.almalinux.org/almalinux/ | grep -oE 'href="[0-9]+/"' | tr -dc '0-9\n'
    ;;
  ubuntu)
    # Debian and Ubuntu keep this list for their own tools. The columns are version, code name,
    # series, start of the work, release, and end of the usual updates.
    today="$(date --utc +%F)"
    read_page https://salsa.debian.org/debian/distro-info-data/-/raw/main/ubuntu.csv |
      awk -F , -v today="${today}" 'NR > 1 && $5 <= today && today < $6 { sub(/ LTS/, "", $1); print $1 }'
    ;;
  mint)
    # The versions with the same first number have the same packages, so only the newest of them
    # is necessary.
    read_page https://www.linuxmint.com/download_all.php |
      tr -d '\n' |
      sed 's|<tr|\n<tr|g' |
      sed -nE 's|^.*<td[^>]*>([0-9.]+)</td>.*<td[^>]*>(Ubuntu\|Debian) [A-Za-z]+</td>.*$|\2 \1|p' |
      sed 's/^Debian /lmde/; s/^Ubuntu //' |
      sort --version-sort --reverse |
      awk '{ split($0, part, ".") } !seen[part[1]]++'
    ;;
  *)
    echo "Usage: distribution-versions.sh fedora|almalinux|ubuntu|mint" >&2
    exit 1
    ;;
esac | sort --version-sort --unique | paste -sd ' '
