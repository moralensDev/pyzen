//! Canonical value formatting for `print` and `str(...)` conversions.

#![forbid(unsafe_code)]

/// Formats an IEEE-754 `f64` per Pyzen 0.1 rules (`language-spec.md` §7.1):
/// shortest round-trip decimal with trailing `.0` when integer-valued, and
/// `inf`, `-inf`, `NaN` for special values.
#[must_use]
pub fn format_float(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value == f64::INFINITY {
        return "inf".to_owned();
    }
    if value == f64::NEG_INFINITY {
        return "-inf".to_owned();
    }
    let mut text = format!("{value}");
    if !text.contains('.') && !text.contains('e') && !text.contains('E') {
        text.push_str(".0");
    }
    text
}

/// Formats a boolean value per Python/Pyzen spelling (`True` or `False`).
#[must_use]
pub const fn format_bool(value: u8) -> &'static str {
    if value != 0 { "True" } else { "False" }
}
