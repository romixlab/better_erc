//! KiCad's markup in a text: `~{RESET}` with a bar over it, `_{sub}` and `^{super}`.

/// How a piece of a text is drawn
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpanStyle {
    #[default]
    Plain,
    /// `~{}`: with a bar over it
    Bar,
    /// `_{}`: small and low
    Sub,
    /// `^{}`: small and high
    Super,
}

/// A piece of a text in one style
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub style: SpanStyle,
}

/// The pieces of a text in their order, the markers left out. Markup in markup has the style of the outer one; one
/// that is not closed reaches to the end.
pub fn spans(markup: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut push = |c: char, style: SpanStyle| match out.last_mut() {
        Some(last) if last.style == style => last.text.push(c),
        _ => out.push(Span {
            text: c.to_string(),
            style,
        }),
    };
    let mut chars = markup.chars().peekable();
    // The style of the outermost marker, and the braces open in it
    let mut open: Option<(SpanStyle, usize)> = None;
    while let Some(c) = chars.next() {
        let marks = match c {
            '~' => Some(SpanStyle::Bar),
            '_' => Some(SpanStyle::Sub),
            '^' => Some(SpanStyle::Super),
            _ => None,
        };
        if let Some(style) = marks.filter(|_| chars.peek() == Some(&'{')) {
            chars.next();
            open = match open {
                Some((outer, depth)) => Some((outer, depth + 1)),
                None => Some((style, 1)),
            };
            continue;
        }
        if let Some((style, depth)) = open.filter(|_| c == '}') {
            open = (depth > 1).then(|| (style, depth - 1));
            continue;
        }
        push(c, open.map_or(SpanStyle::Plain, |(style, _)| style));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_split_at_its_markup() {
        let split = |text: &str| -> Vec<(String, SpanStyle)> {
            let spans = spans(text).into_iter();
            spans.map(|s| (s.text, s.style)).collect()
        };
        let span = |text: &str, style| (text.to_owned(), style);
        assert_eq!(
            split("n~{RESET}/V_{DD}^{2}"),
            [
                span("n", SpanStyle::Plain),
                span("RESET", SpanStyle::Bar),
                span("/V", SpanStyle::Plain),
                span("DD", SpanStyle::Sub),
                span("2", SpanStyle::Super),
            ]
        );
        assert_eq!(split("~{A_{1}B}c")[0], span("A1B", SpanStyle::Bar));
        assert_eq!(split("~{open"), [span("open", SpanStyle::Bar)]);
        assert_eq!(split("~ _x {y}"), [span("~ _x {y}", SpanStyle::Plain)]);
    }
}
