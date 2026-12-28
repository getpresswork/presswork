#!/usr/bin/env bash
set -euo pipefail

# Writes the numbers of the Fedora versions that the Fedora project maintains, for example 44 45.
# Bodhi, the update system of Fedora, has the list. It drops a version when its updates end.

curl -fsSL --retry 4 'https://bodhi.fedoraproject.org/releases/?rows_per_page=100&state=current' |
  jq -r '[.releases[] | select(.id_prefix == "FEDORA") | .version | tonumber] | sort | unique | join(" ")'
