#!/usr/bin/env bash
set -euo pipefail

: "${MACOS_CERTIFICATE:?Set MACOS_CERTIFICATE to the Developer ID certificate as base64 text.}"
: "${MACOS_CERTIFICATE_PASSWORD:?Set MACOS_CERTIFICATE_PASSWORD to the password of the certificate.}"
: "${RUNNER_TEMP:?Set RUNNER_TEMP to a temporary folder.}"
: "${GITHUB_ENV:?Set GITHUB_ENV to the file of the job environment.}"

keychain="${RUNNER_TEMP}/presswork-signing.keychain-db"
certificate="${RUNNER_TEMP}/presswork-signing.p12"
password="$(openssl rand -base64 24)"
trap 'rm -f "${certificate}"' EXIT

security create-keychain -p "${password}" "${keychain}"
security set-keychain-settings -lut 21600 "${keychain}"
security unlock-keychain -p "${password}" "${keychain}"
printf '%s' "${MACOS_CERTIFICATE}" | base64 --decode > "${certificate}"
security import "${certificate}" -k "${keychain}" -f pkcs12 \
  -P "${MACOS_CERTIFICATE_PASSWORD}" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple: -s -k "${password}" "${keychain}" > /dev/null
read -r -a keychains <<< "$(security list-keychains -d user | tr -d '"')"
security list-keychains -d user -s "${keychain}" "${keychains[@]}"

identity="$(security find-identity -v -p codesigning "${keychain}" |
  awk -F '"' '/Developer ID Application/ { print $2; exit }')"
if [[ -z "${identity}" ]]; then
  echo "The certificate is not a Developer ID Application certificate." >&2
  exit 1
fi
echo "MACOS_SIGN_IDENTITY=${identity}" >> "${GITHUB_ENV}"
echo "The keychain has the identity ${identity}."
