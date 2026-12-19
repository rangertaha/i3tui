//! The few number sums the model needs, held to the finite range.

/// The finite values of `values`, in order.
fn finite_values(values: &[f64]) -> impl Iterator<Item = f64> + '_ {
    values.iter().copied().filter(|value| value.is_finite())
}

/// The least and greatest finite values of `values`.
pub(crate) fn range(values: &[f64]) -> Option<(f64, f64)> {
    finite_values(values).fold(None, |seen, value| match seen {
        None => Some((value, value)),
        Some((low, high)) => Some((low.min(value), high.max(value))),
    })
}

/// The mean of the finite values, by a running mean when the sum overflows.
pub(crate) fn mean(values: &[f64]) -> Option<f64> {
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

/// `number` to `places` decimals, whole when it is whole, never `-0`,
/// `NaN` or `inf`.
pub(crate) fn number(number: f64, places: usize) -> String {
    if !number.is_finite() {
        return "—".to_owned();
    }
    let places = if (number - number.round()).abs() < 1e-9 {
        0
    } else {
        places
    };
    let text = if number.abs() >= 1e15 {
        format!("{number:.1e}")
    } else {
        format!("{number:.places$}")
    };
    match text.strip_prefix('-') {
        Some(rest) if rest.bytes().all(|byte| matches!(byte, b'0' | b'.')) => rest.to_owned(),
        _ => text,
    }
}
