//! A KiCad schematic SVG made small enough to commit: kicad-cli writes every stroke of its stroke font as a
//! `<path>` of one segment with four decimals, adds an invisible `<text>` copy of each text and a DTD. This keeps
//! what is drawn and drops the rest: the strokes of an unfilled group become one path, coordinates are rounded to
//! 0.01 mm (under a tenth of a pixel at the book's scale), and the invisible text, descriptions and empty groups go.

/// Decimals kept in coordinates: 0.01 mm
const DECIMALS: usize = 2;

/// One piece of the SVG: a tag with its `<` and `>`, or the text between tags
enum Token<'a> {
    Tag(&'a str),
    Text(&'a str),
}

fn tokens(svg: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find('<') {
        let text = rest[..start].trim();
        if !text.is_empty() {
            out.push(Token::Text(text));
        }
        let Some(len) = rest[start..].find('>') else {
            break;
        };
        out.push(Token::Tag(&rest[start..=start + len]));
        rest = &rest[start + len + 1..];
    }
    out
}

/// The value of `name="..."` in a tag
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let start = tag
        .match_indices(&key)
        .map(|(i, _)| i)
        .find(|&i| tag[..i].ends_with(char::is_whitespace))?
        + key.len();
    let len = tag[start..].find('"')?;
    Some(&tag[start..start + len])
}

/// A number with at most [`DECIMALS`] decimals and no trailing zeros
fn round(n: f64) -> String {
    let s = format!("{n:.DECIMALS$}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

/// Every number in `text` rounded, everything else kept
fn round_numbers(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut number = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || c == '.' || (c == '-' && number.is_empty()) {
            number.push(c);
            continue;
        }
        if !number.is_empty() {
            match number.parse::<f64>() {
                Ok(n) => out.push_str(&round(n)),
                Err(_) => out.push_str(&number),
            }
            number.clear();
        }
        out.push(c);
    }
    out.pop();
    out
}

/// A point in hundredths of a millimetre
type Point = (i64, i64);

/// The commands and numbers of a path's `d`: `M1.5-2` is `M`, `1.5`, `-2`
fn words(d: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    let mut dot = false;
    for (i, c) in d.char_indices() {
        let continues = c.is_ascii_digit() || (c == '.' && !dot);
        if start.is_some() && continues {
            dot |= c == '.';
            continue;
        }
        if let Some(s) = start.take() {
            out.push(&d[s..i]);
        }
        if c.is_ascii_digit() || c == '.' || c == '-' {
            start = Some(i);
            dot = c == '.';
        } else if c.is_ascii_alphabetic() {
            out.push(&d[i..i + c.len_utf8()]);
        }
    }
    if let Some(s) = start {
        out.push(&d[s..]);
    }
    out
}

/// A number of millimetres in hundredths, rounded
fn hundredths(w: &str) -> Option<i64> {
    let mm: f64 = w.parse().ok()?;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a schematic is under a few metres"
    )]
    let h = (mm * 100.0).round() as i64;
    Some(h)
}

/// The points of a path of `M`, `L` and `l` commands, each with whether it starts a new run; `None` for any other
/// path
fn points(d: &str) -> Option<Vec<(bool, Point)>> {
    let mut out = Vec::new();
    let mut words = words(d).into_iter();
    let (mut cmd, mut at, mut moving) = ('M', (0, 0), false);
    while let Some(w) = words.next() {
        let x = match w {
            "M" | "L" | "l" => {
                cmd = w.chars().next()?;
                moving = cmd == 'M';
                continue;
            }
            w => hundredths(w)?,
        };
        let y = hundredths(words.next()?)?;
        at = if cmd == 'l' {
            (at.0 + x, at.1 + y)
        } else {
            (x, y)
        };
        out.push((moving, at));
        if cmd == 'M' {
            cmd = 'L';
        }
        moving = false;
    }
    Some(out)
}

/// Hundredths as the shortest number: `-0.06` is `-.06`, `1.50` is `1.5`
fn short(h: i64) -> String {
    let sign = if h < 0 { "-" } else { "" };
    let (whole, frac) = (h.abs() / 100, h.abs() % 100);
    let frac = if frac == 0 {
        String::new()
    } else {
        format!(".{frac:02}").trim_end_matches('0').to_owned()
    };
    if whole == 0 && !frac.is_empty() {
        format!("{sign}{frac}")
    } else {
        format!("{sign}{whole}{frac}")
    }
}

/// The runs of segments of one unfilled group joined into one path: each run from an absolute `M`, its next
/// points as relative steps
#[derive(Default)]
struct Merged {
    d: String,
    end: Option<Point>,
    /// Whether the last command written is `l`, so more steps need no letter
    in_relative: bool,
}

impl Merged {
    fn push_number(&mut self, h: i64) {
        let n = short(h);
        let last = self.d.chars().last();
        // `1.5-2` and `1.5.25` need no space: the sign or the second point starts a number
        let previous_has_dot = self
            .d
            .rsplit(|c: char| !c.is_ascii_digit() && c != '.')
            .next()
            .is_some_and(|t| t.contains('.'));
        let needs_gap = last.is_some_and(|c| c.is_ascii_digit() || c == '.')
            && !n.starts_with('-')
            && !(n.starts_with('.') && previous_has_dot);
        if needs_gap {
            self.d.push(' ');
        }
        self.d.push_str(&n);
    }

    fn add(&mut self, points: Vec<(bool, Point)>) {
        for (moving, at) in points {
            match self.end {
                Some(end) if moving && end == at => continue,
                Some(end) if !moving => {
                    if !self.in_relative {
                        self.d.push('l');
                        self.in_relative = true;
                    }
                    self.push_number(at.0 - end.0);
                    self.push_number(at.1 - end.1);
                }
                _ => {
                    self.d.push('M');
                    self.in_relative = false;
                    self.push_number(at.0);
                    self.push_number(at.1);
                }
            }
            self.end = Some(at);
        }
    }

    /// A path this module wrote, to add more strokes to
    fn resume(element: &str) -> Option<Self> {
        let d = element.strip_prefix("<path d=\"")?.strip_suffix("\"/>")?;
        let end = points(d)?.last()?.1;
        let in_relative = d.rsplit('M').next().is_some_and(|run| run.contains('l'));
        Some(Self {
            d: d.to_owned(),
            end: Some(end),
            in_relative,
        })
    }

    fn flush(&mut self, out: &mut Vec<String>) {
        if !self.d.is_empty() {
            out.push(format!("<path d=\"{}\"/>", self.d));
        }
        *self = Self::default();
    }
}

/// The fonts the text is shown in: kicad-cli draws KiCad's own stroke font as strokes, far bigger than the text;
/// an `<img>` cannot load web fonts, so a system face stands in, stretched to KiCad's width by `textLength`
const FONT_FAMILY: &str = "'IBM Plex Sans', 'Helvetica Neue', Arial, sans-serif";

/// The size of KiCad's usual 1.27 mm text as kicad-cli writes it: the root sets it, a text says only another
const FONT_SIZE: &str = "1.69";

/// The root tag with only what a browser needs, and what every group of KiCad's sets the same
fn root(tag: &str) -> String {
    let mut out = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"");
    for name in ["width", "height", "viewBox"] {
        if let Some(v) = attr(tag, name) {
            out.push_str(&format!(" {name}=\"{v}\""));
        }
    }
    out.push_str(&format!(
        " stroke-linecap=\"round\" stroke-linejoin=\"round\" font-family=\"{FONT_FAMILY}\" font-size=\"{FONT_SIZE}\">"
    ));
    out
}

/// A tag with its whitespace folded and the numbers of its geometry rounded
fn rounded_tag(tag: &str) -> String {
    let mut out = tag.split_whitespace().collect::<Vec<_>>().join(" ");
    for name in [
        "x",
        "y",
        "width",
        "height",
        "rx",
        "cx",
        "cy",
        "r",
        "d",
        "textLength",
        "font-size",
        "transform",
    ] {
        if let Some(v) = attr(&out, name) {
            let v = v.to_owned();
            out = out.replacen(
                &format!(" {name}=\"{v}\""),
                &format!(" {name}=\"{}\"", round_numbers(&v)),
                1,
            );
        }
    }
    out
}

/// A group's tag without what every group says or what changes nothing: the root carries the line caps and
/// joins, opacity 1 is the default, and so is an identity transform
fn group_tag(tag: &str) -> String {
    let mut out = rounded_tag(tag);
    for default in [
        " transform=\"translate(0 0) scale(1 1)\"",
        "stroke-opacity:1;",
        "fill-opacity:1.0000;",
        "fill-opacity:1;",
        "stroke-linecap:round;",
        "stroke-linejoin:round;",
    ] {
        out = out.replace(default, "");
    }
    out.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" \"", "\"")
        .replace("; ", ";")
}

/// The stroke colour a group's style sets
fn stroke(tag: &str) -> Option<String> {
    let style = attr(tag, "style")?;
    let start = style.find("stroke:")? + "stroke:".len();
    let len = style[start..].find(';').unwrap_or(style.len() - start);
    Some(style[start..start + len].trim().to_owned())
}

/// KiCad's invisible copy of a text made the visible text, in the colour of its strokes. `transform` is what the
/// groups around it that are not written turn it by; `stroked` whether a written group around it strokes.
fn visible_text(
    tag: &str,
    content: &str,
    colour: Option<&str>,
    transform: &str,
    stroked: bool,
) -> String {
    let mut out = rounded_tag(tag);
    for gone in [
        " opacity=\"0\"",
        " stroke-opacity=\"0\"",
        " text-anchor=\"start\"",
        " stroke=\"none\"",
        &format!(" font-size=\"{FONT_SIZE}\""),
    ] {
        out = out.replace(gone, "");
    }
    // A text of one or two characters is as wide in any face
    if content.chars().count() <= SHORT_TEXT_CHARS_MAX {
        for name in ["textLength", "lengthAdjust"] {
            if let Some(v) = attr(&out, name) {
                out = out.replace(&format!(" {name}=\"{v}\""), "");
            }
        }
    }
    let mut head = out.trim_end_matches('>').trim_end().to_owned();
    if attr(&head, "fill").is_none() {
        head.push_str(&format!(" fill=\"{}\"", colour.unwrap_or("#000000")));
    }
    if !transform.is_empty() {
        head = head.replacen("<text", &format!("<text transform=\"{transform}\""), 1);
    }
    if stroked {
        head.push_str(" stroke=\"none\"");
    }
    format!("{head}>{content}</text>")
}

/// The longest text written without its `textLength`
const SHORT_TEXT_CHARS_MAX: usize = 2;

/// Each text colour as a class of a `<style>` after the root, `fill="#1A1A1A"` becoming `class="a"`
fn colour_classes(lines: &mut Vec<String>) {
    let mut colours: Vec<String> = Vec::new();
    for line in lines.iter_mut().filter(|l| l.starts_with("<text")) {
        let Some(colour) = attr(line, "fill").map(str::to_owned) else {
            continue;
        };
        let i = colours
            .iter()
            .position(|c| *c == colour)
            .unwrap_or_else(|| {
                colours.push(colour.clone());
                colours.len() - 1
            });
        *line = line.replacen(
            &format!(" fill=\"{colour}\""),
            &format!(" class=\"{}\"", class_name(i)),
            1,
        );
    }
    if colours.is_empty() {
        return;
    }
    let rules: String = colours
        .iter()
        .enumerate()
        .map(|(i, c)| format!(".{}{{fill:{c}}}", class_name(i)))
        .collect();
    lines.insert(1, format!("<style>{rules}</style>"));
}

/// `a`, `b`, ... `z`, `aa`, `ab`, ...
fn class_name(i: usize) -> String {
    let letter = |n: usize| char::from(b'a' + u8::try_from(n % 26).expect("under 26"));
    if i < 26 {
        letter(i).to_string()
    } else {
        format!("{}{}", letter(i / 26 - 1), letter(i))
    }
}

/// A group as read: its tag, whether it is unfilled (its paths may join), the stroke colour it sets or inherits,
/// and whether it has been written. A group is written only once something other than text is drawn in it: a text
/// carries its own colour and turn.
struct Group {
    tag: String,
    unfilled: bool,
    stroke: Option<String>,
    written: bool,
}

/// Writes the groups not yet written, joining a group to its just-closed twin
fn open_groups(
    groups: &mut [Group],
    out: &mut Vec<String>,
    last_closed: &Option<String>,
    merged: &mut Merged,
) {
    for g in groups.iter_mut().filter(|g| !g.written) {
        g.written = true;
        if out.last().is_some_and(|l| l == "</g>") && last_closed.as_ref() == Some(&g.tag) {
            out.pop();
            // The group's last path takes the new strokes too
            if g.unfilled
                && let Some(m) = out.last().and_then(|l| Merged::resume(l))
            {
                out.pop();
                *merged = m;
            }
        } else {
            out.push(g.tag.clone());
        }
    }
}

/// The SVG without what draws nothing, its strokes merged and rounded, its text as text
pub fn shrink(svg: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    // The tag of the group closed last: a sibling with the same tag continues it
    let mut last_closed: Option<String> = None;
    let mut merged = Merged::default();
    let mut skip_to: Option<&str> = None;
    // Inside a group of stroked text, how many groups deep
    let mut stroked_text: usize = 0;
    // Inside a `<text>`: its tag and content
    let mut text: Option<(&str, String)> = None;
    for token in tokens(svg) {
        let tag = match token {
            Token::Text(t) => {
                if let Some((_, content)) = text.as_mut() {
                    content.push_str(t);
                }
                continue;
            }
            Token::Tag(tag) => tag,
        };
        if let Some(end) = skip_to {
            if tag.starts_with(end) {
                skip_to = None;
            }
            continue;
        }
        if stroked_text > 0 {
            if tag.starts_with("<g") && !tag.ends_with("/>") {
                stroked_text += 1;
            } else if tag.starts_with("</g") {
                stroked_text -= 1;
            }
            continue;
        }
        if let Some((open, content)) = text.take() {
            if tag.starts_with("</text") {
                merged.flush(&mut out);
                let colour = groups.last().and_then(|g| g.stroke.as_deref());
                let transform: Vec<&str> = groups
                    .iter()
                    .filter(|g| !g.written)
                    .filter_map(|g| attr(&g.tag, "transform"))
                    .collect();
                let stroked = groups.iter().any(|g| g.written && stroke(&g.tag).is_some());
                out.push(visible_text(
                    open,
                    &content,
                    colour,
                    &transform.join(" "),
                    stroked,
                ));
            } else {
                text = Some((open, content));
            }
            continue;
        }
        let closing = tag.starts_with("</");
        let bare = tag[if closing { 2 } else { 1 }..]
            .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .next()
            .unwrap_or("");
        let name = match (closing, bare) {
            (false, name) => name,
            (true, "g") => "/g",
            (true, _) => "/",
        };
        match name {
            _ if tag.starts_with("<?") || tag.starts_with("<!") => continue,
            "text" if !tag.ends_with("/>") => {
                text = Some((tag, String::new()));
                continue;
            }
            "desc" | "title" if !tag.ends_with("/>") => {
                skip_to = Some(if name == "desc" { "</desc" } else { "</title" });
                continue;
            }
            "g" if attr(tag, "class") == Some("stroked-text") => {
                stroked_text = 1;
                continue;
            }
            "g" => {
                let tag = group_tag(tag);
                let parent = groups.last();
                let fill_none =
                    attr(&tag, "style").map(|s| s.trim_start().starts_with("fill:none"));
                let unfilled = fill_none.unwrap_or(parent.is_some_and(|g| g.unfilled));
                let stroke = stroke(&tag).or_else(|| parent.and_then(|g| g.stroke.clone()));
                groups.push(Group {
                    tag,
                    unfilled,
                    stroke,
                    written: false,
                });
                continue;
            }
            "/g" => {
                if let Some(g) = groups.pop()
                    && g.written
                {
                    merged.flush(&mut out);
                    out.push("</g>".to_owned());
                    last_closed = Some(g.tag);
                }
                continue;
            }
            "svg" | "/" => {
                merged.flush(&mut out);
                out.push(if name == "svg" {
                    root(tag)
                } else {
                    tag.to_owned()
                });
                continue;
            }
            _ => {}
        }
        open_groups(&mut groups, &mut out, &last_closed, &mut merged);
        if name == "path"
            && groups.last().is_some_and(|g| g.unfilled)
            && attr(tag, "style").is_none()
            && let Some(p) = attr(tag, "d").and_then(points)
        {
            merged.add(p);
            continue;
        }
        merged.flush(&mut out);
        out.push(rounded_tag(tag));
    }
    merged.flush(&mut out);
    colour_classes(&mut out);
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    const KICAD: &str = "<?xml version=\"1.0\" standalone=\"no\"?>\n <!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \n \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\"> \n<svg\n  xmlns:svg=\"http://www.w3.org/2000/svg\"\n  xmlns=\"http://www.w3.org/2000/svg\"\n  version=\"1.1\" width=\"10.00mm\" height=\"5.00mm\" viewBox=\"1.0000 2.0000 10.0000 5.0000\">\n<title>SVG Image</title>\n  <desc>Image generated by Eeschema-SVG </desc>\n<g style=\"fill:#000000;\"\n transform=\"translate(0 0) scale(1 1)\">\n</g>\n<g style=\"fill:none; \nstroke:#966C00;\">\n<g transform=\"rotate(-90.000000 270.0000 33.3020)\">\n<text x=\"270.0000\" y=\"33.9370\" opacity=\"0\">GND</text>\n</g>\n<g class=\"stroked-text\"><desc>GND</desc>\n<path d=\"M269.3700 32.2341\nL269.3095 32.3551\n\" />\n<path d=\"M269.3095 32.3551\nL269.3095 32.5365\n\" />\n<path d=\"M 1.0000,2.0000\n3.0049,4.0000\n\" />\n</g>\n</g>\n<g style=\"fill:#FCF3F4;\">\n<path d=\"M1 1\nL2 2\n\" />\n<rect x=\"58.984000\" y=\"77.460000\" width=\"2.032000\" height=\"5.080000\" rx=\"0.000000\" />\n</g>\n</svg>\n";

    #[test]
    fn keeps_text_as_text_and_drops_the_rest() {
        let out = shrink(KICAD);
        assert_eq!(
            out,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10.00mm\" height=\"5.00mm\" viewBox=\"1.0000 2.0000 10.0000 5.0000\" stroke-linecap=\"round\" stroke-linejoin=\"round\" font-family=\"'IBM Plex Sans', 'Helvetica Neue', Arial, sans-serif\" font-size=\"1.69\">\n<style>.a{fill:#966C00}</style>\n<text transform=\"rotate(-90 270 33.3)\" x=\"270\" y=\"33.94\" class=\"a\">GND</text>\n<g style=\"fill:#FCF3F4;\">\n<path d=\"M1 1 L2 2 \" />\n<rect x=\"58.98\" y=\"77.46\" width=\"2.03\" height=\"5.08\" rx=\"0\" />\n</g>\n</svg>\n"
        );
    }

    #[test]
    fn joins_sibling_groups_of_one_style() {
        let svg = "<svg>\n<g style=\"fill:none;\n a\">\n<path d=\"M1 1\nL2 2\n\" />\n</g>\n<g style=\"fill:none; a\">\n<path d=\"M5 5\nL6 6\n\" />\n</g>\n</svg>";
        assert_eq!(
            shrink(svg),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" stroke-linecap=\"round\" stroke-linejoin=\"round\" font-family=\"'IBM Plex Sans', 'Helvetica Neue', Arial, sans-serif\" font-size=\"1.69\">\n<g style=\"fill:none;a\">\n<path d=\"M1 1l1 1M5 5l1 1\"/>\n</g>\n</svg>\n"
        );
    }

    #[test]
    fn reads_what_it_writes() {
        let d = "M269.37 32.23l-.06.13 0 .18M1 2l2 2";
        assert_eq!(
            points(d).unwrap(),
            [
                (true, (26937, 3223)),
                (false, (26931, 3236)),
                (false, (26931, 3254)),
                (true, (100, 200)),
                (false, (300, 400))
            ]
        );
        assert_eq!(short(-6), "-.06");
        assert_eq!(short(150), "1.5");
        assert_eq!(short(-200), "-2");
        assert_eq!(short(0), "0");
    }

    #[test]
    fn rounds_numbers() {
        assert_eq!(
            round_numbers("M 1.0000,-0.0010 L3.004 4.567"),
            "M 1,0 L3 4.57"
        );
    }
}
