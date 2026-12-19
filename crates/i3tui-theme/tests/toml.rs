//! A theme written as TOML reads back as itself, whatever it holds.

use i3tui_theme::{Rgb, Role, Source, Swatch, THEMES, Theme};
use proptest::prelude::*;

fn rgb() -> impl Strategy<Value = Rgb> {
    any::<(u8, u8, u8)>().prop_map(|(r, g, b)| Rgb(r, g, b))
}

fn source() -> impl Strategy<Value = Source> {
    let swatches: Vec<Swatch> = Swatch::all().collect();
    prop_oneof![
        proptest::sample::select(swatches).prop_map(Source::Palette),
        rgb().prop_map(Source::Rgb),
        Just(Source::Clear),
    ]
}

proptest! {
    #[test]
    fn a_theme_written_out_reads_back_as_itself(
        base in proptest::sample::select(THEMES.to_vec()),
        name in "[a-z\"\\\\ \u{0}-\u{1f}\u{7f}\u{85}é\u{1f600}]{0,12}",
        swatches in proptest::collection::vec(rgb(), 12),
        roles in proptest::collection::vec(source(), Role::all().count()),
    ) {
        let mut theme = Theme::named(base).unwrap_or_default().with_name(name);
        for (swatch, colour) in Swatch::all().zip(swatches) {
            theme = theme.with_swatch(swatch, colour);
        }
        for (role, source) in Role::all().zip(roles) {
            theme = theme.with_role(role, source);
        }
        let read = Theme::from_toml(&theme.to_toml());
        prop_assert_eq!(read.ok(), Some(theme));
    }
}
