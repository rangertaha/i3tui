//! Each example app's config file reads with no issues, so the file that
//! documents every key stays one the app takes as it is.

use std::path::Path;

use i3tui_config::{Config, KEYS, Lookup};

#[test]
fn every_example_config_reads_clean_and_has_every_key() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    for app in ["trading", "coding", "desktop"] {
        let file = examples.join(app).join(format!("{app}.toml"));
        let config = Config::load(Lookup::new(app).flag(file.display().to_string()));
        assert_eq!(config.file(), Some(file.as_path()), "{app}");
        assert!(config.issues().is_empty(), "{app}: {:?}", config.issues());
        assert!(config.theme().is_some(), "{app}: no theme");
        assert!(config.path("data").is_some(), "{app}: no data path");
        for key in KEYS.iter().filter(|key| **key != "theme") {
            assert!(config.table(key).is_some(), "{app}: no [{key}]");
        }
    }
}
