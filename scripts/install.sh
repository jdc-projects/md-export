#!/bin/sh
# Installs md-export on macOS or Linux for the current user, or updates it:
# https://github.com/jdc-projects/md-export#install
#
# It writes only to ~/.local/share/md-export (or below $XDG_DATA_HOME) and the link ~/.local/bin/md-export.
# MD_EXPORT_VERSION chooses another version, and MD_EXPORT_RELEASES another address to download from.

# Everything is in functions, so that half a download does nothing.
main() {
  set -eu
  umask 022
  version=${MD_EXPORT_VERSION:-@VERSION@} # each release has its own version here
  releases=${MD_EXPORT_RELEASES:-https://github.com/jdc-projects/md-export/releases}
  case $version in
    @*) fail "this copy belongs to no release. Set MD_EXPORT_VERSION to a version from $releases" ;;
    [!0-9]* | *[!0-9A-Za-z.+-]*) fail "'$version' is not a version, such as 1.2.0" ;;
  esac
  case $releases in
    https://* | file://*) ;;
    *) fail "MD_EXPORT_RELEASES must start with https:// or file://" ;;
  esac
  [ -d "${HOME-}" ] || fail "HOME is not set to a folder"
  # shellcheck disable=SC2012 # Fedora's container has no find
  owner=$(ls -ldn "$HOME/." | while read -r _ _ id _; do echo "$id"; done)
  [ "$owner" = "$(id -u)" ] ||
    fail "HOME is $HOME, which is another user's. Run this as the user who is to have md-export, without sudo"

  case ${XDG_DATA_HOME-} in
    /*) root=$XDG_DATA_HOME/md-export ;;
    *) root=$HOME/.local/share/md-export ;;
  esac
  bin=$HOME/.local/bin
  link=$bin/md-export
  folder=$root/$version
  lock=
  temporary=
  new_link=
  new_mark=

  find_target
  stop_if_installed_otherwise

  trap clean_up EXIT
  trap '' PIPE # nobody reading what it says is no reason to stop half way
  mkdir -p "$root" "$bin" || fail "cannot write to $root and $bin"
  # Only one run at a time can make this file. With mkdir two could, in the uutils of Ubuntu 26.04.
  # A signal must not come before clean_up knows of it.
  trap '' HUP INT TERM
  if ! (set -C && : > "$root/.lock") 2> /dev/null; then
    [ -w "$root" ] || fail "cannot write to $root"
    fail "another install is running. If not, one was cut short: delete $root/.lock and try again"
  fi
  lock=$root/.lock
  temporary=$root/.new
  trap 'exit 1' HUP INT TERM
  rm -rf "$temporary" # from a run that was cut short
  mkdir "$temporary" || fail "cannot write to $root"

  # Everything beside the mark is ours to delete, so it never goes into a folder that somebody else uses.
  mark=$root/installed-by-script
  if [ ! -e "$mark" ]; then
    for other in "$root"/*; do
      [ ! -e "$other" ] || fail "$root holds something else, $other. Move it elsewhere first"
    done
    new_mark=$mark
    echo 1 > "$mark" # for `md-export upgrade`; the number is the version of this layout
  fi
  new_link=$bin/.md-export-new
  ln -sf "$folder/md-export" "$new_link" || fail "cannot write to $bin"

  if works "$folder"; then
    done="md-export $version is already installed."
  else
    fetch
    if [ -e "$folder" ]; then mv "$folder" "$temporary/broken"; fi
    mv "$temporary/$name" "$folder"
    done="Installed md-export $version in $folder"
  fi
  new_mark=
  mv -f "$new_link" "$link"
  for old in "$root"/[0-9]*.[0-9]*.[0-9]*/md-export; do
    [ ! -e "$old" ] || [ "$old" = "$folder/md-export" ] || rm -rf "${old%/md-export}" || true
  done
  say "$done"
  explain_path
}

say() {
  printf '%s\n' "$*" 2> /dev/null || true
}

fail() {
  say "install.sh: $*" >&2
  exit 1
}

clean_up() {
  if [ -n "$temporary" ]; then rm -rf "$temporary"; fi
  if [ -n "$new_link" ]; then rm -f "$new_link"; fi
  if [ -n "$new_mark" ]; then rm -f "$new_mark"; fi
  if [ -n "$lock" ]; then rm -f "$lock"; fi # last, as another run may start now
  rmdir "$root" 2> /dev/null || true # only if it is empty
}

find_target() {
  processor=$(uname -m)
  case $(uname -s) in
    Darwin)
      system=apple-darwin
      macos=$(sw_vers -productVersion)
      [ "${macos%%.*}" -ge 13 ] || fail "md-export needs macOS 13 or later, and this is $macos"
      # Rosetta gives the processor as x86_64.
      if [ "$(PATH=$PATH:/usr/sbin sysctl -n hw.optional.arm64 2> /dev/null)" = 1 ]; then processor=arm64; fi
      ;;
    Linux)
      system=unknown-linux-gnu
      glibc=$(getconf GNU_LIBC_VERSION 2> /dev/null) ||
        fail "md-export needs glibc, which this system does not have. Alpine and others with musl are not supported"
      glibc=${glibc#glibc }
      minor=${glibc#*.}
      [ "${glibc%%.*}" -eq 2 ] && [ "${minor%%.*}" -ge 28 ] ||
        fail "md-export needs glibc 2.28 or later, and this system has $glibc"
      ;;
    *) fail "md-export does not support $(uname -s) here. On Windows, use install.ps1 in PowerShell" ;;
  esac
  case $processor in
    arm64 | aarch64) target=aarch64-$system ;;
    x86_64 | amd64) target=x86_64-$system ;;
    *) fail "md-export does not support this processor, $processor" ;;
  esac
  if [ "$target" = x86_64-apple-darwin ] && [ "$version" != 1.0.0 ]; then
    fail "md-export 1.0.0 was the last version for Macs with an Intel processor. To install that, set MD_EXPORT_VERSION=1.0.0"
  fi
}

stop_if_installed_otherwise() {
  real_root=$(readlink -f "$root" 2> /dev/null) || real_root=$root
  if [ -L "$link" ]; then
    # What it leads to may be gone.
    ours "$(readlink "$link")" || ours "$(readlink -f "$link")" || already_at "$link"
  elif [ -e "$link" ]; then
    already_at "$link"
  fi
  (
    set -f
    IFS=:
    for place in $PATH; do
      if [ -f "$place/md-export" ] && [ -x "$place/md-export" ]; then
        ours "$(readlink -f "$place/md-export")" || already_at "$place/md-export"
      fi
    done
  )
}

ours() {
  case $1 in
    "$root"/[0-9]*/md-export | "$real_root"/[0-9]*/md-export) ;;
    *) return 1 ;;
  esac
}

already_at() {
  fail "md-export is already installed another way, at $1. Update it that way, or remove it first"
}

works() {
  [ -x "$1/md-export" ] && found=$("$1/md-export" --version) && [ "$found" = "md-export $version" ]
}

fetch() {
  name=md-export-$version-$target
  download SHA256SUMS
  expected=
  while read -r sum file; do
    if [ "$file" = "$name.tar.gz" ]; then expected=$sum; fi
  done < "$temporary/SHA256SUMS"
  [ -n "$expected" ] || fail "release $version has no $name.tar.gz"

  say "Downloading $name.tar.gz"
  download "$name.tar.gz"
  if command -v sha256sum > /dev/null; then
    actual=$(sha256sum < "$temporary/$name.tar.gz")
  else
    actual=$(shasum -a 256 < "$temporary/$name.tar.gz")
  fi
  [ "${actual%% *}" = "$expected" ] ||
    fail "the checksum of $name.tar.gz is wrong, so nothing was installed. Try again"

  tar -xzof "$temporary/$name.tar.gz" -C "$temporary" || fail "cannot unpack $name.tar.gz"
  works "$temporary/$name" || fail "the new md-export does not run here, so nothing was installed"
}

download() {
  url=$releases/download/v$version/$1
  if command -v curl > /dev/null; then
    progress=--silent
    if [ -t 2 ]; then progress=--progress-bar; fi
    curl --fail --location --show-error "$progress" --proto '=https,file' --proto-redir '=https' \
      --connect-timeout 30 --speed-limit 1 --speed-time 60 --retry 3 --globoff --output "$temporary/$1" "$url" || fail "cannot download $url"
    [ -f "$temporary/$1" ] || fail "cannot download $url" # with --retry, curl 8.14.1 of macOS 27.3 says that all is well
  elif command -v wget > /dev/null; then
    # It cannot refuse redirects to plain HTTP, so they go to a proxy that is not there.
    # BusyBox's sends HTTPS there too, and so fails: it does not check certificates.
    no_proxy='' http_proxy=http://127.0.0.1:1 ftp_proxy=http://127.0.0.1:1 \
      wget -q -T 60 -t 3 -O "$temporary/$1" "$url" || fail "cannot download $url"
  else
    fail "this needs curl or GNU wget"
  fi
}

explain_path() {
  case :$PATH: in *":$bin:"*) return ;; esac
  # shellcheck disable=SC2016 # the shell that reads the line is to expand it
  line='export PATH="$HOME/.local/bin:$PATH"'
  case ${SHELL-} in
    */zsh) file=$HOME/.zshrc ;;
    */bash) if [ "$system" = apple-darwin ]; then file=$HOME/.bash_profile; else file=$HOME/.bashrc; fi ;;
    */fish) file=$HOME/.config/fish/config.fish line='fish_add_path ~/.local/bin' ;;
    *) file="your shell's profile" ;;
  esac
  say "$bin is not on your PATH. Add this line to $file, then open a new terminal:"
  say "
  $line
"
}

main
