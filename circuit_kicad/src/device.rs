//! One symbol as a device.
//!
//! KiCad's simulation fields decide where a symbol has them, else the class of the part. A symbol whose terminals or
//! kind stay unclear is a part with its pins, never a guess.

use crate::drawing::Terminals;
use circuit_model::expr::Syntax;
use circuit_model::*;
use erc_analysis::class::classify;
use erc_model::class::DiodeKind;
use erc_model::{Board, NetId, PartClass, PartId, Unit, Value};
use std::collections::HashMap;

/// A device, and what of the symbol it does not hold.
pub(crate) struct Device {
    pub body: Body,
    /// The terminal that each pin is, by the pin's number.
    pub terminals: Terminals,
    pub notes: Vec<String>,
}

/// What the symbol is, before its terminals are looked up.
#[derive(Clone, Copy)]
enum Kind {
    Resistor,
    Capacitor,
    Inductor,
    Diode,
    Zener,
    Bjt(BjtPolarity),
    Fet(Channel, FetType),
    Switch,
    Line,
    Source(Electric),
}

/// Gives the node of a net; for a pin that joins nothing, a node of the name given.
type NodeOf<'a> = &'a mut dyn FnMut(Option<NetId>, &str) -> Ref;

/// The two ends of a device whose ends are alike.
const ENDS: [(&str, &str); 2] = [("+", "a"), ("-", "b")];

struct Symbol<'a> {
    board: &'a Board,
    id: PartId,
    notes: Vec<String>,
    terminals: Terminals,
    /// The values of `Sim.Params`, names in lower case.
    values: Vec<(String, Expr)>,
}

pub(crate) fn device(board: &Board, id: PartId, node: NodeOf<'_>) -> Device {
    let mut s = Symbol {
        board,
        id,
        notes: Vec::new(),
        terminals: Terminals::new(),
        values: Vec::new(),
    };
    s.read_values();
    let body = match s.kind() {
        Some(kind) => s.device(kind, node),
        None => None,
    };
    let body = body.unwrap_or_else(|| s.part(node));
    Device {
        body,
        terminals: s.terminals,
        notes: s.notes,
    }
}

fn stated<U: circuit_model::Unit>(e: Option<Expr>) -> Option<Quantity<U>> {
    e.map(|e| Limits::of(e).into())
}

/// Splits `a=1 b="0 1"` into its pairs.
fn pairs(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while let Some((name, after)) = rest.split_once('=') {
        let name = name
            .split_whitespace()
            .next_back()
            .unwrap_or("")
            .to_ascii_lowercase();
        let after = after.trim_start();
        let (value, next) = match after.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"').unwrap_or((quoted, "")),
            None => after.split_once(char::is_whitespace).unwrap_or((after, "")),
        };
        if !name.is_empty() {
            out.push((name, value.to_owned()));
        }
        rest = next.trim_start();
    }
    out
}

impl Symbol<'_> {
    fn field(&self, name: &str) -> Option<&str> {
        self.board
            .field(self.id, name, None)
            .map(str::trim)
            .filter(|v| !v.is_empty())
    }

    fn read_values(&mut self) {
        for (name, value) in pairs(self.field("Sim.Params").unwrap_or("")) {
            if name == "pwl" || name == "type" || name == "model" || name == "lib" {
                continue;
            }
            match Expr::parse(&value, Syntax::Spice) {
                Ok(e) if !self.values.iter().any(|(n, _)| *n == name) => {
                    self.values.push((name, e))
                }
                Ok(_) => self.notes.push(format!(
                    "{name} is set twice in Sim.Params: the first value counts"
                )),
                Err(e) => self
                    .notes
                    .push(format!("{name} of Sim.Params is no value: {e}")),
            }
        }
    }

    fn take(&mut self, name: &str) -> Option<Expr> {
        let at = self.values.iter().position(|(n, _)| n == name)?;
        Some(self.values.remove(at).1)
    }

    fn kind(&mut self) -> Option<Kind> {
        let Some(sim) = self.field("Sim.Device").map(str::to_ascii_uppercase) else {
            return self.kind_by_class();
        };
        let ty = self.field("Sim.Type").unwrap_or("").to_ascii_uppercase();
        Some(match sim.as_str() {
            "R" => Kind::Resistor,
            "C" => Kind::Capacitor,
            "L" => Kind::Inductor,
            "D" if self.values.iter().any(|(n, _)| n == "bv") => Kind::Zener,
            "D" => Kind::Diode,
            "NPN" => Kind::Bjt(BjtPolarity::Npn),
            "PNP" => Kind::Bjt(BjtPolarity::Pnp),
            "NMOS" => Kind::Fet(Channel::N, FetType::Enhancement),
            "PMOS" => Kind::Fet(Channel::P, FetType::Enhancement),
            "NJFET" => Kind::Fet(Channel::N, FetType::Junction),
            "PJFET" => Kind::Fet(Channel::P, FetType::Junction),
            "SW" if ty != "I" => Kind::Switch,
            "TLINE" => Kind::Line,
            "V" => Kind::Source(Electric::Voltage),
            "I" => Kind::Source(Electric::Current),
            "SUBCKT" => return None,
            _ => {
                self.notes.push(format!(
                    "Sim.Device {sim} {ty} is not known: it is kept as a part"
                ));
                return None;
            }
        })
    }

    fn kind_by_class(&mut self) -> Option<Kind> {
        let class = classify(self.board, self.id).value;
        Some(match class {
            PartClass::Resistor => Kind::Resistor,
            PartClass::Capacitor { .. } => Kind::Capacitor,
            PartClass::Inductor => Kind::Inductor,
            PartClass::Diode {
                kind: Some(DiodeKind::Zener),
            } => Kind::Zener,
            PartClass::Diode { .. } => Kind::Diode,
            PartClass::Bjt { polarity: Some(p) } => Kind::Bjt(match p {
                erc_model::class::BjtPolarity::Npn => BjtPolarity::Npn,
                erc_model::class::BjtPolarity::Pnp => BjtPolarity::Pnp,
            }),
            PartClass::Mosfet { channel: Some(c) } => Kind::Fet(
                match c {
                    erc_model::class::Channel::N => Channel::N,
                    erc_model::class::Channel::P => Channel::P,
                },
                FetType::Enhancement,
            ),
            PartClass::Bjt { .. } | PartClass::Mosfet { .. } | PartClass::Transistor => {
                self.notes.push(
                    "the symbol does not say which transistor it is: it is kept as a part".into(),
                );
                return None;
            }
            _ => return None,
        })
    }

    /// The node of each terminal in `names`, which pair KiCad's names for it with the device's field; `None` and a note when the pins do not give each of them.
    ///
    /// `Sim.Pins` says which pin is which terminal, else the pin's own name does. A device with two like ends takes its
    /// pins in the order of their numbers.
    fn terminals(
        &mut self,
        names: &[(&str, &str)],
        alike: bool,
        node: NodeOf<'_>,
    ) -> Option<Vec<Ref>> {
        let board = self.board;
        let part = board.part(self.id);
        let sim: HashMap<String, String> = match self.field("Sim.Pins") {
            // KiCad 7 wrote the terminals in the order of the pins, without `=`
            Some(text) => pairs(text)
                .into_iter()
                .map(|(n, t)| (n, t.to_ascii_uppercase()))
                .collect(),
            None => HashMap::new(),
        };
        let mut joined: Vec<(String, usize)> = Vec::new();
        let mut found: Vec<Option<(Option<NetId>, String)>> = vec![None; names.len()];
        let mut pins: Vec<_> = part.pins.iter().map(|p| board.pin(*p)).collect();
        pins.sort_by_key(|p| {
            (
                p.number.parse::<u32>().unwrap_or(u32::MAX),
                p.number.clone(),
            )
        });
        let by_order = alike && sim.is_empty();
        if by_order && pins.len() != names.len() {
            self.notes.push(format!(
                "it has {} pins where its kind has {}: it is kept as a part",
                pins.len(),
                names.len()
            ));
            return None;
        }
        for (i, pin) in pins.iter().enumerate() {
            let name = match sim.get(&pin.number.to_ascii_lowercase()) {
                Some(t) => t.clone(),
                None if sim.is_empty() => pin.function_text().to_ascii_uppercase(),
                None => continue,
            };
            let at = if by_order {
                Some(i)
            } else {
                names
                    .iter()
                    .position(|(n, _)| n.split('|').any(|n| n == name))
            };
            let Some(slot) = at.and_then(|at| found.get_mut(at)) else {
                self.notes.push(format!(
                    "pin {} ({name}) is no terminal of its kind: it is kept as a part",
                    pin.number
                ));
                return None;
            };
            joined.push((pin.number.clone(), at.unwrap_or_default()));
            let here = (pin.net, format!("{}.{}", part.designator, pin.number));
            match slot {
                Some((net, _)) if *net != pin.net || net.is_none() => {
                    self.notes.push(format!(
                        "two pins are {name} and join different nets: it is kept as a part"
                    ));
                    return None;
                }
                Some(_) => {}
                None => *slot = Some(here),
            }
        }
        let missing = names
            .iter()
            .zip(&found)
            .find(|((n, _), f)| f.is_none() && !n.ends_with('?'));
        if let Some(((name, _), _)) = missing {
            let name = name.split('|').next().unwrap_or(name);
            self.notes
                .push(format!("no pin is its {name}: it is kept as a part"));
            return None;
        }
        for (pin, at) in joined {
            if let Some((_, field)) = names.get(at) {
                self.terminals.insert(pin, (*field).to_owned());
            }
        }
        Some(
            found
                .into_iter()
                .flatten()
                .map(|(net, alone)| node(net, &alone))
                .collect(),
        )
    }

    /// The value of the symbol in `unit`, from `Sim.Params` or the Value field.
    fn value(&mut self, sim: &str, unit: Unit) -> Option<Limits> {
        if let Some(e) = self.take(sim) {
            return Some(Limits::of(e));
        }
        let text = self.field("Value")?.to_owned();
        if let Some(inner) = text.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
            return match Expr::parse(inner, Syntax::Spice) {
                Ok(e) => Some(Limits::of(e)),
                Err(e) => {
                    self.notes
                        .push(format!("its value {text:?} does not read: {e}"));
                    None
                }
            };
        }
        let read = Value::read(&text, Some(unit));
        let Some(value) = read
            .value
            .quantity()
            .filter(|q| q.unit == unit)
            .map(|q| q.value)
        else {
            self.notes
                .push(format!("its value {text:?} is not in {}", unit.name()));
            return None;
        };
        let mut limits = Limits::of(Expr::Number(value));
        if let Some(percent) = read.tolerance {
            limits.min = Some(value * (1.0 - percent / 100.0));
            limits.max = Some(value * (1.0 + percent / 100.0));
        }
        let more = read
            .ratings
            .iter()
            .map(|r| r.quantity().to_string())
            .chain(read.dielectric);
        let more: Vec<String> = more.collect();
        if !more.is_empty() {
            self.notes.push(format!(
                "its value also states {}, which is not kept",
                more.join(", ")
            ));
        }
        Some(limits)
    }

    /// What is left of `Sim.Params`, with the name of the model.
    fn model(&mut self, with_value: bool) -> Option<Model> {
        let named = self.field("Sim.Name").map(str::to_owned);
        let name = named.or_else(|| {
            with_value
                .then(|| self.field("Value").map(str::to_owned))
                .flatten()
        });
        let model = Model {
            name: name.unwrap_or_default(),
            values: std::mem::take(&mut self.values),
        };
        (model != Model::default()).then_some(model)
    }

    fn device(&mut self, kind: Kind, node: NodeOf<'_>) -> Option<Body> {
        Some(match kind {
            Kind::Resistor => {
                let [a, b] = self.terminals(&ENDS, true, node)?.try_into().ok()?;
                let ohms = self.value("r", Unit::Ohm).map(Into::into);
                let model = self.model(false);
                Body::Resistor(Resistor {
                    a,
                    b,
                    ohms,
                    on: None,
                    model,
                })
            }
            Kind::Capacitor => {
                let [a, b] = self.terminals(&ENDS, true, node)?.try_into().ok()?;
                let farads = self.value("c", Unit::Farad).map(Into::into);
                let initial = stated(self.take("ic"));
                let model = self.model(false);
                Body::Capacitor(Capacitor {
                    a,
                    b,
                    farads,
                    initial,
                    model,
                    ..Capacitor::blank()
                })
            }
            Kind::Inductor => {
                let [a, b] = self.terminals(&ENDS, true, node)?.try_into().ok()?;
                let henries = self.value("l", Unit::Henry).map(Into::into);
                let initial = stated(self.take("ic"));
                let model = self.model(false);
                Body::Inductor(Inductor {
                    a,
                    b,
                    henries,
                    initial,
                    model,
                    ..Inductor::blank()
                })
            }
            Kind::Diode | Kind::Zener => {
                let names = [("A", "anode"), ("K", "cathode")];
                let [anode, cathode] = self.terminals(&names, false, node)?.try_into().ok()?;
                let breakdown = self
                    .values
                    .iter()
                    .find(|(n, _)| n == "bv")
                    .map(|(_, e)| e.clone());
                let model = self.model(true);
                match kind {
                    Kind::Zener => Body::Zener(Zener {
                        anode,
                        cathode,
                        volts: stated(breakdown),
                        forward: None,
                        on: None,
                        model,
                    }),
                    _ => Body::Diode(Diode {
                        anode,
                        cathode,
                        volts: None,
                        on: None,
                        model,
                    }),
                }
            }
            Kind::Bjt(polarity) => {
                let names = [("C", "collector"), ("B", "base"), ("E", "emitter")];
                let [collector, base, emitter] =
                    self.terminals(&names, false, node)?.try_into().ok()?;
                let model = self.model(true);
                Body::Bjt(Bjt {
                    polarity,
                    collector,
                    base,
                    emitter,
                    substrate: None,
                    model,
                })
            }
            Kind::Fet(channel, build) => self.fet(channel, build, node)?,
            Kind::Switch => {
                let names = [
                    ("NO+", "a"),
                    ("NO-", "b"),
                    ("CTRL+", "control_plus"),
                    ("CTRL-", "control_minus"),
                ];
                let [a, b, plus, minus] = self.terminals(&names, false, node)?.try_into().ok()?;
                let (threshold, hysteresis) = (self.take("vt"), self.take("vh"));
                let (ohms, off_ohms) = (stated(self.take("ron")), stated(self.take("roff")));
                self.left_over();
                let control = Some(Control {
                    plus,
                    minus,
                    threshold,
                    hysteresis,
                });
                Body::Switch(Switch {
                    a,
                    b,
                    ohms,
                    off_ohms,
                    control,
                    ..Switch::blank()
                })
            }
            Kind::Line => {
                let names = [
                    ("1+", "near"),
                    ("1-", "near_return"),
                    ("2+", "far"),
                    ("2-", "far_return"),
                ];
                let nodes = self.terminals(&names, false, node)?;
                let [near, near_return, far, far_return] = nodes.try_into().ok()?;
                let (ohms, delay) = (stated(self.take("z0")), stated(self.take("td")));
                self.left_over();
                Body::Line(Line {
                    near,
                    near_return,
                    far,
                    far_return,
                    ohms,
                    delay,
                })
            }
            Kind::Source(gives) => {
                let names = [("+", "plus"), ("-", "minus")];
                let [plus, minus] = self.terminals(&names, true, node)?.try_into().ok()?;
                let wave = self.wave(gives);
                self.left_over();
                match gives {
                    Electric::Voltage => Body::VoltageSource(VoltageSource { plus, minus, wave }),
                    Electric::Current => Body::CurrentSource(CurrentSource { plus, minus, wave }),
                }
            }
        })
    }

    fn fet(&mut self, channel: Channel, build: FetType, node: NodeOf<'_>) -> Option<Body> {
        let has_bulk = self
            .board
            .part(self.id)
            .pins
            .iter()
            .any(|p| self.board.pin(*p).function_text() == "B")
            || self
                .field("Sim.Pins")
                .is_some_and(|t| pairs(t).iter().any(|(_, t)| t.eq_ignore_ascii_case("B")));
        let all = [
            ("D", "drain"),
            ("G", "gate"),
            ("S", "source"),
            ("B", "bulk"),
        ];
        let names = if has_bulk { &all[..] } else { &all[..3] };
        let mut nodes = self.terminals(names, false, node)?.into_iter();
        let (drain, gate, source, bulk) =
            (nodes.next()?, nodes.next()?, nodes.next()?, nodes.next());
        let threshold = self
            .values
            .iter()
            .find(|(n, _)| n == "vto")
            .map(|(_, e)| e.clone());
        let level = threshold
            .as_ref()
            .and_then(|e| e.constant(&|_| None))
            .unwrap_or(0.0);
        let depletion = if channel == Channel::N {
            level < 0.0
        } else {
            level > 0.0
        };
        let build = if build == FetType::Enhancement && depletion {
            FetType::Depletion
        } else {
            build
        };
        Some(Body::Fet(Fet {
            channel,
            build,
            drain,
            gate,
            source,
            bulk,
            threshold: stated(threshold),
            ohms: None,
            model: self.model(true),
        }))
    }

    fn left_over(&mut self) {
        for (name, _) in std::mem::take(&mut self.values) {
            self.notes.push(format!("{name} of Sim.Params is not kept"));
        }
    }

    fn wave(&mut self, gives: Electric) -> Wave {
        let mut wave = Wave {
            dc: self.take("dc"),
            ac: self.take("ac"),
            shape: None,
        };
        match self
            .field("Sim.Type")
            .unwrap_or("DC")
            .to_ascii_uppercase()
            .as_str()
        {
            "DC" => {
                let unit = if gives == Electric::Voltage {
                    Unit::Volt
                } else {
                    Unit::Ampere
                };
                if wave.dc.is_none() {
                    wave.dc = self
                        .value("dc", unit)
                        .and_then(|l| l.expr.or(l.typ.map(Expr::Number)));
                }
            }
            "PULSE" => {
                let mut p = Pulse::default();
                for ((_, slot), name) in p
                    .values()
                    .into_iter()
                    .zip(["y1", "y2", "td", "tr", "tf", "tw", "per"])
                {
                    *slot = self.take(name);
                }
                wave.shape = Some(Shape::Pulse(p));
            }
            "SIN" => {
                let mut s = Sine::default();
                for ((_, slot), name) in s
                    .values()
                    .into_iter()
                    .zip(["dc", "ampl", "f", "td", "theta", "phase"])
                {
                    *slot = self.take(name);
                }
                s.offset = wave.dc.take();
                wave.shape = Some(Shape::Sine(s));
            }
            "PWL" => {
                let given = pairs(self.field("Sim.Params").unwrap_or(""))
                    .into_iter()
                    .find(|(n, _)| n == "pwl");
                let text = given.map(|(_, v)| v).unwrap_or_default();
                let read: Result<Vec<Expr>, _> = text
                    .split_whitespace()
                    .map(|v| Expr::parse(v, Syntax::Spice))
                    .collect();
                match read {
                    Ok(v) if v.len() % 2 == 0 => {
                        let corners = v
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|[time, level]| (time.clone(), level.clone()));
                        wave.shape = Some(Shape::Corners(corners.collect()));
                    }
                    Ok(_) => self
                        .notes
                        .push("a corner of its course has no level".into()),
                    Err(e) => self.notes.push(format!("its course does not read: {e}")),
                }
            }
            other => {
                let other = other.to_owned();
                self.notes.push(format!("the course {other} is not known"));
            }
        }
        wave
    }

    /// The symbol as a part with its pins: by name where no other pin has it, else by number.
    fn part(&mut self, node: NodeOf<'_>) -> Body {
        let board = self.board;
        let p = board.part(self.id);
        let mut count: HashMap<&str, usize> = HashMap::new();
        for pin in p.pins.iter().map(|p| board.pin(*p)) {
            *count.entry(pin.name.as_str()).or_default() += 1;
        }
        let numbers: Vec<&str> = p
            .pins
            .iter()
            .map(|p| board.pin(*p).number.as_str())
            .collect();
        let mut pins: Vec<(String, Ref)> = Vec::new();
        for pin in p.pins.iter().map(|p| board.pin(*p)) {
            let own =
                count.get(pin.name.as_str()) == Some(&1) && !matches!(pin.name.as_str(), "" | "~");
            // A pin named after the number of another would hide it
            let own = own && (pin.name == pin.number || !numbers.contains(&pin.name.as_str()));
            let name = if own { &pin.name } else { &pin.number };
            let to = node(pin.net, &format!("{}.{}", p.designator, pin.number));
            self.terminals.insert(pin.number.clone(), name.clone());
            if pins.iter().any(|(n, _)| n == name) {
                self.notes.push(format!("a second pin {name} is left out"));
            } else {
                pins.push((name.clone(), to));
            }
        }
        let name = self
            .field("Sim.Name")
            .or_else(|| self.field("Value"))
            .unwrap_or(&p.lib_id)
            .to_owned();
        Body::Part(Part {
            part: name,
            circuit: String::new(),
            pins,
            values: std::mem::take(&mut self.values),
        })
    }
}
