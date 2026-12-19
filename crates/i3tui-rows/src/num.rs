//! Numbers as the row engine and the widgets show them: finite values
//! only, never `-0`, `NaN` or `inf`.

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
pub fn fixed(number: f64, places: usize) -> String {
    if !number.is_finite() {
        return GAP.to_owned();
    }
    if number.abs() >= LONG {
        return exponent(number);
    }
    let text = format!("{number:.places$}"); // number: the formatter itself
    unsigned_zero(text)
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
pub fn exponent(number: f64) -> String {
    let text = format!("{number:.1e}"); // number: the formatter itself
    unsigned_zero(text)
}

/// `number` as short as it reads: whole when whole, else to `places`.
#[must_use]
pub fn number(number: f64, places: usize) -> String {
    if number.is_finite() && (number - number.round()).abs() < 1e-9 {
        fixed(number, 0)
    } else {
        fixed(number, places)
    }
}
