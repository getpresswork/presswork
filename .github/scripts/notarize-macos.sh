#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
  echo "Usage: notarize-macos.sh TARGET LABEL" >&2
  exit 1
fi

: "${APPLE_API_KEY:?Set APPLE_API_KEY to the text of the App Store Connect API key file.}"
: "${APPLE_API_KEY_ID:?Set APPLE_API_KEY_ID to the ID of the API key.}"
: "${APPLE_API_ISSUER:?Set APPLE_API_ISSUER to the issuer ID of the API key.}"

dmg="dist/presswork-${2//\//-}-${1}.dmg"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
key="${work}/AuthKey.p8"
printf '%s\n' "${APPLE_API_KEY}" > "${key}"
credentials=(--key "${key}" --key-id "${APPLE_API_KEY_ID}" --issuer "${APPLE_API_ISSUER}")

xcrun notarytool submit "${dmg}" "${credentials[@]}" \
  --wait --timeout 30m --output-format plist > "${work}/result.plist"
id="$(plutil -extract id raw "${work}/result.plist")"
status="$(plutil -extract status raw "${work}/result.plist")"
if [[ "${status}" != Accepted ]]; then
  echo "Apple did not accept the DMG file. The status is ${status}." >&2
  xcrun notarytool log "${id}" "${credentials[@]}" >&2 || true
  exit 1
fi

xcrun stapler staple "${dmg}"
echo "Apple accepted ${dmg}, and the DMG file has the ticket."
