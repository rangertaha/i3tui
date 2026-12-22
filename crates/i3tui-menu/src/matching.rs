//! What's typed against a mode's items: the finders' own matcher
//! (`i3tui_tiles::fuzzy`, fzf's extended search), the best first.

use i3tui_tiles::fuzzy;

/// An item that matched.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Its place among the items.
    pub index: usize,
    /// The characters matched, by place, to light.
    pub hits: Vec<usize>,
}

/// The `items` that match `query`, the best first; of equal ones the
/// shorter, then in their own order. With nothing typed, all of them in
/// their own order. Smart case: a query with a capital matches case,
/// unless `insensitive` (`-i`), which never does.
#[must_use]
pub fn find(query: &str, items: &[String], insensitive: bool) -> Vec<Found> {
    let lowered;
    let query = if insensitive {
        lowered = query.to_lowercase();
        lowered.as_str()
    } else {
        query
    };
    let indexed: Vec<(usize, &str)> = items.iter().map(String::as_str).enumerate().collect();
    fuzzy::filter(query, indexed, |item| item.1)
        .into_iter()
        .map(|((index, _), found)| Found {
            index,
            hits: found.hits,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|t| (*t).to_owned()).collect()
    }

    fn order(query: &str, texts: &[&str], insensitive: bool) -> Vec<String> {
        let all = items(texts);
        find(query, &all, insensitive)
            .into_iter()
            .map(|f| all[f.index].clone())
            .collect()
    }

    #[test]
    fn nothing_typed_keeps_the_input_order() {
        let texts = ["zsh", "a much longer line", "b"];
        assert_eq!(order("", &texts, false), texts);
    }

    #[test]
    fn the_best_match_comes_first() {
        let texts = ["libreoffice", "firefox-esr", "firefox", "fish"];
        assert_eq!(order("firefox", &texts, false), ["firefox", "firefox-esr"]);
        assert_eq!(order("ffx", &texts, false), ["firefox", "firefox-esr"]);
        assert_eq!(order("fi", &texts, false)[0], "fish");
        assert_eq!(order("xyz", &texts, false), Vec::<String>::new());
    }

    #[test]
    fn the_letters_matched_are_given() {
        let all = items(&["sbt-rocket"]);
        let found = find("srk", &all, false);
        assert_eq!(found.len(), 1);
        let lit: String = found[0]
            .hits
            .iter()
            .filter_map(|i| all[0].chars().nth(*i))
            .collect();
        assert_eq!(lit, "srk");
    }

    #[test]
    fn case_is_smart_unless_insensitive() {
        let texts = ["Firefox", "firefox"];
        assert_eq!(order("fire", &texts, false), texts);
        assert_eq!(order("Fire", &texts, false), ["Firefox"]);
        assert_eq!(order("Fire", &texts, true), texts);
    }

    #[test]
    fn fzf_s_terms_work() {
        let texts = ["notes.md", "readme.md", "main.rs"];
        assert_eq!(order(".md$", &texts, false), ["notes.md", "readme.md"]);
        assert_eq!(order("!md", &texts, false), ["main.rs"]);
        assert_eq!(order("^re", &texts, false), ["readme.md"]);
    }
}
