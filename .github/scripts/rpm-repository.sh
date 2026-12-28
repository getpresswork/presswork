#!/usr/bin/env bash
set -euo pipefail

# Makes an RPM repository from the packages in a folder. The repository has only the data about
# the packages. The packages stay at URL, for example at the release on GitHub.
# With the variable RPM_SIGNING_KEY, a private GnuPG key as text, it first signs the packages.

if [[ $# -ne 3 ]]; then
  echo "Usage: rpm-repository.sh PACKAGES URL OUTPUT" >&2
  exit 1
fi

packages="$(cd "$1" && pwd)"
url="${2%/}/"
mkdir -p "$3"
output="$(cd "$3" && pwd)"
site="${RPM_REPOSITORY_URL:-https://getpresswork.github.io/presswork/rpm}"

work="$(mktemp -d)"
trap 'gpgconf --homedir "${work}/gnupg" --kill all 2> /dev/null || true; rm -rf "${work}"' EXIT
export GNUPGHOME="${work}/gnupg"
mkdir -m 700 "${GNUPGHOME}"
key=""
if [[ -n "${RPM_SIGNING_KEY:-}" ]]; then
  gpg --batch --quiet --import <<< "${RPM_SIGNING_KEY}"
  key="$(gpg --batch --list-secret-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')"
  rpmsign --addsign --define "_gpg_name ${key}" "${packages}"/*.rpm
fi

mkdir "${work}/packages"
ln -s "${packages}"/*.rpm "${work}/packages/"
createrepo_c --quiet --general-compress-type=gz --baseurl "${url}" --outputdir "${output}" "${work}/packages"

check=0
if [[ -n "${key}" ]]; then
  check=1
  gpg --batch --yes --local-user "${key}" --armor --detach-sign \
    --output "${output}/repodata/repomd.xml.asc" "${output}/repodata/repomd.xml"
  gpg --batch --armor --export "${key}" > "${output}/presswork.asc"
fi
cat > "${output}/presswork.repo" << EOF
[presswork]
name=Presswork
baseurl=${site}
enabled=1
metadata_expire=6h
gpgcheck=${check}
repo_gpgcheck=${check}
EOF
if [[ -n "${key}" ]]; then
  # rpm-ostree on Fedora Silverblue takes a key only from a file on the computer. dnf takes both.
  echo "gpgkey=file:///etc/pki/rpm-gpg/RPM-GPG-KEY-presswork" >> "${output}/presswork.repo"
fi
echo "The repository of $(find "${packages}" -name '*.rpm' | wc -l) packages is in ${output}."
