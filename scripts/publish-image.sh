#!/bin/sh
# Publishes the container image for all processors under one name: publish-image.sh <folder> <version> <name>
# The folder has an image-<processor>.tar for each. Prints the digest of what it published.
set -eu
folder=$1 version=$2 name=$3
list=md-export-list-$$
trap 'podman manifest rm $list > /dev/null; rm -f "$folder/digest"' EXIT
podman manifest create $list > /dev/null
for processor in x86_64 aarch64; do # all must be there
  podman manifest add $list "docker-archive:$folder/image-$processor.tar" > /dev/null
done
secure=true
case $name in localhost:*) secure=false ;; esac # as in a test
# Older versions of Docker cannot read anything newer than gzip.
podman manifest push --quiet --all --format oci --compression-format gzip --force-compression --tls-verify=$secure \
  --digestfile "$folder/digest" $list "docker://$name:$version" >&2
# A pre-release is nobody's latest.
case $version in
  *-*) ;;
  *)
    for tag in "${version%.*}" "${version%%.*}" latest; do
      skopeo copy --quiet --all --src-tls-verify=$secure --dest-tls-verify=$secure "docker://$name:$version" "docker://$name:$tag" >&2
    done
    ;;
esac
cat "$folder/digest"
