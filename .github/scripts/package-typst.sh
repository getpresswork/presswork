#!/usr/bin/env bash
set -euo pipefail

# Makes the packages of typst-pw, the command-line program of Typst with the patches of Presswork.
# Each system gets an archive. Linux also gets an RPM package and a DEB package.

if [[ $# -ne 3 ]]; then
  echo "Usage: package-typst.sh TARGET LABEL VERSION" >&2
  exit 1
fi

target="$1"
label="$2"
# RPM and DEB sort 1.0.0~alpha.1 before 1.0.0. The release number of the package is the version of
# Presswork, because each release of Presswork can have other patches for the same Typst.
release="${3/-/\~}"
name="typst-pw-${label//\//-}-${target}"
program="target/${target}/release/typst-pw"
version="$(awk '!/^#/ { print $2; exit }' third-party/typst/crates.txt)"

case "${target}" in
  x86_64-unknown-linux-gnu) deb_arch=amd64 rpm_arch=x86_64 ;;
  aarch64-unknown-linux-gnu) deb_arch=arm64 rpm_arch=aarch64 ;;
  *-apple-darwin) ;;
  *)
    echo "There is no typst-pw package for ${target}." >&2
    exit 1
    ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
mkdir -p dist
summary="Typst with the patches of Presswork"
description="The command-line program of Typst with the patches that Presswork uses. It corrects faults of the
layout, and it needs less time and memory for long books. The command is typst-pw, so the official
Typst can also be on the computer."

completions() {
  mkdir -p "$(dirname "$2")"
  "${program}" completions "$1" > "$2"
}

archive="${work}/archive/${name}"
mkdir -p "${archive}"
cp "${program}" "${archive}/typst-pw"
cp "${program}.LICENSE" "${archive}/LICENSE"
cp "${program}.NOTICE" "${archive}/NOTICE"
cp third-party/typst/README.md "${archive}/README.md"
completions bash "${archive}/completions/typst-pw.bash"
completions zsh "${archive}/completions/_typst-pw"
completions fish "${archive}/completions/typst-pw.fish"
if [[ "${target}" == *-apple-darwin && -n "${MACOS_SIGN_IDENTITY:-}" ]]; then
  codesign --force --options runtime --timestamp --sign "${MACOS_SIGN_IDENTITY}" "${archive}/typst-pw"
fi
tar -czf "dist/${name}.tar.gz" -C "${work}/archive" "${name}"
if [[ "${target}" == *-apple-darwin ]]; then
  exit 0
fi

# The second argument is the folder of the license files. The third is the folder for zsh.
stage() {
  local root="$1"
  install -D -m 755 "${program}" "${root}/usr/bin/typst-pw"
  install -D -m 644 "${program}.LICENSE" "${root}/usr/share/$2/typst-pw/LICENSE"
  install -D -m 644 "${program}.NOTICE" "${root}/usr/share/$2/typst-pw/NOTICE"
  install -D -m 644 third-party/typst/README.md "${root}/usr/share/doc/typst-pw/README.md"
  completions bash "${root}/usr/share/bash-completion/completions/typst-pw"
  completions zsh "${root}/usr/share/zsh/$3/_typst-pw"
  completions fish "${root}/usr/share/fish/vendor_completions.d/typst-pw.fish"
}

deb="${work}/deb"
stage "${deb}" doc vendor-completions
mkdir -p "${work}/shlibs/debian" "${deb}/DEBIAN"
printf 'Source: typst-pw\n\nPackage: typst-pw\nArchitecture: any\n' > "${work}/shlibs/debian/control"
depends="$(cd "${work}/shlibs" && dpkg-shlibdeps -O -e "${deb}/usr/bin/typst-pw" | sed -n 's/^shlibs:Depends=//p')"
# A newer glibc has the parts of its old libraries in one file, so dpkg-shlibdeps asks for this newer
# glibc. check-glibc.sh examines the version that the program needs.
depends="$(sed -E 's/libc6 \(>= [0-9.]+\)/libc6 (>= 2.28)/' <<< "${depends}")"
cat > "${deb}/DEBIAN/control" << EOF
Package: typst-pw
Version: ${version}-${release}
Architecture: ${deb_arch}
Maintainer: The Presswork Authors <https://github.com/getpresswork/presswork/issues>
Installed-Size: $(du -sk "${deb}" | cut -f 1)
Depends: ${depends}
Section: text
Priority: optional
Homepage: https://getpresswork.github.io/presswork/
Description: ${summary}
$(sed 's/^/ /' <<< "${description}")
EOF
dpkg-deb --root-owner-group --build "${deb}" "dist/${name}.deb"

stage "${work}/rpm" licenses site-functions
cat > "${work}/typst-pw.spec" << EOF
Name: typst-pw
Version: ${version}
Release: ${release}
Summary: ${summary}
License: Apache-2.0
URL: https://getpresswork.github.io/presswork/
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

%description
${description}

%install
cp -a ${work}/rpm/. %{buildroot}/

%files
/usr/bin/typst-pw
/usr/share/bash-completion/completions/typst-pw
/usr/share/zsh/site-functions/_typst-pw
/usr/share/fish/vendor_completions.d/typst-pw.fish
%doc /usr/share/doc/typst-pw
%license /usr/share/licenses/typst-pw
EOF
rpmbuild -bb --target "${rpm_arch}" --define "_topdir ${work}/rpmbuild" "${work}/typst-pw.spec"
cp "${work}/rpmbuild/RPMS/${rpm_arch}/typst-pw-${version}-${release}.${rpm_arch}.rpm" "dist/${name}.rpm"
