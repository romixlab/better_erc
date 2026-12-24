//! What the text of a Value field says when it is no quantity: a name for the value, the part's own order code, or a
//! KiCad expression

/// A name that stands for the value (`RID_BOM`, `GAIN_SET`): words of letters and digits joined by `_`, the first
/// starting with a letter. The order codes of the part say what is fitted.
pub(super) fn is_name(text: &str) -> bool {
    let mut words = text.trim().split('_');
    let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric());
    text.contains('_')
        && text.trim().starts_with(|c: char| c.is_ascii_alphabetic())
        && words.all(word)
}

/// Whether the text has the order code as a word of its own (`TVS58CA`, `main: TVS58CA; low: TVS36CA`)
pub(super) fn names_code(text: &str, mpn: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'))
        .any(|w| w.eq_ignore_ascii_case(mpn))
}

/// Whether the text is a KiCad expression left as written (`@{5/20*1000}`): what it works out to is not known here
pub(super) fn is_expression(text: &str) -> bool {
    text.contains("@{")
}

/// Whether the text says that the part is not fitted
pub(super) fn is_not_fitted(text: &str) -> bool {
    matches!(text.trim(), "DNP" | "DNM")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for text in ["RID_BOM", "GAIN_SET", "R_SET_2"] {
            assert!(is_name(text), "{text}");
        }
        for text in [
            "10k",
            "4k7",
            "",
            "_",
            "RID_",
            "10k_1%",
            "2_2k",
            "SMAJ58CA",
            "100nF 50V",
        ] {
            assert!(!is_name(text), "{text}");
        }
    }

    #[test]
    fn order_codes_in_a_value() {
        let both = "main: TVS58CA; low: TVS36CA";
        assert!(names_code(both, "TVS58CA") && names_code(both, "tvs36ca"));
        assert!(names_code("TVS58CA", "TVS58CA"));
        assert!(!names_code("TVS58CA-13", "TVS58CA") && !names_code("58V", "TVS58CA"));
    }
}
