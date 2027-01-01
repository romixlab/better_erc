//! kicad-cli's SVG read into what it draws: strokes, fills, circles and text, in paint order, every length in
//! hundredths of a millimetre. KiCad's stroke-font groups, its descriptions and the empty groups draw nothing a
//! reader needs and are not read.

use super::{Item, Look, Paint, Point, Shape, ShrinkError, Text, Turn};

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
pub(super) fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("{name}=\"");
    let start = tag
        .match_indices(&key)
        .map(|(i, _)| i)
        .find(|&i| tag[..i].ends_with(char::is_whitespace))?
        + key.len();
    let len = tag[start..].find('"')?;
    Some(&tag[start..start + len])
}

/// A number of millimetres in hundredths, rounded
pub(super) fn hundredths(mm: &str) -> Result<i64, ShrinkError> {
    let n: f64 = mm
        .trim()
        .parse()
        .map_err(|_| ShrinkError::Number(mm.to_owned()))?;
    if !n.is_finite() || n.abs() > LENGTH_MM_MAX {
        return Err(ShrinkError::Number(mm.to_owned()));
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "bounded by LENGTH_MM_MAX above"
    )]
    Ok((n * 100.0).round() as i64)
}

/// The longest length read: far beyond any sheet
const LENGTH_MM_MAX: f64 = 1.0e6;

fn hundredths_attr(tag: &str, name: &'static str) -> Result<i64, ShrinkError> {
    hundredths(attr(tag, name).ok_or_else(|| ShrinkError::Missing(name, tag.to_owned()))?)
}

/// The commands and numbers of a path's `d`: `M1.5,-2 L3 4` is `M`, `1.5`, `-2`, `L`, `3`, `4`
fn words(d: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in d.char_indices() {
        let in_number = c.is_ascii_digit() || c == '.' || (c == '-' && start.is_none());
        if in_number && (c != '-') {
            start.get_or_insert(i);
            continue;
        }
        if let Some(s) = start.take() {
            out.push(&d[s..i]);
        }
        if c == '-' {
            start = Some(i);
        } else if c.is_ascii_alphabetic() {
            out.push(&d[i..i + c.len_utf8()]);
        }
    }
    if let Some(s) = start {
        out.push(&d[s..]);
    }
    out
}

/// An arc of a path as SVG writes it: from the last point to `to` on a circle of radius `r`
struct Arc {
    from: Point,
    to: Point,
    r: i64,
    /// The longer of the two ways round
    large: bool,
    /// Clockwise, as the y axis points down
    sweep: bool,
}

impl Arc {
    /// How far a stroke may be from the arc, in hundredths of a millimetre
    const OFF_MAX: f64 = 1.0;

    /// The ends of the short strokes that stand for the arc, its start left out
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "lengths within LENGTH_MM_MAX, and at most 360 strokes"
    )]
    fn strokes(&self) -> Vec<Point> {
        use std::f64::consts::TAU;
        let (ax, ay) = (self.from.0 as f64, self.from.1 as f64);
        let (bx, by) = (self.to.0 as f64, self.to.1 as f64);
        let (dx, dy) = (bx - ax, by - ay);
        let chord = dx.hypot(dy);
        if chord == 0.0 || self.r == 0 {
            return vec![self.to];
        }
        // A radius that rounding left too short for the ends is half the chord
        let r = (self.r.unsigned_abs() as f64).max(chord / 2.0);
        let off = (r * r - chord * chord / 4.0).max(0.0).sqrt();
        let side = if self.large == self.sweep { -1.0 } else { 1.0 };
        let cx = (ax + bx) / 2.0 - side * off * dy / chord;
        let cy = (ay + by) / 2.0 + side * off * dx / chord;
        let start = (ay - cy).atan2(ax - cx);
        let turn = ((by - cy).atan2(bx - cx) - start).rem_euclid(TAU);
        let turn = if self.sweep { turn } else { turn - TAU };
        let step = 2.0 * (1.0 - (Self::OFF_MAX / r).min(1.0)).acos();
        let count = (turn.abs() / step).ceil().clamp(1.0, 360.0);
        let mut out: Vec<Point> = (1..count as u32)
            .map(|i| {
                let at = start + turn * f64::from(i) / count;
                (
                    (cx + r * at.cos()).round() as i64,
                    (cy + r * at.sin()).round() as i64,
                )
            })
            .collect();
        out.push(self.to);
        out
    }
}

/// The runs of an absolute `d` of `M`, `L`, `A` and `Z`, and whether it closes. An arc becomes short strokes.
fn runs(d: &str) -> Result<(Vec<Vec<Point>>, bool), ShrinkError> {
    let mut runs: Vec<Vec<Point>> = Vec::new();
    let mut closed = false;
    let mut moving = true;
    let mut words = words(d).into_iter();
    while let Some(w) = words.next() {
        match w {
            "M" => moving = true,
            "L" => {}
            "A" => {
                let unknown = || ShrinkError::Path(d.to_owned());
                let mut next = || words.next().ok_or_else(unknown);
                let (r, r_y, _turn) = (hundredths(next()?)?, hundredths(next()?)?, next()?);
                let (large, sweep) = (next()? == "1", next()? == "1");
                let to = (hundredths(next()?)?, hundredths(next()?)?);
                let run = runs.last_mut().filter(|_| !moving && r == r_y);
                let run = run.ok_or_else(unknown)?;
                let from = *run.last().ok_or_else(unknown)?;
                let arc = Arc {
                    from,
                    to,
                    r,
                    large,
                    sweep,
                };
                run.extend(arc.strokes());
            }
            "Z" | "z" => closed = true,
            w if w.starts_with(|c: char| c.is_ascii_alphabetic()) => {
                return Err(ShrinkError::Path(d.to_owned()));
            }
            x => {
                let y = words
                    .next()
                    .ok_or_else(|| ShrinkError::Path(d.to_owned()))?;
                let at = (hundredths(x)?, hundredths(y)?);
                match runs.last_mut() {
                    Some(run) if !moving => run.push(at),
                    _ => runs.push(vec![at]),
                }
                moving = false;
            }
        }
    }
    Ok((runs, closed))
}

/// A style as a paint in hundredths: the line caps and joins the root sets and opacity 1 go, widths and dashes
/// scale to the hundredths, a property set twice keeps its place and its later value
pub(super) fn paint(style: &str) -> Result<Paint, ShrinkError> {
    let mut props: Vec<(&str, String)> = Vec::new();
    for prop in style.split(';') {
        let Some((key, value)) = prop.split_once(':') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let value = match key {
            "stroke-linecap" | "stroke-linejoin" => continue,
            "stroke-opacity" | "fill-opacity" if value.parse() == Ok(1.0) => continue,
            "stroke-width" | "stroke-dasharray" => value
                .split(',')
                .map(|v| hundredths(&format!("{v}e2")).map(|h| super::write::short(h, 2)))
                .collect::<Result<Vec<_>, _>>()?
                .join(","),
            _ => value.to_owned(),
        };
        match props.iter_mut().find(|(k, _)| *k == key) {
            Some(p) => p.1 = value,
            None => props.push((key, value)),
        }
    }
    Ok(Paint(
        props
            .iter()
            .map(|(k, v)| format!("{k}:{v}"))
            .collect::<Vec<_>>()
            .join(";"),
    ))
}

/// The value of one property of a style
fn property<'a>(style: &'a str, name: &str) -> Option<&'a str> {
    style.split(';').find_map(|p| {
        let (k, v) = p.split_once(':')?;
        (k.trim() == name).then(|| v.trim())
    })
}

/// A group as read: its style and the turn it gives what it holds
struct Group<'a> {
    style: Option<&'a str>,
    turn: Option<Turn>,
}

/// `rotate(a cx cy)` as quarter turns about a centre
fn turn(transform: &str) -> Result<Option<Turn>, ShrinkError> {
    let Some(args) = transform
        .trim()
        .strip_prefix("rotate(")
        .and_then(|t| t.strip_suffix(')'))
    else {
        return Ok(None);
    };
    let unsupported = || ShrinkError::Transform(transform.to_owned());
    let mut args = args.split([' ', ',']).filter(|a| !a.is_empty());
    let degrees: f64 = args
        .next()
        .and_then(|a| a.parse().ok())
        .ok_or_else(unsupported)?;
    let quarters = degrees / 90.0;
    if quarters.fract() != 0.0 || quarters.abs() > 4.0 {
        return Err(unsupported());
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number of quarters within 4"
    )]
    let quarters = (quarters as i64).rem_euclid(4);
    let centre = (
        hundredths(args.next().ok_or_else(unsupported)?)?,
        hundredths(args.next().ok_or_else(unsupported)?)?,
    );
    Ok((quarters != 0).then_some(Turn { quarters, centre }))
}

/// What a `<text>` of KiCad's invisible copies draws: it stands for the stroke-font text beside it, in the stroke
/// colour of its group
fn text(tag: &str, content: &str, groups: &[Group<'_>]) -> Result<Item, ShrinkError> {
    let fill = groups
        .iter()
        .rev()
        .find_map(|g| g.style.and_then(|s| property(s, "stroke")))
        .unwrap_or("#000000");
    let anchor = attr(tag, "text-anchor").filter(|a| *a != "start");
    let size = attr(tag, "font-size").map_or(Ok(0), hundredths)?;
    Ok(Item::Text(Text {
        look: Look {
            fill: fill.to_owned(),
            anchor: anchor.map(str::to_owned),
            size,
        },
        at: (hundredths_attr(tag, "x")?, hundredths_attr(tag, "y")?),
        turn: groups.iter().rev().find_map(|g| g.turn),
        content: content.to_owned(),
        length: attr(tag, "textLength").map(hundredths).transpose()?,
    }))
}

/// The paint of a shape: its own style, else its group's
fn shape_paint(tag: &str, groups: &[Group<'_>]) -> Result<Paint, ShrinkError> {
    let style = attr(tag, "style")
        .or_else(|| groups.iter().rev().find_map(|g| g.style))
        .unwrap_or("");
    paint(style)
}

/// A shape element: `<path>`, `<rect>` or `<circle>`
fn shape(name: &str, tag: &str) -> Result<Option<Shape>, ShrinkError> {
    Ok(Some(match name {
        "path" => {
            let d = attr(tag, "d").ok_or_else(|| ShrinkError::Missing("d", tag.to_owned()))?;
            let (runs, closed) = runs(d)?;
            Shape::Lines { runs, closed }
        }
        "rect" => {
            let (x, y) = (hundredths_attr(tag, "x")?, hundredths_attr(tag, "y")?);
            let (w, h) = (
                hundredths_attr(tag, "width")?,
                hundredths_attr(tag, "height")?,
            );
            Shape::Lines {
                runs: vec![vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]],
                closed: true,
            }
        }
        "circle" => Shape::Circle {
            centre: (hundredths_attr(tag, "cx")?, hundredths_attr(tag, "cy")?),
            r: hundredths_attr(tag, "r")?,
        },
        _ => return Ok(None),
    }))
}

/// The tag's element name: `g` of `<g ...>`, `/g` of `</g>`
fn name(tag: &str) -> &str {
    let closing = tag.starts_with("</");
    let bare = tag[if closing { 1 } else { 0 } + 1..]
        .split(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .next()
        .unwrap_or("");
    if closing {
        &tag[1..2 + bare.len()]
    } else {
        bare
    }
}

/// The root tag and the drawn items, in paint order
pub(super) fn parse(svg: &str) -> Result<(Option<&str>, Vec<Item>), ShrinkError> {
    let mut root = None;
    let mut items = Vec::new();
    let mut groups: Vec<Group<'_>> = Vec::new();
    // Inside a part not read (KiCad's stroke font, a description): the groups opened in it and the tag that ends it
    let mut skip: Option<(usize, &str)> = None;
    let mut open_text: Option<(&str, String)> = None;
    for token in tokens(svg) {
        let tag = match token {
            Token::Text(t) => {
                if let Some((_, content)) = open_text.as_mut() {
                    content.push_str(t);
                }
                continue;
            }
            Token::Tag(tag) => tag,
        };
        let name = name(tag);
        let single = tag.ends_with("/>");
        if let Some((depth, end)) = skip.as_mut() {
            if name == *end && *depth == 0 {
                skip = None;
            } else if name == "g" && !single {
                *depth += 1;
            } else if name == "/g" {
                *depth = depth.saturating_sub(1);
            }
            continue;
        }
        if let Some((open, content)) = open_text.take() {
            if name == "/text" {
                items.push(text(open, &content, &groups)?);
            } else {
                open_text = Some((open, content));
            }
            continue;
        }
        match name {
            "svg" => root = Some(tag),
            "text" if !single => open_text = Some((tag, String::new())),
            "desc" | "title" if !single => {
                skip = Some((0, if name == "desc" { "/desc" } else { "/title" }))
            }
            "g" if attr(tag, "class") == Some("stroked-text") => skip = Some((0, "/g")),
            "g" if !single => groups.push(Group {
                style: attr(tag, "style"),
                turn: attr(tag, "transform").map(turn).transpose()?.flatten(),
            }),
            "/g" => {
                groups.pop();
            }
            _ => {
                if let Some(shape) = shape(name, tag)? {
                    items.push(Item::Shape {
                        paint: shape_paint(tag, &groups)?,
                        shape,
                    });
                }
            }
        }
    }
    Ok((root, items))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_kicad_paths() {
        assert_eq!(
            runs("M269.3700 32.2341\nL269.3095 32.3551\n").unwrap(),
            (vec![vec![(26937, 3223), (26931, 3236)]], false)
        );
        assert_eq!(
            runs("M 1.0000,2.0000\n3.0049,-4.0000\nZ").unwrap(),
            (vec![vec![(100, 200), (300, -400)]], true)
        );
        assert!(runs("M1 1 C2 2").is_err());
    }

    #[test]
    fn arcs_are_short_strokes() {
        // The half turns of an inductor, both ways round, and three quarters of a circle
        for (d, middle) in [
            ("M120 48.74 A0.64 0.64 0.0 0 0 120 47.46", (12064, 4810)),
            ("M120 48.74 A0.64 0.64 0.0 0 1 120 47.46", (11936, 4810)),
            ("M10 0 A10 10 0 1 1 0 -10", (-707, 707)),
        ] {
            let (runs, closed) = runs(d).unwrap();
            let [run] = runs.as_slice() else {
                panic!("one run: {runs:?}");
            };
            assert!(!closed && run.len() > 4, "{run:?}");
            let near = |p: &Point| (p.0 - middle.0).abs() <= 130 && (p.1 - middle.1).abs() <= 130;
            assert!(run.iter().any(near), "{d}: {run:?}");
        }
        let (half, _) = runs("M120 48.74 A0.64 0.64 0.0 0 0 120 47.46").unwrap();
        for (x, y) in &half[0] {
            let r = f64::hypot((x - 12000) as f64, (y - 4810) as f64);
            assert!((r - 64.0).abs() < 1.5, "{half:?}");
            assert!(*x >= 12000, "the right half: {half:?}");
        }
        assert_eq!(half[0].last(), Some(&(12000, 4746)));
        assert!(runs("M1 1 A2 3 0 0 0 4 4").is_err());
    }

    #[test]
    fn reads_quarter_turns() {
        let t = turn("rotate(-90.000000 270.0000 33.3020)")
            .unwrap()
            .unwrap();
        assert_eq!((t.quarters, t.centre), (3, (27000, 3330)));
        assert!(turn("rotate(0 1 2)").unwrap().is_none());
        assert!(turn("rotate(45 1 2)").is_err());
        assert!(turn("translate(0 0) scale(1 1)").unwrap().is_none());
    }

    #[test]
    fn scales_paint_to_hundredths() {
        assert_eq!(
            paint("fill:none; \nstroke:#966C00; stroke-width:0.1524; stroke-opacity:1; \nstroke-linecap:round; stroke-linejoin:round;stroke-dasharray:1.6764,0.6096;fill:none").unwrap().0,
            "fill:none;stroke:#966C00;stroke-width:15.24;stroke-dasharray:167.64,60.96"
        );
    }
}
