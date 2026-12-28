#!/usr/bin/env bash
set -euo pipefail
shopt -s nullglob

root="$(cd "$(dirname "$0")/../.." && pwd)"
temporary="$(mktemp -d)"
trap 'rm -rf "${temporary}"' EXIT

usage() {
  cat >&2 << 'EOF'
Usage: typst-patches.sh COMMAND
  build                Write the changed crates from the official releases and the patches.
  check                Make sure that the crates and the README agree with the patches.
  open PROJECT FOLDER  Clone PROJECT into FOLDER, with one commit for each patch.
  save PROJECT FOLDER  Write the patches from the commits in FOLDER, then build.
PROJECT is typst, krilla, or comemo.
EOF
  exit 1
}

# Selects the project that the other functions use.
use() {
  case "$1" in
    typst) upstream="https://github.com/typst/typst" prefix="v" ;;
    krilla) upstream="https://github.com/LaurenzV/krilla" prefix="krilla-v" ;;
    comemo) upstream="https://github.com/typst/comemo" prefix="v" ;;
    *) usage ;;
  esac
  folder="${root}/third-party/$1"
  crates="${folder}/crates.txt"
  notice="// Presswork changed this file. Refer to third-party/$1/README.md."
  work="${temporary}/$1"
  mkdir -p "${work}"
}

fail() {
  echo "$1" >&2
  exit 1
}

release() {
  awk '!/^#/ { print $2; exit }' "${crates}"
}

names() {
  awk '!/^#/ { print $1 }' "${crates}"
}

# The files that the patches change, each with the name of its crate and its path in the crate.
# The crate comemo is at the top of its repository, and its macros are in a folder.
changed_files() {
  local rules='s|^+++ b/crates/||p'
  if [[ "${folder}" == */comemo ]]; then
    rules='s|^+++ b/macros/|comemo-macros/|p; t; s|^+++ b/|comemo/|p'
  fi
  cat /dev/null "${folder}"/patches/*.patch | sed -n "${rules}" | sort -u
}

# Writes the crates with the patches into the work folder.
write_crates() {
  local includes=()
  local place=(-p2)
  [[ "${folder}" != */comemo ]] || place=(-p1 --directory=comemo)
  local name version digest file patch
  while read -r name version digest; do
    [[ "${name}" == "#" ]] && continue
    file="${work}/${name}.crate"
    curl -fsSL -o "${file}" "https://static.crates.io/crates/${name}/${name}-${version}.crate"
    if [[ "$(sha256sum "${file}" | cut -d ' ' -f 1)" != "${digest}" ]]; then
      fail "The digest of ${name} ${version} is not the digest in crates.txt."
    fi
    tar -xzf "${file}" -C "${work}"
    mv "${work}/${name}-${version}" "${work}/${name}"
    rm -f "${file}" "${work}/${name}"/{.cargo-ok,.cargo_vcs_info.json,Cargo.lock,Cargo.toml.orig,README.md}
    includes+=("--include=${name}/*")
  done < "${crates}"

  changed_files | cut -d / -f 1 | sort -u | while read -r name; do
    if ! names | grep -qx "${name}" && grep -qx "name = \"${name}\"" "${root}/Cargo.lock"; then
      fail "A patch changes ${name}, and Presswork uses it, but crates.txt does not have it."
    fi
  done
  for patch in "${folder}"/patches/*.patch; do
    (cd "${work}" && GIT_CEILING_DIRECTORIES="$(dirname "${work}")" \
      git apply "${place[@]}" --whitespace=nowarn "${includes[@]}" "${patch}")
  done
  changed_files | while read -r file; do
    [[ -f "${work}/${file}" ]] || continue
    { echo "${notice}"; cat "${work}/${file}"; } > "${work}/changed"
    mv "${work}/changed" "${work}/${file}"
  done
}

build() {
  local name
  write_crates
  for name in $(names); do
    rm -rf "${folder:?}/${name}"
    cp -R "${work}/${name}" "${folder}/${name}"
  done
}

# The subject of a patch, also if it goes across two lines.
subject() {
  sed -n '/^Subject: /,/^$/p' "$1" | tr -d '\n' | sed 's/^Subject: \[PATCH\] //'
}

check() {
  local name patch
  for patch in "${folder}"/patches/*.patch; do
    if ! grep -qF "| $(subject "${patch}") |" "${folder}/README.md"; then
      fail "The table in ${folder#"${root}/"}/README.md has no row for \"$(subject "${patch}")\"."
    fi
  done
  write_crates
  for name in $(names); do
    if ! diff -r "${work}/${name}" "${folder}/${name}"; then
      fail "${name} does not agree with the patches. Change a patch, not the crate. Then run typst-patches.sh build."
    fi
    if grep -A 2 -x "name = \"${name}\"" "${root}/Cargo.lock" | grep -q '^source'; then
      fail "Cargo.lock uses the official ${name}, without the patches. Move the patches to the new version."
    fi
  done
}

open() {
  git -c advice.detachedHead=false clone --quiet --depth 1 --branch "${prefix}$(release)" "${upstream}" "$1"
  git -C "$1" config user.name "The Presswork Authors"
  git -C "$1" config user.email "presswork@localhost"
  git -C "$1" switch --quiet --create presswork
  git -C "$1" am --quiet "${folder}"/patches/*.patch
}

save() {
  local tag version name digest
  tag="$(git -C "$1" describe --tags --abbrev=0 --match "${prefix}*")"
  version="${tag#"${prefix}"}"
  if [[ "${version}" != "$(release)" ]]; then
    for name in $(names); do
      digest="$(curl -fsSL "https://index.crates.io/${name:0:2}/${name:2:2}/${name}" \
        | grep -F "\"vers\":\"${version}\"" | sed 's/.*"cksum":"\([0-9a-f]*\)".*/\1/')"
      echo "${name} ${version} ${digest}"
    done > "${work}/crates.txt"
    grep '^#' "${crates}" > "${work}/header"
    cat "${work}/header" "${work}/crates.txt" > "${crates}"
  fi
  rm -f "${folder}"/patches/*.patch
  git -C "$1" format-patch --quiet --zero-commit --no-signature --no-stat --no-numbered \
    --output-directory "${folder}/patches" "${tag}"
  build
}

case "${1:-} $#" in
  "build 1" | "check 1")
    for project in "${root}"/third-party/*/; do
      use "$(basename "${project}")"
      "$1"
    done
    [[ "$1" == "build" ]] || echo "The changed crates agree with the patches."
    ;;
  "open 3" | "save 3")
    use "$2"
    "$1" "$3"
    ;;
  *) usage ;;
esac
