#!/usr/bin/env bash
set -euo pipefail

scripts="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
failures=0

fail() {
  echo "Failed: $1."
  failures=$((failures + 1))
}

export GIT_AUTHOR_NAME=Test GIT_AUTHOR_EMAIL=test@localhost
export GIT_COMMITTER_NAME=Test GIT_COMMITTER_EMAIL=test@localhost

# A Typst repository with two releases. The second release adds a line above the changed line.
typst="${work}/typst"
mkdir -p "${typst}/crates/typst-one/src" "${typst}/crates/typst-two/src" "${work}/files" "${work}/bin"
git init --quiet "${typst}"
publish() {
  local version="$1"
  local name
  git -C "${typst}" add --all
  git -C "${typst}" commit --quiet --message "Version ${version}"
  git -C "${typst}" tag "v${version}"
  for name in typst-one typst-two; do
    mkdir -p "${work}/${name}-${version}"
    cp -R "${typst}/crates/${name}/src" "${work}/${name}-${version}/src"
    echo "[package]" > "${work}/${name}-${version}/Cargo.toml"
    echo "a lock file" > "${work}/${name}-${version}/Cargo.lock"
    tar -czf "${work}/files/${name}-${version}.crate" -C "${work}" "${name}-${version}"
  done
}
printf 'one\ntwo\nthree\nfour\nfive\n' > "${typst}/crates/typst-one/src/lib.rs"
echo 'other' > "${typst}/crates/typst-one/src/other.rs"
echo 'two' > "${typst}/crates/typst-two/src/lib.rs"
publish 1.0.0
printf 'zero\none\ntwo\nthree\nfour\nfive\n' > "${typst}/crates/typst-one/src/lib.rs"
publish 1.1.0

digest() {
  sha256sum "${work}/files/typst-one-$1.crate" | cut -d ' ' -f 1
}

cat > "${work}/bin/curl" << EOF
#!/usr/bin/env bash
set -euo pipefail
url="\${*: -1}"
case "\${url}" in
  https://static.crates.io/*) cp "${work}/files/\$(basename "\${url}")" "\$3" ;;
  https://index.crates.io/ty/ps/typst-one)
    echo '{"name":"typst-one","vers":"1.0.0","cksum":"$(digest 1.0.0)","yanked":false}'
    echo '{"name":"typst-one","vers":"1.1.0","cksum":"$(digest 1.1.0)","yanked":false}'
    ;;
  *) exit 1 ;;
esac
EOF
chmod +x "${work}/bin/curl"
export PATH="${work}/bin:${PATH}"
export GIT_CONFIG_COUNT=2
export GIT_CONFIG_KEY_0="url.file://${typst}.insteadOf"
export GIT_CONFIG_VALUE_0="https://github.com/typst/typst"
export GIT_CONFIG_KEY_1="url.file://${typst}.insteadOf"
export GIT_CONFIG_VALUE_1="https://github.com/LaurenzV/krilla"

# A repository that changes only the crate "typst-one".
root="${work}/presswork"
folder="${root}/third-party/typst"
mkdir -p "${root}/.github/scripts" "${folder}/patches"
cp "${scripts}/typst-patches.sh" "${root}/.github/scripts/"
script="${root}/.github/scripts/typst-patches.sh"
echo "# crate version sha256" > "${folder}/crates.txt"
echo "typst-one 1.0.0 $(digest 1.0.0)" >> "${folder}/crates.txt"
cat > "${folder}/patches/0001-Change-two-crates.patch" << 'EOF'
From 0000000000000000000000000000000000000000 Mon Sep 17 00:00:00 2001
From: Test <test@localhost>
Date: Sun, 27 Dec 2026 08:00:00 +0000
Subject: [PATCH] Change two crates

diff --git a/crates/typst-one/src/lib.rs b/crates/typst-one/src/lib.rs
--- a/crates/typst-one/src/lib.rs
+++ b/crates/typst-one/src/lib.rs
@@ -1,5 +1,5 @@
 one
 two
 three
-four
+changed
 five
diff --git a/crates/typst-two/src/lib.rs b/crates/typst-two/src/lib.rs
--- a/crates/typst-two/src/lib.rs
+++ b/crates/typst-two/src/lib.rs
@@ -1 +1 @@
-two
+changed too
EOF
echo "| Change two crates | The effect. | No |" > "${folder}/README.md"
lock() {
  printf '[[package]]\nname = "typst-one"\nversion = "1.0.0"\n%s' "$1" > "${root}/Cargo.lock"
}
lock ""
notice="// Presswork changed this file. Refer to third-party/typst/README.md."

bash "${script}" build
[[ "$(cat "${folder}/typst-one/src/lib.rs")" == "$(printf '%s\none\ntwo\nthree\nchanged\nfive' "${notice}")" ]] \
  || fail "a changed file has the patch and a notice"
[[ "$(cat "${folder}/typst-one/src/other.rs")" == "other" ]] || fail "other files stay the same"
[[ ! -e "${folder}/typst-one/Cargo.lock" ]] || fail "the lock file of the release is not necessary"
[[ ! -e "${folder}/typst-two" ]] || fail "a crate that is not in the list is not in the repository"

bash "${script}" check > /dev/null || fail "crates that agree with the patches are correct"

cp "${folder}/README.md" "${work}/README.md"
echo "| A different patch | The effect. | No |" > "${folder}/README.md"
if bash "${script}" check > /dev/null 2>&1; then fail "a patch without a row in the README is an error"; fi
cp "${work}/README.md" "${folder}/README.md"

echo "by hand" >> "${folder}/typst-one/src/other.rs"
if bash "${script}" check > /dev/null 2>&1; then fail "a change by hand is an error"; fi
bash "${script}" build

lock 'source = "registry+https://github.com/rust-lang/crates.io-index"'
if bash "${script}" check > /dev/null 2>&1; then fail "the use of an official crate is an error"; fi
lock ""

cp "${folder}/crates.txt" "${work}/crates.txt"
echo "typst-one 1.0.0 0000" > "${folder}/crates.txt"
if bash "${script}" build 2> /dev/null; then fail "a file with a different digest is an error"; fi
cp "${work}/crates.txt" "${folder}/crates.txt"

clone="${work}/clone"
bash "${script}" open typst "${clone}"
[[ "$(git -C "${clone}" log --format=%s v1.0.0..HEAD)" == "Change two crates" ]] \
  || fail "a clone has one commit for each patch"
[[ "$(cat "${clone}/crates/typst-two/src/lib.rs")" == "changed too" ]] \
  || fail "a clone has the changes of all crates"

git -C "${clone}" fetch --quiet --depth 1 origin tag v1.1.0
git -C "${clone}" rebase --quiet --onto v1.1.0 v1.0.0
bash "${script}" save typst "${clone}"
grep -q -x "typst-one 1.1.0 $(digest 1.1.0)" "${folder}/crates.txt" \
  || fail "the list has the version and the digest of the new release"
[[ "$(cat "${folder}/typst-one/src/lib.rs")" == "$(printf '%s\nzero\none\ntwo\nthree\nchanged\nfive' "${notice}")" ]] \
  || fail "the new release has the patch"
bash "${script}" check > /dev/null || fail "the saved patches agree with the crates"

# The second project has a different name for its tags. It has the same content.
cp -R "${folder}" "${root}/third-party/krilla"
git -C "${typst}" tag krilla-v1.1.0 v1.1.0
bash "${script}" open krilla "${work}/second"
[[ "$(git -C "${work}/second" describe --tags --abbrev=0 --match 'krilla-v*')" == "krilla-v1.1.0" ]] \
  || fail "each project has its own tags"
bash "${script}" save krilla "${work}/second"
[[ "$(head -n 1 "${root}/third-party/krilla/typst-one/src/lib.rs")" == "${notice/typst/krilla}" ]] \
  || fail "the notice names the folder of the project"
bash "${script}" check > /dev/null || fail "the crates of all projects agree with their patches"
echo "by hand" >> "${root}/third-party/krilla/typst-one/src/other.rs"
if bash "${script}" check > /dev/null 2>&1; then fail "a check includes all projects"; fi
bash "${script}" build

# The third project has its crate at the top of the repository, and a second crate in a folder.
comemo="${work}/comemo"
mkdir -p "${comemo}/src" "${comemo}/macros/src" "${work}/comemo-1.0.0"
git init --quiet "${comemo}"
printf 'one\ntwo\n' > "${comemo}/src/lib.rs"
echo 'macro' > "${comemo}/macros/src/lib.rs"
git -C "${comemo}" add --all
git -C "${comemo}" commit --quiet --message "Version 1.0.0"
git -C "${comemo}" tag v1.0.0
cp -R "${comemo}/src" "${work}/comemo-1.0.0/src"
echo "[package]" > "${work}/comemo-1.0.0/Cargo.toml"
tar -czf "${work}/files/comemo-1.0.0.crate" -C "${work}" comemo-1.0.0
export GIT_CONFIG_COUNT=3
export GIT_CONFIG_KEY_2="url.file://${comemo}.insteadOf"
export GIT_CONFIG_VALUE_2="https://github.com/typst/comemo"
top="${root}/third-party/comemo"
mkdir -p "${top}/patches"
echo "comemo 1.0.0 $(sha256sum "${work}/files/comemo-1.0.0.crate" | cut -d ' ' -f 1)" > "${top}/crates.txt"
echo "| Change the top | The effect. |" > "${top}/README.md"
bash "${script}" build
[[ "$(cat "${top}/comemo/src/lib.rs")" == "$(printf 'one\ntwo')" ]] || fail "a project can have no patch"
git -c advice.detachedHead=false clone --quiet --branch v1.0.0 "${comemo}" "${work}/top"
printf 'one\nchanged\n' > "${work}/top/src/lib.rs"
git -C "${work}/top" commit --quiet --all --message "Change the top"
bash "${script}" save comemo "${work}/top"
[[ "$(cat "${top}/comemo/src/lib.rs")" == "$(printf '%s\none\nchanged' "${notice/typst/comemo}")" ]] \
  || fail "a crate at the top of a repository gets its patch"
bash "${script}" check > /dev/null || fail "a crate at the top of a repository agrees with its patch"
echo 'changed' > "${work}/top/macros/src/lib.rs"
git -C "${work}/top" commit --quiet --all --amend --no-edit
printf '\n[[package]]\nname = "comemo-macros"\nversion = "1.0.0"\n' >> "${root}/Cargo.lock"
if bash "${script}" save comemo "${work}/top" 2> /dev/null; then
  fail "a changed crate that is not in the list is an error"
fi

if bash "${script}" 2> /dev/null; then fail "the script needs a command"; fi
if bash "${script}" open typst 2> /dev/null; then fail "the command needs a folder"; fi
if bash "${script}" open other "${work}/other" 2> /dev/null; then fail "a project that is not known is an error"; fi

if [[ "${failures}" -ne 0 ]]; then
  echo "${failures} patch tests failed."
  exit 1
fi
echo "All patch tests passed."
