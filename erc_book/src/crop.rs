//! A KiCad schematic SVG cropped to what it draws: kicad-cli exports the whole page, so a small test circuit sits
//! in a corner of an A4 sheet. KiCad writes every stroke as a `<path>` of absolute `M` and `L` commands, plus
//! `<rect>` and `<circle>`, all in millimetres on the page; the box around those is the drawing.

/// Millimetres of paper kept around the drawing
const MARGIN_MM: f64 = 4.0;

/// The box around everything drawn, in the page's millimetres: (min x, min y, max x, max y)
type Bounds = (f64, f64, f64, f64);

fn grow(b: Option<Bounds>, x: f64, y: f64) -> Option<Bounds> {
    Some(match b {
        None => (x, y, x, y),
        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
    })
}

/// The value of `name="..."` in one element's text
fn attr(element: &str, name: &str) -> Option<f64> {
    let key = format!(" {name}=\"");
    let start = element.find(&key)? + key.len();
    let end = element[start..].find('"')? + start;
    element[start..end].trim().parse().ok()
}

/// The box around every point of the drawing; `None` for an empty page
fn bounds(svg: &str) -> Option<Bounds> {
    let mut b = None;
    for chunk in svg.split('<').skip(1) {
        let element = chunk.split('>').next().unwrap_or("");
        if let Some(d) = element
            .strip_prefix("path")
            .and_then(|e| e.split(" d=\"").nth(1))
        {
            let d = d.split('"').next().unwrap_or("");
            let numbers: Vec<f64> = d
                .split(|c: char| c.is_ascii_alphabetic() || c.is_whitespace() || c == ',')
                .filter_map(|t| t.parse().ok())
                .collect();
            for p in numbers.as_chunks::<2>().0 {
                b = grow(b, p[0], p[1]);
            }
        } else if element.starts_with("rect ") {
            if let (Some(x), Some(y), Some(w), Some(h)) = (
                attr(element, "x"),
                attr(element, "y"),
                attr(element, "width"),
                attr(element, "height"),
            ) {
                b = grow(grow(b, x, y), x + w, y + h);
            }
        } else if element.starts_with("circle ")
            && let (Some(x), Some(y), Some(r)) =
                (attr(element, "cx"), attr(element, "cy"), attr(element, "r"))
        {
            b = grow(grow(b, x - r, y - r), x + r, y + r);
        }
    }
    b
}

/// The SVG with its root's `width`, `height` and `viewBox` set to the drawing and a margin; unchanged when it
/// draws nothing or has no root element
pub fn crop(svg: &str) -> String {
    let Some((x0, y0, x1, y1)) = bounds(svg) else {
        return svg.to_owned();
    };
    let Some(root) = svg.find("<svg") else {
        return svg.to_owned();
    };
    let Some(root_end) = svg[root..].find('>').map(|i| i + root) else {
        return svg.to_owned();
    };
    let (x, y) = (x0 - MARGIN_MM, y0 - MARGIN_MM);
    let (w, h) = (x1 - x0 + 2.0 * MARGIN_MM, y1 - y0 + 2.0 * MARGIN_MM);
    let mut head = svg[root..root_end].to_owned();
    for name in ["width", "height", "viewBox"] {
        let key = format!("{name}=\"");
        let Some(start) = head
            .match_indices(&key)
            .map(|(i, _)| i)
            .find(|&i| head[..i].ends_with(char::is_whitespace))
        else {
            continue;
        };
        if let Some(len) = head[start + key.len()..].find('"') {
            head.replace_range(start..start + key.len() + len + 1, "");
        }
    }
    let head = head.trim_end();
    format!(
        "{}{head} width=\"{w:.2}mm\" height=\"{h:.2}mm\" viewBox=\"{x:.4} {y:.4} {w:.4} {h:.4}\"{}",
        &svg[..root],
        &svg[root_end..]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_to_paths_rects_and_circles() {
        let svg = "<?xml version=\"1.0\"?>\n<svg\n  xmlns=\"http://www.w3.org/2000/svg\"\n  width=\"297mm\" height=\"210mm\" viewBox=\"0 0 297 210\">\n<path d=\"M100.0 50.0\nL120.0 60.0\n\" />\n<rect x=\"90\" y=\"55\" width=\"5\" height=\"5\" />\n<circle cx=\"130\" cy=\"58\" r=\"2\" />\n</svg>\n";
        let out = crop(svg);
        assert!(
            out.contains("viewBox=\"86.0000 46.0000 50.0000 18.0000\""),
            "{out}"
        );
        assert!(
            out.contains("width=\"50.00mm\" height=\"18.00mm\""),
            "{out}"
        );
        assert!(!out.contains("297"), "{out}");
        assert!(out.contains("<path d=\"M100.0 50.0"), "{out}");
    }

    #[test]
    fn leaves_an_empty_page_alone() {
        let svg = "<svg width=\"297mm\" viewBox=\"0 0 297 210\"></svg>";
        assert_eq!(crop(svg), svg);
    }
}
