#!/bin/sh
# Prints which platforms the Release workflow is to build and install on: all of them for a release, a pull request that
# changes the version or one that is labelled, and otherwise only a few.
# $BASE is the commit that a pull request is based on, and $LABELLED is `true` if it asks for all.
set -eu
version() { sed -n 's/^version = "\(.*\)"/\1/p'; }

all=true
if [ -n "${BASE-}" ] && [ "${LABELLED-}" != true ]; then
  before=$(git show "$BASE:Cargo.toml" | version)
  now=$(version < Cargo.toml)
  if [ "$before" = "$now" ]; then all=false; fi
fi

platforms=$(yq --output-format json .github/release-platforms.yml)
chosen=$(echo "$platforms" | jq --compact-output --argjson all "$all" '[.[] | select($all or .always)]')
echo "build=$chosen"
echo "images=$(echo "$chosen" | jq --compact-output '[.[] | select(.image)]')"
# Only this name is ever published, so that a release cannot take a few platforms for all.
if [ "$all" = true ]; then echo release=release; else echo release=release-of-few; fi
