//! A template on one page: every item at its place on the paper, repeats written out and variables filled in.

use super::{LAID_ITEMS_MAX, REPEATS_MAX, TEXT_CHARS_MAX};
use crate::sch::font;
use crate::sch::outline::{Fonts, TextFont};
use draw_check::Style;
use erc_model::Pt;
use erc_model::drawing_sheet::{
    DrawingSheet, LaidItem, LaidSheet, OnPages, Setup, SheetTemplate, TemplateItem, TemplateShape,
    TemplateText,
};
use erc_model::geometry::{Rect, Text, TitleBlock, text_rect};

/// How deep a variable may lead to another
const NESTING_MAX: usize = 8;
/// How many values one text takes: variables that name each other would multiply
const VALUES_MAX: usize = 256;

/// What a template says of the page it is on
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetPage {
    /// Width and height, nanometres
    pub paper_size: (i64, i64),
    /// The paper's name (`A4`)
    pub paper: String,
    /// The page number shown in KiCad (`${#}`)
    pub number: String,
    /// How many pages there are (`${##}`)
    pub count: usize,
    /// Whether it is the first of them
    pub is_first: bool,
    /// The sheet's name, and its path in the tree of sheets (`/MCU/`)
    pub name: String,
    pub path: String,
    /// The sheet file, relative to the project directory
    pub file: String,
    pub title_block: TitleBlock,
    /// The program that wrote it (`KiCad E.D.A. 10.0`)
    pub tool: String,
    /// Today (`2026-12-25`), which only the caller knows; empty: `${CURRENT_DATE}` stays as it is
    pub today: String,
    /// The project's text variables
    pub variables: Vec<(String, String)>,
}

impl SheetPage {
    /// Whether an item for these pages is on this one
    fn has(&self, on: OnPages) -> bool {
        match on {
            OnPages::All => true,
            OnPages::First => self.is_first,
            OnPages::NotFirst => !self.is_first,
        }
    }

    /// The value of a variable; those of the page go before the project's
    fn variable(&self, name: &str) -> Option<String> {
        let block = &self.title_block;
        let value = match name {
            "#" => self.number.clone(),
            "##" => self.count.to_string(),
            "KICAD_VERSION" => self.tool.clone(),
            "SHEETNAME" => self.name.clone(),
            "SHEETPATH" => self.path.clone(),
            "FILENAME" => {
                let name = self.file.rsplit(['/', '\\']).next();
                name.unwrap_or_default().to_owned()
            }
            "PAPER" => self.paper.clone(),
            "TITLE" => block.title.clone(),
            "ISSUE_DATE" => block.date.clone(),
            "CURRENT_DATE" if !self.today.is_empty() => self.today.clone(),
            "REVISION" => block.rev.clone(),
            "COMPANY" => block.company.clone(),
            _ => return self.comment(name).or_else(|| self.of_project(name)),
        };
        Some(value)
    }

    /// `COMMENT1` to `COMMENT9`, empty where the title block has none
    fn comment(&self, name: &str) -> Option<String> {
        let number: u32 = name.strip_prefix("COMMENT")?.parse().ok()?;
        let mut comments = self.title_block.comments.iter();
        let comment = comments.find(|(n, _)| *n == number);
        let is_known = (1..=9).contains(&number);
        is_known.then(|| comment.map(|(_, text)| text.clone()).unwrap_or_default())
    }

    fn of_project(&self, name: &str) -> Option<String> {
        let mut variables = self.variables.iter();
        let found = variables.find(|(n, _)| n == name);
        found.map(|(_, value)| value.clone())
    }

    /// `text` with its variables filled in, those in their values too; one that is not known stays as it is
    fn filled(&self, text: &str) -> String {
        let mut out = Filled {
            text: String::new(),
            values_left: VALUES_MAX,
        };
        self.fill(text, NESTING_MAX, &mut out);
        out.text
    }

    fn fill(&self, text: &str, nesting: usize, out: &mut Filled) {
        let mut rest = text;
        while let Some((before, after)) = rest.split_once("${") {
            out.push(before);
            let Some((name, tail)) = after.split_once('}') else {
                out.push("${");
                out.push(after);
                return;
            };
            match self.variable(name).filter(|_| nesting > 0) {
                Some(_) if out.values_left == 0 => return,
                Some(value) => {
                    out.values_left -= 1;
                    self.fill(&value, nesting - 1, out);
                }
                None => {
                    out.push("${");
                    out.push(name);
                    out.push("}");
                }
            }
            rest = tail;
        }
        out.push(rest);
    }
}

/// A text while its variables are filled in
struct Filled {
    text: String,
    /// How many more values may go in
    values_left: usize,
}

impl Filled {
    /// Adds as much of `text` as there is room for
    fn push(&mut self, text: &str) {
        let room = TEXT_CHARS_MAX.saturating_sub(self.text.chars().count());
        self.text.extend(text.chars().take(room));
    }
}

/// The template on a page
pub fn lay(template: &SheetTemplate, page: &SheetPage) -> LaidSheet {
    let fonts = Fonts::with(template.default_font.as_deref(), &[]);
    let mut layout = Layout {
        page,
        setup: &template.sheet.setup,
        frame: frame(&template.sheet, page.paper_size),
        fonts: &fonts,
        items: Vec::new(),
    };
    let is_whole = template.sheet.items.iter().all(|item| layout.item(item));
    let cut = || {
        format!(
            "The drawing sheet has more than {LAID_ITEMS_MAX} items with its repeats: the rest is not drawn."
        )
    };
    LaidSheet {
        items: layout.items,
        problem: template.problem.clone().or_else(|| (!is_whole).then(cut)),
    }
}

/// The variables that make a rectangle around their texts a title block
const TITLE_VARIABLES: [&str; 4] = ["${TITLE}", "${ISSUE_DATE}", "${REVISION}", "${COMPANY}"];

/// How far the lines of a title block may be apart and still meet, nanometres: some are drawn by hand
const LINES_MEET: i64 = 100_000;

/// The box of the title block on a page, around all texts with the title, the date, the revision or the company: the
/// smallest rectangle of the template there, else the single lines that meet around them. `None` for a template
/// without such texts, or with neither: what goes around the middle of the paper is the frame.
pub fn title_block(template: &DrawingSheet, page: &SheetPage) -> Option<Rect> {
    let frame = frame(template, page.paper_size);
    let here = || template.items.iter().filter(|i| page.has(i.on));
    let titles = here().filter_map(|i| match &i.shape {
        TemplateShape::Text(t) if TITLE_VARIABLES.iter().any(|v| t.text.contains(v)) => {
            Some(t.at.on(frame))
        }
        _ => None,
    });
    let titles: Vec<Pt> = titles.collect();
    if titles.is_empty() {
        return None;
    }
    let (width, height) = page.paper_size;
    let middle = Pt::new(width / 2, height / 2);
    let boxes = here().filter_map(|i| match &i.shape {
        TemplateShape::Rect { start, end, .. } => Some(Rect::of(start.on(frame), end.on(frame))),
        _ => None,
    });
    let around = boxes.filter(|r| !r.contains(middle) && titles.iter().all(|at| r.contains(*at)));
    around
        .min_by_key(|r| i128::from(r.width()) * i128::from(r.height()))
        .or_else(|| {
            let lines = here().filter_map(|i| match &i.shape {
                TemplateShape::Line { start, end, .. } if i.repeat.count == 1 => {
                    Some(Rect::of(start.on(frame), end.on(frame)))
                }
                _ => None,
            });
            // Neither the frame's sides nor what is above
            let is_short = |r: &Rect| r.min.y > middle.y && r.width() < width / 3 * 2;
            block_of_lines(&titles, lines.filter(is_short).collect())
        })
}

/// The box of the `lines` that meet each other and the box around `titles`; `None` where no line does, or where they
/// leave a title out
fn block_of_lines(titles: &[Pt], mut lines: Vec<Rect>) -> Option<Rect> {
    let mut reached = Rect::around(titles.iter().copied())?;
    let mut block: Option<Rect> = None;
    loop {
        let near = Rect {
            min: Pt::new(reached.min.x - LINES_MEET, reached.min.y - LINES_MEET),
            max: Pt::new(reached.max.x + LINES_MEET, reached.max.y + LINES_MEET),
        };
        let meets = |r: &Rect| {
            let is_beside = r.min.x > near.max.x || r.max.x < near.min.x;
            !is_beside && r.min.y <= near.max.y && r.max.y >= near.min.y
        };
        let (met, rest): (Vec<Rect>, Vec<Rect>) = lines.into_iter().partition(meets);
        let Some(met) = met.into_iter().reduce(|a, b| a.union(b)) else {
            return block.filter(|b| titles.iter().all(|at| b.contains(*at)));
        };
        block = Some(block.map_or(met, |b| b.union(met)));
        reached = reached.union(met);
        lines = rest;
    }
}

/// The room inside the margins, which the places of a template are measured from
fn frame(sheet: &DrawingSheet, (width, height): (i64, i64)) -> Rect {
    let setup = &sheet.setup;
    Rect {
        min: Pt::new(setup.left_margin, setup.top_margin),
        max: Pt::new(width - setup.right_margin, height - setup.bottom_margin),
    }
}

struct Layout<'a> {
    page: &'a SheetPage,
    setup: &'a Setup,
    frame: Rect,
    fonts: &'a Fonts,
    items: Vec<LaidItem>,
}

/// `own`, or the default for 0
fn or(own: i64, default: i64) -> i64 {
    if own > 0 { own } else { default }
}

impl Layout<'_> {
    /// Adds an item with its repeats; whether there was room for all of them
    fn item(&mut self, item: &TemplateItem) -> bool {
        if !self.page.has(item.on) {
            return true;
        }
        for time in 0..item.repeat.count.min(REPEATS_MAX) {
            let Some(laid) = self.laid(item, time) else {
                continue;
            };
            if self.items.len() + laid.len() > LAID_ITEMS_MAX {
                return false;
            }
            self.items.extend(laid);
        }
        true
    }

    /// The item the `time`-th time; `None` for a repeat that leaves the frame, which KiCad does not draw
    fn laid(&self, item: &TemplateItem, time: u32) -> Option<Vec<LaidItem>> {
        let on = |at: erc_model::drawing_sheet::Anchored| {
            let at = at.stepped(item.repeat.step, time).on(self.frame);
            (time == 0 || self.frame.contains(at)).then_some(at)
        };
        let line = |width| or(width, self.setup.line_width);
        Some(match &item.shape {
            TemplateShape::Line { start, end, width } => vec![LaidItem::Line {
                a: on(*start)?,
                b: on(*end)?,
                width: line(*width),
            }],
            TemplateShape::Rect { start, end, width } => vec![LaidItem::Rect {
                rect: Rect::of(on(*start)?, on(*end)?),
                width: line(*width),
            }],
            TemplateShape::Polygon {
                at,
                turn,
                width,
                outlines,
            } => {
                let at = on(*at)?;
                let laid = outlines.iter().map(|points| LaidItem::Polygon {
                    points: points.iter().map(|p| turned(*p, *turn, at)).collect(),
                    // Without a width a polygon has its ground only
                    width: *width,
                });
                laid.collect()
            }
            TemplateShape::Text(text) => {
                let at = on(text.at)?;
                let step = i64::from(item.repeat.label_step) * i64::from(time);
                self.text(text, at, step).into_iter().collect()
            }
            TemplateShape::Bitmap { at, scale, png } => vec![LaidItem::Bitmap {
                at: on(*at)?,
                scale: *scale,
                png: png.clone(),
            }],
        })
    }

    /// A text at its place, its last character `step` further; `None` for an empty one
    fn text(&self, text: &TemplateText, at: Pt, step: i64) -> Option<LaidItem> {
        let shown = match step {
            0 => text.text.clone(),
            step => counted(&text.text, step),
        };
        let markup = self.page.filled(&shown);
        if markup.trim().is_empty() {
            return None;
        }
        let default = self.setup.text_size;
        let mut size = (or(text.size.0, default.0), or(text.size.1, default.1));
        let style = Style {
            bold: text.is_bold,
            italic: text.is_italic,
        };
        let face = TextFont {
            fonts: self.fonts,
            family: text.face.as_deref(),
        };
        let extent = |size| draw_check::extent(&markup, size, style, &face);
        let (width, height) = extent(size);
        size.1 = fitted(size.1, width, text.width_max);
        size.0 = fitted(size.0, height, text.height_max);
        // Upwards is what a text knows by itself
        let vertical = text.turn == 90.0;
        let plain = font::plain(&markup);
        Some(LaidItem::Text {
            text: Text {
                bbox: text_rect(at, vertical, extent(size), text.halign, text.valign),
                markup: if plain == markup {
                    String::new()
                } else {
                    markup.clone()
                },
                text: plain,
                at,
                vertical,
                size,
                bold: text.is_bold,
                italic: text.is_italic,
                halign: text.halign,
                valign: text.valign,
            },
            colour: text.colour,
            turn: if vertical { 0.0 } else { text.turn },
        })
    }
}

/// The size that makes what is `long` now fit into `max`; 0 is no limit
fn fitted(size: i64, long: i64, max: i64) -> i64 {
    match max > 0 && long > max {
        true => (size as f64 * max as f64 / long as f64) as i64,
        false => size,
    }
}

/// `text` with the digit or the letter at its end counted `step` on: `1` by 9 is `10`, `A` by 2 is `C`
fn counted(text: &str, step: i64) -> String {
    let Some(last) = text.chars().last() else {
        return String::new();
    };
    let before = &text[..text.len() - last.len_utf8()];
    match last.to_digit(10) {
        Some(digit) => format!("{before}{}", i64::from(digit) + step),
        None => {
            let next = u32::try_from(i64::from(u32::from(last)) + step).ok();
            let next = next.and_then(char::from_u32).filter(|c| !c.is_control());
            format!("{before}{}", next.unwrap_or(last))
        }
    }
}

/// A point of a polygon, turned counter-clockwise by `degrees` around its place `at`
fn turned(p: Pt, degrees: f64, at: Pt) -> Pt {
    let (sin, cos) = match degrees {
        0.0 => (0.0, 1.0),
        degrees => degrees.to_radians().sin_cos(),
    };
    let (x, y) = (p.x as f64, p.y as f64);
    Pt::new(
        at.x.saturating_add((x * cos + y * sin).round() as i64),
        at.y.saturating_add((y * cos - x * sin).round() as i64),
    )
}

#[cfg(test)]
mod tests {
    use super::super::{built_in, read};
    use super::*;

    const MM: i64 = 1_000_000;

    fn page() -> SheetPage {
        SheetPage {
            paper_size: (297 * MM, 210 * MM),
            paper: "A4".to_owned(),
            number: "2".to_owned(),
            count: 3,
            path: "/MCU/".to_owned(),
            file: "sub/mcu.kicad_sch".to_owned(),
            title_block: TitleBlock {
                title: "Board ${PRODUCT}".to_owned(),
                rev: "B".to_owned(),
                comments: vec![(2, "second".to_owned())],
                ..TitleBlock::default()
            },
            variables: vec![
                ("PRODUCT".to_owned(), "Seven".to_owned()),
                ("LOOP".to_owned(), "x${LOOP}${LOOP}".to_owned()),
            ],
            ..SheetPage::default()
        }
    }

    fn laid(sheet: DrawingSheet, page: &SheetPage) -> LaidSheet {
        let template = SheetTemplate {
            sheet,
            ..SheetTemplate::default()
        };
        lay(&template, page)
    }

    fn texts(sheet: &LaidSheet) -> Vec<(&str, Pt)> {
        let texts = sheet.items.iter().filter_map(|i| match i {
            LaidItem::Text { text, .. } => Some((text.text.as_str(), text.at)),
            _ => None,
        });
        texts.collect()
    }

    /// The places are those of `kicad-cli sch export svg` for an A4 sheet
    #[test]
    fn the_built_in_sheet_is_kicads() {
        let sheet = laid(built_in(), &page());
        let texts = texts(&sheet);
        let has = |text: &str, x: i64, y: i64| {
            let at = Pt::new(x * MM / 10, y * MM / 10);
            assert!(texts.contains(&(text, at)), "{text} {at:?} in {texts:?}");
        };
        has("1", 350, 110);
        has("6", 2850, 1990);
        has("A", 110, 350);
        has("D", 2860, 1850);
        has("Title: Board Seven", 1780, 1893);
        has("Rev: B", 2630, 1931);
        has("Id: 2/3", 2630, 1959);
        has("File: mcu.kicad_sch", 1780, 1857);
        has("Sheet: /MCU/", 1780, 1830);
        has("second", 1780, 1740);
        // Six numbers above and below, four letters on each side, and nine lines of the title block
        assert_eq!(texts.len(), 2 * 6 + 2 * 4 + 8, "{texts:?}");
        let rects = sheet.items.iter().filter_map(|i| match i {
            LaidItem::Rect { rect, .. } => Some((rect.min.x / MM, rect.max.y / MM)),
            _ => None,
        });
        assert_eq!(
            rects.collect::<Vec<_>>(),
            [(177, 198), (10, 200), (12, 198)]
        );
        let lines = sheet
            .items
            .iter()
            .filter(|i| matches!(i, LaidItem::Line { .. }));
        assert_eq!(lines.count(), 2 * 5 + 2 * 3 + 6);
    }

    #[test]
    fn the_title_block_is_the_box_around_the_title() {
        let tenths = |x, y| Pt::new(x * MM / 10, y * MM / 10);
        let kicads = Rect::of(tenths(1770, 1660), tenths(2850, 1980));
        assert_eq!(title_block(&built_in(), &page()), Some(kicads));

        let of = |items: &str, is_first| {
            let sheet = read(&format!("(kicad_wks {items})")).unwrap();
            title_block(&sheet, &SheetPage { is_first, ..page() })
        };
        let frame = "(rect (start 0 0 ltcorner) (end 0 0))";
        let title = r#"(tbtext "${TITLE}" (pos 20 5))"#;
        // The frame is no title block, and a box with other texts neither
        assert_eq!(of(&format!("{frame} {title}"), true), None);
        let other = r#"(rect (start 60 10) (end 40 0)) (tbtext "Checked" (pos 50 5))"#;
        assert_eq!(of(&format!("{other} {title}"), true), None);
        assert_eq!(of(other, true), None);
        // One for the first page is there on that page only
        let first = format!("(rect (start 30 10) (end 0 0) (option page1only)) {title}");
        let block = Rect::of(tenths(2570, 1900), tenths(2870, 2000));
        assert_eq!(of(&first, true), Some(block));
        assert_eq!(of(&first, false), None);
    }

    /// Drawn line by line, with ends that miss each other by a little, in a frame of lines
    #[test]
    fn a_title_block_of_single_lines_is_the_box_around_them() {
        let line = |a: &str, b: &str| format!("(line (start {a}) (end {b}))");
        let frame = [
            line("0 0.007", "277 0.007"),
            line("0 0.007", "0 190"),
            line("277 0", "277 190"),
        ];
        let block = [
            line("0.002 27.007", "140 27.002"),
            line("0.002 18.007", "140 18.002"),
            line("140 27", "140 0"),
            line("73 18", "73 0"),
        ];
        let texts = r#"(tbtext "${TITLE}" (pos 34 21)) (tbtext "${ISSUE_DATE}" (pos 101 3))"#;
        let of = |lines: &[String]| {
            let sheet = format!("(kicad_wks {} {texts})", lines.concat());
            title_block(&read(&sheet).unwrap(), &page())
        };
        let found = of(&[&frame[..], &block[..]].concat()).expect("a title block");
        let mm = |v: i64| (v as f64 / MM as f64).round() as i64;
        let (min, max) = (found.min, found.max);
        assert_eq!((mm(min.x), mm(min.y)), (147, 173));
        assert_eq!((mm(max.x), mm(max.y)), (287, 200));
        assert_eq!(of(&frame), None, "the frame alone");
    }

    #[test]
    fn items_keep_to_their_pages() {
        let sheet = read(
            r#"(kicad_wks (tbtext "first" (option page1only)) (tbtext "later" (option notonpage1)) (tbtext "all"))"#,
        )
        .unwrap();
        let shown = |is_first| {
            let sheet = laid(sheet.clone(), &SheetPage { is_first, ..page() });
            let texts = texts(&sheet).into_iter().map(|(t, _)| t.to_owned());
            texts.collect::<Vec<_>>()
        };
        assert_eq!(shown(true), ["first", "all"]);
        assert_eq!(shown(false), ["later", "all"]);
    }

    #[test]
    fn a_text_is_counted_on_and_kept_in_its_room() {
        assert_eq!(counted("R9", 3), "R12");
        assert_eq!(counted("A", 2), "C");
        let long =
            r#"(kicad_wks (tbtext "a long line of text" (pos 9 9) (font (size 2 2)) (maxlen 5)))"#;
        let sheet = laid(read(long).unwrap(), &page());
        let [LaidItem::Text { text, .. }] = &sheet.items[..] else {
            panic!("{:?}", sheet.items);
        };
        assert!(text.bbox.width() <= 5 * MM, "{:?}", text.bbox);
        assert_eq!(text.size.0, 2 * MM, "as high as before");
    }

    #[test]
    fn a_variable_that_names_itself_ends() {
        let dated = SheetPage {
            today: "2026-12-25".to_owned(),
            ..page()
        };
        assert_eq!(dated.filled("${CURRENT_DATE}"), "2026-12-25");
        assert_eq!(page().filled("${CURRENT_DATE}"), "${CURRENT_DATE}");
        let filled = page().filled("${LOOP} ${UNKNOWN} ${open");
        assert!(filled.chars().count() <= TEXT_CHARS_MAX);
        assert!(filled.ends_with("${UNKNOWN} ${open"), "{filled}");
    }

    #[test]
    fn a_page_has_a_limit_of_items() {
        let line = "(line (start 1 1) (end 1 1) (repeat 100))";
        let many = format!("(kicad_wks {})", line.repeat(LAID_ITEMS_MAX / 100 + 1));
        let sheet = laid(read(&many).unwrap(), &page());
        assert!(sheet.items.len() <= LAID_ITEMS_MAX);
        assert!(sheet.problem.unwrap().contains("more than"));
    }
}
