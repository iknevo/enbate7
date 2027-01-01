#!/bin/sh
# Prints the name of the Debian 12 image the Linux app is built in
# (packaging/linux/build.Dockerfile), and builds it first unless Docker already
# has it. Building it takes minutes, as it compiles shaderc. The name ends in a
# hash of the Dockerfile, so a changed Dockerfile is always built again, and the
# actions keep the image from one run to the next
# (.github/actions/linux-build-image).
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
file="$root/packaging/linux/build.Dockerfile"
image="enbate7-build:$(sha256sum "$file" | cut -c1-16)"
if ! docker image inspect "$image" >/dev/null 2>&1; then
  docker build --quiet --tag "$image" --file "$file" "$root/packaging/linux" >&2
fi
echo "$image"
