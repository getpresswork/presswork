#!/usr/bin/env bash
set -euo pipefail

# Runs cargo in a container of AlmaLinux 8, which has glibc 2.28. A program needs the glibc of the
# system that builds it, so the Linux programs then start on each distribution that has a package.

# With the variable BUILD_IMAGE, the script uses this image and does not make its own.
image="${BUILD_IMAGE:-presswork-build}"
if [[ -z "${BUILD_IMAGE:-}" ]]; then
  docker build --quiet --tag "${image}" - > /dev/null << 'EOF'
FROM quay.io/almalinuxorg/almalinux:8
RUN dnf install -y gcc-toolset-14-gcc gcc-toolset-14-gcc-c++ make perl-core && dnf clean all
ENV PATH=/cargo/bin:/opt/rh/gcc-toolset-14/root/usr/bin:/usr/local/bin:/usr/bin:/bin
EOF
fi

variables=(CARGO_HOME=/cargo RUSTUP_HOME=/rustup HOME=/tmp)
while IFS='=' read -r name value; do
  variables+=("${name}=${value}")
done < <(env | grep -E '^(CARGO_(TERM_COLOR|TARGET_DIR|INCREMENTAL|PROFILE_[A-Z_]+)|TYPST_[A-Z_]+|GITHUB_SHA)=')

folder="$(pwd)"
root="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck disable=SC2086 # The variable has the options for a container behind a proxy.
docker run --rm ${CONTAINER_OPTIONS:-} --user "$(id -u):$(id -g)" \
  "${variables[@]/#/--env=}" \
  --volume "$(realpath "${CARGO_HOME:-${HOME}/.cargo}"):/cargo" \
  --volume "$(realpath "${RUSTUP_HOME:-${HOME}/.rustup}"):/rustup" \
  --volume "${root}:${root}" --volume /tmp:/tmp --workdir "${folder}" \
  "${image}" cargo "$@"
