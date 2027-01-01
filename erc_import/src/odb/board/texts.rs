//! The texts of a job that draws them as lines: each line names the text it is a part of (`.string`)

use super::{Reader, Sheet, max, min, piece_bounds};
use crate::odb::features::Drawn;
use crate::odb::symbols::Piece;
use erc_model::layout::{BoardText, Geom, LayerKind, Pt, Side};

/// How far the next part of a text may be, in widths of its line. A letter is 5 to 10 of them high, and a space is
/// narrower than a letter is high.
const WIDTHS_APART_MAX: i64 = 12;

/// The parts of one text so far
struct Run {
    string: u32,
    low: Pt,
    high: Pt,
    /// The width of the widest line
    width: i64,
    /// It is drawn with lines only, not with areas
    is_stroked: bool,
}

impl Run {
    fn of(string: u32, pieces: &[Piece]) -> Option<Run> {
        let boxes = pieces.iter().filter_map(piece_bounds);
        let (low, high) = boxes.reduce(|(a, b), (c, d)| (min(a, c), max(b, d)))?;
        Some(Run {
            string,
            low,
            high,
            width: pieces.iter().map(|p| p.width).max().unwrap_or_default(),
            is_stroked: pieces.iter().all(|p| matches!(p.geom, Geom::Line(..))),
        })
    }

    /// Takes the next part into it; gives back one that belongs to another text
    fn take(&mut self, next: Run) -> Option<Run> {
        let across = (next.low.x - self.high.x).max(self.low.x - next.high.x);
        let down = (next.low.y - self.high.y).max(self.low.y - next.high.y);
        let height = (self.high.x - self.low.x).min(self.high.y - self.low.y);
        let apart_max = match self.is_stroked {
            true => WIDTHS_APART_MAX * self.width,
            false => 2 * height,
        };
        if next.string != self.string || across.max(down) > apart_max {
            return Some(next);
        }
        self.low = min(self.low, next.low);
        self.high = max(self.high, next.high);
        self.width = self.width.max(next.width);
        self.is_stroked &= next.is_stroked;
        None
    }

    /// The height of its letters, 0 where the drawing does not tell it. Only a digit is surely as high as the letters
    /// are said to be: an `x` is lower, and a job may have all its texts in capitals.
    fn letter_height(&self, text: &str) -> i64 {
        if !self.is_stroked || !text.contains(|c: char| c.is_ascii_digit()) {
            return 0;
        }
        let (w, h) = (self.high.x - self.low.x, self.high.y - self.low.y);
        // One or two letters may be narrower than they are high
        let height = match text.chars().count() {
            0..=2 => w.max(h),
            _ => w.min(h),
        };
        (height - self.width).max(0)
    }
}

impl Reader<'_, '_> {
    /// Adds the texts whose lines a layer has. One that is the designator of a part on its side is a text of that part.
    pub(super) fn texts(&mut self, row: usize, sheet: &Sheet) {
        let layer = self.matrix.rows[row].layer.clone();
        let mut runs: Vec<Run> = Vec::new();
        for feature in &sheet.features.features {
            let Some(string) = feature.marks.string.filter(|_| !feature.is_negative) else {
                continue;
            };
            if matches!(feature.drawn, Drawn::Text(_)) {
                continue;
            }
            let pieces = self.pieces(feature, sheet);
            let Some(next) = pieces.and_then(|p| Run::of(string, &p)) else {
                continue;
            };
            let other = match runs.last_mut() {
                Some(run) => run.take(next),
                None => Some(next),
            };
            runs.extend(other);
        }
        for run in runs {
            let Some(text) = sheet.features.string(run.string) else {
                continue;
            };
            let side = layer.side();
            self.has_silk_texts |= layer.kind() == LayerKind::Silk;
            let own = self.named.get(&text.to_ascii_uppercase()).copied();
            let own = own.filter(|f| side == Some(self.layout.footprints[*f].side));
            let text = BoardText {
                layer: layer.clone(),
                text: text.to_owned(),
                at: Pt::new((run.low.x + run.high.x) / 2, (run.low.y + run.high.y) / 2),
                size: run.letter_height(text),
                hidden: false,
                // The job does not say which way it reads: as it should on its side
                mirrored: side == Some(Side::Back),
                // Its lines are drawings of their own, each with its width
                stroke: None,
            };
            match own {
                Some(f) => self.layout.footprints[f].texts.push(text),
                None => self.layout.texts.push(text),
            }
        }
    }

    /// The parts by their designators in capitals, as a job may write its texts; one that two parts have is left out
    pub(super) fn name_parts(&mut self) {
        let mut twice = Vec::new();
        for (i, f) in self.layout.footprints.iter().enumerate() {
            let name = f.reference.to_ascii_uppercase();
            if !name.is_empty() && self.named.insert(name.clone(), i).is_some() {
                twice.push(name);
            }
        }
        for name in twice {
            self.named.remove(&name);
        }
    }
}
