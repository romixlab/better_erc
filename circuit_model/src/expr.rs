//! Expressions as trees, read from and written as text.
//!
//! `V(a)`, `V(a, b)` and `I(device)` are the voltage and the current of the circuit, `time` is the time. A name that is
//! not a plain word is written in double quotes. Functions keep their name; which ones an engine knows is its own matter.

use crate::id::Ref;
use crate::limits::{EXPR_DEPTH_MAX, EXPR_NODES_MAX};
use crate::number::number;
use std::fmt::{self, Write as _};

/// A value computed from parameters, voltages, currents and the time.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Number(f64),
    Parameter(String),
    /// The voltage of a node against another, or against ground.
    Volts {
        plus: Ref,
        minus: Option<Ref>,
    },
    /// The current through a device.
    Amperes(Ref),
    Time,
    Unary(Unary, Box<Expr>),
    Binary(Binary, Box<Expr>, Box<Expr>),
    /// `when ? then : otherwise`
    Choice(Box<[Expr; 3]>),
    Call(String, Vec<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unary {
    Negate,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Equal,
    NotEqual,
    And,
    Or,
}

impl Binary {
    /// Every operator with its sign and how tightly it binds. The order never changes: files store the place in it.
    pub const ALL: [(Binary, &'static str, u8); 13] = [
        (Binary::Add, "+", 5),
        (Binary::Subtract, "-", 5),
        (Binary::Multiply, "*", 6),
        (Binary::Divide, "/", 6),
        (Binary::Power, "**", 8),
        (Binary::Less, "<", 4),
        (Binary::LessOrEqual, "<=", 4),
        (Binary::Greater, ">", 4),
        (Binary::GreaterOrEqual, ">=", 4),
        (Binary::Equal, "==", 3),
        (Binary::NotEqual, "!=", 3),
        (Binary::And, "&&", 2),
        (Binary::Or, "||", 1),
    ];

    fn sign(self) -> (&'static str, u8) {
        let (_, sign, binds) = Self::ALL
            .into_iter()
            .find(|(b, ..)| *b == self)
            .expect("ALL lists every operator");
        (sign, binds)
    }
}

/// How numbers and names are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// The text form: numbers without a suffix.
    Plain,
    /// SPICE: `10k`, `1meg`, `4.7uF`, `^` as a power, and names with `#`, `.` and `:` in them.
    Spice,
}

/// Why a text is not an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExprError {
    pub message: String,
    /// The byte it was found at.
    pub at: usize,
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at column {}", self.message, self.at + 1)
    }
}

impl std::error::Error for ExprError {}

/// Whether a name is written without quotes.
pub fn is_word(name: &str) -> bool {
    let mut b = name.bytes();
    b.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !name.eq_ignore_ascii_case("time")
}

fn write_name(out: &mut String, name: &str) {
    if is_word(name) {
        out.push_str(name);
    } else {
        out.push('"');
        for c in name.chars() {
            if matches!(c, '"' | '\\') {
                out.push('\\');
            }
            out.push(c);
        }
        out.push('"');
    }
}

fn write_ref(out: &mut String, r: &Ref) {
    match r {
        Ref::Name(n) => write_name(out, n),
        Ref::Id(id) => write_name(out, &format!("#{id}")),
    }
}

const CHOICE_BINDS: u8 = 0;
const UNARY_BINDS: u8 = 7;

impl Expr {
    /// Calls `f` with this expression and every one in it.
    pub fn each(&mut self, f: &mut dyn FnMut(&mut Expr)) {
        f(self);
        match self {
            Expr::Unary(_, a) => a.each(f),
            Expr::Binary(_, a, b) => {
                a.each(f);
                b.each(f);
            }
            Expr::Choice(c) => c.iter_mut().for_each(|e| e.each(f)),
            Expr::Call(_, args) => args.iter_mut().for_each(|e| e.each(f)),
            _ => {}
        }
    }

    /// The value, where it needs nothing but numbers and the parameters that `of` knows.
    ///
    /// Knows the operators, `abs`, `min`, `max` and `sqrt`. Truth is 1 and 0, as in SPICE.
    pub fn constant(&self, of: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
        let truth = |b: bool| f64::from(u8::from(b));
        let value = match self {
            Expr::Number(n) => *n,
            Expr::Parameter(p) => of(p)?,
            Expr::Unary(Unary::Negate, a) => -a.constant(of)?,
            Expr::Unary(Unary::Not, a) => truth(a.constant(of)? == 0.0),
            Expr::Binary(op, a, b) => {
                let (a, b) = (a.constant(of)?, b.constant(of)?);
                match op {
                    Binary::Add => a + b,
                    Binary::Subtract => a - b,
                    Binary::Multiply => a * b,
                    Binary::Divide => a / b,
                    // Only whole powers: others differ in the last digit between platforms
                    Binary::Power if b.fract() == 0.0 && b.abs() <= 64.0 => {
                        let raised = (0..b.abs() as u32).fold(1.0, |r, _| r * a);
                        if b < 0.0 { 1.0 / raised } else { raised }
                    }
                    Binary::Power => return None,
                    Binary::Less => truth(a < b),
                    Binary::LessOrEqual => truth(a <= b),
                    Binary::Greater => truth(a > b),
                    Binary::GreaterOrEqual => truth(a >= b),
                    Binary::Equal => truth(a == b),
                    Binary::NotEqual => truth(a != b),
                    Binary::And => truth(a != 0.0 && b != 0.0),
                    Binary::Or => truth(a != 0.0 || b != 0.0),
                }
            }
            Expr::Choice(c) => {
                let taken = if c[0].constant(of)? != 0.0 {
                    &c[1]
                } else {
                    &c[2]
                };
                taken.constant(of)?
            }
            Expr::Call(name, args) => {
                let args: Vec<f64> = args.iter().map(|a| a.constant(of)).collect::<Option<_>>()?;
                match (name.to_ascii_lowercase().as_str(), args.as_slice()) {
                    ("abs", [a]) => a.abs(),
                    ("sqrt", [a]) => a.sqrt(),
                    ("min", [a, b]) => a.min(*b),
                    ("max", [a, b]) => a.max(*b),
                    _ => return None,
                }
            }
            Expr::Volts { .. } | Expr::Amperes(_) | Expr::Time => return None,
        };
        value.is_finite().then_some(value)
    }

    /// How many levels the tree has.
    pub fn depth(&self) -> usize {
        1 + match self {
            Expr::Unary(_, a) => a.depth(),
            Expr::Binary(_, a, b) => a.depth().max(b.depth()),
            Expr::Choice(c) => c.iter().map(Expr::depth).max().unwrap_or(0),
            Expr::Call(_, args) => args.iter().map(Expr::depth).max().unwrap_or(0),
            _ => 0,
        }
    }

    fn write(&self, out: &mut String, within: u8) {
        let binds = match self {
            Expr::Choice(_) => CHOICE_BINDS,
            Expr::Unary(..) => UNARY_BINDS,
            Expr::Binary(op, ..) => op.sign().1,
            Expr::Number(n) if n.is_sign_negative() => UNARY_BINDS,
            _ => u8::MAX,
        };
        let wrap = binds < within;
        if wrap {
            out.push('(');
        }
        match self {
            Expr::Number(n) => out.push_str(&number(*n)),
            Expr::Parameter(p) => write_name(out, p),
            Expr::Time => out.push_str("time"),
            Expr::Volts { plus, minus } => {
                out.push_str("V(");
                write_ref(out, plus);
                if let Some(m) = minus {
                    out.push_str(", ");
                    write_ref(out, m);
                }
                out.push(')');
            }
            Expr::Amperes(d) => {
                out.push_str("I(");
                write_ref(out, d);
                out.push(')');
            }
            Expr::Unary(op, a) => {
                out.push(match op {
                    Unary::Negate => '-',
                    Unary::Not => '!',
                });
                // `-2` is a number, so the negation of one keeps its brackets
                let within = if matches!(**a, Expr::Number(_)) {
                    u8::MAX
                } else {
                    UNARY_BINDS + 1
                };
                if matches!(**a, Expr::Number(n) if !n.is_sign_negative()) {
                    out.push('(');
                    a.write(out, 0);
                    out.push(')');
                } else {
                    a.write(out, within);
                }
            }
            Expr::Binary(op, a, b) => {
                let (sign, binds) = op.sign();
                a.write(
                    out,
                    if *op == Binary::Power {
                        binds + 1
                    } else {
                        binds
                    },
                );
                if *op == Binary::Power {
                    out.push_str(sign);
                } else {
                    let _ = write!(out, " {sign} ");
                }
                b.write(out, binds + 1);
            }
            Expr::Choice(c) => {
                c[0].write(out, CHOICE_BINDS + 1);
                out.push_str(" ? ");
                c[1].write(out, CHOICE_BINDS + 1);
                out.push_str(" : ");
                c[2].write(out, CHOICE_BINDS);
            }
            Expr::Call(name, args) => {
                // V( and I( are the circuit's, so a function of that name is quoted
                if name.eq_ignore_ascii_case("v") || name.eq_ignore_ascii_case("i") {
                    let _ = write!(out, "\"{name}\"");
                } else {
                    write_name(out, name);
                }
                out.push('(');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    a.write(out, 0);
                }
                out.push(')');
            }
        }
        if wrap {
            out.push(')');
        }
    }

    /// Reads an expression; the names in it stay names.
    ///
    /// # Errors
    ///
    /// A text that is no expression, one nested deeper than [`EXPR_DEPTH_MAX`] or longer than [`EXPR_NODES_MAX`].
    pub fn parse(text: &str, syntax: Syntax) -> Result<Expr, ExprError> {
        let mut p = Parser {
            text,
            at: 0,
            syntax,
            depth: 0,
            nodes: 0,
        };
        let e = p.choice()?;
        p.space();
        if p.at < text.len() {
            return p.fail("unexpected text");
        }
        if e.depth() > EXPR_DEPTH_MAX {
            return p.fail(format!("nested deeper than {EXPR_DEPTH_MAX} levels"));
        }
        Ok(e)
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        self.write(&mut out, 0);
        f.write_str(&out)
    }
}

/// A number as SPICE writes it, with what is left after its suffix and unit: `4.7uF`, `1meg`, `10k`.
pub fn spice_number(text: &str) -> Option<(f64, &str)> {
    let digits = number_len(text)?;
    let (head, rest) = text.split_at(digits);
    let value: f64 = head.parse().ok()?;
    let letters = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let (suffix, rest) = rest.split_at(letters);
    let lower = suffix.to_ascii_lowercase();
    // The exponent goes into the decimal text, so 4.7u is exactly 4.7e-6
    let power = match lower.as_bytes() {
        [b'm', b'e', b'g', ..] => 6,
        [b'm', b'i', b'l', ..] => return Some((value * 25.4e-6, rest)),
        [b't', ..] => 12,
        [b'g', ..] => 9,
        [b'k', ..] => 3,
        [b'm', ..] => -3,
        [b'u', ..] => -6,
        [b'n', ..] => -9,
        [b'p', ..] => -12,
        [b'f', ..] => -15,
        [b'a', ..] => -18,
        _ => 0,
    };
    let value = if power == 0 {
        value
    } else if let Some((mantissa, e)) = head.split_once(['e', 'E']) {
        let e: i32 = e.parse().ok()?;
        format!("{mantissa}e{}", e.checked_add(power)?)
            .parse()
            .ok()?
    } else {
        format!("{head}e{power}").parse().ok()?
    };
    value.is_finite().then_some((value, rest))
}

/// Bytes of the number at the start of `text`, without a sign.
fn number_len(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let digits = |from: usize| {
        b.iter()
            .skip(from)
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    let whole = digits(0);
    let mut n = whole;
    let mut fraction = 0;
    if b.get(n) == Some(&b'.') {
        fraction = digits(n + 1);
        n += 1 + fraction;
    }
    if whole + fraction == 0 {
        return None;
    }
    if matches!(b.get(n), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(b.get(n + 1), Some(b'+' | b'-')));
        let e = digits(n + 1 + sign);
        if e > 0 {
            n += 1 + sign + e;
        }
    }
    Some(n)
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    syntax: Syntax,
    depth: usize,
    nodes: usize,
}

type Parsed<T> = Result<T, ExprError>;

impl<'a> Parser<'a> {
    fn fail<T>(&self, message: impl Into<String>) -> Parsed<T> {
        Err(ExprError {
            message: message.into(),
            at: self.at,
        })
    }

    fn rest(&self) -> &'a str {
        self.text.get(self.at..).unwrap_or("")
    }

    fn space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start().len();
    }

    fn eat(&mut self, sign: &str) -> bool {
        self.space();
        let found = self.rest().starts_with(sign);
        if found {
            self.at += sign.len();
        }
        found
    }

    fn expect(&mut self, sign: &str) -> Parsed<()> {
        if self.eat(sign) {
            Ok(())
        } else {
            self.fail(format!("expected `{sign}`"))
        }
    }

    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        self.nodes += 1;
        // Brackets nest the reader deeper than the tree, whose own depth is checked at the end
        if self.depth >= 4 * EXPR_DEPTH_MAX {
            return self.fail(format!("nested deeper than {EXPR_DEPTH_MAX} levels"));
        }
        if self.nodes > EXPR_NODES_MAX {
            return self.fail(format!("more than {EXPR_NODES_MAX} operations"));
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    fn choice(&mut self) -> Parsed<Expr> {
        self.deeper(|p| {
            let when = p.binary(1)?;
            if !p.eat("?") {
                return Ok(when);
            }
            let then = p.choice()?;
            p.expect(":")?;
            let otherwise = p.choice()?;
            Ok(Expr::Choice(Box::new([when, then, otherwise])))
        })
    }

    fn operator(&mut self, least: u8) -> Option<(Binary, u8)> {
        self.space();
        let rest = self.rest();
        let two = |b: &(Binary, &str, u8)| b.1.len() == 2;
        let found = Binary::ALL
            .into_iter()
            .filter(two)
            .chain(Binary::ALL.into_iter().filter(|b| !two(b)))
            .find(|(_, sign, _)| rest.starts_with(sign));
        let (op, len, binds) = match found {
            Some((op, sign, binds)) => (op, sign.len(), binds),
            None if self.syntax == Syntax::Spice && rest.starts_with('^') => (Binary::Power, 1, 8),
            None => return None,
        };
        (binds >= least).then(|| {
            self.at += len;
            (op, binds)
        })
    }

    fn binary(&mut self, least: u8) -> Parsed<Expr> {
        let mut left = self.unary()?;
        let mut levels = 0;
        while let Some((op, binds)) = self.operator(least) {
            levels += 1;
            if levels > EXPR_DEPTH_MAX {
                return self.fail(format!("nested deeper than {EXPR_DEPTH_MAX} levels"));
            }
            let right = self.deeper(|p| p.binary(binds + 1))?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Parsed<Expr> {
        self.space();
        let op = match self.rest().bytes().next() {
            Some(b'-') => Unary::Negate,
            Some(b'!') => Unary::Not,
            Some(b'+') => {
                self.at += 1;
                return self.deeper(Self::unary);
            }
            _ => return self.atom(),
        };
        self.at += 1;
        // -2 is a number; -2**2 is not
        if op == Unary::Negate
            && let Some(n) = self.number()?
        {
            if self.rest().trim_start().starts_with("**")
                || (self.syntax == Syntax::Spice && self.rest().trim_start().starts_with('^'))
            {
                let power = self.operator(8).map(|(op, _)| op).unwrap_or(Binary::Power);
                let right = self.deeper(|p| p.binary(9))?;
                let raised = Expr::Binary(power, Box::new(Expr::Number(n)), Box::new(right));
                return Ok(Expr::Unary(Unary::Negate, Box::new(raised)));
            }
            return Ok(Expr::Number(-n));
        }
        let of = self.deeper(|p| p.binary(UNARY_BINDS + 1))?;
        Ok(Expr::Unary(op, Box::new(of)))
    }

    fn number(&mut self) -> Parsed<Option<f64>> {
        let rest = self.rest();
        let Some(len) = number_len(rest) else {
            return Ok(None);
        };
        let (value, left) = match self.syntax {
            Syntax::Spice => match spice_number(rest) {
                Some(v) => v,
                None => return self.fail("a number out of range"),
            },
            Syntax::Plain => match rest
                .get(..len)
                .and_then(|t| t.parse::<f64>().ok())
                .filter(|v| v.is_finite())
            {
                Some(v) => (v, rest.get(len..).unwrap_or("")),
                None => return self.fail("a number out of range"),
            },
        };
        self.at += rest.len() - left.len();
        Ok(Some(value))
    }

    /// A name: in quotes, or as long as its characters allow.
    fn name(&mut self, in_call: bool) -> Parsed<Option<String>> {
        self.space();
        let rest = self.rest();
        if rest.starts_with('"') {
            let mut name = String::new();
            let mut chars = rest.char_indices().skip(1);
            while let Some((i, c)) = chars.next() {
                match c {
                    '"' => {
                        self.at += i + 1;
                        return Ok(Some(name));
                    }
                    '\\' => name.extend(chars.next().map(|(_, c)| c)),
                    c => name.push(c),
                }
            }
            return self.fail("a name without its closing quote");
        }
        let spice = self.syntax == Syntax::Spice;
        let of_node =
            |c: char| spice && in_call && !c.is_whitespace() && !matches!(c, ',' | '(' | ')' | '"');
        let len: usize = rest
            .chars()
            .enumerate()
            .take_while(|(i, c)| {
                of_node(*c)
                    || *c == '_'
                    || c.is_ascii_alphabetic()
                    || (*i > 0 && c.is_ascii_digit())
                    || (spice && *i > 0 && matches!(c, '.' | '#' | '@'))
            })
            .map(|(_, c)| c.len_utf8())
            .sum();
        self.at += len;
        Ok(rest.get(..len).filter(|n| !n.is_empty()).map(str::to_owned))
    }

    fn named(&mut self, what: &str) -> Parsed<Ref> {
        match self.name(true)? {
            Some(n) => Ok(Ref::Name(n)),
            None => self.fail(format!("expected {what}")),
        }
    }

    fn atom(&mut self) -> Parsed<Expr> {
        if let Some(n) = self.number()? {
            return Ok(Expr::Number(n));
        }
        if self.eat("(") {
            let e = self.choice()?;
            self.expect(")")?;
            return Ok(e);
        }
        if self.syntax == Syntax::Spice && self.eat("{") {
            let e = self.choice()?;
            self.expect("}")?;
            return Ok(e);
        }
        let quoted = self.rest().starts_with('"');
        let Some(name) = self.name(false)? else {
            return self.fail("expected a value");
        };
        if !self.eat("(") {
            return Ok(if !quoted && name.eq_ignore_ascii_case("time") {
                Expr::Time
            } else {
                Expr::Parameter(name)
            });
        }
        if !quoted && name.eq_ignore_ascii_case("v") {
            let plus = self.named("a node")?;
            let minus = if self.eat(",") {
                Some(self.named("a node")?)
            } else {
                None
            };
            self.expect(")")?;
            return Ok(Expr::Volts { plus, minus });
        }
        if !quoted && name.eq_ignore_ascii_case("i") {
            let d = self.named("a device")?;
            self.expect(")")?;
            return Ok(Expr::Amperes(d));
        }
        let mut args = Vec::new();
        if !self.eat(")") {
            loop {
                args.push(self.choice()?);
                if !self.eat(",") {
                    break;
                }
            }
            self.expect(")")?;
        }
        Ok(Expr::Call(name, args))
    }
}
