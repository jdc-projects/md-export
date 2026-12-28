#!/bin/sh
# Says whether the checked out commit, just merged into trunk, brings a new version, which is then to be released:
# `new=true` or `new=false`.
set -eu
version() { sed -n 's/^version = "\(.*\)"/\1/p'; }

now=$(version < Cargo.toml)
[ -n "$now" ] || { echo "::error::Cargo.toml has no version" >&2; exit 1; }
if [ "$now" = "$(git show HEAD^:Cargo.toml | version)" ]; then
  echo new=false
  exit
fi

tags=$(git ls-remote --tags --refs origin 'v*' | sed 's|.*refs/tags/v||')
if echo "$tags" | grep -qxF "$now"; then
  echo new=false # as it is out already, such as after going back to it
  exit
fi
# A pre-release counts as its release here, as sort does not know which comes first.
highest=$(printf '%s\n%s\n' "$tags" "$now" | sed 's/-.*//' | sort -V | tail -1)
if [ "$highest" != "${now%%-*}" ]; then
  echo "::error::$now is lower than $highest, which is out" >&2
  exit 1
fi
echo new=true
