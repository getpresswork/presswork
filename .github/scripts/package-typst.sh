#!/usr/bin/env bash
set -euo pipefail

# Makes the RPM package of typst-pw, the command-line program of Typst with the patches of Presswork.

if [[ $# -ne 3 ]]; then
  echo "Usage: package-typst.sh TARGET LABEL VERSION" >&2
  exit 1
fi

target="$1"
label="$2"
# RPM sorts 1.0.0~alpha.1 before 1.0.0. The release number of the package is the version of
# Presswork, because each release of Presswork can have other patches for the same Typst.
release="${3/-/\~}"
name="typst-pw-${label//\//-}-${target}"
program="target/${target}/release/typst-pw"
version="$(awk '!/^#/ { print $2; exit }' third-party/typst/crates.txt)"

case "${target}" in
  x86_64-unknown-linux-gnu) arch=x86_64 ;;
  aarch64-unknown-linux-gnu) arch=aarch64 ;;
  *)
    echo "There is no typst-pw package for ${target}." >&2
    exit 1
    ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
mkdir -p dist
root="${work}/rpm"
install -D -m 755 "${program}" "${root}/usr/bin/typst-pw"
install -D -m 644 "${program}.LICENSE" "${root}/usr/share/licenses/typst-pw/LICENSE"
install -D -m 644 "${program}.NOTICE" "${root}/usr/share/licenses/typst-pw/NOTICE"
install -D -m 644 third-party/typst/README.md "${root}/usr/share/doc/typst-pw/README.md"
completions() {
  mkdir -p "$(dirname "${root}/usr/share/$2")"
  "${program}" completions "$1" > "${root}/usr/share/$2"
}
completions bash bash-completion/completions/typst-pw
completions zsh zsh/site-functions/_typst-pw
completions fish fish/vendor_completions.d/typst-pw.fish

cat > "${work}/typst-pw.spec" << EOF
Name: typst-pw
Version: ${version}
Release: ${release}
Summary: Typst with the patches of Presswork
License: Apache-2.0
URL: https://getpresswork.github.io/presswork/
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

%description
The command-line program of Typst with the patches that Presswork uses. It corrects faults of the
layout, and it needs less time and memory for long books. The command is typst-pw, so the official
Typst can also be on the computer.

%install
cp -a ${root}/. %{buildroot}/

%files
/usr/bin/typst-pw
/usr/share/bash-completion/completions/typst-pw
/usr/share/zsh/site-functions/_typst-pw
/usr/share/fish/vendor_completions.d/typst-pw.fish
%doc /usr/share/doc/typst-pw
%license /usr/share/licenses/typst-pw
EOF
rpmbuild -bb --target "${arch}" --define "_topdir ${work}/rpmbuild" "${work}/typst-pw.spec"
cp "${work}/rpmbuild/RPMS/${arch}/typst-pw-${version}-${release}.${arch}.rpm" "dist/${name}.rpm"
