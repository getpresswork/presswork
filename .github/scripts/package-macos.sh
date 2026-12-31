#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: package-macos.sh TARGET LABEL VERSION" >&2
  exit 1
fi

target="$1"
label="$2"
version="$3"
name="presswork-${label//\//-}-${target}"

case "${target}" in
  aarch64-apple-darwin | x86_64-apple-darwin) ;;
  *)
    echo "There is no DMG file for ${target}." >&2
    exit 1
    ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
app="${work}/image/Presswork.app"
mkdir -p "${app}/Contents/MacOS" "${app}/Contents/Resources" dist

cp "target/${target}/release/presswork" "${app}/Contents/MacOS/presswork"
cp crates/presswork/icons/presswork.icns LICENSE NOTICE "${app}/Contents/Resources/"
sed -e "s/@VERSION@/${version}/g" -e "s/@NUMBER@/${version%%-*}/g" packaging/macos/Info.plist > "${app}/Contents/Info.plist"
cp -R packaging/macos/es.lproj "${app}/Contents/Resources/"
plutil -lint "${app}/Contents/Info.plist" "${app}/Contents/Resources/es.lproj/InfoPlist.strings"
identity="${MACOS_SIGN_IDENTITY:-}"
if [[ -n "${identity}" ]]; then
  codesign --force --options runtime --timestamp --sign "${identity}" "${app}"
else
  codesign --force --sign - "${app}"
fi
ln -s /Applications "${work}/image/Applications"
# The Finder reads the size of the window and the places of the icons from .DS_Store.
cp packaging/macos/layout.dsstore "${work}/image/.DS_Store"
cp packaging/macos/background.tiff "${work}/image/.background.tiff"

for attempt in 1 2 3 4 5; do
  if hdiutil create -volname Presswork -srcfolder "${work}/image" -fs HFS+ -format UDZO -ov "dist/${name}.dmg"; then
    if [[ -n "${identity}" ]]; then
      codesign --force --timestamp --sign "${identity}" "dist/${name}.dmg"
    fi
    exit 0
  fi
  echo "Attempt ${attempt} of hdiutil did not complete." >&2
  sleep 10
done
exit 1
