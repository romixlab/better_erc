//! Writing internals into a design before a run: the roles of the pins of every part that names internals (the
//! `Internals` field, or `[parts.REF]` in the project file), the project file's own pin roles over them, the pins
//! joined inside each module instance, and a pin type fact for pins whose role says how they drive.

use super::def::PinDef;
use super::{FIELD, InternalsDef, Spec, builtin};
use crate::ctx::Config;
use crate::link::LinkedDef;
use crate::link::settings::of_board;
use crate::project_file::nets::toml_key;
use erc_model::{
    Board, BoardId, Design, EcadPinType, Fact, Facts, Internals, Join, Part, PartId, PinId,
    PinRole, Provenance, RoleKind,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// The pin type a role states, for the pins whose role says how they drive: the signal roles, and the power roles
/// that bring power onto a net. A pin that takes power or returns it keeps its symbol's type: a fan's ground pin may
/// sit on a switched net, which a power-input type would make a rail.
fn pin_type(kind: RoleKind) -> Option<EcadPinType> {
    Some(match kind {
        RoleKind::Input => EcadPinType::Input,
        RoleKind::Output => EcadPinType::Output,
        RoleKind::OpenCollector => EcadPinType::OpenCollector,
        RoleKind::Bidirectional => EcadPinType::Bidirectional,
        RoleKind::RegulatorOut | RoleKind::SupplyOut => EcadPinType::PowerOut,
        RoleKind::NotConnected => EcadPinType::NoConnect,
        RoleKind::Ground
        | RoleKind::SupplyIn
        | RoleKind::Supply
        | RoleKind::Passive
        | RoleKind::Shield => return None,
    })
}

/// An internals entry by name: the project file's, else a built-in
fn lookup<'c>(config: &'c Config, name: &str) -> Option<&'c InternalsDef> {
    config.internals.get(name).or_else(|| builtin::get(name))
}

/// The design with every board's internals filled, and notes on what could not be used. The design is copied only
/// when some part names internals or the project file sets pin roles.
pub fn apply<'d>(design: &'d Design, config: &Config) -> (Cow<'d, Design>, Vec<String>) {
    let mut notes = Vec::new();
    for (designator, s) in &config.parts {
        let table = format!("project file parts.{}", toml_key(designator));
        let Some(part) = part_named(design, designator) else {
            notes.push(format!("{table}: no board has a part {designator}"));
            continue;
        };
        for (key, was) in [("value", &s.value), ("footprint", &s.footprint)] {
            let field = if key == "value" { "Value" } else { "Footprint" };
            let now = part.field(field).unwrap_or("");
            if let Some(was) = was
                && was != now
            {
                notes.push(format!(
                    "{table}.{key}: {designator} is now {now:?}, not {was:?}: check that its pin roles still fit"
                ));
            }
        }
    }
    let ids = (0..design.boards.len()).map(BoardId::from_index);
    let configs: Vec<Cow<Config>> = ids.map(|id| of_board(config, design, id)).collect();
    let wanted = |bi: usize, b: &Board| {
        b.parts.iter().any(|p| {
            let own = || configs[bi].part_settings(b, bi == 0, &p.designator);
            p.field(FIELD).is_some() || own().is_some()
        })
    };
    if !design
        .boards
        .iter()
        .enumerate()
        .any(|(bi, b)| wanted(bi, b))
    {
        return (Cow::Borrowed(design), notes);
    }
    let mut out = design.clone();
    for (bi, b) in out.boards.iter_mut().enumerate() {
        if wanted(bi, b) {
            let mut found = Vec::new();
            fill(b, &configs[bi], bi == 0, &config.linked, &mut found);
            // What a linked board's own project says wrong of it is for a check of that board
            let stated = |n: &String| {
                let mut parts = config.parts.keys().filter(|k| k.contains('/'));
                parts.any(|k| n.contains(&toml_key(k)) || n.contains(k.as_str()))
            };
            let is_linked = matches!(configs[bi], Cow::Owned(_));
            found.retain(|n| !is_linked || stated(n));
            notes.append(&mut found);
        }
    }
    (Cow::Owned(out), notes)
}

/// The part a `[parts.REF]` key means: the host's `J5`, or `adapter/J1` of the linked board `adapter`
fn part_named<'d>(design: &'d Design, key: &str) -> Option<&'d Part> {
    let (board, part) = part_by_key(design, key)?;
    Some(design.board(board).part(part))
}

/// The place of the part that a reference in the project file means: the host's `J5`, or `adapter/J1` of a linked board
pub fn part_by_key(design: &Design, key: &str) -> Option<(BoardId, PartId)> {
    let on = |board: usize, designator: &str| {
        let part = design.boards.get(board)?.part_by_designator(designator)?;
        Some((BoardId::from_index(board), part))
    };
    on(0, key).or_else(|| {
        let (name, designator) = key.rsplit_once('/')?;
        let mut linked = design.boards.iter().skip(1);
        on(1 + linked.position(|b| b.name == name)?, designator)
    })
}

/// The facts collected for one board
#[derive(Default)]
struct Collect {
    roles: BTreeMap<PinId, Facts<PinRole>>,
    /// Pins by instance and net
    nets: BTreeMap<(String, String), BTreeSet<PinId>>,
    /// The source of each instance-and-net, for its join
    net_source: BTreeMap<(String, String), Provenance>,
}

impl Collect {
    fn add(&mut self, pin: PinId, def: &PinDef, instance: &str, fact: Fact<()>) {
        if let Some(net) = &def.net {
            let key = (instance.to_owned(), net.clone());
            self.nets.entry(key.clone()).or_default().insert(pin);
            self.net_source
                .entry(key)
                .or_insert_with(|| fact.source.clone());
        }
        self.roles
            .entry(pin)
            .or_default()
            .set(fact.map(|()| def.role.clone()));
    }
}

/// Fills one board's internals
fn fill(
    b: &mut Board,
    config: &Config,
    is_host: bool,
    linked: &BTreeMap<String, LinkedDef>,
    notes: &mut Vec<String>,
) {
    let mut c = Collect::default();
    let mut headers: BTreeMap<(String, String), PartId> = BTreeMap::new();
    for (i, part) in b.parts.iter().enumerate() {
        let id = PartId::from_index(i);
        let own = config.part_settings(b, is_host, &part.designator);
        // An entry's roles rank as internals wherever the name came from, under the project file's own pin roles
        if let Some((text, origin)) = super::named(b, is_host, part, config) {
            let Some(spec) = Spec::parse(&text) else {
                notes.push(format!(
                    "{origin}: {text:?} is not name[@instance][:header], ignored"
                ));
                continue;
            };
            // A linked board brings its own parts (NET-13): [`crate::link`] joins it
            if linked.contains_key(&spec.name) {
                continue;
            }
            let Some(def) = lookup(config, &spec.name) else {
                notes.push(format!(
                    "{origin}: no internals {:?} (built-in or [internals] in the project file), ignored",
                    spec.name
                ));
                continue;
            };
            let instance = match (&spec.instance, def.headers.is_empty()) {
                (Some(i), _) => format!("{}@{i}", spec.name),
                (None, true) => format!("{} {}", spec.name, part.designator),
                (None, false) => spec.name.clone(),
            };
            let map: Option<&Vec<String>> =
                match &spec.header {
                    Some(h) => {
                        let Some(list) = def.headers.get(h) else {
                            let known: Vec<&str> = def.headers.keys().map(String::as_str).collect();
                            notes.push(format!(
                                "{origin}: {} has no header {h} (it has {}), ignored",
                                spec.name,
                                if known.is_empty() {
                                    "none".to_owned()
                                } else {
                                    known.join(", ")
                                }
                            ));
                            continue;
                        };
                        if let Some(other) = headers.insert((instance.clone(), h.clone()), id) {
                            notes.push(format!(
                            "{origin}: {} is also {spec}; name the instances ({}@A:{h}, {}@B:{h})",
                            b.parts[other.index()].designator, spec.name, spec.name
                        ));
                        }
                        Some(list)
                    }
                    None => None,
                };
            for pin in &part.pins {
                let number = &b.pins[pin.index()].number;
                let module_pin = match map {
                    Some(list) => number
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| n.checked_sub(1))
                        .and_then(|n| list.get(n)),
                    None => Some(number),
                };
                let Some(module_pin) = module_pin else {
                    continue;
                };
                let Some(pd) = def.pins.get(module_pin) else {
                    continue;
                };
                let source = Provenance::Internals {
                    name: spec.to_string(),
                    pin: module_pin.clone(),
                };
                c.add(*pin, pd, &instance, Fact::new((), source));
            }
        }
        if let Some(own) = own {
            let name = erc_model::system::designator(&b.name, is_host, &part.designator);
            let table = format!("parts.{}.pins", toml_key(&name));
            for (number, pd) in &own.pins {
                let mut found = false;
                for pin in part
                    .pins
                    .iter()
                    .filter(|p| b.pins[p.index()].number == *number)
                {
                    found = true;
                    let source = config.source(&format!("{table}.\"{number}\""));
                    c.add(*pin, pd, &part.designator, Fact::new((), source));
                }
                if !found {
                    notes.push(format!(
                        "project file {table}.\"{number}\": {name} has no pin {number}"
                    ));
                }
            }
        }
    }
    for (pin, facts) in &c.roles {
        let Some(best) = facts.resolve() else {
            continue;
        };
        if let Some(t) = pin_type(best.value.kind) {
            let fact = Fact::new(t, best.source.clone()).with_rank(best.rank);
            b.pins[pin.index()].etype.set(fact);
        }
    }
    let joins = c
        .nets
        .into_iter()
        .filter(|(_, pins)| pins.len() > 1)
        .map(|(key, pins)| Join {
            name: format!("{} {}", key.0, key.1),
            source: c.net_source[&key].clone(),
            pins: pins.into_iter().collect(),
        })
        .collect();
    b.internals = Internals {
        roles: c.roles,
        joins,
    };
}
