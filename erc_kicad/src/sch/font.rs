//! KiCad's text markup (`~{over}`, `_{sub}`, `^{super}`) and its width in the stroke font, whose glyph advances
//! are [`Newstroke`]'s. Checked against `kicad-cli sch export svg` (`tests/geometry.rs`).

use draw_check::{FontMetrics, Newstroke, Style};

/// How much smaller KiCad draws `_{sub}` and `^{super}` text
const SCRIPT_SCALE: f64 = 0.8;

/// A text as shown: `~{OVER}`, `_{sub}` and `^{super}` without their markers
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '~' | '_' | '^' if chars.peek() == Some(&'{') => {
                chars.next();
                let mut depth = 1;
                for c in chars.by_ref() {
                    match c {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    if depth == 0 {
                        break;
                    }
                    out.push(c);
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// A piece of a line drawn at one size: `_{sub}` and `^{super}` text is a script run, `~{over}` and plain text not
#[derive(Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub script: bool,
}

/// A line split at its markup into what is drawn at each size, the markers left out
pub fn runs(line: &str) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    let mut push = |c: char, script: bool| match out.last_mut() {
        Some(r) if r.script == script => r.text.push(c),
        _ => out.push(Run {
            text: c.to_string(),
            script,
        }),
    };
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '~' | '_' | '^' if chars.peek() == Some(&'{') => {
                chars.next();
                let script = c != '~';
                for c in chars.by_ref() {
                    if c == '}' {
                        break;
                    }
                    push(c, script);
                }
            }
            c => push(c, false),
        }
    }
    out
}

/// The width of one line with its markup in the stroke font, in the units of `size`
pub fn line_width(line: &str, size: f64) -> f64 {
    runs(line)
        .iter()
        .map(|r| {
            let scale = if r.script { SCRIPT_SCALE } else { 1.0 };
            Newstroke.line_width(&r.text, size * scale, Style::default())
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_split_at_scripts() {
        let r = runs("a_{1}~{B}c");
        let texts: Vec<(&str, bool)> = r.iter().map(|r| (r.text.as_str(), r.script)).collect();
        assert_eq!(texts, [("a", false), ("1", true), ("Bc", false)]);
    }

    /// As `kicad-cli` of KiCad 10.0 draws it, by the places of the letters in its SVG
    #[test]
    fn scripts_are_four_fifths_as_wide() {
        let letter = line_width("HH", 10.0) - line_width("H", 10.0);
        let more = line_width("H_{H}^{H}~{H}", 10.0) - line_width("HH", 10.0);
        assert!((letter - 10.476).abs() < 0.01, "{letter}");
        assert!((more - 2.0 * 8.381).abs() < 0.01, "{more}");
    }

    #[test]
    fn markup_is_not_drawn() {
        assert_eq!(plain("~{RST}_{1}x"), "RST1x");
        assert_eq!(line_width("~{R}", 21.0), line_width("R", 21.0));
        assert!(line_width("a_{1}", 21.0) < line_width("a1", 21.0));
    }
}
