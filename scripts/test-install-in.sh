#!/bin/sh
# Tests installing in a container of each image: test-install-in.sh <image>...
set -eu
[ $# -gt 0 ]
failed=
for image in "$@"; do
  echo "::group::$image"
  MD_EXPORT_IMAGE="docker.io/library/$image" mise run test-install || failed="$failed $image"
  echo "::endgroup::"
done
if [ -n "$failed" ]; then
  echo "::error::Failed:$failed"
  exit 1
fi
