#!/bin/sh
# Builds the add-on for text, which Cargo does not do for tests, and puts it where the plugins in target/debug load it from.
set -eu
cargo build --quiet --locked --package md-export-text-addon
for built in "$CARGO_TARGET_DIR"/debug/libmd_export_text_addon.*; do
  case "$built" in
    *.so | *.dylib) cp "$built" "$CARGO_TARGET_DIR/debug/plugins/shared/text.node" ;;
  esac
done
