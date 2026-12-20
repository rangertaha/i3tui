//! Every number shown goes through here: never `-0`, `NaN` or `inf`,
//! and never cut. A number with no room for all of it gets fewer places,
//! then a unit (`k`, `M`, `B`), then an exponent, then an ellipsis.
//! Sums, spans and scaling to cells saturate instead of overflowing.

/// What a value that is not a number is shown as.
pub const GAP: &str = "—";

/// Past this a number is shown with an exponent (`1.2e20`), not in
/// hundreds of digits.
pub const LONG: f64 = 1e15;

/// The finite values of `values`, in order.
pub fn finite_values(values: &[f64]) -> impl Iterator<Item = f64> + '_ {
    values.iter().copied().filter(|value| value.is_finite())
}

/// The mean of the finite values of `values`; none when there are none.
/// The sum shared out when it is finite, so whole numbers keep a whole
/// mean; else a running mean, so values near `f64::MAX` never overflow.
#[must_use]
pub fn mean(values: &[f64]) -> Option<f64> {
    let mut count = 0.0_f64;
    let mut total = 0.0_f64;
    for value in finite_values(values) {
        count += 1.0;
        total += value;
    }
    if count == 0.0 {
        return None;
    }
    if total.is_finite() {
        return Some(total / count);
    }
    let mut mean = 0.0_f64;
    let mut seen = 0.0_f64;
    for value in finite_values(values) {
        seen += 1.0;
        mean += value / seen - mean / seen;
    }
    Some(mean.clamp(f64::MIN, f64::MAX))
}

/// The least and greatest finite values of `values`; none when there are
/// none.
#[must_use]
pub fn range(values: &[f64]) -> Option<(f64, f64)> {
    finite_values(values).fold(None, |seen, value| match seen {
        None => Some((value, value)),
        Some((low, high)) => Some((low.min(value), high.max(value))),
    })
}

/// `number` to `places` decimals: a value that is not a number [`GAP`],
/// no minus sign when it rounds to zero (`-0.004` reads `0.00`), and one
/// past 1e15 with an exponent (`1.2e20`).
#[must_use]
pub fn fixed(number: impl Into<f64>, places: usize) -> String {
    let number: f64 = number.into();
    if !number.is_finite() {
        return GAP.to_owned();
    }
    if number.abs() >= LONG {
        return exponent(number);
    }
    let text = format!("{number:.places$}"); // number: the formatter itself
    unsigned_zero(text)
}

/// `number` whole, its thousands apart by commas: `18,877`.
#[must_use]
pub fn grouped(number: impl Into<f64>) -> String {
    let number: f64 = number.into();
    let whole = fixed(number.round(), 0);
    let (sign, digits) = match whole.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", whole.as_str()),
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return whole;
    }
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}

/// `text` without a minus sign when all its digits are 0.
fn unsigned_zero(text: String) -> String {
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|byte| matches!(byte, b'0' | b'.')) => rest.to_owned(),
        _ => text,
    }
}

/// `number` with an exponent, a tenth: `1.2e20`.
#[must_use]
pub fn exponent(number: impl Into<f64>) -> String {
    let number: f64 = number.into();
    let text = format!("{number:.1e}"); // number: the formatter itself
    unsigned_zero(text)
}

/// `number` as short as it reads: whole when whole, else to `places`.
#[must_use]
pub fn number(number: impl Into<f64>, places: usize) -> String {
    let number: f64 = number.into();
    if number.is_finite() && (number - number.round()).abs() < 1e-9 {
        fixed(number, 0)
    } else {
        fixed(number, places)
    }
}

/// `value` when it is finite.
#[must_use]
pub fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

/// `value` held to `f64::MIN..=f64::MAX`: an infinity the largest finite
/// value of its sign, a NaN none.
#[must_use]
pub fn saturate(value: f64) -> Option<f64> {
    if value.is_nan() {
        None
    } else {
        Some(value.clamp(f64::MIN, f64::MAX))
    }
}

/// The finite values of `values` summed, held to the finite range (a sum
/// past `f64::MAX` is `f64::MAX`, never an infinity or a NaN).
#[must_use]
pub fn sum(values: &[f64]) -> f64 {
    finite_values(values).fold(0.0, |total, value| {
        // A sum that overflowed one way and then the other is a NaN: held
        // at each step, it stays a number.
        (total + value).clamp(f64::MIN, f64::MAX)
    })
}

/// `high - low`, held to `f64::MAX` when it overflows (the two at either
/// end of the finite range); 0 when either is not finite or `high` is
/// below `low`.
#[must_use]
pub fn span(low: f64, high: f64) -> f64 {
    if !low.is_finite() || !high.is_finite() || high <= low {
        return 0.0;
    }
    (high - low).min(f64::MAX)
}

/// How far `value` is from `low` to `high`, 0 to 1: 0 for a value that is
/// not a number or a range with no span, held at 0 and 1 outside it.
#[must_use]
pub fn fraction(value: f64, low: f64, high: f64) -> f64 {
    if value.is_nan() || !low.is_finite() || !high.is_finite() || high <= low {
        return 0.0;
    }
    // In halves: `high - low` and `value - low` overflow when the range
    // spans most of an f64.
    let whole = high / 2.0 - low / 2.0;
    let part = value.clamp(low, high) / 2.0 - low / 2.0;
    if whole <= 0.0 {
        return 0.0;
    }
    (part / whole).clamp(0.0, 1.0)
}

/// `fraction` (0 to 1) of `cells`, rounded: a NaN none, held to
/// `0..=cells`.
#[must_use]
pub fn cells(fraction: f64, cells: usize) -> usize {
    if fraction.is_nan() {
        return 0;
    }
    #[allow(clippy::cast_precision_loss)]
    let scaled = fraction.clamp(0.0, 1.0) * cells as f64;
    to_usize(scaled.round()).min(cells)
}

/// `value` as a whole count, held to `0..=usize::MAX`; a NaN 0.
#[must_use]
pub fn to_usize(value: f64) -> usize {
    // `as` saturates and takes a NaN to 0: this is where it is said.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = value as usize;
    count
}

/// `value` as a whole number, held to `0..=u64::MAX`; a NaN 0.
#[must_use]
pub fn to_u64(value: f64) -> u64 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = value as u64;
    count
}

/// `value` as a whole number, held to the `i64` range; a NaN 0.
#[must_use]
pub fn to_i64(value: f64) -> i64 {
    #[allow(clippy::cast_possible_truncation)]
    let whole = value as i64;
    whole
}

/// `count` as an `f64` (exact up to 2^53, the nearest past it).
#[must_use]
pub fn of_count(count: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)]
    let value = count as f64;
    value
}

/// `number` as Rust writes it, shortest first (`0.1`, `2.5`, `-3`), but
/// never `-0`, `NaN` or `inf`, and past 1e15 with an exponent.
#[must_use]
pub fn plain(number: impl Into<f64>) -> String {
    let number: f64 = number.into();
    if !number.is_finite() {
        return GAP.to_owned();
    }
    if number.abs() >= LONG {
        return exponent(number);
    }
    if number == 0.0 {
        return "0".to_owned();
    }
    number.to_string() // number: the formatter itself
}

/// `number` to `places` decimals with its sign always written (`+1.25`,
/// `-0.50`), and none on a number that rounds to zero (`0.00`).
#[must_use]
pub fn signed(number: impl Into<f64>, places: usize) -> String {
    let number: f64 = number.into();
    let text = fixed(number, places);
    let zero = text.bytes().all(|byte| matches!(byte, b'0' | b'.'));
    if number.is_finite() && (number > 0.0 || zero) {
        format!("+{text}")
    } else {
        text
    }
}

/// `number` in at most `room` characters where it can be: whole when it
/// fits, else in thousands, millions and on to a tenth (`123.5M`), the
/// unit rolled over when rounding reaches the next (`999.96k` reads
/// `1.0M`), else with an exponent.
#[must_use]
pub fn compact(number: impl Into<f64>, room: usize) -> String {
    let number: f64 = number.into();
    let whole = fixed(number, 0);
    // A finite number is ASCII: its bytes are its cells.
    if !number.is_finite() || whole.len() <= room {
        return whole;
    }
    let mut scaled = number;
    for unit in ["k", "M", "G", "T", "P", "E"] {
        scaled /= 1000.0;
        if scaled.abs() < 999.95 {
            return format!("{}{unit}", fixed(scaled, 1));
        }
    }
    exponent(number)
}

/// `number` in at most `room` characters, never cut to a wrong number
/// (`-0.52` cut to two reads `-0`): to `places` decimals, fewer when
/// that is too long, then in thousands, millions and on (`12k`), then
/// with an exponent, and when nothing fits an ellipsis.
#[must_use]
pub fn fit(number: impl Into<f64>, places: usize, room: usize) -> String {
    let number: f64 = number.into();
    // Every text tried is ASCII but the gap and the ellipsis: a byte a
    // cell.
    if !number.is_finite() {
        return if room == 0 {
            String::new()
        } else {
            GAP.to_owned()
        };
    }
    for places in (0..=places).rev() {
        let text = fixed(number, places);
        if text.len() <= room {
            return text;
        }
    }
    let mut scaled = number;
    for unit in ["k", "M", "G", "T", "P", "E"] {
        scaled /= 1000.0;
        for places in [1, 0] {
            let shown = fixed(scaled, places);
            let whole = shown
                .trim_start_matches('-')
                .split('.')
                .next()
                .unwrap_or("");
            // Rounded to a thousand of this unit: the next unit's. Rounded
            // to none of it (`0M` for 270k) says nothing true.
            if whole.len() > 3
                || shown
                    .trim_start_matches('-')
                    .bytes()
                    .all(|b| matches!(b, b'0' | b'.'))
            {
                continue;
            }
            let text = format!("{shown}{unit}");
            if text.len() <= room {
                return text;
            }
        }
    }
    let text = exponent(number);
    if text.len() <= room {
        text
    } else if room == 0 {
        String::new()
    } else {
        "…".to_owned()
    }
}

/// `number` short, as a market shows a size or volume: whole below a
/// thousand (to `places` when not whole), else to a tenth of `k`, `M`,
/// `B`, rolled over when rounding reaches the next.
#[must_use]
pub fn short(number: impl Into<f64>, places: usize) -> String {
    let number: f64 = number.into();
    if !number.is_finite() {
        return GAP.to_owned();
    }
    let size = number.abs();
    if size < 999.5 {
        return self::number(number, places);
    }
    for (unit, scale) in [("k", 1e3), ("M", 1e6), ("B", 1e9)] {
        if size / scale < 999.95 {
            return format!("{}{unit}", fixed(number / scale, 1));
        }
    }
    if size / 1e12 < 999.95 {
        return format!("{}T", fixed(number / 1e12, 1));
    }
    exponent(number)
}

/// `bytes` as people read a size: `812 B`, `3.4 KiB`, `1.2 MiB`, on to
/// `EiB`. The unit is picked after rounding to a tenth: 1023.95 KiB
/// reads `1.0 MiB`, not `1024.0 KiB`.
#[must_use]
pub fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut size = of_count(bytes) / 1024.0;
    for unit in ["KiB", "MiB", "GiB", "TiB", "PiB"] {
        if size < 1023.95 {
            return format!("{} {unit}", fixed(size, 1));
        }
        size /= 1024.0;
    }
    format!("{} EiB", fixed(size, 1))
}

/// `value` as Rust names it when it isn't finite (`NaN`, `inf`, `-inf`),
/// for a message. Never shown in a cell: see [`GAP`].
pub(crate) fn plain_raw(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_owned()
    } else if value.is_infinite() {
        if value > 0.0 { "inf" } else { "-inf" }.to_owned()
    } else {
        plain(value)
    }
}

/// The fewest places that write `step` in full, at most 6: `0.25` is 2,
/// `5` is 0. What a slider's or a stepper's number shows.
#[must_use]
pub fn places_of(step: f64) -> usize {
    if !step.is_finite() {
        return 0;
    }
    (0..=6_i32)
        .find(|&places| {
            let scaled = step.abs() * 10f64.powi(places);
            (scaled - scaled.round()).abs() < 1e-6 * scaled.max(1.0)
        })
        .map_or(6, |places| usize::try_from(places).unwrap_or(6))
}

/// The places for values `tick` apart: none for whole ticks, else 2, or
/// more when the tick needs them, at most 6. One rule for an axis's
/// labels, a ladder's prices and a ticket's, so they agree.
#[must_use]
pub fn tick_places(tick: f64) -> usize {
    if !tick.is_finite() || tick <= 0.0 {
        return 2;
    }
    let fits = |places: i32| {
        let scaled = tick * 10f64.powi(places);
        (scaled - scaled.round()).abs() < 1e-6 * scaled.abs().max(1.0)
    };
    if fits(0) {
        0
    } else {
        (2..=6)
            .find(|p| fits(*p))
            .map_or(6, |p| usize::try_from(p).unwrap_or(6))
    }
}

/// `value` with the places of a tick `tick` wide, in at most `room`
/// cells, shortened as [`fit`] does. Every label on an axis gets the
/// same places, so `121` never sits over `120.50`.
#[must_use]
pub fn on_tick(value: impl Into<f64>, tick: f64, room: usize) -> String {
    let value: f64 = value.into();
    fit(value, tick_places(tick), room)
}

/// `fraction` (0 to 1) as a whole percentage, rounded down so it reads
/// 100 only when it's all: `42 %`. A NaN reads `0 %`.
#[must_use]
pub fn percent(fraction: f64) -> String {
    let whole = to_usize((fraction.clamp(0.0, 1.0) * 100.0).floor());
    format!("{whole} %")
}
