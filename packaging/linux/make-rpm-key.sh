#!/usr/bin/env bash
set -euo pipefail

# Makes the key that signs the RPM packages and the repositories for the Linux distributions, one
# time for the project.
# The private key goes to a file on this computer and to the secret RPM_SIGNING_KEY of the
# repository on GitHub. Keep a copy of the file in a safe place. With a new key, each user must
# accept that key before the next update.

repository="${1:-getpresswork/presswork}"
file="${2:-${HOME}/presswork-rpm-signing-key.asc}"
for program in gpg gh; do
  if ! command -v "${program}" > /dev/null; then
    echo "Install ${program} first." >&2
    exit 1
  fi
done
if [[ -e "${file}" ]]; then
  echo "${file} is already there. The project needs only one key." >&2
  exit 1
fi
if ! secrets="$(gh secret list --repo "${repository}")"; then
  echo "Sign in with 'gh auth login' first, with an account that can change ${repository}." >&2
  exit 1
fi
if grep -q '^RPM_SIGNING_KEY' <<< "${secrets}"; then
  echo "${repository} already has a key." >&2
  exit 1
fi

GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
trap 'gpgconf --kill all; rm -rf "${GNUPGHOME}"' EXIT
gpg --batch --quiet --passphrase '' --quick-generate-key 'Presswork packages' rsa4096 sign never
(umask 077 && gpg --batch --armor --export-secret-keys > "${file}")
gh secret set RPM_SIGNING_KEY --repo "${repository}" < "${file}"
echo "The private key is in ${file}, and ${repository} has it as the secret RPM_SIGNING_KEY."
echo "Fingerprint: $(gpg --list-keys --with-colons | awk -F: '$1 == "fpr" { print $10; exit }')"
