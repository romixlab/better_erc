//! Numbers as text.

/// A number the way the text form writes it: thousands and small ones with an exponent that is a multiple of three.
pub(crate) fn number(n: f64) -> String {
    let size = n.abs();
    if !n.is_finite() || size == 0.0 || (1e-3..1e4).contains(&size) {
        return format!("{n:?}");
    }
    let shortest = format!("{n:e}");
    let (sign, unsigned) = shortest
        .strip_prefix('-')
        .map_or(("", shortest.as_str()), |s| ("-", s));
    let (mantissa, exponent) = unsigned.split_once('e').unwrap_or((unsigned, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let shift = exponent.rem_euclid(3) as usize;
    let mut digits = mantissa.replace('.', "");
    while digits.len() < shift + 1 {
        digits.push('0');
    }
    let (whole, fraction) = digits.split_at(shift + 1);
    let point = if fraction.is_empty() { "" } else { "." };
    format!("{sign}{whole}{point}{fraction}e{}", exponent - shift as i32)
}
