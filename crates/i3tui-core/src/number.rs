//! Whole numbers as a config or a command writes them: ASCII digits
//! alone, read checked, so a sign, a space, a fraction or a number past
//! the type's range is refused rather than read as something else.
//! `str::parse` takes a leading `+`, which then prints back without it.

/// `text` as a whole number: one or more ASCII digits, nothing else, in
/// `T`'s range.
pub(crate) fn whole<T: TryFrom<u128>>(text: &str) -> Option<T> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // Leading zeros say nothing; more digits than a u128 holds is past
    // any range asked for.
    let digits = text.trim_start_matches('0');
    if digits.len() > 38 {
        return None;
    }
    let n: u128 = if digits.is_empty() {
        0
    } else {
        digits.parse().ok()?
    };
    T::try_from(n).ok()
}

/// As [`whole`], within `lo..=hi`.
pub(crate) fn whole_in<T: TryFrom<u128> + PartialOrd>(text: &str, lo: T, hi: T) -> Option<T> {
    whole(text).filter(|n| (lo..=hi).contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_alone_read_and_nothing_else() {
        assert_eq!(whole::<u16>("42"), Some(42));
        assert_eq!(whole::<u16>("007"), Some(7));
        assert_eq!(whole::<u16>("0"), Some(0));
        for bad in [
            "", "+1", "-1", " 1", "1 ", "1.0", "1e3", "٣", "65536", "NaN",
        ] {
            assert_eq!(whole::<u16>(bad), None, "{bad}");
        }
        assert_eq!(whole::<u64>(&"9".repeat(60)), None);
        assert_eq!(whole_in::<u16>("11", 1, 10), None);
        assert_eq!(whole_in::<u16>("10", 1, 10), Some(10));
    }
}
