//! `.func`: functions of the netlist, put into the expressions that call them.

use crate::lines::Line;
use crate::token::expression;
use circuit_model::limits::{EXPR_DEPTH_MAX, EXPR_NODES_MAX};
use circuit_model::{Expr, Ref};

/// A function: `.func name(a, b) {expression}`.
#[derive(Clone, Debug)]
pub(crate) struct Function {
    pub name: String,
    pub arguments: Vec<String>,
    pub body: Expr,
}

impl Function {
    pub(crate) fn read(line: &Line) -> Result<Function, String> {
        let text = line
            .text
            .split_once(char::is_whitespace)
            .map_or("", |t| t.1);
        let (name, rest) = text
            .split_once('(')
            .ok_or("a .func without its arguments")?;
        let (arguments, body) = rest.split_once(')').ok_or("a .func without a `)`")?;
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(format!("a .func cannot be named {name:?}"));
        }
        let arguments: Vec<String> = arguments
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|a| !a.is_empty())
            .map(str::to_owned)
            .collect();
        for (i, a) in arguments.iter().enumerate() {
            let before = arguments.iter().take(i);
            if before.into_iter().any(|b| b.eq_ignore_ascii_case(a)) {
                return Err(format!("function {name} has two arguments {a}"));
            }
        }
        let body = body.trim_start();
        let body = body.strip_prefix('=').unwrap_or(body).trim();
        let quoted = body
            .strip_prefix('\'')
            .and_then(|b| b.strip_suffix('\''))
            .unwrap_or(body);
        Ok(Function {
            body: expression(quoted).map_err(|e| format!("function {name}: {e}"))?,
            name: name.to_owned(),
            arguments,
        })
    }

    /// The body with the values in the place of the arguments, all at once.
    fn filled(&self, mut body: Expr, values: &[Expr]) -> Result<Expr, String> {
        let value_of = |name: &str| {
            let at = self
                .arguments
                .iter()
                .position(|a| a.eq_ignore_ascii_case(name))?;
            values.get(at)
        };
        self.fill(&mut body, &value_of)?;
        Ok(body)
    }

    fn fill<'v>(
        &self,
        e: &mut Expr,
        value_of: &dyn Fn(&str) -> Option<&'v Expr>,
    ) -> Result<(), String> {
        // An argument may name what is measured: V(a)
        let named = |r: &mut Ref| {
            let Ref::Name(n) = &*r else { return Ok(()) };
            let Some(value) = value_of(n) else {
                return Ok(());
            };
            *r = Ref::Name(match value {
                Expr::Parameter(p) => p.clone(),
                Expr::Number(v) if v.fract() == 0.0 && (0.0..1e9).contains(v) => format!("{v:.0}"),
                other => return Err(format!("function {} measures at {other}", self.name)),
            });
            Ok(())
        };
        match e {
            Expr::Parameter(p) => {
                if let Some(v) = value_of(p) {
                    *e = v.clone();
                }
            }
            Expr::Volts { plus, minus } => {
                named(plus)?;
                minus.iter_mut().try_for_each(named)?;
            }
            Expr::Amperes(d) => named(d)?,
            Expr::Number(_) | Expr::Time => {}
            Expr::Unary(_, a) => self.fill(a, value_of)?,
            Expr::Binary(_, a, b) => {
                self.fill(a, value_of)?;
                self.fill(b, value_of)?;
            }
            Expr::Choice(c) => c.iter_mut().try_for_each(|e| self.fill(e, value_of))?,
            Expr::Call(_, args) => args.iter_mut().try_for_each(|e| self.fill(e, value_of))?,
        }
        Ok(())
    }
}

/// How many parts an expression has.
pub(crate) fn size(e: &Expr) -> usize {
    1 + match e {
        Expr::Unary(_, a) => size(a),
        Expr::Binary(_, a, b) => size(a) + size(b),
        Expr::Choice(c) => c.iter().map(size).sum(),
        Expr::Call(_, args) => args.iter().map(size).sum(),
        _ => 0,
    }
}

/// Whether an expression keeps the limits of the model.
pub(crate) fn within_limits(e: &Expr) -> Result<(), String> {
    let depth = e.depth();
    if depth > EXPR_DEPTH_MAX {
        return Err(format!(
            "an expression of {depth} levels, more than {EXPR_DEPTH_MAX}"
        ));
    }
    let size = size(e);
    if size > EXPR_NODES_MAX {
        return Err(format!(
            "an expression of {size} parts, more than {EXPR_NODES_MAX}"
        ));
    }
    Ok(())
}

/// Puts functions into the expressions that call them.
pub(crate) struct Expander<'a> {
    /// The functions that can be seen, the nearest first.
    pub functions: Vec<&'a Function>,
    /// The parts that may still be made in the whole netlist.
    pub left: &'a mut usize,
}

impl Expander<'_> {
    pub(crate) fn of(&self, name: &str) -> Option<&Function> {
        let mut all = self.functions.iter().copied();
        all.find(|f| f.name.eq_ignore_ascii_case(name))
    }

    /// Replaces every call of a function of the netlist. An expression that fails stays as it was.
    pub(crate) fn expand(&mut self, e: &mut Expr) -> Result<(), String> {
        let mut calls = false;
        e.each(&mut |e| calls |= matches!(e, Expr::Call(name, _) if self.of(name).is_some()));
        if calls {
            let mut out = e.clone();
            self.within(&mut out, &mut Vec::new())?;
            within_limits(&out)?;
            *e = out;
        }
        Ok(())
    }

    /// `open` are the functions whose bodies this is in.
    fn within(&mut self, e: &mut Expr, open: &mut Vec<String>) -> Result<(), String> {
        match e {
            Expr::Unary(_, a) => self.within(a, open)?,
            Expr::Binary(_, a, b) => {
                self.within(a, open)?;
                self.within(b, open)?;
            }
            Expr::Choice(c) => c.iter_mut().try_for_each(|e| self.within(e, open))?,
            Expr::Call(name, args) => {
                args.iter_mut().try_for_each(|e| self.within(e, open))?;
                let Some(f) = self.of(name).cloned() else {
                    return Ok(());
                };
                *e = self.call(&f, args, open)?;
            }
            Expr::Number(_)
            | Expr::Parameter(_)
            | Expr::Volts { .. }
            | Expr::Amperes(_)
            | Expr::Time => {}
        }
        Ok(())
    }

    fn call(
        &mut self,
        f: &Function,
        args: &[Expr],
        open: &mut Vec<String>,
    ) -> Result<Expr, String> {
        let name = &f.name;
        if args.len() != f.arguments.len() {
            return Err(format!(
                "function {name} has {} arguments, not {}",
                f.arguments.len(),
                args.len()
            ));
        }
        if open.contains(name) {
            return Err(format!("function {name} calls itself"));
        }
        if open.len() >= EXPR_DEPTH_MAX {
            return Err(format!(
                "functions in each other deeper than {EXPR_DEPTH_MAX}"
            ));
        }
        open.push(name.clone());
        let mut body = f.body.clone();
        self.within(&mut body, open)?;
        open.pop();
        // What it comes to is counted before it is made
        let mut parts = size(&body);
        body.each(&mut |e| {
            if let Expr::Parameter(p) = e {
                let at = f.arguments.iter().position(|a| a.eq_ignore_ascii_case(p));
                parts += at.and_then(|at| args.get(at)).map_or(0, size);
            }
        });
        if parts > EXPR_NODES_MAX {
            return Err(format!(
                "function {name} comes to more than {EXPR_NODES_MAX} parts"
            ));
        }
        *self.left = self
            .left
            .checked_sub(parts)
            .ok_or("the functions of the netlist come to too many parts")?;
        let out = f.filled(body, args)?;
        within_limits(&out)?;
        Ok(out)
    }
}
