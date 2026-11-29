//! The read items written back as a small SVG: shapes by paint, filled ones first; texts by turn, on top; the
//! groups drawn more than once as `<defs>` placed by `<use>`.

use super::parse::{attr, hundredths};
use super::{Item, Look, Paint, Point, Shape, ShrinkError, Text};
use std::collections::HashMap;

/// The fonts the text is shown in: kicad-cli draws KiCad's own stroke font as strokes, far bigger than the text;
/// an `<img>` cannot load web fonts, so a system face stands in
const FONT_FAMILY: &str = "'IBM Plex Sans', 'Helvetica Neue', Arial, sans-serif";

/// What a definition costs beyond its content: `<g id="ab">` and `</g>`, and what a `<use>` costs
const DEF_BYTES: usize = 16;
const USE_BYTES: usize = 32;

/// A number of hundredths (or of another power of ten) as the shortest number: `-6` with 2 decimals is `-.06`
pub(super) fn short(h: i64, decimals: u32) -> String {
    let scale = 10_i64.pow(decimals);
    let sign = if h < 0 { "-" } else { "" };
    let (whole, frac) = (h.abs() / scale, h.abs() % scale);
    let frac = if frac == 0 {
        String::new()
    } else {
        format!(".{frac:0width$}", width = decimals as usize)
            .trim_end_matches('0')
            .to_owned()
    };
    if whole == 0 && !frac.is_empty() {
        format!("{sign}{frac}")
    } else {
        format!("{sign}{whole}{frac}")
    }
}

/// A path's `d` being written: runs from a move, steps relative, a command letter only where it changes
#[derive(Default)]
struct PathData {
    d: String,
    end: Option<Point>,
    last: Option<char>,
}

impl PathData {
    fn number(&mut self, n: i64) {
        if n >= 0 && self.d.ends_with(|c: char| c.is_ascii_digit()) {
            self.d.push(' ');
        }
        self.d.push_str(&n.to_string());
    }

    fn command(&mut self, c: char) {
        if self.last != Some(c) {
            self.d.push(c);
            self.last = Some(c);
        }
    }

    /// One run; a run that draws nothing (all its points one) is left out
    fn run(&mut self, run: &[Point], closed: bool) {
        let mut points = run.to_vec();
        points.dedup();
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        let (Some(&start), true) = (points.first(), points.len() > 1) else {
            return;
        };
        let continues = !closed && self.end == Some(start) && self.last != Some('z');
        if !continues {
            self.move_to(start);
        }
        for w in points.windows(2) {
            let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            if dy == 0 {
                self.command('h');
                self.number(dx);
            } else if dx == 0 {
                self.command('v');
                self.number(dy);
            } else {
                self.command('l');
                self.number(dx);
                self.number(dy);
            }
        }
        self.end = Some(*points.last().expect("two points or more"));
        if closed {
            self.command('z');
            self.end = Some(start);
        }
    }

    /// `M` to the point or `m` from the last end, whichever is shorter; the steps after it are `L` or `l`
    fn move_to(&mut self, to: Point) {
        let relative = self.end.map(|e| (to.0 - e.0, to.1 - e.1));
        let digits = |p: Point| format!("{} {}", p.0, p.1).len();
        match relative {
            Some(r) if digits(r) < digits(to) => {
                self.last = None;
                self.command('m');
                self.number(r.0);
                self.number(r.1);
                self.last = Some('l');
            }
            _ => {
                self.last = None;
                self.command('M');
                self.number(to.0);
                self.number(to.1);
                self.last = Some('L');
            }
        }
    }
}

/// The CSS classes of the picture, each a rule, named in the order first asked for
#[derive(Default)]
struct Classes {
    rules: Vec<String>,
}

impl Classes {
    fn name(&mut self, rule: String) -> String {
        let i = self
            .rules
            .iter()
            .position(|r| *r == rule)
            .unwrap_or_else(|| {
                self.rules.push(rule);
                self.rules.len() - 1
            });
        short_name(i)
    }

    fn look(&mut self, look: &Look, default_size: i64) -> String {
        let mut rule = format!("fill:{}", look.fill);
        if let Some(anchor) = &look.anchor {
            rule.push_str(&format!(";text-anchor:{anchor}"));
        }
        if look.size != default_size {
            rule.push_str(&format!(";font-size:{}px", look.size));
        }
        self.name(rule)
    }

    fn style(&self) -> String {
        let rules: String = self
            .rules
            .iter()
            .enumerate()
            .map(|(i, r)| format!(".{}{{{r}}}", short_name(i)))
            .collect();
        format!("<style>{rules}</style>")
    }
}

/// `a`, `b`, ... `z`, `aa`, `ab`, ...
fn short_name(i: usize) -> String {
    let letter = |n: usize| char::from(b'a' + u8::try_from(n % 26).expect("under 26"));
    if i < 26 {
        letter(i).to_string()
    } else {
        format!("{}{}", letter(i / 26 - 1), letter(i))
    }
}

/// Advance widths of Helvetica's printable ASCII, from the space on, in thousandths of the size
const HELVETICA_WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// The width of a character this table does not hold: as wide as the widest
const WIDTH_UNKNOWN: u16 = 1015;

/// The text as shown, entities decoded and KiCad's overbar marks gone
fn shown(content: &str) -> String {
    content
        .replace("~{", "")
        .replace('}', "")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Whether a text keeps KiCad's width (`textLength`): when Helvetica, stretched by [`STRETCH_PERCENT`], would
/// draw it wider or narrower by more than [`LENGTH_SLACK_MAX`], so it would run into what is beside it or visibly
/// shift off its place. A text of up to [`SHORT_TEXT_CHARS_MAX`] characters never keeps it: KiCad's width of a
/// pin number or a reference is mostly spacing.
fn keeps_length(text: &Text) -> bool {
    let Some(length) = text.length else {
        return false;
    };
    let shown = shown(&text.content);
    let thousandths: i64 = shown
        .chars()
        .map(|c| {
            let i = usize::from(u8::try_from(c).unwrap_or(0)).wrapping_sub(32);
            i64::from(*HELVETICA_WIDTHS.get(i).unwrap_or(&WIDTH_UNKNOWN))
        })
        .sum();
    let width = thousandths * text.look.size * STRETCH_PERCENT / 100_000;
    shown.chars().count() > SHORT_TEXT_CHARS_MAX && (length - width).abs() > LENGTH_SLACK_MAX
}

/// The longest text that never keeps KiCad's width
const SHORT_TEXT_CHARS_MAX: usize = 2;

/// How much narrower or wider than KiCad's a text may be drawn, in hundredths: 0.75 mm, half a character of 1.27 mm text
const LENGTH_SLACK_MAX: i64 = 75;

/// KiCad's `~{X}` overbar as an overlined span
fn overbars(content: &str) -> String {
    let mut out = String::new();
    let mut rest = content;
    while let Some(start) = rest.find("~{") {
        let Some(len) = rest[start..].find('}') else {
            break;
        };
        out.push_str(&rest[..start]);
        out.push_str(&format!(
            "<tspan text-decoration=\"overline\">{}</tspan>",
            &rest[start + 2..start + len]
        ));
        rest = &rest[start + len + 1..];
    }
    out.push_str(rest);
    out
}

/// The point turned by quarters about the origin
fn turned(p: Point, quarters: i64) -> Point {
    match quarters.rem_euclid(4) {
        1 => (-p.1, p.0),
        2 => (-p.0, -p.1),
        3 => (p.1, -p.0),
        _ => p,
    }
}

/// Where a text turned about its centre stands in a group turned about the origin: the group's turn of this
/// point is the text's own turn of its place
fn place(text: &Text, offset: Point) -> (Point, i64) {
    let at = (text.at.0 - offset.0, text.at.1 - offset.1);
    let Some(turn) = text.turn else {
        return (at, 0);
    };
    let c = (turn.centre.0 - offset.0, turn.centre.1 - offset.1);
    let back = turned(c, -turn.quarters);
    ((back.0 + at.0 - c.0, back.1 + at.1 - c.1), turn.quarters)
}

fn text_element(text: &Text, at: Point, classes: &mut Classes, default_size: i64) -> String {
    let class = classes.look(&text.look, default_size);
    let length = match text.length {
        Some(l) if keeps_length(text) => format!(
            " textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\"",
            unstretched(l)
        ),
        _ => String::new(),
    };
    format!(
        "<text x=\"{}\" y=\"{}\"{length} class=\"{class}\">{}</text>",
        unstretched(at.0),
        at.1,
        overbars(&text.content)
    )
}

/// How much wider than the system face's own every text is drawn, in percent: KiCad's stroke font is wider than
/// IBM Plex Sans and Helvetica, by a median 19 % and 14 % over the texts of the test schematics. Each text group
/// is stretched by this, its places along the text divided by it, so no text needs a width of its own.
const STRETCH_PERCENT: i64 = 115;

/// A length along the text in a stretched text group, rounded
fn unstretched(h: i64) -> i64 {
    (h * 100 * 2 + STRETCH_PERCENT).div_euclid(STRETCH_PERCENT * 2)
}

/// Shapes and texts written relative to `offset`: the shapes of each paint together, filled paints first; then
/// the texts, the turned ones in a group per turn
struct Body {
    shapes: Vec<String>,
    texts: Vec<String>,
}

impl Body {
    fn write(items: &[&Item], offset: Point, classes: &mut Classes, default_size: i64) -> Self {
        let mut paints: Vec<&Paint> = Vec::new();
        for item in items {
            if let Item::Shape { paint, .. } = item
                && !paints.contains(&paint)
            {
                paints.push(paint);
            }
        }
        paints.sort_by_key(|p| !p.filled());
        let shapes = paints
            .iter()
            .filter_map(|paint| {
                let shapes = items.iter().filter_map(|i| match i {
                    Item::Shape { paint: p, shape } if p == *paint => Some(shape),
                    _ => None,
                });
                paint_group(paint, shapes, offset, classes)
            })
            .collect();
        let mut texts = Vec::new();
        for quarters in 0..4 {
            let turned: Vec<String> = items
                .iter()
                .filter_map(|i| match i {
                    Item::Text(t) => Some(t),
                    Item::Shape { .. } => None,
                })
                .map(|t| (t, place(t, offset)))
                .filter(|(_, (_, q))| *q == quarters)
                .map(|(t, (at, _))| text_element(t, at, classes, default_size))
                .collect();
            if turned.is_empty() {
                continue;
            }
            let degrees = if quarters == 3 { -90 } else { quarters * 90 };
            let turn = if quarters == 0 {
                String::new()
            } else {
                format!("rotate({degrees}) ")
            };
            texts.push(format!(
                "<g transform=\"{turn}scale({} 1)\">\n{}\n</g>",
                short(STRETCH_PERCENT, 2),
                turned.join("\n")
            ));
        }
        Self { shapes, texts }
    }
}

/// The shapes of one paint: one path for all strokes of an unfilled paint, a path per filled shape, a circle per
/// circle; `None` when nothing is drawn
fn paint_group<'a>(
    paint: &Paint,
    shapes: impl Iterator<Item = &'a Shape>,
    offset: Point,
    classes: &mut Classes,
) -> Option<String> {
    let mut elements = Vec::new();
    let mut joined = PathData::default();
    for shape in shapes {
        match shape {
            Shape::Lines { runs, closed } => {
                let mut own = PathData::default();
                let data = if paint.filled() {
                    &mut own
                } else {
                    &mut joined
                };
                for run in runs {
                    let run: Vec<Point> = run
                        .iter()
                        .map(|p| (p.0 - offset.0, p.1 - offset.1))
                        .collect();
                    data.run(&run, *closed);
                }
                if !own.d.is_empty() {
                    elements.push(format!("<path d=\"{}\"/>", own.d));
                }
            }
            Shape::Circle { centre, r } => elements.push(format!(
                "<circle cx=\"{}\" cy=\"{}\" r=\"{r}\"/>",
                centre.0 - offset.0,
                centre.1 - offset.1
            )),
        }
    }
    if !joined.d.is_empty() {
        elements.insert(0, format!("<path d=\"{}\"/>", joined.d));
    }
    if elements.is_empty() {
        return None;
    }
    let class = format!(" class=\"{}\"", classes.name(paint.0.clone()));
    match elements.as_slice() {
        [one] => Some(one.replacen(' ', &format!("{class} "), 1)),
        _ => Some(format!("<g{class}>\n{}\n</g>", elements.join("\n"))),
    }
}

/// Where a run of items stands: the first point of its first item
fn anchor(item: &Item) -> Point {
    match item {
        Item::Shape {
            shape: Shape::Lines { runs, .. },
            ..
        } => runs
            .first()
            .and_then(|r| r.first())
            .copied()
            .unwrap_or((0, 0)),
        Item::Shape {
            shape: Shape::Circle { centre, .. },
            ..
        } => *centre,
        Item::Text(t) => t.at,
    }
}

/// The items cut where a shape starts: a shape and the texts drawn after it, as kicad-cli draws a pin with its
/// name and number, or a power symbol's pin with its value
fn segments(items: &[Item]) -> Vec<&[Item]> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, item) in items.iter().enumerate() {
        if i > start && matches!(item, Item::Shape { .. }) {
            out.push(&items[start..i]);
            start = i;
        }
    }
    if start < items.len() {
        out.push(&items[start..]);
    }
    out
}

/// The most common text size: the root's, so a text says only another
fn common_size(items: &[Item]) -> i64 {
    let mut counts: Vec<(i64, usize)> = Vec::new();
    for item in items {
        if let Item::Text(t) = item {
            match counts.iter_mut().find(|(s, _)| *s == t.look.size) {
                Some(c) => c.1 += 1,
                None => counts.push((t.look.size, 1)),
            }
        }
    }
    counts
        .iter()
        .max_by_key(|(s, n)| (*n, -*s))
        .map_or(0, |(s, _)| *s)
}

/// The root tag: the size kicad-cli gave, the `viewBox` in hundredths, and what every element shares
fn root(tag: &str, default_size: i64) -> Result<String, ShrinkError> {
    let mut out = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"");
    for name in ["width", "height"] {
        if let Some(v) = attr(tag, name) {
            out.push_str(&format!(" {name}=\"{v}\""));
        }
    }
    if let Some(v) = attr(tag, "viewBox") {
        let numbers = v
            .split([' ', ','])
            .filter(|n| !n.is_empty())
            .map(|n| hundredths(n).map(|h| h.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        out.push_str(&format!(" viewBox=\"{}\"", numbers.join(" ")));
    }
    out.push_str(&format!(
        " stroke-linecap=\"round\" stroke-linejoin=\"round\" font-family=\"{FONT_FAMILY}\" font-size=\"{default_size}\">"
    ));
    Ok(out)
}

/// The whole picture
pub(super) fn document(root_tag: &str, items: &[Item]) -> Result<String, ShrinkError> {
    let default_size = common_size(items);
    let mut classes = Classes::default();
    let segments = segments(items);
    let keys: Vec<String> = segments
        .iter()
        .map(|s| {
            let s: Vec<&Item> = s.iter().collect();
            let body = Body::write(&s, anchor(s[0]), &mut classes, default_size);
            [body.shapes, body.texts].concat().join("\n")
        })
        .collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for k in &keys {
        *counts.entry(k).or_default() += 1;
    }
    let mut defs: Vec<&str> = Vec::new();
    let mut uses = Vec::new();
    let mut inline: Vec<&Item> = Vec::new();
    for (segment, key) in segments.iter().zip(&keys) {
        let n = counts[key.as_str()];
        if key.is_empty() || n < 2 || key.len() * n <= key.len() + DEF_BYTES + n * USE_BYTES {
            inline.extend(segment.iter());
            continue;
        }
        let id = defs.iter().position(|d| d == key).unwrap_or_else(|| {
            defs.push(key);
            defs.len() - 1
        });
        let (x, y) = anchor(&segment[0]);
        uses.push(format!(
            "<use href=\"#{}\" x=\"{x}\" y=\"{y}\"/>",
            short_name(id)
        ));
    }
    let body = Body::write(&inline, (0, 0), &mut classes, default_size);
    let mut out = vec![root(root_tag, default_size)?];
    if !classes.rules.is_empty() {
        out.push(classes.style());
    }
    if !defs.is_empty() {
        out.push("<defs>".to_owned());
        for (i, d) in defs.iter().enumerate() {
            out.push(format!("<g id=\"{}\">\n{d}\n</g>", short_name(i)));
        }
        out.push("</defs>".to_owned());
    }
    out.extend(body.shapes);
    out.extend(uses);
    out.extend(body.texts);
    out.push("</svg>".to_owned());
    Ok(out.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::super::shrink;
    use super::*;

    #[test]
    fn writes_hundredths_shortest() {
        assert_eq!(short(-6, 2), "-.06");
        assert_eq!(short(150, 2), "1.5");
        assert_eq!(short(-200, 2), "-2");
        assert_eq!(short(0, 2), "0");
        assert_eq!(short(1524, 2), "15.24");
    }

    #[test]
    fn writes_steps_and_drops_zero_strokes() {
        let mut p = PathData::default();
        p.run(&[(27000, 3381), (27000, 3381)], false);
        assert_eq!(p.d, "");
        p.run(&[(100, 200), (300, 200), (300, 100), (310, 90)], false);
        p.run(&[(310, 90), (320, 80)], false);
        p.run(&[(330, 80), (330, 100)], false);
        p.run(&[(0, 0), (10, 0), (10, 10), (0, 0)], true);
        assert_eq!(p.d, "M100 200h200v-100l10-10 10-10m10 0v20M0 0h10v10z");
    }

    #[test]
    fn maps_a_turned_text_into_the_turned_group() {
        // KiCad's `rotate(-90 270 33.302)` of a text at (270, 33.937)
        let text = Text {
            look: Look {
                fill: "#000".to_owned(),
                anchor: None,
                size: 169,
            },
            at: (27000, 3394),
            turn: Some(super::super::Turn {
                quarters: 3,
                centre: (27000, 3330),
            }),
            content: "GND".to_owned(),
            length: Some(407),
        };
        let (at, quarters) = place(&text, (0, 0));
        assert_eq!((at, quarters), ((-3330, 27000 + 64), 3));
        // `rotate(-90)` of the mapped point is KiCad's turn of the text's place
        let shown = turned(at, quarters);
        let kicad = (27000 + (3394 - 3330), 3330);
        assert_eq!(shown, kicad);
        assert!(!keeps_length(&text));
    }

    #[test]
    fn keeps_text_length_only_where_the_width_shows() {
        let mut text = Text {
            look: Look {
                fill: "#000".to_owned(),
                anchor: None,
                size: 169,
            },
            at: (0, 0),
            turn: None,
            content: "~{RESET}".to_owned(),
            length: Some(500),
        };
        assert!(keeps_length(&text), "wider than KiCad's");
        text.length = Some(1000);
        assert!(keeps_length(&text), "far narrower than KiCad's");
        text.length = Some(680);
        assert!(!keeps_length(&text), "a little off");
        text.content = "1".to_owned();
        text.length = Some(141);
        assert!(!keeps_length(&text), "short");
        assert_eq!(
            overbars("A~{RST}&amp;B"),
            "A<tspan text-decoration=\"overline\">RST</tspan>&amp;B"
        );
    }

    /// One power symbol as kicad-cli draws it: a pin of length 0, its turned name, its number and its value
    fn power(x: &str, y: &str) -> String {
        format!(
            "<g style=\"fill:none; \nstroke:#966C00; stroke-width:0.1524; stroke-opacity:1; \nstroke-linecap:round; stroke-linejoin:round;\">\n<path d=\"M{x} {y}\nL{x} {y}\n\" />\n</g>\n<g style=\"fill:none; stroke:#1A1A1A; stroke-width:0.1524;\">\n<g transform=\"rotate(-90.000000 {x} {y})\">\n<text x=\"{x}\" y=\"{y}\"\ntextLength=\"4.0737\" font-size=\"1.6933\" lengthAdjust=\"spacingAndGlyphs\"\ntext-anchor=\"start\" opacity=\"0\" stroke-opacity=\"0\">GND</text>\n</g>\n<g class=\"stroked-text\"><desc>GND</desc>\n<path d=\"M269.3700 32.2341\nL269.3095 32.3551\n\" />\n</g></g>\n<g style=\"fill:none; stroke:#4A4A4A; stroke-width:0.1524;\">\n<text x=\"{x}\" y=\"{y}\"\ntextLength=\"4.0737\" font-size=\"1.6933\" lengthAdjust=\"spacingAndGlyphs\"\ntext-anchor=\"middle\" opacity=\"0\" stroke-opacity=\"0\">GND</text>\n<g class=\"stroked-text\"><desc>GND</desc>\n</g></g>\n"
        )
    }

    #[test]
    fn draws_a_repeated_group_once() {
        let svg = format!(
            "<?xml version=\"1.0\" standalone=\"no\"?>\n<svg\n  xmlns=\"http://www.w3.org/2000/svg\"\n  width=\"10.00mm\" height=\"5.00mm\" viewBox=\"1.0000 2.0000 10.0000 5.0000\">\n<title>SVG Image</title>\n<g style=\"fill:#FCF3F4; fill-opacity:1.0000; stroke:none;\">\n<rect x=\"1\" y=\"1\" width=\"2\" height=\"3\" rx=\"0.000000\" />\n</g>\n{}{}{}<g style=\"fill:none; stroke:#966C00; stroke-width:0.1524;\">\n<path d=\"M1 1\nL2 1\n\" />\n<circle cx=\"5\" cy=\"5\" r=\"0.5\" />\n</g>\n<g style=\"fill:none; stroke:#4A4A4A; stroke-width:0.1524;\">\n<text x=\"7\" y=\"8\" font-size=\"2.54\" text-anchor=\"start\" opacity=\"0\">~{{RST}}</text>\n</g>\n</svg>\n",
            power("270.0000", "33.3020"),
            power("280.0000", "33.3020"),
            power("290.0000", "43.3020")
        );
        assert_eq!(
            shrink(&svg).unwrap(),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10.00mm\" height=\"5.00mm\" viewBox=\"100 200 1000 500\" stroke-linecap=\"round\" stroke-linejoin=\"round\" font-family=\"'IBM Plex Sans', 'Helvetica Neue', Arial, sans-serif\" font-size=\"169\">\n\
             <style>.a{fill:#FCF3F4;stroke:none}.b{fill:#4A4A4A;text-anchor:middle}.c{fill:#1A1A1A}.d{fill:none;stroke:#966C00;stroke-width:15.24}.e{fill:#4A4A4A;font-size:254px}</style>\n\
             <defs>\n<g id=\"a\">\n<g transform=\"scale(1.15 1)\">\n<text x=\"0\" y=\"0\" class=\"b\">GND</text>\n</g>\n<g transform=\"rotate(-90) scale(1.15 1)\">\n<text x=\"0\" y=\"0\" class=\"c\">GND</text>\n</g>\n</g>\n</defs>\n\
             <path class=\"a\" d=\"M100 100h200v300h-200z\"/>\n\
             <g class=\"d\">\n<path d=\"M100 100h100\"/>\n<circle cx=\"500\" cy=\"500\" r=\"50\"/>\n</g>\n\
             <use href=\"#a\" x=\"27000\" y=\"3330\"/>\n<use href=\"#a\" x=\"28000\" y=\"3330\"/>\n<use href=\"#a\" x=\"29000\" y=\"4330\"/>\n\
             <g transform=\"scale(1.15 1)\">\n<text x=\"609\" y=\"800\" class=\"e\"><tspan text-decoration=\"overline\">RST</tspan></text>\n</g>\n</svg>\n"
        );
    }
}
