//! What stands beside an element: its value, its condition and its limits, each as a short line.

use circuit_model::circuit::Object;
use circuit_model::id::Ref;
use circuit_model::kinds::{Body, Fields};
use circuit_model::value::{Condition, Control, Limits, Logic, Off, OpensAbove};
use erc_model::part_circuit::PartCircuit;

/// The lines above an element (its name and value) and below it (when it conducts, up to where)
pub(super) struct Lines {
    pub names: Vec<String>,
    pub notes: Vec<String>,
}

pub(super) fn lines(circuit: &PartCircuit, object: &Object) -> Lines {
    let mut names = Vec::new();
    if !object.name.is_empty() {
        names.push(object.name.clone());
    }
    names.extend(value(circuit, object));
    let mut notes = Notes {
        circuit,
        object,
        out: Vec::new(),
        is_estimate: object.from_figure,
    };
    object.body.clone().walk(&mut notes);
    if notes.is_estimate {
        notes.out.push("read from a figure".to_owned());
    }
    Lines {
        names,
        notes: notes.out,
    }
}

fn value(circuit: &PartCircuit, object: &Object) -> Option<String> {
    let (limits, unit) = match &object.body {
        Body::Resistor(r) => (r.ohms.as_ref().map(|q| &q.limits), "Ω"),
        Body::Switch(s) => (s.ohms.as_ref().map(|q| &q.limits), "Ω"),
        Body::Fet(f) => (f.ohms.as_ref().map(|q| &q.limits), "Ω"),
        Body::Diode(d) => (d.volts.as_ref().map(|q| &q.limits), "V"),
        Body::Zener(z) => (z.volts.as_ref().map(|q| &q.limits), "V"),
        Body::Capacitor(c) => (c.farads.as_ref().map(|q| &q.limits), "F"),
        Body::Inductor(l) => (l.henries.as_ref().map(|q| &q.limits), "H"),
        _ => (None, ""),
    };
    figure(circuit, object, limits?, unit)
}

/// The typical value, or else the limit that is stated
fn figure(circuit: &PartCircuit, object: &Object, limits: &Limits, unit: &str) -> Option<String> {
    let figure = circuit.figure(object, limits)?;
    let typ = figure.typ.map(|v| si(v, unit));
    let max = || figure.max.map(|v| format!("≤ {}", si(v, unit)));
    let min = || figure.min.map(|v| format!("≥ {}", si(v, unit)));
    typ.or_else(max).or_else(min)
}

/// `278 mΩ`: a value with an SI prefix, to three digits after the point
pub(super) fn si(value: f64, unit: &str) -> String {
    const PREFIXES: [(f64, &str); 8] = [
        (1e9, "G"),
        (1e6, "M"),
        (1e3, "k"),
        (1.0, ""),
        (1e-3, "m"),
        (1e-6, "µ"),
        (1e-9, "n"),
        (1e-12, "p"),
    ];
    if value == 0.0 {
        return format!("0 {unit}");
    }
    let (scale, prefix) = PREFIXES
        .into_iter()
        .find(|(scale, _)| value.abs() >= *scale)
        .unwrap_or((1e-12, "p"));
    let digits = (value / scale * 1e3).round() / 1e3;
    format!("{digits} {prefix}{unit}")
}

/// Collects the lines of an element's condition and limits
struct Notes<'a> {
    circuit: &'a PartCircuit,
    object: &'a Object,
    out: Vec<String>,
    is_estimate: bool,
}

impl Notes<'_> {
    fn list(&self, refs: &[Ref], word: &str) -> Option<String> {
        let names: Vec<&str> = refs.iter().map(|r| self.circuit.name_of(r)).collect();
        let (last, rest) = names.split_last()?;
        Some(match rest {
            [] => (*last).to_owned(),
            rest => format!("{} {word} {last}", rest.join(", ")),
        })
    }
}

impl Fields for Notes<'_> {
    fn condition(&mut self, _: &'static str, v: &mut Option<Condition>) {
        let Some(on) = v else { return };
        let all = [
            (&on.high, "and", "high"),
            (&on.low, "and", "low"),
            (&on.powered, "and", "powered"),
            (&on.powered_any, "or", "powered"),
            (&on.unpowered, "and", "unpowered"),
            (&on.joined, "and", "joined outside"),
        ];
        for (refs, word, is) in all {
            if let Some(names) = self.list(refs, word) {
                let is_one = refs.len() == 1 || word == "or";
                let verb = if is_one { "is" } else { "are" };
                self.out.push(format!("while {names} {verb} {is}"));
            }
        }
    }

    fn opt_node(&mut self, name: &'static str, v: &mut Option<Ref>) {
        if let (Some(r), "passes_up_to") = (v, name) {
            let name = self.circuit.name_of(r);
            self.out.push(format!("passes up to {name}"));
        }
    }

    fn opt_device(&mut self, name: &'static str, v: &mut Option<Ref>) {
        if let (Some(r), "senses") = (v, name) {
            let name = self.circuit.name_of(r);
            self.out.push(format!("senses the current of {name}"));
        }
    }

    fn flag(&mut self, name: &'static str, v: &mut bool) {
        if *v && name == "open_drain" {
            self.out.push("open drain".to_owned());
        }
    }

    fn limits(&mut self, name: &'static str, v: &mut Option<Limits>) {
        let (Some(limits), "threshold") = (v, name) else {
            return;
        };
        let (word, unit) = match self.object.body {
            Body::Switch(_) => ("closed above", "A"),
            _ => ("threshold", "V"),
        };
        if let Some(value) = figure(self.circuit, self.object, limits, unit) {
            self.out.push(format!("{word} {value}"));
        }
    }

    fn control(&mut self, _: &'static str, v: &mut Option<Control>) {
        let Some(control) = v else { return };
        let limits = Limits {
            expr: control.threshold.clone(),
            ..Limits::default()
        };
        let volts = figure(self.circuit, self.object, &limits, "V");
        let plus = self.circuit.name_of(&control.plus);
        let minus = self.circuit.name_of(&control.minus);
        self.out.push(match volts {
            Some(volts) => format!("closed above {volts} from {minus} to {plus}"),
            None => format!("worked by the voltage from {minus} to {plus}"),
        });
    }

    fn off(&mut self, _: &'static str, v: &mut Option<Off>) {
        match v {
            None => self.out.push("while off: not stated".to_owned()),
            Some(Off::DiodeFrom { from_figure, .. }) => self.is_estimate |= *from_figure,
            Some(Off::Blocks) => {}
        }
    }

    fn opens_above(&mut self, _: &'static str, v: &mut Option<OpensAbove>) {
        let Some(limit) = v else { return };
        let of = |limits: &Limits| figure(self.circuit, self.object, limits, "V");
        let mut line = "opens above".to_owned();
        if let Some(volts) = limit.volts.as_ref().and_then(of) {
            line += &format!(" {volts}");
        }
        let mut rows: Vec<_> = limit.table.iter().map(|row| &row.volts).collect();
        let volts = |l: &Limits| l.typ.or(l.max).or(l.min).unwrap_or_default();
        rows.sort_by(|a, b| volts(a).total_cmp(&volts(b)));
        if let (Some(low), Some(high)) = (
            rows.first().and_then(|l| of(l)),
            rows.last().and_then(|l| of(l)),
        ) {
            line += &format!(" {low} to {high}");
        }
        if let Some(pins) = self.list(&limit.pins, "or") {
            line += &format!(" at {pins}");
        }
        self.out.push(line);
        if let Some(pin) = &limit.set_by {
            let name = self.circuit.name_of(pin);
            self.out.push(format!("set by {name}"));
        }
    }
}

/// What stands in the box of an element without a symbol of its own
pub(super) fn title(body: &Body) -> String {
    match body {
        Body::Gate(gate) => match gate.logic {
            Logic::Buffer => "1",
            Logic::Not => "1, inverted",
            Logic::And => "&",
            Logic::Nand => "&, inverted",
            Logic::Or => "≥1",
            Logic::Nor => "≥1, inverted",
            Logic::Xor => "=1",
            Logic::Xnor => "=1, inverted",
        }
        .to_owned(),
        Body::Part(part) if !part.part.is_empty() => part.part.clone(),
        Body::Part(part) if !part.circuit.is_empty() => part.circuit.clone(),
        Body::Scripted(_) => "script".to_owned(),
        body => body.word().replace('_', " "),
    }
}

/// `A1…A8` for names that count up, else all of them; a name that comes again is there once
pub(super) fn names(all: &[&str]) -> String {
    let mut once: Vec<&str> = Vec::new();
    for name in all {
        if !once.contains(name) {
            once.push(name);
        }
    }
    let counted = |name: &str| {
        let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let digits = name.get(stem.len()..)?;
        Some((stem.to_owned(), digits.parse::<u32>().ok()?))
    };
    let numbers: Option<Vec<_>> = once.iter().map(|n| counted(n)).collect();
    let is_run = numbers.is_some_and(|n| {
        n.windows(2)
            .all(|w| w[0].0 == w[1].0 && w[0].1.checked_add(1) == Some(w[1].1))
    });
    match once.as_slice() {
        [first, _, _, .., last] if is_run => format!("{first}…{last}"),
        all => all.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_have_a_prefix_and_counted_names_are_a_range() {
        let shown = [(0.278, "Ω"), (5100.0, "Ω"), (6.0, "V"), (0.0, "V")].map(|(v, u)| si(v, u));
        assert_eq!(shown, ["278 mΩ", "5.1 kΩ", "6 V", "0 V"]);
        assert_eq!(names(&["A1", "A2", "A3", "A4"]), "A1…A4");
        assert_eq!(names(&["A1", "A2"]), "A1, A2");
        assert_eq!(names(&["A1", "A2", "A4", "A5"]), "A1, A2, A4, A5");
        assert_eq!(names(&["OE", "OE"]), "OE");
    }
}
