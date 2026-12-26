//! What is on a net: what drives it, pulls it and lies in series with it, and the levels between its pins.

use crate::workspace::ItemRef;
use crate::workspace::query::states::NetInState;
use crate::workspace::query::{Named, On, Selected, Selection};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins_with_mated;
use erc_analysis::pins::Drive;
use erc_analysis::pull::{Pull, pulls};
use erc_checks::electrical::{InputLevel, LevelDriver};
use erc_model::{BoardId, Fact, NetId, PartClass, PinId, Provenance, Subject, natural_cmp};
use std::collections::BTreeMap;

/// What is known of a net beside its pins
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetFacts {
    /// It in Off, in All on and in every state the project names; empty for a net that no power reaches
    pub states: Vec<NetInState>,
    pub drivers: Vec<DriverFact>,
    pub pulls: Vec<PullFact>,
    /// The parts it goes through, with the net behind each
    pub series: Vec<SeriesFact>,
    pub test_points: Vec<Named>,
    /// The connectors it leaves the board by
    pub connectors: Vec<Named>,
    /// The interfaces it is a line of, each with what the line does there (`SPI1`, `SCK`)
    pub buses: Vec<(String, String)>,
    /// The sheets that show it
    pub sheets: Vec<Named>,
    /// The high level each driver gives each input
    pub levels: Vec<LineLevel>,
}

/// A pin that can drive a net
#[derive(Clone, Debug, PartialEq)]
pub struct DriverFact {
    pub pin: Named,
    pub drive: Fact<Drive>,
}

/// Which way a resistor pulls
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullSide {
    Up,
    Down,
    /// Up while a pin or a transistor switches it on
    Switched,
}

/// A pull resistor of a net
#[derive(Clone, Debug, PartialEq)]
pub struct PullFact {
    pub part: Named,
    pub side: PullSide,
    /// The rail, ground or switched net it goes to
    pub to: Named,
    /// `None` when a value does not read
    pub ohms: Option<f64>,
    /// The series part between the net and the resistor
    pub via: Option<Named>,
}

/// A part that a net goes through
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesFact {
    pub part: Named,
    /// What it is there (`resistor`)
    pub what: &'static str,
    /// The part's value
    pub value: Option<String>,
    pub far: Named,
}

/// The level that a driver gives an input, beside what the input asks for
#[derive(Clone, Debug, PartialEq)]
pub struct LineLevel {
    /// The output; `None` for pull-up resistors alone
    pub driver: Option<Named>,
    /// The rails of the pull-ups that set the level without an output
    pub rails: Vec<Named>,
    pub receiver: Named,
    /// The unloaded high level at the input, V
    pub volts: f64,
    /// The lowest voltage the input takes as high, with what says so
    pub vih: Option<Fact<f64>>,
    /// The highest voltage the input may see, with what says so
    pub volts_max: Option<Fact<f64>>,
    /// The low level of the output at its heaviest load, V, for one of a known logic family
    pub low: Option<f64>,
    /// The highest voltage the input takes as low
    pub vil: Option<Fact<f64>>,
}

impl Selection {
    /// What is known of the net `item` names; `None` when that is no net on a selected board
    pub fn net_facts(&self, item: &ItemRef) -> Option<NetFacts> {
        let (selected, Subject::Net(board, own)) = self.find(item)? else {
            return None;
        };
        let on = selected.circuit(board)?;
        let net = on.circuit.net(board, own)?;
        let members = on.circuit.members(net);
        let refs = members
            .iter()
            .filter_map(|(b, n)| selected.snapshot.item(Subject::Net(*b, *n)));
        let refs: Vec<ItemRef> = refs.collect();
        let sheets = self.sheets_showing(&refs).into_iter().filter_map(|sheet| {
            let Subject::Sheet(board, id) = selected.snapshot.resolve(&sheet)? else {
                return None;
            };
            Some(selected.sheet_named((board, id)))
        });
        Some(NetFacts {
            states: selected.supplied_states(members),
            drivers: on.drivers(net),
            pulls: on.pull_facts(net),
            series: on.series(net),
            test_points: on.access(net, |class| class == PartClass::TestPoint),
            connectors: on.access(net, PartClass::is_connector),
            buses: on.buses(net),
            sheets: sheets.collect(),
            levels: on.line_levels(net),
        })
    }
}

impl Selected {
    /// A net in each state of the project; empty for one that has a supply in none, a signal
    pub(super) fn supplied_states(&self, members: &[(BoardId, NetId)]) -> Vec<NetInState> {
        let states: Vec<NetInState> = self.net_in_states(members);
        match states.iter().any(|s| s.supply.is_some()) {
            true => states,
            false => Vec::new(),
        }
    }
}

fn by_name(items: &mut [Named]) {
    items.sort_by(|a, b| natural_cmp(&a.name, &b.name).then_with(|| a.item.cmp(&b.item)));
}

impl On<'_> {
    fn drivers(&self, net: NetId) -> Vec<DriverFact> {
        let analyses = &self.circuit.analyses;
        // The supply pins of a rail say `in` or `out` too, and its sources are in the power tree
        if analyses.power.is_ground(net) {
            return Vec::new();
        }
        let pins = net_pins_with_mated(self.circuit.on(), net);
        let drivers = pins.filter_map(|pin| {
            let drive = analyses.pins.get(pin)?.drive.clone()?;
            (drive.value != Drive::Input).then(|| DriverFact {
                pin: self.pin(pin),
                drive,
            })
        });
        let mut drivers: Vec<DriverFact> = drivers.collect();
        drivers.sort_by(|a, b| natural_cmp(&a.pin.name, &b.pin.name));
        drivers
    }

    fn pull_facts(&self, net: NetId) -> Vec<PullFact> {
        let a = &self.circuit.analyses;
        if a.power.is_power_net(net) {
            return Vec::new();
        }
        let view = self.circuit.view();
        let found = pulls(view, &a.classes, &a.values, &a.power, &a.feeds, net);
        let of = |side: PullSide, pulls: Vec<Pull>| {
            pulls.into_iter().map(move |pull| PullFact {
                part: self.part(pull.part),
                side,
                to: self.net(pull.to),
                ohms: pull.ohms(&a.classes, &a.values),
                via: pull.via.map(|part| self.part(part)),
            })
        };
        let up = of(PullSide::Up, found.up);
        let down = of(PullSide::Down, found.down);
        let switched = of(PullSide::Switched, found.switched);
        up.chain(down).chain(switched).collect()
    }

    fn series(&self, net: NetId) -> Vec<SeriesFact> {
        let power = &self.circuit.analyses.power;
        let view = self.circuit.view();
        if power.is_ground(net) {
            return Vec::new();
        }
        let edges = self.circuit.analyses.conduction.edges_at(net);
        let edges = edges.filter(|edge| {
            let far = edge.far(net);
            // Beside a rail or ground, a resistor is a pull and a capacitor a filter: neither passes the signal on
            let is_beside = matches!(edge.element, Element::Resistor(_) | Element::Capacitor(_));
            far != net && !power.is_ground(far) && !(is_beside && power.is_power_net(far))
        });
        let mut found: Vec<SeriesFact> = edges
            .map(|edge: &Edge| SeriesFact {
                part: self.part(edge.part),
                what: element(edge.element),
                value: view.value_text(edge.part).and_then(super::super::stated),
                far: self.net(edge.far(net)),
            })
            .collect();
        found.sort_by(|a, b| natural_cmp(&a.part.name, &b.part.name));
        found.dedup();
        found
    }

    /// The parts of a class on a net, each once
    fn access(&self, net: NetId, is_it: impl Fn(PartClass) -> bool) -> Vec<Named> {
        let board = self.circuit.on();
        let classes = &self.circuit.analyses.classes;
        let pins = net_pins_with_mated(board, net);
        let parts = pins.map(|pin| board.pin(pin).part);
        let parts: std::collections::BTreeSet<_> =
            parts.filter(|part| is_it(classes.get(*part))).collect();
        let mut parts: Vec<Named> = parts.into_iter().map(|part| self.part(part)).collect();
        by_name(&mut parts);
        parts
    }

    fn buses(&self, net: NetId) -> Vec<(String, String)> {
        let analyses = &self.circuit.analyses;
        let mut out = Vec::new();
        for bus in &analyses.i2c.buses {
            for (line, signal) in [(bus.scl, "SCL"), (bus.sda, "SDA")] {
                if line == net {
                    out.push((format!("I2C {}", bus.name), signal.to_owned()));
                }
            }
        }
        for interface in &analyses.interfaces.interfaces {
            let kind = interface.kind.name();
            let name = match &interface.name {
                Some(name) if name.starts_with(kind) => name.clone(),
                Some(name) => format!("{kind} {name}"),
                None => kind.to_owned(),
            };
            let lines = interface.lines.iter().filter(|line| line.net == net);
            out.extend(lines.map(|line| (name.clone(), line.signal.clone())));
        }
        out
    }

    /// The levels at the inputs of a net
    pub(super) fn line_levels(&self, net: NetId) -> Vec<LineLevel> {
        let board = self.circuit.on();
        let electrical = &self.circuit.analyses.electrical;
        let touches = |pin: PinId| board.pin(pin).net == Some(net);
        let mut low: BTreeMap<PinId, Option<f64>> = BTreeMap::new();
        let levels = electrical.levels.iter().filter(|level| {
            let is_from = matches!(level.driver, LevelDriver::Pin(pin) if touches(pin));
            is_from || touches(level.receiver)
        });
        levels
            .map(|level| self.line_level(level, &mut low))
            .collect()
    }

    fn line_level(&self, level: &InputLevel, low: &mut BTreeMap<PinId, Option<f64>>) -> LineLevel {
        let electrical = &self.circuit.analyses.electrical;
        let input = self.circuit.analyses.pins.get(level.receiver);
        let supply = electrical.supplies.get(&level.receiver).map(|s| s.volts);
        let logic = self.logic_of(level.receiver);
        // What the part data states goes before the family, and the family before what berc assumes
        let limit = |fact: Option<&Fact<_>>, family: Option<f64>| {
            let model = fact.and_then(|fact: &Fact<erc_model::part_data::Level>| {
                let volts = fact.value.volts(supply)?;
                Some(fact.clone().map(|_| volts))
            });
            let family = family.zip(logic.as_ref()).map(|(volts, logic)| {
                let doc = logic.doc.clone();
                Fact::new(volts, Provenance::Datasheet { doc }).with_note(logic.family.clone())
            });
            match model {
                Some(model) if !model.source.is_estimate() => Some(model),
                model => family.or(model),
            }
        };
        let (driver, rails) = match &level.driver {
            LevelDriver::Pin(pin) => (Some(*pin), Vec::new()),
            LevelDriver::PullUp(rails) => (None, self.nets(rails)),
        };
        LineLevel {
            vih: limit(
                input.and_then(|p| p.vih.as_ref()),
                logic.as_ref().and_then(|l| l.vih),
            ),
            vil: limit(
                input.and_then(|p| p.vil.as_ref()),
                logic.as_ref().and_then(|l| l.vil),
            ),
            volts_max: input.and_then(|p| p.highest_volts(supply)),
            low: driver.and_then(|pin| {
                *low.entry(pin).or_insert_with(|| {
                    let levels = self.logic_of(pin)?;
                    levels.vol.iter().map(|l| l.volts).reduce(f64::max)
                })
            }),
            driver: driver.map(|pin| self.pin(pin)),
            rails,
            receiver: self.pin(level.receiver),
            volts: level.volts,
        }
    }

    fn logic_of(&self, pin: PinId) -> Option<super::LogicLevels> {
        let supply = self.circuit.analyses.electrical.supplies.get(&pin)?;
        let part = self.circuit.on().pin(pin).part;
        self.logic_levels(part, Some(supply.net))?.ok()
    }
}

fn element(element: Element) -> &'static str {
    match element {
        Element::Resistor(_) => "resistor",
        Element::Capacitor(_) => "capacitor",
        Element::Inductor => "inductor",
        Element::Ferrite => "ferrite bead",
        Element::Short => "short",
        Element::Fuse => "fuse",
        Element::Diode | Element::Zener | Element::BodyDiode => "diode",
        Element::Clamp => "clamp",
        Element::Transistor { .. } => "transistor",
        Element::Switch => "switch",
        Element::PassGate => "pass gate",
        Element::Buffered => "buffer",
        Element::Isolated => "isolator",
        Element::Coupled => "transformer",
        Element::Inner => "circuit of the part",
    }
}
