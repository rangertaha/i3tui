//! Themes for i3tui.
//!
//! Roles, the palette, the eight Bootstrap variants, the built-in light and
//! dark themes, and themes read from TOML. A theme reaches a subtree of
//! containers through the kernel's context. See docs/customize/theme.md.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod colour;
mod file;
mod palette;
mod provide;
mod role;
mod theme;
mod tone;
mod variant;
mod zone;

pub use colour::{BadColour, Bg, Fg, Hue, Ink, Rgb, Stroke, contrast, mix, on};
pub use file::{LARGEST, ThemeError};
pub use palette::{Palette, Swatch};
pub use provide::{RegistryTheme, ThemeProvider, ThemeSwitch, use_theme};
pub use role::{Kind, Role};
pub use theme::{Roles, Source, THEMES, Theme};
pub use tone::{FLASH, Tone, ToneColours};
pub use variant::Variant;
pub use zone::{Zone, use_zone};
