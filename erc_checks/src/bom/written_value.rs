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

/// Whether the text gives each order code a label of its own, which says where it goes (`high: TVS58CA; low: TVS36CA`).
/// A bare list of the codes says nothing about their difference.
pub(super) fn labels_codes(text: &str, mpns: &[&str]) -> bool {
    let entries: Vec<(&str, &str)> = text
        .split([';', ',', '\n'])
        .filter_map(|entry| entry.split_once(':'))
        .map(|(label, rest)| (label.trim(), rest))
        .filter(|(label, _)| !label.is_empty())
        .collect();
    let mut labels: Vec<String> = Vec::new();
    for mpn in mpns {
        let Some((label, _)) = entries.iter().find(|(_, rest)| names_code(rest, mpn)) else {
            return false;
        };
        let label = label.to_lowercase();
        if labels.contains(&label) {
            return false;
        }
        labels.push(label);
    }
    true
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

    #[test]
    fn labels_of_order_codes() {
        let codes = ["TVS58CA", "TVS36CA"];
        for text in [
            "main: TVS58CA; low: TVS36CA",
            "low: tvs36ca, main: TVS58CA (58 V)",
            "main: TVS58CA\nlow: TVS36CA",
        ] {
            assert!(labels_codes(text, &codes), "{text}");
        }
        for text in [
            "TVS58CA, TVS36CA",
            "TVS58CA TVS36CA",
            "TVS: TVS58CA, TVS36CA",
            "TVS: TVS58CA TVS36CA",
            ": TVS58CA; : TVS36CA",
            "main: TVS58CA",
            "",
        ] {
            assert!(!labels_codes(text, &codes), "{text}");
        }
    }
}
