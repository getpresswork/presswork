#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 3 ]]; then
  echo "Usage: check-macos-package.sh TARGET LABEL VERSION" >&2
  exit 1
fi

target="$1"
label="$2"
version="$3"
dmg="dist/presswork-${label//\//-}-${target}.dmg"
failures=0

case "${target}" in
  aarch64-apple-darwin) arch=arm64 ;;
  x86_64-apple-darwin) arch=x86_64 ;;
  *)
    echo "There is no DMG file for ${target}." >&2
    exit 1
    ;;
esac

fail() {
  echo "Failed: $1" >&2
  failures=$((failures + 1))
}

expect_key() {
  local key="$1"
  local expected="$2"
  local actual
  actual="$(plutil -extract "${key}" raw "${app}/Contents/Info.plist")"
  if [[ "${actual}" != "${expected}" ]]; then
    fail "${key} is '${actual}', not '${expected}'"
  fi
}

mount="$(mktemp -d)"
hdiutil attach -nobrowse -readonly -mountpoint "${mount}" "${dmg}" > /dev/null
trap 'hdiutil detach "${mount}" > /dev/null || true' EXIT
app="${mount}/Presswork.app"

if [[ ! -L "${mount}/Applications" ]]; then
  fail "the DMG file has no link to the Applications folder"
fi
for file in .DS_Store .background.tiff; do
  if [[ ! -f "${mount}/${file}" ]]; then
    fail "the window of the DMG file has no ${file}"
  fi
done
expect_key CFBundleIdentifier io.github.getpresswork.Presswork
expect_key CFBundleExecutable presswork
expect_key CFBundleIconFile presswork
expect_key CFBundleShortVersionString "${version}"
expect_key CFBundleVersion "${version%%-*}"
expect_key CFBundleDocumentTypes.0.LSItemContentTypes.0 io.github.getpresswork.typst
expect_key UTImportedTypeDeclarations.0.UTTypeTagSpecification.public\\.filename-extension.0 typ
expect_key LSEnvironment.WGPU_POWER_PREF low
expect_key CFBundleURLTypes.0.CFBundleURLSchemes.0 presswork
if [[ "$(lipo -archs "${app}/Contents/MacOS/presswork")" != "${arch}" ]]; then
  fail "the program is not for ${arch}"
fi
if [[ ! -f "${app}/Contents/Resources/presswork.icns" ]]; then
  fail "the app has no icon file"
fi
# macOS shows this text when it asks for the permission to use a folder.
for key in $(plutil -p "${app}/Contents/Info.plist" | sed -n 's/^ *"\(NS[A-Za-z]*UsageDescription\)".*/\1/p'); do
  if ! plutil -extract "${key}" raw "${app}/Contents/Resources/es.lproj/InfoPlist.strings" > /dev/null; then
    fail "${key} has no Spanish text"
  fi
done
if ! codesign --verify --strict "${app}"; then
  fail "the signature of the app is not valid"
fi
if [[ "${MACOS_SIGNING:-false}" == true ]]; then
  details="$(codesign --display --verbose=2 "${app}" 2>&1)"
  if ! grep -q '^Authority=Developer ID Application' <<< "${details}"; then
    fail "the app has no Developer ID signature"
  fi
  if ! grep -q '^Timestamp=' <<< "${details}"; then
    fail "the signature of the app has no time stamp"
  fi
  if ! grep -Eq '^CodeDirectory .*flags=.*runtime' <<< "${details}"; then
    fail "the app does not use the hardened runtime"
  fi
  if ! codesign --verify --strict "${dmg}"; then
    fail "the signature of the DMG file is not valid"
  fi
fi
if [[ "${MACOS_NOTARY:-false}" == true ]]; then
  if ! xcrun stapler validate "${dmg}"; then
    fail "the DMG file has no notarization ticket"
  fi
  if ! spctl --assess --type open --context context:primary-signature "${dmg}"; then
    fail "Gatekeeper does not accept the DMG file"
  fi
fi

if [[ "${failures}" -ne 0 ]]; then
  echo "${failures} macOS package checks failed." >&2
  exit 1
fi
echo "The DMG file of Presswork ${version} is correct."
