#!/bin/sh
# Adds what apt and dnf read to a release with its packages, signed with the only key that gpg has:
# linux-index.sh <folder> <version> <address of all releases>
# apt takes everything from the release. dnf needs folders, which a release cannot have, so the website has its index.
set -eu
version=$2 releases=$3
cd "$1"
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT

mkdir "$work/apt" "$work/rpm"
# The version's own address, as with that of the latest release, a list from before a newer one would lead to no file.
apt-ftparchive packages . | sed "s|^Filename: \./|Filename: download/v$version/|" > "$work/apt/Packages"
apt-ftparchive -o APT::FTPArchive::Release::Origin=md-export -o APT::FTPArchive::Release::Suite=latest/download/ \
  -o APT::FTPArchive::Release::Architectures="amd64 arm64" release "$work/apt" > "$work/Release"
cp "$work/apt/Packages" .
gpg --batch --yes --clearsign --output InRelease "$work/Release"

# gzip, as old versions of dnf cannot read the default.
createrepo_c --no-database --general-compress-type gz --baseurl "$releases/download/v$version/" \
  --outputdir "$work/rpm" .
gpg --batch --armor --detach-sign "$work/rpm/repodata/repomd.xml"
tar -C "$work" -czf "md-export-$version-rpm-index.tar.gz" rpm
