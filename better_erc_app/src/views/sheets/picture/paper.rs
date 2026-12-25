//! The paper with its frame and title block.

use super::Picture;
use crate::views::sheets::inks::paint;
use crate::views::sheets::shapes::boxed;
use crate::views::sheets::words::Words;
use better_erc::model::geometry::{HAlign, Rect, SheetGeometry};
use better_erc::model::layout::Pt;
use paint_list::Item;

/// The margin between the paper and its frame, nanometres
const MARGIN: i64 = 10_000_000;
/// The title block: its width, the height of a line and of its letters, nanometres
const BLOCK: i64 = 108_000_000;
const BLOCK_LINE: i64 = 5_000_000;
const BLOCK_TEXT: i64 = 1_800_000;

impl Picture<'_> {
    pub(super) fn paper(&mut self, sheet: &SheetGeometry, name: &str) {
        let (width, height) = sheet.paper_size;
        let paper = Rect::of(Pt::new(0, 0), Pt::new(width, height));
        self.items
            .push(Item::fill(boxed(paper), paint(self.inks.paper)));
        self.outline(paper, self.inks.frame);
        let frame = paper.grown(-MARGIN);
        self.outline(frame, self.inks.frame);

        let block = &sheet.title_block;
        let rev = match block.rev.as_str() {
            "" => String::new(),
            rev => format!("Rev {rev}"),
        };
        let comments = block.comments.iter().map(|(_, text)| text.clone());
        let mut lines: Vec<String> = comments.collect();
        lines.extend([
            block.company.clone(),
            block.title.clone(),
            format!("{}   {}", block.date, rev).trim().to_owned(),
            format!("Sheet: {name}   File: {}", sheet.file),
        ]);
        lines.retain(|l| !l.is_empty());
        let top = frame.max.y - BLOCK_LINE * lines.len() as i64;
        let left = frame.max.x - BLOCK;
        self.outline(Rect::of(Pt::new(left, top), frame.max), self.inks.frame);
        for (i, line) in lines.iter().enumerate() {
            let middle = top + BLOCK_LINE * i as i64 + BLOCK_LINE / 2;
            let words = Words {
                text: line,
                height: BLOCK_TEXT,
                bbox: Rect::of(
                    Pt::new(left + BLOCK_TEXT, middle - BLOCK_TEXT / 2),
                    Pt::new(frame.max.x - BLOCK_TEXT, middle + BLOCK_TEXT / 2),
                ),
                vertical: false,
                halign: HAlign::Left,
                is_bold: false,
                is_italic: false,
            };
            self.words(words, self.inks.quiet);
        }
    }
}
