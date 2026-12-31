#!/bin/sh
# Pack Rove's packages into FOLDER/packages.tar.gz, with its checksum, for
# install.sh:  sh tools/pack-packages.sh FOLDER
set -eu
mkdir -p "$1"
out="$(cd "$1" && pwd)"
cd "$(dirname "$0")/.."
git archive --format=tar HEAD packages | gzip -9n > "$out/packages.tar.gz"
cd "$out"
if command -v sha256sum > /dev/null; then sha256sum packages.tar.gz; else shasum -a 256 packages.tar.gz; fi > packages.tar.gz.sha256
