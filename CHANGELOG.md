# Changelog

## Unreleased

### Breaking changes

- The `i3tui-widgets` crate is gone. Use the components in `i3tui-components` instead. To show them in a tiling pane, put them in a `ComponentPane`.
- The facade's `widgets` module is gone, and so are its `widgets`, `markdown` and `passphrase` features. `highlight` and `images` now turn on the components' own.
- `Ladder::source(feed)` is now `Ladder::feed(feed)`. `Ladder::source` takes a source's name.

### Changes

- The crates came over from ctm in imux as i3tui-core, i3tui-tiles, i3tui-widgets, i3tui-data and i3tui-app. The widgets have since given way to components.
- The design docs: kernel, layout, components, forms, FDC3, Rune, and seven example apps.
