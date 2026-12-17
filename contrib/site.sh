#!/bin/sh
# Puts the docs and the API docs together in _site, as GitHub Pages
# serves them: the docs at the root, the rustdoc under api/. Run after
# the docs are built into target/docs and `cargo doc` into target/doc.
set -eu
rm -rf _site
cp -r target/docs _site
cp -r target/doc _site/api
# api/ itself lands on the tiling crate's page, the one most people want.
printf '<!DOCTYPE html><meta http-equiv="refresh" content="0; url=i3tui_tiles/index.html"><a href="i3tui_tiles/index.html">i3tui API</a>\n' > _site/api/index.html
