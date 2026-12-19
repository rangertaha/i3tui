//! `cx.use_config`: a component's own section, typed.

use i3tui_kernel::{Cx, Setter};
use serde::Serialize;
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use crate::config::{Config, Problem};
use crate::issue::Issue;
use crate::provider::Overrides;
use crate::setting;

/// The config hooks, on [`Cx`]: `use i3tui_config::UseConfig;`.
pub trait UseConfig {
    /// The section of the component `id`, read into `T`. What's set
    /// wins in this order:
    ///
    /// 1. what's saved for `id` over the file
    /// 2. the nearest [`ConfigProvider::section`] of `id`, then the ones
    ///    above it
    /// 3. `[components.<id>]` in the file
    /// 4. `T::default()`
    ///
    /// Give `T` `#[serde(default)]`, so a section that sets some keys
    /// keeps the defaults of the rest. A key `T` doesn't have, or a
    /// value of the wrong type, is left out and kept as an issue. The
    /// container renders again only when its own section changes. With
    /// no [`ConfigProvider`] above, it's `T::default()`.
    ///
    /// [`ConfigProvider`]: crate::ConfigProvider
    /// [`ConfigProvider::section`]: crate::ConfigProvider::section
    fn use_config<T>(&mut self, id: &str) -> T
    where
        T: DeserializeOwned + Default + PartialEq + Clone + 'static;

    /// [`UseConfig::use_config`] with what the code set on top, winning
    /// over everything else. `code` is any struct of `Option`s: the ones
    /// that are `Some` are set.
    fn use_config_with<T, P>(&mut self, id: &str, code: &P) -> T
    where
        T: DeserializeOwned + Default + PartialEq + Clone + 'static,
        P: Serialize;

    /// Everything in the config that didn't read, as the issues panel
    /// shows it. Empty with no [`ConfigProvider`] above.
    ///
    /// [`ConfigProvider`]: crate::ConfigProvider
    fn use_config_issues(&mut self) -> Vec<Issue>;

    /// The setter of the nearest config, to reload it or save state with
    /// [`ConfigSetter`]. `None` with no [`ConfigProvider`] above.
    ///
    /// [`ConfigProvider`]: crate::ConfigProvider
    /// [`ConfigSetter`]: crate::ConfigSetter
    fn use_config_setter(&mut self) -> Option<Setter<Config>>;
}

impl UseConfig for Cx {
    fn use_config<T>(&mut self, id: &str) -> T
    where
        T: DeserializeOwned + Default + PartialEq + Clone + 'static,
    {
        read(self, id, None)
    }

    fn use_config_with<T, P>(&mut self, id: &str, code: &P) -> T
    where
        T: DeserializeOwned + Default + PartialEq + Clone + 'static,
        P: Serialize,
    {
        // A struct of options with none set is an empty table.
        let code = Table::try_from(code).ok().filter(|code| !code.is_empty());
        read(self, id, code)
    }

    fn use_config_issues(&mut self) -> Vec<Issue> {
        if self.use_config_setter().is_none() {
            return Vec::new();
        }
        self.use_context_select(Config::issues)
    }

    fn use_config_setter(&mut self) -> Option<Setter<Config>> {
        // The setter's provider never changes, so reading it renders
        // nothing again.
        self.use_context::<Setter<Config>>()
    }
}

/// `id`'s layers merged, `code` on top, read into `T`, and what didn't
/// read kept in the config.
fn read<T>(cx: &mut Cx, id: &str, code: Option<Table>) -> T
where
    T: DeserializeOwned + Default + PartialEq + Clone + 'static,
{
    let setter = cx.use_config_setter();
    let mut merged = Table::new();
    if setter.is_some() {
        let key = id.to_owned();
        let (file, saved) = cx.use_context_select(move |config: &Config| config.layers(&key));
        let key = id.to_owned();
        let overrides = cx.use_context_select(move |overrides: &Overrides| overrides.of(&key));
        for layer in file.into_iter().chain(overrides).chain(saved) {
            merge(&mut merged, layer);
        }
    }
    if let Some(code) = code {
        merge(&mut merged, code);
    }
    // A `ConfigPath` in the section expands with the config's names,
    // so a change to `[paths]` reads the section again.
    let scope = if setter.is_some() {
        let key = id.to_owned();
        Some(cx.use_context_select(move |config: &Config| config.scope(&key)))
    } else {
        None
    };
    let (value, problems) = cx.use_memo((merged.clone(), scope.clone()), || {
        setting::within(scope, || decode::<T>(merged))
    });
    let id = id.to_owned();
    cx.use_effect((id, problems), move |(id, problems)| {
        let id = id.clone();
        if let Some(set) = setter {
            let noted = problems.clone();
            let at = id.clone();
            set.update(move |config| config.note(&at, &noted));
        }
        move || {
            if let Some(set) = setter {
                set.update(|config| config.unnote(&id));
            }
        }
    });
    value
}

/// `over` laid on `base`: tables merge key by key, anything else
/// replaces.
pub(crate) fn merge(base: &mut Table, over: Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(Value::Table(base)), Value::Table(over)) => merge(base, over),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// `table` read into `T`. A key of the wrong type is taken out and read
/// again without it, so one bad value doesn't cost the rest. Keys `T`
/// doesn't have are problems too, unless they hold a table: that's the
/// section of a nested id.
pub(crate) fn decode<T: DeserializeOwned + Default>(mut table: Table) -> (T, Vec<Problem>) {
    let mut problems = Vec::new();
    loop {
        let mut ignored = Vec::new();
        let read = serde_ignored::deserialize(Value::Table(table.clone()), |path| {
            ignored.push(path.to_string());
        });
        match read {
            Ok(value) => {
                for key in ignored {
                    if !matches!(get(&table, &key), Some(Value::Table(_))) {
                        problems.push((key, "isn't a setting here".to_owned()));
                    }
                }
                return (value, problems);
            }
            Err(err) => {
                let message = err.to_string();
                let (why, key) = match message.trim_end().rsplit_once("\nin `") {
                    Some((why, key)) => (why.to_owned(), key.trim_end_matches('`').to_owned()),
                    None => (message.trim_end().to_owned(), String::new()),
                };
                let taken = !key.is_empty() && take(&mut table, &key);
                problems.push((key, why));
                if !taken {
                    // Nothing to take out: the whole section is the defaults.
                    return (T::default(), problems);
                }
            }
        }
    }
}

/// The value at dotted `key` in `table`.
fn get<'a>(table: &'a Table, key: &str) -> Option<&'a Value> {
    let mut parts = key.split('.');
    let mut at = table.get(parts.next()?)?;
    for part in parts {
        at = at.as_table()?.get(part)?;
    }
    Some(at)
}

/// Takes dotted `key` out of `table`, `false` when it isn't there.
fn take(table: &mut Table, key: &str) -> bool {
    match key.split_once('.') {
        None => table.remove(key).is_some(),
        Some((head, rest)) => table
            .get_mut(head)
            .and_then(Value::as_table_mut)
            .is_some_and(|inner| take(inner, rest)),
    }
}

#[cfg(test)]
mod tests {
    use super::{decode, merge};
    use serde::Deserialize;
    use toml::Table;

    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Prices {
        rows: u32,
        title: String,
        inner: Inner,
    }

    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Inner {
        on: bool,
    }

    fn table(text: &str) -> Table {
        text.parse().unwrap_or_else(|err| panic!("{err}"))
    }

    #[test]
    fn a_bad_value_costs_only_itself_and_unknown_keys_are_kept() {
        let (prices, problems) = decode::<Prices>(table(
            "rows = \"x\"\ntitle = \"t\"\nzz = 1\n[inner]\non = 3\n",
        ));
        assert_eq!(prices.title, "t");
        assert_eq!(prices.rows, 0);
        let keys: Vec<&str> = problems.iter().map(|(key, _)| key.as_str()).collect();
        assert!(keys.contains(&"rows"), "{problems:?}");
        assert!(keys.contains(&"inner.on"), "{problems:?}");
        assert!(keys.contains(&"zz"), "{problems:?}");
        // A table it doesn't know is a nested id's section.
        let (_, problems) = decode::<Prices>(table("[left]\nwidth = 3\n"));
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn tables_merge_key_by_key() {
        let mut base = table("a = 1\n[t]\nx = 1\ny = 2\n");
        merge(&mut base, table("b = 2\n[t]\ny = 3\n"));
        assert_eq!(base, table("a = 1\nb = 2\n[t]\nx = 1\ny = 3\n"));
    }
}
