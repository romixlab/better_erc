//! KiCad's stroke font (newstroke): a glyph advances `units / 21` of the character width, a capital is as tall as
//! the character height

use crate::text::{FontMetrics, Style};

/// Glyph advances in 1/21 of the character width, U+0020 to U+007E
const ADVANCE: [u8; 95] = [
    16, 10, 16, 21, 20, 24, 26, 10, 14, 14, 16, 26, 10, 26, 10, 22, 20, 20, 20, 20, 20, 20, 20, 20,
    20, 20, 10, 10, 26, 26, 26, 18, 27, 18, 21, 21, 21, 19, 18, 21, 22, 10, 16, 21, 17, 24, 22, 22,
    21, 22, 21, 20, 16, 22, 18, 24, 20, 18, 20, 14, 14, 14, 12, 16, 8, 19, 19, 18, 19, 18, 12, 19,
    19, 10, 10, 17, 11, 28, 19, 19, 19, 19, 13, 17, 12, 19, 16, 22, 17, 16, 17, 14, 20, 14, 15,
];

/// The units a character width holds
const UNITS: f64 = 21.0;

/// KiCad's stroke font. Bold and italic glyphs advance as the regular ones do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Newstroke;

impl Newstroke {
    /// Line pitch over the character height
    pub const LINE_PITCH: f64 = 1.62;

    /// The advance of a glyph in 1/21 of the character width; a glyph beyond ASCII that schematics rarely use as wide
    /// as a digit
    pub fn advance(c: char) -> u32 {
        match c {
            ' '..='~' => u32::from(ADVANCE[c as usize - 0x20]),
            '±' | '×' | '≈' | '≤' | '≥' | '→' => 26,
            'µ' | 'μ' => 22,
            '°' | '²' | '³' => 16,
            'Ω' => 24,
            '–' => 12,
            '—' => 24,
            '…' => 30,
            _ => 20,
        }
    }
}

impl FontMetrics for Newstroke {
    fn line_width(&self, line: &str, size: f64, _: Style) -> f64 {
        line.chars()
            .map(|c| f64::from(Newstroke::advance(c)))
            .sum::<f64>()
            * size
            / UNITS
    }

    fn line_pitch(&self) -> f64 {
        Newstroke::LINE_PITCH
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_as_kicad_draws_them() {
        // textLength of kicad-cli's SVG, less its constant 0.2032 mm
        let w = |t: &str| Newstroke.line_width(t, 1.27, Style::default());
        assert!((w("+3V3_TGT") - 9.2528).abs() < 1e-3);
        assert!((w("connect") - 7.4384).abs() < 1e-3);
    }
}
