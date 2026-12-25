//! One element line as a device.

use crate::netlist::ModelCard;
use crate::token::{Token, Words, expression};
use circuit_model::*;

/// What an element may look up while it is read.
pub(crate) trait Scope {
    /// The `.model` card of a name that the element's subcircuit sees.
    fn model(&self, name: &str) -> Option<&ModelCard>;
    /// The subcircuit of a name: its name as written, and its pins.
    fn subcircuit(&self, name: &str) -> Option<(&str, &[String])>;
}

/// A device whose nodes are still names, and what of the line it does not hold.
pub(crate) struct Element {
    pub body: Body,
    pub notes: Vec<String>,
}

pub(crate) type Res<T> = Result<T, String>;

pub(crate) struct Reader<'a> {
    pub words: Words,
    scope: &'a dyn Scope,
    notes: Vec<String>,
}

/// Reads an element. `text` is the line without the element's name, `kind` the letter it starts with.
pub(crate) fn element(kind: char, text: &str, scope: &dyn Scope) -> Res<Element> {
    let mut r = Reader {
        words: Words::of(text),
        scope,
        notes: Vec::new(),
    };
    let body = match kind {
        'r' => r.resistor()?,
        'c' => r.capacitor()?,
        'l' => r.inductor()?,
        'k' => r.coupling()?,
        'd' => r.diode()?,
        'q' => r.bjt()?,
        'm' => r.mosfet()?,
        'j' => r.junction_fet()?,
        's' => r.switch()?,
        'w' => r.current_switch()?,
        't' => r.line()?,
        'v' => {
            let (plus, minus) = (r.node()?, r.node()?);
            let wave = r.wave()?;
            Body::VoltageSource(VoltageSource { plus, minus, wave })
        }
        'i' => {
            let (plus, minus) = (r.node()?, r.node()?);
            let wave = r.wave()?;
            Body::CurrentSource(CurrentSource { plus, minus, wave })
        }
        'e' => r.controlled(Electric::Voltage, Electric::Voltage)?,
        'g' => r.controlled(Electric::Current, Electric::Voltage)?,
        'f' => r.controlled(Electric::Current, Electric::Current)?,
        'h' => r.controlled(Electric::Voltage, Electric::Current)?,
        'b' => {
            r.words = Words::default();
            behavioural(text)?
        }
        'x' => r.instance()?,
        _ => return Err("this kind of element is not known".into()),
    };
    if !r.words.plain.is_empty() {
        let rest: Vec<&str> = r.words.plain.iter().map(Token::text).collect();
        r.notes.push(format!("not understood: {}", rest.join(" ")));
    }
    for name in &r.words.again {
        r.notes
            .push(format!("{name} is set twice: the first value counts"));
    }
    if !r.words.pairs.is_empty() {
        let rest: Vec<String> = r
            .words
            .pairs
            .iter()
            .map(|(n, v)| format!("{n}={}", v.text()))
            .collect();
        r.notes.push(format!("not understood: {}", rest.join(" ")));
    }
    Ok(Element {
        body,
        notes: r.notes,
    })
}

fn stated<U: Unit>(e: Option<Expr>) -> Option<Quantity<U>> {
    e.map(|e| Limits::of(e).into())
}

/// Takes the value of `name` out of a model's values.
fn taken(values: &mut Vec<(String, Expr)>, name: &str) -> Option<Expr> {
    let at = values.iter().position(|(n, _)| n == name)?;
    Some(values.remove(at).1)
}

fn value_of<'a>(values: &'a [(String, Expr)], name: &str) -> Option<&'a Expr> {
    values.iter().find(|(n, _)| n == name).map(|(_, e)| e)
}

/// `V = expression` or `I = expression`, the rest of the line without brackets.
fn behavioural(text: &str) -> Res<Body> {
    let text = text.trim_start();
    let mut nodes = Vec::new();
    let mut rest = text;
    for _ in 0..2 {
        let (node, after) = rest
            .split_once(char::is_whitespace)
            .ok_or("needs two nodes and an expression")?;
        nodes.push(Ref::Name(node.to_owned()));
        rest = after.trim_start();
    }
    let (what, value) = rest.split_once('=').ok_or("needs V = or I =")?;
    let gives = match what.trim().to_ascii_lowercase().as_str() {
        "v" => Electric::Voltage,
        "i" => Electric::Current,
        other => return Err(format!("{other:?} is neither V nor I")),
    };
    let value = value.trim();
    let value = value
        .strip_prefix('\'')
        .and_then(|v| v.strip_suffix('\''))
        .unwrap_or(value);
    let value = expression(value)?;
    let mut nodes = nodes.into_iter();
    let (Some(plus), Some(minus)) = (nodes.next(), nodes.next()) else {
        return Err("needs two nodes".into());
    };
    Ok(Body::ExpressionSource(ExpressionSource {
        gives,
        plus,
        minus,
        value,
    }))
}

impl Reader<'_> {
    pub(crate) fn node(&mut self) -> Res<Ref> {
        self.words
            .name()
            .map(Ref::Name)
            .ok_or_else(|| "too few nodes".into())
    }

    /// The next word as a value, if it is one and not the name of a model.
    fn value(&mut self) -> Res<Option<Expr>> {
        let Some(t) = self.words.plain.first() else {
            return Ok(None);
        };
        if matches!(t, Token::Word(w) if self.scope.model(w).is_some()) {
            return Ok(None);
        }
        let value = t.value()?;
        self.words.next();
        Ok(Some(value))
    }

    fn pair(&mut self, name: &str) -> Res<Option<Expr>> {
        self.words.pair(name).map(|t| t.value()).transpose()
    }

    /// The model the next word names. Its values are followed by those of the element itself, which count first.
    fn model(&mut self) -> Res<Option<(ModelCard, Model)>> {
        let mut card = ModelCard {
            name: String::new(),
            kind: String::new(),
            values: Vec::new(),
            flags: Vec::new(),
        };
        if let Some(Token::Word(name)) = self.words.plain.first().cloned() {
            self.words.next();
            match self.scope.model(&name) {
                Some(m) => card = m.clone(),
                None => {
                    self.notes.push(format!("model {name} is not there"));
                    card.name = name;
                }
            }
        }
        for (n, v) in std::mem::take(&mut self.words.pairs) {
            let n = n.to_ascii_lowercase();
            card.values.retain(|(m, _)| *m != n);
            card.values.push((n, v.value()?));
        }
        if card.name.is_empty() && card.values.is_empty() {
            return Ok(None);
        }
        let model = Model {
            name: card.name.clone(),
            values: card.values.clone(),
        };
        Ok(Some((card, model)))
    }

    /// The model of a device that is nothing without one.
    fn known_model(&mut self) -> Res<(ModelCard, Model)> {
        match self.model()? {
            Some((card, _)) if card.kind.is_empty() => {
                Err(format!("model {:?} is not there", card.name))
            }
            Some(found) => Ok(found),
            None => Err("has no model".into()),
        }
    }

    /// Two nodes, a value under `name` or as a word, and a model.
    fn passive(&mut self, name: &str) -> Res<(Ref, Ref, Option<Expr>, Option<Model>)> {
        let (a, b) = (self.node()?, self.node()?);
        let named = self.pair(name)?;
        let value = match named {
            Some(v) => Some(v),
            None => self.value()?,
        };
        let model = self.model()?.map(|(_, m)| m);
        if value.is_none() && model.is_none() {
            return Err("has no value".into());
        }
        Ok((a, b, value, model))
    }

    fn resistor(&mut self) -> Res<Body> {
        let (a, b, ohms, model) = self.passive("r")?;
        Ok(Body::Resistor(Resistor {
            a,
            b,
            ohms: stated(ohms),
            on: None,
            model,
        }))
    }

    fn capacitor(&mut self) -> Res<Body> {
        let initial = stated(self.pair("ic")?);
        let (a, b, farads, model) = self.passive("c")?;
        Ok(Body::Capacitor(Capacitor {
            initial,
            farads: stated(farads),
            model,
            a,
            b,
            ..Capacitor::blank()
        }))
    }

    fn inductor(&mut self) -> Res<Body> {
        let initial = stated(self.pair("ic")?);
        let (a, b, henries, model) = self.passive("l")?;
        Ok(Body::Inductor(Inductor {
            initial,
            henries: stated(henries),
            model,
            a,
            b,
            ..Inductor::blank()
        }))
    }

    fn coupling(&mut self) -> Res<Body> {
        let factor = self.words.plain.pop().ok_or("has no factor")?.value()?;
        let mut windings = Vec::new();
        while let Some(l) = self.words.name() {
            windings.push(Ref::Name(l));
        }
        if windings.len() < 2 {
            return Err("needs two inductors and a factor".into());
        }
        Ok(Body::Coupling(Coupling {
            windings,
            factor: stated(Some(factor)),
        }))
    }

    /// The area factor behind a model name, as the value `area`.
    fn area(&mut self, model: &mut Option<Model>) -> Res<()> {
        let is_off = self.words.plain.first().is_some_and(|t| t.is("off"));
        if let Some(area) = if is_off { None } else { self.value()? } {
            model
                .get_or_insert_with(Model::default)
                .values
                .push(("area".into(), area));
        }
        Ok(())
    }

    fn diode(&mut self) -> Res<Body> {
        let (anode, cathode) = (self.node()?, self.node()?);
        let (card, mut model) = self.model()?.unzip();
        self.area(&mut model)?;
        let breakdown = card
            .as_ref()
            .and_then(|c| value_of(&c.values, "bv"))
            .cloned();
        Ok(match breakdown {
            Some(volts) => Body::Zener(Zener {
                anode,
                cathode,
                volts: stated(Some(volts)),
                forward: None,
                on: None,
                model,
            }),
            None => Body::Diode(Diode {
                anode,
                cathode,
                volts: None,
                on: None,
                model,
            }),
        })
    }

    /// Takes the nodes before the model's name: at least `least`, and one more where the name comes later.
    fn terminals(&mut self, least: usize) -> Res<(Vec<Ref>, Option<Ref>)> {
        let nodes = (0..least).map(|_| self.node()).collect::<Res<Vec<_>>>()?;
        let is_model =
            |t: Option<&Token>| matches!(t, Some(Token::Word(w)) if self.scope.model(w).is_some());
        let next_is = is_model(self.words.plain.first());
        let then_is = is_model(self.words.plain.get(1)) || self.words.plain.len() > 1;
        let more = if !next_is && then_is {
            Some(self.node()?)
        } else {
            None
        };
        Ok((nodes, more))
    }

    fn bjt(&mut self) -> Res<Body> {
        let (nodes, substrate) = self.terminals(3)?;
        let (card, mut model) = self.known_model()?;
        let mut own = Some(std::mem::take(&mut model));
        self.area(&mut own)?;
        let polarity = match card.kind.as_str() {
            "pnp" | "lpnp" => BjtPolarity::Pnp,
            "npn" => BjtPolarity::Npn,
            _ => return Err(format!("model {} is neither npn nor pnp", card.name)),
        };
        let [collector, base, emitter] = three(nodes)?;
        Ok(Body::Bjt(Bjt {
            polarity,
            collector,
            base,
            emitter,
            substrate,
            model: own,
        }))
    }

    fn mosfet(&mut self) -> Res<Body> {
        let (nodes, bulk) = self.terminals(3)?;
        let (card, model) = self.known_model()?;
        let channel = match card.kind.as_str() {
            "nmos" => Channel::N,
            "pmos" => Channel::P,
            "vdmos" if card.flags.iter().any(|f| f == "pchan") => Channel::P,
            "vdmos" => Channel::N,
            _ => return Err(format!("model {} is no field-effect transistor", card.name)),
        };
        let threshold = value_of(&card.values, "vto").cloned();
        let sign = threshold
            .as_ref()
            .and_then(|e| e.constant(&|_| None))
            .unwrap_or(0.0);
        let depletion = if channel == Channel::N {
            sign < 0.0
        } else {
            sign > 0.0
        };
        let build = if depletion {
            FetType::Depletion
        } else {
            FetType::Enhancement
        };
        let [drain, gate, source] = three(nodes)?;
        Ok(Body::Fet(Fet {
            channel,
            build,
            drain,
            gate,
            source,
            bulk,
            threshold: stated(threshold),
            ohms: None,
            model: Some(model),
        }))
    }

    fn junction_fet(&mut self) -> Res<Body> {
        let (nodes, more) = self.terminals(3)?;
        let (card, model) = self.known_model()?;
        let channel = match card.kind.as_str() {
            "njf" => Channel::N,
            "pjf" => Channel::P,
            _ => return Err(format!("model {} is neither njf nor pjf", card.name)),
        };
        let [drain, gate, source] = three(nodes)?;
        Ok(Body::Fet(Fet {
            channel,
            build: FetType::Junction,
            drain,
            gate,
            source,
            bulk: more,
            threshold: stated(value_of(&card.values, "vto").cloned()),
            ohms: None,
            model: Some(model),
        }))
    }

    /// The model of a switch: its resistances, and at what it switches under two names.
    fn switch_model(
        &mut self,
        kind: &str,
        [threshold, hysteresis]: [&str; 2],
    ) -> Res<[Option<Expr>; 4]> {
        let (card, mut model) = self.known_model()?;
        if card.kind != kind {
            return Err(format!("model {} is no {kind}", card.name));
        }
        let names = ["ron", "roff", threshold, hysteresis];
        let values = names.map(|n| taken(&mut model.values, n));
        if !model.values.is_empty() {
            let names: Vec<&str> = model.values.iter().map(|(n, _)| n.as_str()).collect();
            self.notes.push(format!(
                "values of model {} not kept: {}",
                card.name,
                names.join(" ")
            ));
        }
        Ok(values)
    }

    fn switch(&mut self) -> Res<Body> {
        let (a, b, plus, minus) = (self.node()?, self.node()?, self.node()?, self.node()?);
        let [ohms, off_ohms, threshold, hysteresis] = self.switch_model("sw", ["vt", "vh"])?;
        Ok(Body::Switch(Switch {
            a,
            b,
            ohms: stated(ohms),
            off_ohms: stated(off_ohms),
            control: Some(Control {
                plus,
                minus,
                threshold,
                hysteresis,
            }),
            ..Switch::blank()
        }))
    }

    fn current_switch(&mut self) -> Res<Body> {
        let (a, b, senses) = (self.node()?, self.node()?, self.node()?);
        let [ohms, off_ohms, threshold, hysteresis] = self.switch_model("csw", ["it", "ih"])?;
        Ok(Body::Switch(Switch {
            a,
            b,
            ohms: stated(ohms),
            off_ohms: stated(off_ohms),
            senses: Some(senses),
            threshold: stated(threshold),
            hysteresis: stated(hysteresis),
            ..Switch::blank()
        }))
    }

    fn line(&mut self) -> Res<Body> {
        let (near, near_return, far, far_return) =
            (self.node()?, self.node()?, self.node()?, self.node()?);
        Ok(Body::Line(Line {
            near,
            near_return,
            far,
            far_return,
            ohms: stated(self.pair("z0")?.or(self.pair("zo")?)),
            delay: stated(self.pair("td")?),
        }))
    }

    /// The values behind the name of a course, as many as there are.
    fn series(&mut self) -> Res<Vec<Expr>> {
        let mut out = Vec::new();
        while let Some(t) = self.words.plain.first() {
            match t.value() {
                Ok(Expr::Parameter(p)) if matches!(t, Token::Word(_)) && is_course(&p) => break,
                Ok(v) => out.push(v),
                Err(e) => return Err(e),
            }
            self.words.next();
        }
        Ok(out)
    }

    fn wave(&mut self) -> Res<Wave> {
        let mut wave = Wave::default();
        while let Some(t) = self.words.next() {
            let word = if let Token::Word(w) = &t {
                w.to_ascii_lowercase()
            } else {
                String::new()
            };
            match word.as_str() {
                "dc" => wave.dc = self.value()?,
                "ac" => {
                    let mut v = self.series()?.into_iter();
                    wave.ac = v.next().or(Some(Expr::Number(1.0)));
                    if v.next().is_some() {
                        self.notes
                            .push("the phase of the small signal is not kept".into());
                    }
                }
                "pulse" => {
                    let mut p = Pulse::default();
                    let left = fill(p.values(), self.series()?);
                    self.left_over("pulse", left);
                    wave.shape = Some(Shape::Pulse(p));
                }
                "sin" => {
                    let mut s = Sine::default();
                    let left = fill(s.values(), self.series()?);
                    self.left_over("sin", left);
                    wave.shape = Some(Shape::Sine(s));
                }
                "pwl" => {
                    let mut v = self.series()?.into_iter();
                    let mut corners = Vec::new();
                    while let Some(time) = v.next() {
                        corners.push((time, v.next().ok_or("a corner without a level")?));
                    }
                    wave.shape = Some(Shape::Corners(corners));
                }
                w if is_course(w) => return Err(format!("the course {w} is not known")),
                _ => wave.dc = Some(t.value()?),
            }
        }
        Ok(wave)
    }

    fn left_over(&mut self, what: &str, count: usize) {
        if count > 0 {
            self.notes
                .push(format!("{count} more values of {what} are not kept"));
        }
    }

    fn controlled(&mut self, gives: Electric, senses: Electric) -> Res<Body> {
        let (plus, minus) = (self.node()?, self.node()?);
        for name in ["value", "vol", "cur"] {
            if let Some(value) = self.pair(name)? {
                return Ok(Body::ExpressionSource(ExpressionSource {
                    gives,
                    plus,
                    minus,
                    value,
                }));
            }
        }
        if let Some(body) = self.beyond_gain(gives, senses, (&plus, &minus))? {
            return Ok(body);
        }
        if let Some(w) = self
            .words
            .plain
            .iter()
            .find(|t| t.is("freq") || t.is("chebyshev"))
        {
            return Err(format!("a source by {} is not known", w.text()));
        }
        let mut source = ControlledSource {
            gives,
            plus,
            minus,
            control_plus: None,
            control_minus: None,
            senses: None,
            gain: None,
        };
        if senses == Electric::Voltage {
            source.control_plus = Some(self.node()?);
            source.control_minus = Some(self.node()?);
        } else {
            source.senses = Some(self.node()?);
        }
        let gain = self.value()?.ok_or("has no gain")?;
        source.gain = stated(Some(gain));
        Ok(Body::ControlledSource(source))
    }

    fn instance(&mut self) -> Res<Body> {
        let mut nodes = Vec::new();
        while let Some(n) = self.words.name() {
            nodes.push(n);
        }
        let name = nodes.pop().ok_or("names no subcircuit")?;
        let (circuit, pins) = match self.scope.subcircuit(&name) {
            Some((name, pins)) if pins.len() == nodes.len() => (name.to_owned(), pins.to_vec()),
            Some((_, pins)) => {
                return Err(format!(
                    "joins {} nodes to {name}, which has {} pins",
                    nodes.len(),
                    pins.len()
                ));
            }
            None => {
                self.notes.push(format!(
                    "subcircuit {name} is not there: its pins are numbered"
                ));
                (
                    String::new(),
                    (1..=nodes.len()).map(|n| n.to_string()).collect(),
                )
            }
        };
        let pairs = std::mem::take(&mut self.words.pairs);
        let values = pairs
            .into_iter()
            .map(|(n, v)| Ok((n, v.value()?)))
            .collect::<Res<_>>()?;
        Ok(Body::Part(Part {
            part: if circuit.is_empty() {
                name
            } else {
                String::new()
            },
            circuit,
            pins: pins
                .into_iter()
                .zip(nodes.into_iter().map(Ref::Name))
                .collect(),
            values,
        }))
    }
}

/// The words that start the course of a source.
fn is_course(word: &str) -> bool {
    [
        "dc", "ac", "pulse", "sin", "pwl", "exp", "sffm", "am", "trnoise", "trrandom", "external",
    ]
    .iter()
    .any(|w| w.eq_ignore_ascii_case(word))
}

/// Fills the values in order, and gives how many are left.
fn fill<const N: usize>(of: [(&'static str, &mut Option<Expr>); N], with: Vec<Expr>) -> usize {
    let left = with.len().saturating_sub(N);
    for ((_, slot), v) in of.into_iter().zip(with) {
        *slot = Some(v);
    }
    left
}

fn three(nodes: Vec<Ref>) -> Res<[Ref; 3]> {
    nodes
        .try_into()
        .map_err(|_: Vec<Ref>| "needs three nodes".to_owned())
}
