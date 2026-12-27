#!/bin/sh
# Completes a release: gather-release.sh <folder> <version> <target>...
# The folder has the archives for exactly those targets, and the schemas. It may have Linux packages too. This adds the install scripts and SHA256SUMS.
set -eu
folder=$1 version=$2
shift 2
scripts=$(cd "$(dirname "$0")" && pwd)
cd "$folder"

expected=$(for part in schemas "$@"; do echo "md-export-$version-$part"; done | sort)
found=$(for file in *; do case $file in (*.deb | *.rpm) continue ;; esac; file=${file%.zip} && echo "${file%.tar.gz}"; done | sort)
if [ "$found" != "$expected" ]; then
  printf 'Expected archives:\n%s\nFound:\n%s\n' "$expected" "$found" >&2
  exit 1
fi

for file in install.sh install.ps1; do sed "s/@VERSION@/$version/" "$scripts/$file" > "$file"; done
if command -v sha256sum > /dev/null; then set -- sha256sum; else set -- shasum -a 256; fi
sums=$("$@" -- *)
echo "$sums" | sed 's/ \*/  /' > SHA256SUMS # Windows marks each file as binary
cat SHA256SUMS
