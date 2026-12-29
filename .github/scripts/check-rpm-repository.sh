#!/usr/bin/env bash
set -euo pipefail

# Installs and starts Presswork and typst-pw from an RPM repository in a container of each maintained
# version of Fedora and AlmaLinux, and with rpm-ostree on the newest Fedora Silverblue. For the
# check, a key for this check only signs the repository. With "website" as PACKAGES and "newest" as
# VERSION, the check uses the repository on the website of Presswork.

if [[ $# -lt 2 ]]; then
  echo "Usage: check-rpm-repository.sh PACKAGES VERSION [DISTRIBUTION...]
A distribution is, for example, fedora45, almalinux9, or silverblue45." >&2
  exit 1
fi

packages="$1"
version="${2/-/\~}"
shift 2
here="$(cd "$(dirname "$0")" && pwd)"
if [[ $# -gt 0 ]]; then
  releases=("$@")
else
  read -ra fedora <<< "$(bash "${here}/distribution-versions.sh" fedora)"
  read -ra almalinux <<< "$(bash "${here}/distribution-versions.sh" almalinux)"
  releases=("${fedora[@]/#/fedora}" "silverblue${fedora[-1]}" "${almalinux[@]/#/almalinux}")
fi
if [[ ${#releases[@]} -eq 0 ]]; then
  echo "There is no list of versions." >&2
  exit 1
fi

work="$(mktemp -d)"
server=""
finish() {
  [[ -z "${server}" ]] || kill "${server}" 2> /dev/null || true
  rm -rf "${work}"
}
trap finish EXIT
port="${PORT:-8765}"
site="http://127.0.0.1:${port}"

make_site() {
  export GNUPGHOME="${work}/gnupg"
  mkdir -m 700 "${GNUPGHOME}"
  gpg --batch --quiet --passphrase '' --quick-generate-key 'Check of the Presswork repository' rsa4096 sign never
  RPM_SIGNING_KEY="$(gpg --batch --armor --export-secret-keys)"
  export RPM_SIGNING_KEY
  gpgconf --kill all
  unset GNUPGHOME

  mkdir -p "${work}/site/packages"
  cp "${packages}"/*.rpm "${work}/site/packages/"
  RPM_REPOSITORY_URL="${site}/rpm" bash "${here}/rpm-repository.sh" "${work}/site/packages" "${site}/packages" "${work}/site/rpm"
  python3 -m http.server --bind 127.0.0.1 --directory "${work}/site" "${port}" > "${work}/server.log" 2>&1 &
  server=$!
}

if [[ "${packages}" == website ]]; then
  site=https://getpresswork.github.io/presswork
else
  packages="$(cd "${packages}" && pwd)"
  make_site
fi

cat > "${work}/check.sh" << 'EOF'
set -euo pipefail
version="$1"
site="$2"
curl -fsS "${site}/rpm/presswork.repo" -o /etc/yum.repos.d/presswork.repo
rpm -qa | sort > /tmp/before
if command -v rpm-ostree > /dev/null; then
  if [[ "${site}" == http://* ]]; then
    # rpm-ostree does not take a key from an address without TLS, such as the site of this check.
    key=/etc/pki/rpm-gpg/RPM-GPG-KEY-presswork
    curl -fsS "${site}/rpm/presswork.asc" -o "${key}"
    sed -i "s|^gpgkey=.*|gpgkey=file://${key}|" /etc/yum.repos.d/presswork.repo
  fi
  # Each more package makes an update of Silverblue slower.
  rpm-ostree install presswork typst-pw
  [[ "$(rpm -qa | sort | comm -13 /tmp/before - | wc -l)" == 2 ]]
  grep -q ':application/x-presswork-project:presswork\.toml' /usr/share/mime/globs2
  grep -q '^x-scheme-handler/presswork=' /usr/share/applications/mimeinfo.cache
else
  dnf install -y --setopt=install_weak_deps=False presswork typst-pw
fi
# rpm-ostree cannot add a package that has files out of /usr or changes the running system.
if rpm -ql presswork typst-pw | grep -v '^/usr/' || rpm -ql presswork typst-pw | grep '^/usr/local'; then
  exit 1
fi
[[ -z "$(rpm -q --scripts --triggers presswork typst-pw)" ]]
rpm -q --queryformat '%{NAME} %{VERSION} %{RELEASE}\n' presswork typst-pw
if [[ "${version}" != newest ]]; then
  [[ "$(rpm -q --queryformat '%{VERSION}' presswork)" == "${version}" ]]
  [[ "$(rpm -q --queryformat '%{RELEASE}' typst-pw)" == "${version}" ]]
fi
rpm --verify presswork typst-pw
if ldd /usr/bin/presswork /usr/bin/typst-pw | grep 'not found'; then
  exit 1
fi
cd /tmp
cat > book.typ << 'BOOK'
#set page(width: 200pt, height: 120pt, margin: 10pt)
#block(height: 62pt)[Start]
#outline()
#pagebreak()
= First chapter
= Second chapter
BOOK
typst-pw --version
# The corrections are on, so the title of the outline is on the second page, with the first entry.
[[ "$(typst-pw eval --in book.typ 'query(outline).first().location().page()')" == 2 ]]
[[ "$(typst-pw eval --corrections off --in book.typ 'query(outline).first().location().page()')" == 1 ]]
typst-pw compile book.typ
[[ "$(head -c 5 book.pdf)" == "%PDF-" ]]
bash /start.sh
if command -v rpm-ostree > /dev/null; then
  exit 0
fi
dnf remove -y presswork typst-pw
[[ ! -e /usr/bin/presswork && ! -e /usr/bin/typst-pw ]]
EOF
for release in "${releases[@]}"; do
  case "${release}" in
    fedora*) image="registry.fedoraproject.org/fedora:${release#fedora}" ;;
    silverblue*) image="quay.io/fedora/fedora-silverblue:${release#silverblue}" ;;
    *) image="quay.io/almalinuxorg/almalinux:${release#almalinux}" ;;
  esac
  echo "${image}"
  # shellcheck disable=SC2086 # The variable has the options for a container behind a proxy.
  docker run --rm --network host ${CONTAINER_OPTIONS:-} --volume "${work}/check.sh:/check.sh:ro,z" \
    --volume "${here}/check-start.sh:/start.sh:ro,z" "${image}" bash /check.sh "${version}" "${site}"
done
echo "Presswork ${version} and typst-pw install and start on ${releases[*]}."
