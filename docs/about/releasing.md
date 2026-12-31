# Releasing

Every crate has the same version, the workspace's. A release is a tag
`v0.1.0` with that version, and the Release workflow run on it by hand:
CI, the docs, then the crates and the GitHub release.

Before the tag:

```sh
make crate-names     # crates.io takes every name
make package-check   # every crate builds from its own package
make publish-list    # what will be published, in order
```

## The first version

The workflow publishes through crates.io's trusted publishing, which only
takes crates already there. The first version of a crate goes up by hand:

1. Sign in to crates.io and verify an email address (Account Settings).
2. Make an API token there that may publish new crates, and `cargo login`.
3. `python3 scripts/publish_crates.py --go`

crates.io takes five new crates at once, then one every ten minutes, so
the 25 take about three and a half hours. The script waits. Stopped, it
goes on where it was when run again.

Then, on each crate's settings page, add this repository's `release.yml`
(environment `crates-io`) as a trusted publisher, and revoke the token.

A version can't be taken back once published, only yanked: a yanked one
stays readable, and its number can't be used again.

## The patched Rune

`vendor/rune` is published as `i3tui-rune` with a version of its own.
Change the patch and that version has to go up too, or what's on
crates.io stays the old one.
