#!/usr/bin/env bash
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/add-to-release.sh"
work="$(mktemp -d)"
trap 'rm -rf "${work}"' EXIT
mkdir -p "${work}/bin" "${work}/release" "${work}/dist"

# A copy of the two commands of gh, with a folder in the place of the release.
cat > "${work}/bin/gh" <<'END'
#!/usr/bin/env bash
set -euo pipefail
command="$2"
shift 3
case "${command}" in
  download) cp "${RELEASE}/SHA256SUMS" known ;;
  upload)
    for name in "$@"; do
      [[ "${name}" == --* ]] && break
      cp "${name}" "${RELEASE}/"
    done
    ;;
esac
END
chmod +x "${work}/bin/gh"
export PATH="${work}/bin:${PATH}" RELEASE="${work}/release" GITHUB_REPOSITORY=example/example

check() {
  local count
  (cd "${work}/release" && sha256sum --check --quiet SHA256SUMS)
  count="$(wc -l < "${work}/release/SHA256SUMS")"
  if [[ "${count}" -ne "$1" ]]; then
    echo "SHA256SUMS has ${count} lines, not $1." >&2
    exit 1
  fi
}

echo linux > "${work}/release/presswork-v1.0.0-linux.deb"
(cd "${work}/release" && sha256sum presswork-* > SHA256SUMS)
echo mac > "${work}/dist/presswork-v1.0.0-mac.dmg"
echo typst > "${work}/dist/typst-pw-v1.0.0-mac.tar.gz"
bash "${script}" v1.0.0 "${work}/dist"
check 3

# A second run has new files with the same names.
rm "${work}/dist/SHA256SUMS"
echo newer > "${work}/dist/presswork-v1.0.0-mac.dmg"
bash "${script}" v1.0.0 "${work}/dist"
check 3

echo "All tests of add-to-release.sh passed."
