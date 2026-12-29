#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 4 ]]; then
  echo "Usage: package-linux.sh TARGET LABEL VERSION APPIMAGE-TOOLS" >&2
  exit 1
fi

target="$1"
label="$2"
# DEB and RPM sort 1.0.0~alpha.1 before 1.0.0.
version="${3/-/\~}"
tools="$4"
id="io.github.getpresswork.Presswork"
name="presswork-${label//\//-}-${target}"
binary="target/${target}/release/presswork"
icons="crates/presswork/icons"

case "${target}" in
  x86_64-unknown-linux-gnu) deb_arch=amd64 rpm_arch=x86_64 ;;
  aarch64-unknown-linux-gnu) deb_arch=arm64 rpm_arch=aarch64 ;;
  *)
    echo "There are no Linux packages for ${target}." >&2
    exit 1
    ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
mkdir -p dist

stage() {
  local root="$1"
  install -D -m 755 "${binary}" "${root}/usr/bin/presswork"
  install -D -m 644 "packaging/linux/${id}.desktop" "${root}/usr/share/applications/${id}.desktop"
  install -D -m 644 "packaging/linux/${id}.xml" "${root}/usr/share/mime/packages/${id}.xml"
  for size in 16 24 32 48 64 128 256 512; do
    install -D -m 644 "${icons}/presswork-${size}.png" \
      "${root}/usr/share/icons/hicolor/${size}x${size}/apps/${id}.png"
  done
  install -D -m 644 "${icons}/presswork.svg" "${root}/usr/share/icons/hicolor/scalable/apps/${id}.svg"
  install -D -m 644 -t "${root}/usr/share/doc/presswork" LICENSE NOTICE README.md
}

summary="Typesetting and publication workbench for Typst"
description="Presswork is a desktop application to write, typeset, and publish books and other publications with Typst."

deb="${work}/deb"
stage "${deb}"
mkdir -p "${work}/shlibs/debian"
printf 'Source: presswork\n\nPackage: presswork\nArchitecture: any\n' > "${work}/shlibs/debian/control"
depends="$(cd "${work}/shlibs" && dpkg-shlibdeps -O -e "${deb}/usr/bin/presswork" | sed -n 's/^shlibs:Depends=//p')"
# A newer glibc has the parts of its old libraries in one file, so dpkg-shlibdeps asks for this newer
# glibc. check-glibc.sh examines the version that the program needs.
depends="$(sed -E 's/libc6 \(>= [0-9.]+\)/libc6 (>= 2.28)/' <<< "${depends}")"
# Presswork loads the libraries of the desktop at the start, so dpkg-shlibdeps does not find them.
# Without them, it stops at the start.
depends+=", libwayland-client0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0"
size="$(du -sk "${deb}" | cut -f 1)"
mkdir -p "${deb}/DEBIAN"
cat > "${deb}/DEBIAN/control" << EOF
Package: presswork
Version: ${version}
Architecture: ${deb_arch}
Maintainer: The Presswork Authors <https://github.com/getpresswork/presswork/issues>
Installed-Size: ${size}
Depends: ${depends}
Recommends: libegl1, libvulkan1, libwayland-egl1, xdg-desktop-portal, xdg-utils
Section: editors
Priority: optional
Homepage: https://getpresswork.github.io/presswork/
Description: ${summary}
 ${description}
EOF
dpkg-deb --root-owner-group --build "${deb}" "dist/${name}.deb"

rpm_root="${work}/rpm"
stage "${rpm_root}"
# Fedora has the licenses in their own folder, also in an image without documentation.
install -D -m 644 -t "${rpm_root}/usr/share/licenses/presswork" LICENSE NOTICE
rm "${rpm_root}/usr/share/doc/presswork/"{LICENSE,NOTICE}
cat > "${work}/presswork.spec" << EOF
Name: presswork
Version: ${version}
Release: 1
Summary: ${summary}
License: Apache-2.0
URL: https://getpresswork.github.io/presswork/
Requires: libwayland-client.so.0()(64bit)
Requires: libX11.so.6()(64bit)
Requires: libX11-xcb.so.1()(64bit)
Requires: libXcursor.so.1()(64bit)
Requires: libXi.so.6()(64bit)
Requires: libxkbcommon.so.0()(64bit)
Requires: libxkbcommon-x11.so.0()(64bit)
Recommends: libEGL.so.1()(64bit)
Recommends: libvulkan.so.1()(64bit)
Recommends: libwayland-egl.so.1()(64bit)
Recommends: xdg-desktop-portal
Recommends: xdg-utils
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

%description
${description}

%install
cp -a ${rpm_root}/. %{buildroot}/

%files
/usr/bin/presswork
/usr/share/applications/${id}.desktop
/usr/share/mime/packages/${id}.xml
/usr/share/icons/hicolor/*/apps/${id}.*
%doc /usr/share/doc/presswork
%license /usr/share/licenses/presswork
EOF
rpmbuild -bb --target "${rpm_arch}" --define "_topdir ${work}/rpmbuild" "${work}/presswork.spec"
cp "${work}/rpmbuild/RPMS/${rpm_arch}/presswork-${version}-1.${rpm_arch}.rpm" "dist/${name}.rpm"

appdir="${work}/AppDir"
stage "${appdir}"
ln -s usr/bin/presswork "${appdir}/AppRun"
cp "packaging/linux/${id}.desktop" "${appdir}/${id}.desktop"
cp "${icons}/presswork-256.png" "${appdir}/${id}.png"
ln -s "${id}.png" "${appdir}/.DirIcon"
ARCH="${rpm_arch}" "${tools}/appimagetool" --appimage-extract-and-run --no-appstream \
  --runtime-file "${tools}/runtime" "${appdir}" "dist/${name}.AppImage"
