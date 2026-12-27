#!/bin/sh
# Installs a release's packages in containers with the website's own commands, updates from an older version, and removes
# them: test-linux-packages.sh <folder> <version> <image>...
# Files stand in for the addresses, and a key made here for the real one.
set -eu
release=$(cd "$1" && pwd) version=$2
shift 2
scripts=$(cd "$(dirname "$0")" && pwd)
site=$scripts/../website
work=$(mktemp -d "$PWD/target/linux-XXXXXX")
chmod 755 "$work" # apt reads it as a user of its own
GNUPGHOME=$(mktemp -d /tmp/gpg-XXXXXX) # a short path, as it holds a socket
export GNUPGHOME
trap 'gpgconf --kill gpg-agent; rm -rf "$work" "$GNUPGHOME"' EXIT
gpg --batch --quiet --passphrase '' --quick-gen-key trial rsa4096 sign never

new=$work/download/v$version old=$work/download/v0.0.1
mkdir -p "$new" "$old" "$work/linux"
cp "$release"/*-linux-gnu.deb "$release"/*-linux-gnu.rpm "$new"
for package in "$new"/*.deb; do
  name=$(basename "$package" .deb | sed "s/-$version-/-0.0.1-/")
  mkdir "$work/$name"
  printf '#!/bin/sh\necho md-export 0.0.1\n' > "$work/$name/md-export"
  chmod +x "$work/$name/md-export"
  tar -C "$work" -czf "$old/$name.tar.gz" "$name"
done
"$scripts/linux-packages.sh" "$old" 0.0.1
cp -R "$new" "$work/forged"
"$scripts/linux-index.sh" "$old" 0.0.1 file:///releases
"$scripts/linux-index.sh" "$new" "$version" file:///releases
gpg --armor --export > "$work/linux/md-export.asc"
# The same release, but signed by somebody else.
gpg --batch --quiet --passphrase '' --quick-gen-key forger rsa4096 sign never
echo "default-key forger" > "$GNUPGHOME/gpg.conf"
"$scripts/linux-index.sh" "$work/forged" "$version" file:///releases
for folder in "$old" "$new" "$work/forged"; do tar -C "$folder" -xzf "$folder"/*-rpm-index.tar.gz; done

local='s|https://github.com/jdc-projects/md-export/releases|file:/releases|; s|https://md-export.jdc-projects.dev/linux|file:///linux|'
sed "$local" "$site/static/linux/md-export.repo" > "$work/linux/md-export.repo"
{
  sed "$local; /^Signed-By:/q" "$site/static/linux/md-export.sources"
  sed 's/^$/./; s/^/ /' "$work/linux/md-export.asc"
} > "$work/linux/md-export.sources"
# The first block under each heading installs, the second updates and the third removes.
for system in apt dnf; do
  awk -v manager="$system" -v into="$work/$system" '
    /^## / { here = index($0, "With " manager) }
    here && /^```/ { inside = !inside; if (inside) { block++; file = into "-" block }; next }
    here && inside { print > file }
  ' "$site/docs/install.md"
  sed -i.bak "$local" "$work/$system"-?
done

cat > "$work/try.sh" << 'EOF'
set -eux
if command -v apt > /dev/null; then
  system=apt
  echo 'APT::Get::Assume-Yes "true";' > /etc/apt/apt.conf.d/yes
else
  system=dnf
  echo assumeyes=1 >> /etc/dnf/dnf.conf
fi
printf '#!/bin/sh\nexec "$@"\n' > /usr/local/bin/sudo
chmod +x /usr/local/bin/sudo
mkdir -p /releases/latest
cp -R /w/linux /linux
ln -s /w/download /releases/download
use() { rm -f /releases/latest/download /linux/rpm && ln -s "$1" /releases/latest/download && ln -s "$1/rpm" /linux/rpm; }

use /w/download/v0.0.1
sh -eux "/w/$system-1"
[ "$(md-export --version)" = "md-export 0.0.1" ]
use "/w/download/v$1"
$system reinstall md-export # with a list from before the newer release
[ "$(md-export --version)" = "md-export 0.0.1" ]
sh -eux "/w/$system-2"
[ "$(md-export --version)" = "md-export $1" ]
[ "$(cat /usr/lib/md-export/installed-by-package)" = "$system" ]
printf '# Hi\n\n```mermaid\nflowchart LR\n  A --> B\n```\n' > /tmp/page.md
md-export convert /tmp/page.md
[ "$(head -c 5 /tmp/page.pdf)" = %PDF- ]
[ "$(md-export docs --path)" = /usr/lib/md-export/docs.html ]
sh -eux "/w/$system-3"
[ ! -e /usr/lib/md-export ]
[ ! -e /usr/bin/md-export ]

# It has the right checksums, so that only the signature is wrong.
use /w/forged
rm -rf /var/lib/apt/lists/*
[ $system = apt ] || dnf clean all
if sh -eux "/w/$system-1" > /tmp/log 2>&1; then exit 1; fi
cat /tmp/log
grep -E 'is not signed|signature verification error' /tmp/log
[ ! -e /usr/lib/md-export ]
EOF

engine=docker
command -v docker > /dev/null || engine=podman
failed=
for image in "$@"; do
  echo "::group::$image"
  $engine run --rm --volume "$work:/w" "docker.io/library/$image" sh /w/try.sh "$version" 2>&1 || failed="$failed $image"
  echo "::endgroup::"
done
if [ -n "$failed" ]; then
  echo "::error::Failed:$failed"
  exit 1
fi
