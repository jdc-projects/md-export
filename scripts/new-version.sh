#!/bin/sh
# Says whether the checked out commit, just merged into trunk, brings a new version, which is then to be released:
# `new=true` or `new=false`. Fails for one that cannot be. The Release workflow asks again just before it publishes, as
# another version may have come out since.
set -eu
version() { sed -n 's/^version = "\(.*\)"/\1/p'; }
fail() {
  echo "::error::$*" >&2
  exit 1
}

# Git's answers go into variables first, as a pipe would hide a failure.
before=$(git show HEAD^:Cargo.toml)
before=$(echo "$before" | version)
now=$(version < Cargo.toml)
[ -n "$now" ] || fail "Cargo.toml has no version"
if [ "$now" = "$before" ]; then
  echo new=false
  exit
fi

commit=$(git rev-parse HEAD)
found=$(git ls-remote --tags origin 'v*')
tags=$(echo "$found" | sed -n 's|.*refs/tags/v||p')
# An administrator may have tagged this very commit, as the runbook says. An annotated tag's commit is at its name with ^{}.
if echo "$tags" | grep -qxF "$now" &&
  ! echo "$found" | grep -qxF -e "$commit	refs/tags/v$now" -e "$commit	refs/tags/v$now^{}"; then
  fail "There is a tag v$now already, on another commit"
fi
# With ~, sort puts a pre-release before its release.
highest=$(printf '%s\n%s\n' "$tags" "$now" | sed 's/\^{}$//; s/-/~/' | sort -V | tail -1 | sed 's/~/-/')
[ "$highest" = "$now" ] || fail "$now is lower than $highest, which has a tag"
echo new=true
