#!/bin/sh
# Makes the container image from a Linux archive of a release for this processor: image.sh <archive> <version> <name>
# $ENGINE can be `podman`.
set -eu
archive=$1 version=$2 name=$3
scripts=$(cd "$(dirname "$0")" && pwd)
engine=${ENGINE:-docker}
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
mkdir "$work/files"
tar -xzf "$archive" -C "$work/files" --strip-components 1
address=https://github.com/jdc-projects/md-export
label=org.opencontainers.image
$engine build --file "$scripts/../image/Dockerfile" --tag "$name" \
  --label "$label.title=md-export" \
  --label "$label.description=Convert Markdown to PDF, Word, HTML or PNG, with diagrams, charts and maths" \
  --label "$label.source=$address" \
  --label "$label.documentation=https://md-export.jdc-projects.dev/install/#with-docker-or-podman" \
  --label "$label.licenses=MIT OR Apache-2.0" \
  --label "$label.version=$version" \
  --label "$label.revision=$(git -C "$scripts" rev-parse HEAD)" \
  "$work"
