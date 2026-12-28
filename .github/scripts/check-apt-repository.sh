#!/usr/bin/env bash
set -euo pipefail

# Installs Presswork and typst-pw from an APT repository in a container of each Linux Mint version
# that the Linux Mint project maintains. For the check, a key for this check only signs the
# repository. The site of the check has TLS, and it sends the packages from a different address, as
# GitHub does. With "website" as PACKAGES and "newest" as VERSION, the check uses the repository on
# the website of Presswork.

if [[ $# -lt 2 ]]; then
  echo "Usage: check-apt-repository.sh PACKAGES VERSION [MINT-VERSION...]" >&2
  exit 1
fi

packages="$1"
version="${2/-/\~}"
shift 2
here="$(cd "$(dirname "$0")" && pwd)"
if [[ $# -gt 0 ]]; then
  releases=("$@")
else
  read -ra releases <<< "$(bash "${here}/mint-versions.sh")"
fi
if [[ ${#releases[@]} -eq 0 ]]; then
  echo "There is no list of Linux Mint versions." >&2
  exit 1
fi

work="$(mktemp -d)"
server=""
finish() {
  [[ -z "${server}" ]] || kill "${server}" 2> /dev/null || true
  rm -rf "${work}"
}
trap finish EXIT
port="${PORT:-8766}"
site="https://localhost:${port}"

make_site() {
  export GNUPGHOME="${work}/gnupg"
  mkdir -m 700 "${GNUPGHOME}"
  gpg --batch --quiet --passphrase '' --quick-generate-key 'Check of the Presswork repository' rsa4096 sign never
  RPM_SIGNING_KEY="$(gpg --batch --armor --export-secret-keys)"
  export RPM_SIGNING_KEY
  gpgconf --kill all
  unset GNUPGHOME

  mkdir -p "${work}/site/files"
  cp "${packages}"/*.deb "${work}/site/files/"
  APT_REPOSITORY_URL="${site}/apt" bash "${here}/apt-repository.sh" \
    "${work}/site/files" "${site}/download/v${version}" "${work}/site/apt"
  openssl req -x509 -newkey rsa:2048 -nodes -days 2 -subj /CN=localhost \
    -addext subjectAltName=DNS:localhost -keyout "${work}/key.pem" -out "${work}/site.pem" 2> /dev/null
  cat > "${work}/server.py" << 'EOF'
import functools
import http.server
import ssl
import sys

folder, certificate, key, port = sys.argv[1:]


class Site(http.server.SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        if self.path.startswith("/download/"):
            self.send_response(302)
            self.send_header("Location", f"https://localhost:{port}/files/{self.path.split('/')[-1]}")
            self.send_header("Content-Length", "0")
            self.end_headers()
        else:
            super().do_GET()


server = http.server.ThreadingHTTPServer(
    ("127.0.0.1", int(port)), functools.partial(Site, directory=folder)
)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(certificate, key)
server.socket = context.wrap_socket(server.socket, server_side=True)
server.serve_forever()
EOF
  python3 "${work}/server.py" "${work}/site" "${work}/site.pem" "${work}/key.pem" "${port}" \
    > "${work}/server.log" 2>&1 &
  server=$!
}

if [[ "${packages}" == website ]]; then
  site=https://getpresswork.github.io/presswork
  : > "${work}/site.pem"
else
  packages="$(cd "${packages}" && pwd)"
  make_site
fi

cat > "${work}/check.sh" << 'EOF'
set -euo pipefail
version="$1"
site="$2"
export DEBIAN_FRONTEND=noninteractive
echo 'Dpkg::Use-Pty "0";' > /etc/apt/apt.conf.d/91check
certificate=()
if [[ -s /site.pem ]]; then
  certificate=(--ca-certificate=/site.pem)
  echo 'Acquire::https::CaInfo "/site.pem";' > /etc/apt/apt.conf.d/90check
fi
wget -q "${certificate[@]}" -O /etc/apt/keyrings/presswork.asc "${site}/apt/presswork.asc"
wget -q "${certificate[@]}" -O /etc/apt/sources.list.d/presswork.list "${site}/apt/presswork.list"
apt-get update 2>&1 | tee /tmp/update
if grep -E "^[EWN]:.*(presswork|${site#https://})" /tmp/update; then
  exit 1
fi
apt-get install --yes --no-install-recommends presswork typst-pw
dpkg-query --show --showformat='${Package} ${Version}\n' presswork typst-pw
if [[ "${version}" != newest ]]; then
  [[ "$(dpkg-query --show --showformat='${Version}' presswork)" == "${version}" ]]
  [[ "$(dpkg-query --show --showformat='${Version}' typst-pw)" == *"-${version}" ]]
fi
# The images of Linux Mint leave out the documentation of each package.
if dpkg --verify presswork typst-pw | grep -v ' /usr/share/doc/'; then
  exit 1
fi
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
apt-get remove --yes presswork typst-pw
[[ ! -e /usr/bin/presswork && ! -e /usr/bin/typst-pw ]]
EOF
for release in "${releases[@]}"; do
  image="linuxmintd/${release}-amd64"
  [[ "${release}" == lmde* ]] || image="linuxmintd/mint${release}-amd64"
  echo "${image}"
  present="$(docker images --quiet "${image}")"
  # shellcheck disable=SC2086 # The variable has the options for a container behind a proxy.
  docker run --rm --network host ${CONTAINER_OPTIONS:-} --volume "${work}/check.sh:/check.sh:ro,z" \
    --volume "${work}/site.pem:/site.pem:ro,z" "${image}" bash /check.sh "${version}" "${site}"
  # Each image needs approximately 3 GB, so an image that this script downloaded does not stay.
  [[ -n "${present}" ]] || docker image rm "${image}" > /dev/null
done
echo "Presswork ${version} and typst-pw install on Linux Mint ${releases[*]}."
