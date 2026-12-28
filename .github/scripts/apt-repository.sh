#!/usr/bin/env bash
set -euo pipefail

# Makes the APT repository for Linux Mint from the DEB packages for x86_64 in a folder. The
# repository has only the data about the packages. The packages stay at URL, for example at the
# release on GitHub. The variable RPM_SIGNING_KEY has the key as text, the same as for the RPM
# packages. APT reads the signature of the data, and the data have the checksum of each package.

if [[ $# -ne 3 ]]; then
  echo "Usage: apt-repository.sh PACKAGES URL OUTPUT" >&2
  exit 1
fi
if [[ -z "${RPM_SIGNING_KEY:-}" ]]; then
  echo "APT needs a signed repository. Set RPM_SIGNING_KEY." >&2
  exit 1
fi

packages="$(cd "$1" && pwd)"
url="${2%/}"
mkdir -p "$3"
output="$(cd "$3" && pwd)"
site="${APT_REPOSITORY_URL:-https://getpresswork.github.io/presswork/apt}"

work="$(mktemp -d)"
trap 'gpgconf --homedir "${work}/gnupg" --kill all 2> /dev/null || true; rm -rf "${work}"' EXIT
export GNUPGHOME="${work}/gnupg"
mkdir -m 700 "${GNUPGHOME}"
gpg --batch --quiet --import <<< "${RPM_SIGNING_KEY}"
key="$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')"

# APT cannot take a package from a different website than the data, but its list of mirrors can
# have one address for the data and one for the packages. The path of a package contains the
# release, so the list stays the same for all releases.
printf '%s\ttype:index\n%s\ttype:deb\n' "${site}/" "${url%/*}/" > "${output}/mirrors.txt"

suite="${output}/dists/stable"
index="main/binary-amd64"
mkdir -p "${suite}/${index}/by-hash/SHA256"
mkdir "${work}/packages"
for package in "${packages}"/*.deb; do
  if [[ "$(dpkg-deb --field "${package}" Architecture)" == amd64 ]]; then
    ln -s "${package}" "${work}/packages/"
  fi
done
(cd "${work}/packages" && dpkg-scanpackages --multiversion . /dev/null) |
  sed "s|^Filename: \./|Filename: ${url##*/}/|" > "${suite}/${index}/Packages"
gzip --keep --no-name --best "${suite}/${index}/Packages"
{
  echo "Origin: Presswork"
  echo "Label: Presswork"
  echo "Suite: stable"
  echo "Codename: stable"
  echo "Date: $(date --utc --rfc-email)"
  echo "Architectures: amd64"
  echo "Components: main"
  echo "Description: Presswork, and Typst with the patches of Presswork"
  echo "Acquire-By-Hash: yes"
  echo "SHA256:"
  for file in Packages Packages.gz; do
    sum="$(sha256sum "${suite}/${index}/${file}" | cut -d ' ' -f 1)"
    echo " ${sum} $(stat --format %s "${suite}/${index}/${file}") ${index}/${file}"
    cp "${suite}/${index}/${file}" "${suite}/${index}/by-hash/SHA256/${sum}"
  done
} > "${suite}/Release"
gpg --batch --yes --local-user "${key}" --clear-sign --output "${suite}/InRelease" "${suite}/Release"
gpg --batch --yes --local-user "${key}" --armor --detach-sign --output "${suite}/Release.gpg" "${suite}/Release"

# The window Software Sources of Linux Mint 21 shows only repositories in a file with the name .list.
gpg --batch --armor --export "${key}" > "${output}/presswork.asc"
options="arch=amd64 signed-by=/etc/apt/keyrings/presswork.asc"
echo "deb [${options}] mirror+${site}/mirrors.txt stable main" > "${output}/presswork.list"
echo "The repository of $(grep -c '^Package:' "${suite}/${index}/Packages") packages is in ${output}."
