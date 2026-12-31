#!/bin/sh
# Builds every crate from the files its package holds, against the other
# packages, as someone who takes them from crates.io does. In a copy with
# the patched rune a member, so nothing has to be published first.
set -eu
cd "$(dirname "$0")/.."
out="${CARGO_TARGET_DIR:-$PWD/target}/package-check"
rm -rf "$out/src"
mkdir -p "$out/src"
git ls-files -z | tar --null -T - -cf - | tar -xf - -C "$out/src"
cd "$out/src"
sed 's#^members = .*#members = ["crates/*", "vendor/rune"]#; /^exclude = /d' Cargo.toml > Cargo.toml.new
mv Cargo.toml.new Cargo.toml
CARGO_TARGET_DIR="$out/target" cargo package --workspace --exclude i3tui-sims --allow-dirty
