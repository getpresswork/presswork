#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
failures=0

expect() {
  local message="$1" expected="$2" filter="$3" found
  found="$(jq -r "${filter}" "${work}/presswork.json")"
  if [[ "${found}" != "${expected}" ]]; then
    echo "Failed: ${message}: '${found}', not '${expected}'" >&2
    failures=$((failures + 1))
  fi
}

make() {
  python3 "${here}/scoop-manifest.py" 1.0.0-alpha.6 v1.0.0-alpha.6 https://example.test/files "${work}/digests" \
    > "${work}/presswork.json"
}

name="presswork-v1.0.0-alpha.6"
printf '%s\n' "aa11  ${name}-x86_64-pc-windows-msvc.msi" "bb22  ${name}-x86_64-pc-windows-msvc.zip" \
  "cc33 *${name}-aarch64-pc-windows-msvc.zip" > "${work}/digests"
make
expect "the version" 1.0.0-alpha.6 .version
expect "the digest for x86_64" bb22 '.architecture["64bit"].hash'
expect "the digest for Arm" cc33 .architecture.arm64.hash
expect "the address" "https://example.test/files/${name}-aarch64-pc-windows-msvc.zip" .architecture.arm64.url
expect "the folder in the ZIP file" "${name}-x86_64-pc-windows-msvc" '.architecture["64bit"].extract_dir'
expect "the links are registered" 1 '[.post_install[] | select(contains("URL:Presswork link"))] | length'
expect "the links are removed" 1 '[.uninstaller.script[] | select(contains("Remove-ItemProperty"))] | length'

printf '%s\n' "bb22  ${name}-x86_64-pc-windows-msvc.zip" > "${work}/digests"
make
expect "a release without the file for Arm" 64bit '.architecture | keys | join(" ")'

printf '%s\n' "aa11  ${name}-x86_64-unknown-linux-gnu.tar.gz" > "${work}/digests"
if make 2> /dev/null; then
  echo "Failed: a release without files for Windows has a manifest" >&2
  failures=$((failures + 1))
fi

if [[ "${failures}" -ne 0 ]]; then
  exit 1
fi
echo "The Scoop manifest is correct."
