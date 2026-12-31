#!/bin/sh
# Makes a .deb and an .rpm beside each Linux archive of a release: linux-packages.sh <folder> <version>
set -eu
version=$2
cd "$1"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

for archive in "md-export-$version-"*-linux-gnu.tar.gz; do
  [ -f "$archive" ] || { echo "No Linux archive of $version in $1" >&2 && exit 1; }
  name=${archive%.tar.gz}
  tar -xzf "$archive" -C "$work"
  case $name in
    *-x86_64-*) arch=amd64 ;;
    *-aarch64-*) arch=arm64 ;;
    *) echo "What is $archive for?" >&2 && exit 1 ;;
  esac
  for system in apt dnf; do echo $system > "$work/$system"; done
  cat > "$work/$name.yaml" << EOF
name: md-export
arch: $arch
version: $version
maintainer: md-export <https://github.com/jdc-projects/md-export/issues>
description: Convert Markdown to PDF, Word, HTML or PNG, with diagrams, charts and maths
homepage: https://md-export.jdc-projects.dev
license: MIT OR Apache-2.0
section: text
contents:
  - { src: "$work/$name/", dst: /usr/lib/md-export, type: tree }
  - { src: /usr/lib/md-export/md-export, dst: /usr/bin/md-export, type: symlink }
  # So that \`md-export upgrade\` can say how.
  - { src: "$work/apt", dst: /usr/lib/md-export/installed-by-package, packager: deb }
  - { src: "$work/dnf", dst: /usr/lib/md-export/installed-by-package, packager: rpm }
overrides:
  deb: { depends: [libc6 (>= 2.28)] }
  rpm: { depends: [glibc >= 2.28] }
deb: { compression: xz }
rpm: { compression: xz }
EOF
  nfpm package --config "$work/$name.yaml" --packager deb --target "$name.deb" &
  deb=$!
  nfpm package --config "$work/$name.yaml" --packager rpm --target "$name.rpm"
  wait $deb
  rm -r "${work:?}/$name"
done
