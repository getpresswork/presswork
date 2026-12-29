#!/usr/bin/env bash
set -euo pipefail

# Builds the command-line program of Typst with the patches of Presswork. The command has the
# name typst-pw, so that it can be on a computer together with the official Typst.

if [[ $# -ne 1 ]]; then
  echo "Usage: build-typst.sh TARGET" >&2
  exit 1
fi

target="$1"
root="$(cd "$(dirname "$0")/../.." && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
cd "${root}"

bash .github/scripts/typst-patches.sh open typst "${work}/typst"
version="$(awk '!/^#/ { print $2; exit }' third-party/typst/crates.txt)-pw"
export TYPST_VERSION="${version}"
export TYPST_COMMAND="typst-pw"
export TYPST_DEFAULT_CORRECTIONS="on"
TYPST_COMMIT_SHA="$(git rev-parse HEAD)"
export TYPST_COMMIT_SHA

patches=()
for crate in krilla/krilla comemo/comemo; do
  patches+=(--config "patch.crates-io.${crate#*/}.path='${root}/third-party/${crate}'")
done
build=(cargo)
if [[ "${target}" == *-linux-* ]]; then
  build=(bash .github/scripts/cargo-linux.sh)
fi
"${build[@]}" build --release --package typst-cli --features vendor-openssl --target "${target}" \
  --manifest-path "${work}/typst/Cargo.toml" --target-dir "${root}/target" "${patches[@]}"
mv "target/${target}/release/typst" "target/${target}/release/typst-pw"
cp "${work}/typst/LICENSE" "target/${target}/release/typst-pw.LICENSE"
cp "${work}/typst/NOTICE" "target/${target}/release/typst-pw.NOTICE"

printed="$("target/${target}/release/typst-pw" --version)"
if [[ "${printed}" != "typst-pw ${version} "* ]]; then
  echo "The program says '${printed}', not 'typst-pw ${version}'." >&2
  exit 1
fi
echo "${printed}"
