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
GNUPGHOME=$(mktemp -d /tmp/gpg-XXXXXX) # a short path, as it holds a socket
export GNUPGHOME
trap 'gpgconf --kill gpg-agent; rm -rf "$work" "$GNUPGHOME"' EXIT
gpg --batch --quiet --passphrase '' --quick-gen-key trial rsa4096 sign never

mkdir "$work/new" "$work/old" "$work/linux"
cp "$release"/*-linux-gnu.deb "$release"/*-linux-gnu.rpm "$work/new"
for package in "$release"/*-linux-gnu.deb; do
  name=$(basename "$package" .deb | sed "s/-$version-/-0.0.1-/")
  mkdir "$work/$name"
  printf '#!/bin/sh\necho md-export 0.0.1\n' > "$work/$name/md-export"
  chmod +x "$work/$name/md-export"
  tar -C "$work" -czf "$work/old/$name.tar.gz" "$name"
done
"$scripts/linux-packages.sh" "$work/old" 0.0.1
"$scripts/linux-index.sh" "$work/old" 0.0.1 file:///release
"$scripts/linux-index.sh" "$work/new" "$version" file:///release
for age in old new; do tar -C "$work/$age" -xzf "$work/$age"/*-rpm-index.tar.gz; done

gpg --armor --export > "$work/linux/md-export.asc"
local='s|https://github.com/jdc-projects/md-export/releases/latest/download|file:/release|; s|https://md-export.jdc-projects.dev/linux|file:///linux|'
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
ln -s /w/linux /linux
use() { rm -f /release /w/linux/rpm && ln -s "/w/$1" /release && ln -s "/w/$1/rpm" /w/linux/rpm; }

use old
sh -eux "/w/$system-1"
[ "$(md-export --version)" = "md-export 0.0.1" ]
use new
sh -eux "/w/$system-2"
[ "$(md-export --version)" = "md-export $1" ]
[ "$(cat /usr/lib/md-export/installed-by-package)" = "$system" ]
printf '# Hi\n\n```mermaid\nflowchart LR\n  A --> B\n```\n' > /tmp/page.md
md-export convert /tmp/page.md
[ "$(head -c 5 /tmp/page.pdf)" = %PDF- ]
sh -eux "/w/$system-3"
[ ! -e /usr/lib/md-export ]
[ ! -e /usr/bin/md-export ]

# An index that somebody else changed.
cp -r /w/new /tmp/changed
echo >> /tmp/changed/Packages
echo >> /tmp/changed/rpm/repodata/repomd.xml
rm /release /w/linux/rpm
ln -s /tmp/changed /release
ln -s /tmp/changed/rpm /w/linux/rpm
rm -rf /var/lib/apt/lists/*
[ $system = apt ] || dnf clean all
if sh -eux "/w/$system-1"; then exit 1; fi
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
