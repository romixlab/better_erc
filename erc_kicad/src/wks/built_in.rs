//! KiCad's own drawing sheet, described from what `kicad-cli sch export svg` draws: a double frame with numbers and
//! letters every 50 mm, and a title block of 108 by 32 mm in the right bottom corner.

use erc_model::drawing_sheet::{
    Anchored, Corner, DrawingSheet, Repeat, Setup, TemplateItem, TemplateShape, TemplateText,
};
use erc_model::geometry::HAlign;

/// A tenth of a millimetre, in nanometres: the grid the sheet is drawn on
const TENTH: i64 = 100_000;
/// Between two marks of the frame
const STEP: i64 = 500;
/// More marks than the largest paper has
const MARKS: u32 = 30;
/// The height of the marks' numbers and letters
const MARK_TEXT: i64 = 13;

/// A place in tenths of a millimetre from a corner
fn at(x: i64, y: i64, corner: Corner) -> Anchored {
    Anchored {
        x: x * TENTH,
        y: y * TENTH,
        corner,
    }
}

fn once(shape: TemplateShape) -> TemplateItem {
    repeated(shape, 1, (0, 0))
}

fn repeated(shape: TemplateShape, count: u32, (x, y): (i64, i64)) -> TemplateItem {
    TemplateItem {
        on: Default::default(),
        repeat: Repeat {
            count,
            step: (x * TENTH, y * TENTH),
            ..Repeat::default()
        },
        shape,
    }
}

fn line(start: Anchored, end: Anchored) -> TemplateShape {
    TemplateShape::Line {
        start,
        end,
        width: 0,
    }
}

/// The marks along one side of the frame: lines across the space between its two lines, and what stands between them
fn marks(corner: Corner, first: &str, is_across: bool) -> [TemplateItem; 2] {
    let place = |along: i64, off: i64| match is_across {
        true => at(along, off, corner),
        false => at(off, along, corner),
    };
    let step = match is_across {
        true => (STEP, 0),
        false => (0, STEP),
    };
    let text = TemplateText {
        text: first.to_owned(),
        at: place(STEP / 2, 10),
        size: (MARK_TEXT * TENTH, MARK_TEXT * TENTH),
        halign: match is_across {
            true => HAlign::Left,
            false => HAlign::Center,
        },
        ..TemplateText::default()
    };
    [
        repeated(line(place(STEP, 0), place(STEP, 20)), MARKS, step),
        repeated(TemplateShape::Text(text), MARKS, step),
    ]
}

/// KiCad's default drawing sheet
pub fn sheet() -> DrawingSheet {
    const BLOCK: Corner = Corner::RightBottom;
    let frame = TemplateShape::Rect {
        start: at(0, 0, Corner::LeftTop),
        end: at(0, 0, Corner::RightBottom),
        width: 0,
    };
    let block = TemplateShape::Rect {
        start: at(1100, 340, BLOCK),
        end: at(20, 20, BLOCK),
        width: 0,
    };
    let mut items = vec![once(block), repeated(frame, 2, (20, 20))];
    items.extend(marks(Corner::LeftTop, "1", true));
    items.extend(marks(Corner::LeftBottom, "1", true));
    items.extend(marks(Corner::LeftTop, "A", false));
    items.extend(marks(Corner::RightTop, "A", false));
    let rows = [55, 85, 125, 185].map(|y| line(at(1100, y, BLOCK), at(20, y, BLOCK)));
    let columns = [
        line(at(900, 85, BLOCK), at(900, 55, BLOCK)),
        line(at(260, 85, BLOCK), at(260, 20, BLOCK)),
    ];
    items.extend(rows.into_iter().chain(columns).map(once));
    let text = |text: &str, x: i64, y: i64| TemplateText {
        text: text.to_owned(),
        at: at(x, y, BLOCK),
        ..TemplateText::default()
    };
    let bold = |text| TemplateText {
        is_bold: true,
        ..text
    };
    let title = TemplateText {
        size: (20 * TENTH, 20 * TENTH),
        is_italic: true,
        ..bold(text("Title: ${TITLE}", 1090, 107))
    };
    let texts = [
        text("Date: ${ISSUE_DATE}", 870, 69),
        text("${KICAD_VERSION}", 1090, 41),
        bold(text("Rev: ${REVISION}", 240, 69)),
        text("Size: ${PAPER}", 1090, 69),
        text("Id: ${#}/${##}", 240, 41),
        title,
        text("File: ${FILENAME}", 1090, 143),
        text("Sheet: ${SHEETPATH}", 1090, 170),
        bold(text("${COMPANY}", 1090, 200)),
        text("${COMMENT1}", 1090, 230),
        text("${COMMENT2}", 1090, 260),
        text("${COMMENT3}", 1090, 290),
        text("${COMMENT4}", 1090, 320),
    ];
    items.extend(texts.into_iter().map(TemplateShape::Text).map(once));
    DrawingSheet {
        setup: Setup::default(),
        items,
    }
}
