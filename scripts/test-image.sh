#!/bin/sh
# Tries the container image: test-image.sh <image> <version> <the archive that it was made from>
# $ENGINE can be `podman`.
set -eu
image=$1 version=$2 archive=$3
repository=$(cd "$(dirname "$0")/.." && pwd)
engine=${ENGINE:-docker}
mkdir -p "$repository/target"
work=$(mktemp -d "$repository/target/image-XXXXXX")
chmod 755 "$work"
volume=md-export-test-$$
trap '$engine volume rm --force $volume > /dev/null; $engine run --rm --volume "$work:/w" "$system" rm -rf /w/image /w/archive; rm -rf "$work"' EXIT
system=$(sed -n 's/^FROM \(docker[^ ]*\) .*/\1/p' "$repository/image/Dockerfile")
fail() {
  echo "::error::$*"
  exit 1
}
in_image() { $engine run --rm --env SOURCE_DATE_EPOCH=1 "$@"; }

[ "$(in_image "$image" --version)" = "md-export $version" ] || fail "another version"

echo "Every example is as the archive makes it, in a file system that cannot change"
for by in image archive; do
  cp -R "$repository/examples" "$work/$by"
  rm -rf "$work/$by/out"
  chmod -R a+rwX "$work/$by"
done
mkdir "$work/files"
tar -xzf "$archive" -C "$work/files" --strip-components 1
in_image --read-only --network none --volume "$work/image:/work" "$image"
in_image --volume "$work/archive:/work" --volume "$work/files:/md-export:ro" --workdir /work "$system" /md-export/md-export
[ "$(find "$work/image/out" -type f | wc -l)" -ge 13 ] || fail "too few files"
diff -r "$work/image/out" "$work/archive/out" || fail "not what the archive makes"

echo "It reads standard input, as whoever runs it"
page='# Hi
```mermaid
flowchart LR
  A --> B
```'
for user in 0:0 1234:1234; do
  echo "$page" | in_image --interactive --user $user "$image" convert - -o - > "$work/page.pdf"
  [ "$(head -c 5 "$work/page.pdf")" = %PDF- ] || fail "no PDF as $user"
done
mkdir -m 777 "$work/mine"
echo "$page" > "$work/mine/page.md"
in_image --user 1234:1234 --volume "$work/mine:/work" "$image" convert page.md -o page.html
[ "$($engine run --rm --volume "$work/mine:/w" "$system" stat -c %u:%g /w/page.html)" = 1234:1234 ] || fail "of another user"

echo "It downloads what a config uses, and keeps it in a volume"
echo '{ version: 1, fonts: [Inter], design: { extends: plain, body_font: Inter } }' > "$work/mine/md-export.yaml"
for args in "install --yes" "convert page.md -o font.pdf"; do
  # shellcheck disable=SC2086 # several arguments
  in_image --user 1234:1234 --volume "$volume:/home" --volume "$work/mine:/work" "$image" $args
done

echo "It trusts a project only at a path of its own"
if in_image --volume "$work/mine:/work" "$image" trust add . 2> "$work/said"; then fail "it trusts any project"; fi
grep -q 'a path of its own' "$work/said" || fail "$(cat "$work/said")"
in_image --volume "$work/mine:/projects/mine" --workdir /projects/mine "$image" trust add .
mkdir -p "$work/home/.config/md-export"
echo '{ "version": 2, "directories": ["/work"], "sources": [] }' > "$work/home/.config/md-export/trust.json"
if in_image --volume "$work/home:/home" --volume "$repository/examples/cards:/work:ro" "$image" convert cards.md -o - > /dev/null 2> "$work/said"; then
  fail "a list from elsewhere makes it trust any project"
fi
grep -q 'not trusted' "$work/said" || fail "$(cat "$work/said")"

echo "It stops when told to"
container=$($engine run --detach --interactive "$image" convert - -o -)
sleep 1
$engine stop --time 20 "$container" > /dev/null
code=$($engine inspect --format '{{.State.ExitCode}}' "$container")
$engine rm "$container" > /dev/null
[ "$code" = 143 ] || fail "ended with $code"

echo "It says how to get a newer one, and where the docs are"
mkdir "$work/latest" "$work/latest/latest" "$work/latest/latest/download"
echo "0  md-export-999.0.0-schemas.tar.gz" > "$work/latest/latest/download/SHA256SUMS"
said=$(in_image --volume "$work/latest:/releases:ro" --env MD_EXPORT_RELEASES=file:///releases "$image" upgrade --check)
case $said in *"pull a newer ghcr.io/jdc-projects/md-export-cli"*) ;; *) fail "$said" ;; esac
if said=$(in_image "$image" docs --path 2>&1); then fail "it has docs"; fi
case $said in *https://md-export.jdc-projects.dev*) ;; *) fail "$said" ;; esac

echo "It holds nothing else"
found=$(
  container=$($engine create "$image")
  $engine export "$container" | tar -t
  $engine rm "$container" > /dev/null
)
# Engines add some empty files of their own.
others=$(echo "$found" | grep -vE '/$|^usr/lib/md-export/(LICENSE-|designs/|installed-by-package$|licences/|md-export$|plugins/|runtimes/)|^usr/share/(doc|common-licenses)/|^var/lib/dpkg/status\.d/|^etc/(hostname|hosts|mtab|resolv\.conf|os-release|debian_version|ssl/certs/ca-certificates\.crt)$|^\.dockerenv$|^dev/|^run/|^(usr/)?lib(64)?/([a-z0-9_]+-linux-gnu/)?(ld-linux-[a-z0-9-]+|lib(c|dl|gcc_s|m|pthread))\.so\.[0-9]+$' || true)
[ -z "$others" ] || fail "for nothing: $others"
echo "All is well"
