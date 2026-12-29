#!/usr/bin/env bash
set -euo pipefail

# AlmaLinux 8 has glibc 2.28, AlmaLinux 9 has 2.34, and Ubuntu 22.04 has 2.35.
maximum=2.28

if [[ $# -ne 1 ]]; then
  echo "Usage: check-glibc.sh PROGRAM" >&2
  exit 1
fi

program="$1"
needed="$(objdump -T "${program}" | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -uV | tail -n 1)"
if [[ -z "${needed}" ]]; then
  echo "Failed: ${program} has no glibc symbols" >&2
  exit 1
fi
highest="$(printf '%s\n%s\n' "${needed}" "${maximum}" | sort -V | tail -n 1)"
if [[ "${highest}" != "${maximum}" ]]; then
  echo "Failed: ${program} needs glibc ${needed}, but the packages must start with glibc ${maximum}" >&2
  exit 1
fi
echo "${program} needs glibc ${needed} or later."
