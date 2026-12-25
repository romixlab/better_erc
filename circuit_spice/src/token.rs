//! Words, values and `name=value` pairs of a line.

use circuit_model::Expr;
use circuit_model::expr::Syntax;

/// A word, or an expression in braces or quotes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Token {
    Word(String),
    Expression(String),
    Equals,
}

/// The words of a line. Brackets and commas only part words, as in SPICE itself.
pub(crate) fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut chars = text.chars();
    let end = |word: &mut String, out: &mut Vec<Token>| {
        if !word.is_empty() {
            out.push(Token::Word(std::mem::take(word)));
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '=' => {
                end(&mut word, &mut out);
                out.push(Token::Equals);
            }
            '{' | '\'' | '"' => {
                end(&mut word, &mut out);
                let mut depth = 1usize;
                let inside = chars.by_ref().take_while(|n| {
                    match (c, n) {
                        ('{', '{') => depth += 1,
                        ('{', '}') => depth -= 1,
                        (q, n) if q != '{' && q == *n => depth = 0,
                        _ => {}
                    }
                    depth > 0
                });
                out.push(Token::Expression(inside.collect()));
            }
            c if c.is_whitespace() || matches!(c, '(' | ')' | ',') => end(&mut word, &mut out),
            c => word.push(c),
        }
    }
    end(&mut word, &mut out);
    out
}

/// The words of a line and its `name=value` pairs.
#[derive(Clone, Debug, Default)]
pub(crate) struct Words {
    pub plain: Vec<Token>,
    pub pairs: Vec<(String, Token)>,
    /// Pairs whose name was there before: the first one counts.
    pub again: Vec<String>,
}

impl Words {
    pub(crate) fn of(text: &str) -> Words {
        let mut out = Words::default();
        let mut tokens = tokens(text).into_iter().peekable();
        while let Some(t) = tokens.next() {
            if t == Token::Equals {
                continue;
            }
            let named = tokens.peek() == Some(&Token::Equals);
            match t {
                Token::Word(name) if named => {
                    tokens.next();
                    if let Some(value) = tokens.next_if(|t| *t != Token::Equals) {
                        if out.pairs.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                            out.again.push(name);
                        } else {
                            out.pairs.push((name, value));
                        }
                    }
                }
                Token::Word(w) if w.eq_ignore_ascii_case("params:") => {}
                t => out.plain.push(t),
            }
        }
        out
    }

    /// Takes the pair of a name.
    pub(crate) fn pair(&mut self, name: &str) -> Option<Token> {
        let at = self
            .pairs
            .iter()
            .position(|(n, _)| n.eq_ignore_ascii_case(name))?;
        Some(self.pairs.remove(at).1)
    }

    /// Takes the next plain word.
    pub(crate) fn next(&mut self) -> Option<Token> {
        (!self.plain.is_empty()).then(|| self.plain.remove(0))
    }

    /// Takes the next plain word if it is a name.
    pub(crate) fn name(&mut self) -> Option<String> {
        match self.next()? {
            Token::Word(w) => Some(w),
            _ => None,
        }
    }
}

impl Token {
    pub(crate) fn text(&self) -> &str {
        match self {
            Token::Word(w) | Token::Expression(w) => w,
            Token::Equals => "=",
        }
    }

    pub(crate) fn value(&self) -> Result<Expr, String> {
        expression(self.text())
    }

    pub(crate) fn is(&self, word: &str) -> bool {
        matches!(self, Token::Word(w) if w.eq_ignore_ascii_case(word))
    }
}

/// An expression in SPICE's syntax, or why it is none.
pub(crate) fn expression(text: &str) -> Result<Expr, String> {
    Expr::parse(text, Syntax::Spice).map_err(|e| format!("{text:?} is no value: {e}"))
}
