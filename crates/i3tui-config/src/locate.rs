//! The line a dotted key is on in a TOML file, for an issue to point at.

/// The line (from 1) byte `at` of `text` is on.
pub(crate) fn line_at(text: &str, at: Option<usize>) -> Option<usize> {
    let before = text.get(..at?.min(text.len())).unwrap_or(text);
    Some(before.matches('\n').count() + 1)
}

/// The keys of `raw`, split at dots outside quotes, quotes taken off.
fn keys(raw: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut key = String::new();
    let mut quote = None;
    for c in raw.chars() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '.') => keys.push(std::mem::take(&mut key).trim().to_owned()),
            _ => key.push(c),
        }
    }
    keys.push(key.trim().to_owned());
    keys
}

/// The line (from 1) of the key at `path` in `text`, or of the nearest
/// table above it that's written there.
pub(crate) fn line_of(text: &str, path: &[&str]) -> Option<usize> {
    (1..=path.len())
        .rev()
        .find_map(|len| exact(text, &path[..len]))
}

/// The line where `path` is written as a table header or a key.
fn exact(text: &str, path: &[&str]) -> Option<usize> {
    let mut table: Vec<String> = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = line.trim();
        let found = if let Some(header) = line.strip_prefix('[') {
            let header = header.trim_start_matches('[');
            let end = header.find(']').unwrap_or(header.len());
            table = keys(&header[..end]);
            table.clone()
        } else if let Some((key, _)) = line.split_once('=')
            && !line.starts_with('#')
        {
            let mut full = table.clone();
            full.extend(keys(key));
            full
        } else {
            continue;
        };
        if found.len() == path.len() && found.iter().zip(path).all(|(a, b)| a == b) {
            return Some(at + 1);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::line_of;

    const TEXT: &str = "theme = \"tron\"\n\n[paths]\ndata = \"~/x\"\n\n[components.prices]\nrows = 5\n\"col.width\" = 3\n\n[components.desk.left]\nwidth = 30\n";

    #[test]
    fn keys_headers_and_dotted_ids_are_found() {
        assert_eq!(line_of(TEXT, &["theme"]), Some(1));
        assert_eq!(line_of(TEXT, &["paths", "data"]), Some(4));
        assert_eq!(line_of(TEXT, &["components", "prices"]), Some(6));
        assert_eq!(line_of(TEXT, &["components", "prices", "rows"]), Some(7));
        assert_eq!(
            line_of(TEXT, &["components", "prices", "col.width"]),
            Some(8)
        );
        assert_eq!(
            line_of(TEXT, &["components", "desk", "left", "width"]),
            Some(11)
        );
        // Not written: the nearest table that is.
        assert_eq!(line_of(TEXT, &["components", "prices", "gone"]), Some(6));
        assert_eq!(line_of(TEXT, &["nowhere"]), None);
    }
}
