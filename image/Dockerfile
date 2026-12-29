# The image of md-export, from the unpacked archive of a release: see scripts/image.sh.
FROM docker.io/library/buildpack-deps:trixie-curl@sha256:0ef1f7985094f84de459839374fcab108f9d03dd4b324b68bdc6daf7a7905f4c AS files
COPY . /image/usr/lib/md-export
WORKDIR /image
# Only what the programs load, the certificates for downloads, and the licences and versions of these.
RUN set -eu; \
  rm usr/lib/md-export/docs.html; \
  echo image > usr/lib/md-export/installed-by-package; \
  mkdir -p etc/ssl/certs var/lib/dpkg/status.d work; \
  mkdir -m 1777 home tmp; \
  cp /etc/ssl/certs/ca-certificates.crt etc/ssl/certs; \
  cp /etc/os-release etc; \
  find usr/lib/md-export -type f \( -perm -u+x -o -name '*.node' \) -exec ldd {} + > /tmp/loaded; \
  sed -nE 's/^\t(.* => )?(\/[^ ]+) \(0x.*/\2/p' /tmp/loaded > /tmp/files; \
  sort --unique --output /tmp/files /tmp/files; \
  for package in libc6 libgcc-s1 ca-certificates; do \
    dpkg --status "$package" > "var/lib/dpkg/status.d/$package"; \
    readlink --canonicalize "/usr/share/doc/$package/copyright" >> /tmp/files; \
  done; \
  xargs cp --dereference --parents --target-directory . < /tmp/files

# As root, so that it can write to a folder of yours under Docker on Linux and under Podman. `--user` makes it another.
FROM scratch
COPY --from=files /image /
ENV HOME=/home PATH=/usr/lib/md-export
WORKDIR /work
ENTRYPOINT ["/usr/lib/md-export/md-export"]
