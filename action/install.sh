#!/bin/bash
# Installs the md-export of this action's own version into the runner's tool cache, unless it is there, and sets up the
# job for it. Unlike the install script, it leaves other versions, as a runner may have several jobs.
set -euo pipefail
fail() {
  echo "::error::$*"
  exit 1
}

sum() {
  if command -v sha256sum > /dev/null; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi | cut -d ' ' -f 1
}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$GITHUB_ACTION_PATH/Cargo.toml")
releases=${MD_EXPORT_RELEASES:-https://github.com/jdc-projects/md-export/releases}
case $RUNNER_ARCH in
  ARM64) processor=aarch64 ;;
  X64) processor=x86_64 ;;
  *) fail "md-export does not support this processor, $RUNNER_ARCH" ;;
esac
program=md-export
case $RUNNER_OS in
  Linux) system=unknown-linux-gnu ending=tar.gz data=${XDG_DATA_HOME:-$HOME/.local/share}/md-export- ;;
  macOS) system=apple-darwin ending=tar.gz data=${XDG_DATA_HOME:-$HOME/.local/share}/md-export- ;;
  Windows) system=pc-windows-msvc ending=zip data=$LOCALAPPDATA\\md-export\\ program=md-export.exe ;;
  *) fail "md-export does not support $RUNNER_OS" ;;
esac
name=md-export-$version-$processor-$system
# Each install gets a folder of its own, and this file names the one to use. So jobs side by side never change or delete
# what another uses, and nothing counts before it is complete.
cache=$RUNNER_TOOL_CACHE/md-export/$version
named=$cache/$RUNNER_ARCH
installed() { [ -f "$named" ] && folder=$cache/$(cat "$named") && [ -x "$folder/$program" ]; }

if installed; then
  echo "md-export $version is there already"
else
  command -v curl > /dev/null || fail "this needs curl"
  # Looks again, as another job may just have finished.
  if [ -e "$named" ] && ! installed; then rm -f "$named"; fi # names a folder that somebody has deleted
  mkdir -p "$cache"
  new=$(mktemp -d "$cache/$RUNNER_ARCH.XXXXXX")
  work=$(mktemp -d)
  trap 'rm -rf "$work" "$new"' EXIT
  for file in SHA256SUMS "$name.$ending"; do
    curl --fail --location --silent --show-error --proto '=https,file' --proto-redir '=https' --retry 3 --connect-timeout 30 \
      --output "$work/$file" "$releases/download/v$version/$file" || fail "cannot download $file of md-export $version"
    [ -f "$work/$file" ] || fail "cannot download $file of md-export $version" # with --retry, curl 8.14.1 of macOS 27.3 says that all is well
  done
  grep -qxF "$(sum "$work/$name.$ending")  $name.$ending" "$work/SHA256SUMS" || fail "the checksum of $name.$ending is wrong. Try again"
  # Git for Windows has a tar that cannot read a zip, before Windows' own, which can.
  if [ "$RUNNER_OS" = Windows ]; then
    "$(cygpath --unix "$SYSTEMROOT")/System32/tar.exe" -xf "$(cygpath --windows "$work/$name.zip")" -C "$(cygpath --windows "$new")"
  else
    tar -xzof "$work/$name.tar.gz" -C "$new"
  fi
  [ "$("$new/$name/$program" --version)" = "md-export $version" ] || fail "md-export does not run here"
  echo "${new##*/}/$name" > "$new/name"
  # A link fails if the file is there, so that of jobs side by side, one wins and the others use that.
  if ln "$new/name" "$named" 2> /dev/null; then trap 'rm -rf "$work"' EXIT; fi
  installed || fail "cannot install md-export in $cache"
fi

if [ "$RUNNER_OS" = Windows ]; then folder=$(cygpath --windows "$folder"); fi
echo "$folder" >> "$GITHUB_PATH"
# Later steps that run md-export themselves have these too.
echo "::add-matcher::$GITHUB_ACTION_PATH/action/problems.json"
if [ -z "${SOURCE_DATE_EPOCH-}" ] && date=$(git -c safe.directory='*' log -1 --format=%ct 2> /dev/null); then
  echo "SOURCE_DATE_EPOCH=$date" >> "$GITHUB_ENV"
fi

# What the config takes from elsewhere, by what its lock file says.
config=${CONFIG:-${MD_EXPORT_CONFIG:-md-export.yaml}}
lock=${config%.*}.lock
if [ -f "$lock" ]; then
  {
    echo "key=md-export-$RUNNER_OS-$RUNNER_ARCH-$(sum "$lock")"
    echo "kept<<END"
    echo "${data}plugins"
    echo "${data}designs"
    echo "${data}fonts"
    echo "END"
  } >> "$GITHUB_OUTPUT"
fi
