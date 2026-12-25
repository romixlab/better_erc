//! Controlled sources beyond a gain: `POLY`, `TABLE` and `LAPLACE`.

use crate::element::{Reader, Res};
use crate::function::within_limits;
use crate::limits::POLY_INPUTS_MAX;
use crate::token::Token;
use circuit_model::limits::EXPR_NODES_MAX;
use circuit_model::*;

/// Terms up to here are added one after the other, more of them in halves: a sum nests one level for each.
const PLAIN_TERMS_MAX: usize = 32;

fn binary(op: Binary, a: Expr, b: Expr) -> Expr {
    Expr::Binary(op, Box::new(a), Box::new(b))
}

fn sum(mut terms: Vec<Expr>) -> Expr {
    if terms.len() > PLAIN_TERMS_MAX {
        let rest = terms.split_off(terms.len() / 2);
        return binary(Binary::Add, sum(terms), sum(rest));
    }
    let add = |a, b| binary(Binary::Add, a, b);
    terms.into_iter().reduce(add).unwrap_or(Expr::Number(0.0))
}

/// The inputs of the next term, in SPICE's order: for two inputs a, b, aa, ab, bb, aaa, aab.
fn advance(term: &mut Vec<usize>, inputs: usize) {
    match term.iter().rposition(|i| i + 1 < inputs) {
        Some(at) => {
            let next = term[at] + 1;
            term[at..].fill(next);
        }
        None => {
            let longer = term.len() + 1;
            term.clear();
            term.resize(longer, 0);
        }
    }
}

/// A coefficient with the inputs that it is multiplied by: `2 * V(a)**2 * V(b)`.
fn product(coefficient: Expr, term: &[usize], inputs: &[Expr]) -> Expr {
    let powers = term.chunk_by(|a, b| a == b).filter_map(|same| {
        let input = inputs.get(*same.first()?)?.clone();
        let power = Expr::Number(same.len() as f64);
        let once = same.len() == 1;
        Some(if once {
            input
        } else {
            binary(Binary::Power, input, power)
        })
    });
    let mut factors: Vec<Expr> = powers.collect();
    if factors.is_empty() || coefficient != Expr::Number(1.0) {
        factors.insert(0, coefficient);
    }
    let multiply = |a, b| binary(Binary::Multiply, a, b);
    factors
        .into_iter()
        .reduce(multiply)
        .unwrap_or(Expr::Number(1.0))
}

/// The polynomial of the inputs.
fn polynomial(inputs: &[Expr], mut coefficients: Vec<Expr>) -> Res<Expr> {
    if coefficients.is_empty() {
        return Err("a polynomial without coefficients".into());
    }
    // Every term is longer than the ones before, so their number is checked before they are made
    if coefficients.len() > EXPR_NODES_MAX {
        return Err(format!("a polynomial of more than {EXPR_NODES_MAX} terms"));
    }
    // One coefficient of one input is its gain, not the constant
    if inputs.len() == 1 && coefficients.len() == 1 {
        coefficients.insert(0, Expr::Number(0.0));
    }
    let mut term = Vec::new();
    let mut terms = Vec::new();
    for c in coefficients {
        if c != Expr::Number(0.0) {
            terms.push(product(c, &term, inputs));
        }
        advance(&mut term, inputs.len());
    }
    let out = sum(terms);
    within_limits(&out)?;
    Ok(out)
}

impl Reader<'_> {
    /// The source after its two nodes, when a word says that it is more than a gain.
    pub(crate) fn beyond_gain(
        &mut self,
        gives: Electric,
        senses: Electric,
        (plus, minus): (&Ref, &Ref),
    ) -> Res<Option<Body>> {
        let source = |value| {
            Body::ExpressionSource(ExpressionSource {
                gives,
                plus: plus.clone(),
                minus: minus.clone(),
                value,
            })
        };
        if self.words.plain.first().is_some_and(|t| t.is("poly")) {
            self.words.next();
            let inputs = self.poly_inputs(senses)?;
            let coefficients = self.values()?;
            return polynomial(&inputs, coefficients).map(source).map(Some);
        }
        if senses == Electric::Current {
            return Ok(None);
        }
        for word in ["value", "table", "laplace"] {
            let Some(input) = self.input_of(word)? else {
                continue;
            };
            return Ok(Some(match word {
                "value" => source(input),
                "table" => source(self.table(input)?),
                _ => {
                    let transfer = self.words.next().ok_or("has no transfer function")?;
                    Body::LaplaceSource(LaplaceSource {
                        gives,
                        plus: plus.clone(),
                        minus: minus.clone(),
                        input,
                        transfer: transfer.value()?,
                    })
                }
            }));
        }
        Ok(None)
    }

    /// What `word` is applied to: `TABLE {expression}`, or `a b TABLE=`, where it is the voltage from a to b.
    fn input_of(&mut self, word: &str) -> Res<Option<Expr>> {
        if self.words.plain.first().is_some_and(|t| t.is(word)) {
            self.words.next();
            let input = self.words.next().ok_or(format!("has no {word}"))?;
            return input.value().map(Some);
        }
        if word == "value" {
            return Ok(None);
        }
        if let Some(first) = self.words.pair(word) {
            let input = self.volts()?;
            self.words.plain.insert(0, first);
            return Ok(Some(input));
        }
        if self.words.plain.get(2).is_some_and(|t| t.is(word)) {
            let input = self.volts()?;
            self.words.next();
            return Ok(Some(input));
        }
        Ok(None)
    }

    fn volts(&mut self) -> Res<Expr> {
        Ok(Expr::Volts {
            plus: self.node()?,
            minus: Some(self.node()?),
        })
    }

    fn poly_inputs(&mut self, senses: Electric) -> Res<Vec<Expr>> {
        let count = self.words.name().and_then(|n| n.parse::<usize>().ok());
        let count = count.filter(|n| (1..=POLY_INPUTS_MAX).contains(n));
        let count = count.ok_or(format!("poly needs 1 to {POLY_INPUTS_MAX} inputs"))?;
        let input = |_| match senses {
            Electric::Voltage => self.volts(),
            Electric::Current => self.node().map(Expr::Amperes),
        };
        (0..count).map(input).collect()
    }

    /// All values that are left.
    fn values(&mut self) -> Res<Vec<Expr>> {
        let rest = std::mem::take(&mut self.words.plain);
        rest.iter().map(Token::value).collect()
    }

    /// The corners behind an input as the function `table`: `table(input, x1, y1, x2, y2)`.
    fn table(&mut self, input: Expr) -> Res<Expr> {
        let corners = self.values()?;
        if corners.is_empty() || corners.len() % 2 != 0 {
            return Err("a table needs pairs of values".into());
        }
        let args = std::iter::once(input).chain(corners).collect();
        let out = Expr::Call("table".into(), args);
        within_limits(&out)?;
        Ok(out)
    }
}

/// The frequency of a transfer function is written `s`, whatever a parameter of that name is spelled like.
pub(crate) fn name_frequency(transfer: &mut Expr) {
    transfer.each(&mut |e| {
        if let Expr::Parameter(p) = e
            && p.eq_ignore_ascii_case("s")
        {
            *p = "s".into();
        }
    });
}
