# Progress

How far a task has got, as a bar with a percentage.

## Example

![Progress drawn in the i3tui theme](../img/components/progress.svg)

```text
 Downloading  64 %                               12.8 / 20.0 MB 

 Indexing                                          no total yet 
```

The bar is one block. The done part is filled with the colour and the rest is a dark shade, and the label, the percentage and the detail are written inside it, dark on the fill and light on the shade. A task with no total yet slides dim stripes of the colour along the bar, with its text light all the way.

```rust
Progress::new(done as f64 / total as f64)
    .label("Downloading")
    .detail(format!("{:.1} / {:.1} MB", done_mb, total_mb))
    .variant(Variant::Primary)
```

## Variants

Every variant takes its colour from the theme's palette. Each one also has a glyph or word, so it reads the same with no colour.

| variant | glyph | use it for |
|---|---|---|
| `Variant::Primary` | `●` | the main thing on the screen |
| `Variant::Secondary` | `○` | something that matters less |
| `Variant::Success` | `✓` | done, saved, healthy |
| `Variant::Danger` | `✗` | failed, removed, can't undo |
| `Variant::Warning` | `!` | needs a look |
| `Variant::Info` | `i` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

![progress variants](../img/components/progress-variants.svg)

<!-- svg: progress-variants -->
```text
 Primary  64 %                                                  

 Success  100 %                                            done 

 Warning  85 %                                 disk nearly full 

 Danger  30 %                                          2 failed 

 Info  50 %                                                     

 Disk  used 42 %  cache 18 %                       120 / 200 GB 
```

The last one is `.stacked(...)`: used and cached on one disk, each part in its own colour.

With `NO_COLOR` set, the done part is drawn reversed and the text stays, so the percentage still says it.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Progress::new(f)` | `f64` 0.0..=1.0 |  | how far |
| `Progress::indeterminate()` |  |  | moving stripes, for work with no total |
| `.label(s)` | `impl Into<String>` | none | inside the bar, at the left |
| `.detail(s)` | `impl Into<String>` | none | inside the bar, at the right |
| `.show_percent(b)` | `bool` | `true` | the percentage, after the label |
| `.stacked(parts)` | `&[(f64, Variant)]` | none | several bars in one, like a disk's used and cached |

## Responsive

The bar takes the whole width it's given. The text inside it gives way first: below `Sm` the detail is dropped, then the label, and the percentage stays.

## Keys

It takes no keys of its own.

## Events

It has no callbacks.

## Accessibility

The percentage is always drawn as text, inside the bar, so it reads without colour.

## Made from

ctm-widgets' `progress`.
