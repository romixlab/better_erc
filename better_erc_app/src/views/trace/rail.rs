//! The trace from a rail: the part of the power map between the sources that bring the rail up and the rails made
//! from it, and what hangs at those. The map and the analyses are those of the Power page.

use super::names::Names;
use crate::views::power::query::{At, Part, PowerMap, Rail, board_of, maps};
use better_erc::analysis::conduction::Element;
use better_erc::analysis::graph::net_pins;
use better_erc::analysis::passive_role::PassiveRole;
use better_erc::analysis::value::format_si;
use better_erc::model::{NetId, PartClass, PartId, Subject, Unit, natural_cmp};
use better_erc::workspace::query::Named;
use better_erc::workspace::{ItemRef, Selection};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The most rails one start adds before the trace stops; going on from a rail allows as many again
const RAILS_MAX: usize = 40;

/// A rail with what brings it up and what it feeds
#[derive(Clone, Debug, PartialEq)]
pub struct RailTrace {
    /// The one map with the rails of the trace and the parts between them, a list as the Power page draws it
    pub(super) maps: Vec<PowerMap>,
    /// The place of the start in [`PowerMap::rails`]
    pub(super) start: usize,
    /// What the start and the rails made from it feed
    pub(super) groups: Vec<Group>,
    pub(super) stops: Vec<Stop>,
}

/// The parts of one kind at a rail
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    pub at: At,
    pub kind: Kind,
    /// In natural order
    pub loads: Vec<Load>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Ics,
    Connectors,
    PullUps,
    Other,
    /// From the rail to a ground
    Capacitors {
        /// The sum of the known values
        farads: f64,
        /// How many state no value
        unknown: usize,
    },
}

/// A part at a rail
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Load {
    pub part: Named,
    /// Its value or class, and the net it pulls up
    pub what: Option<String>,
}

/// A rail at which a limit stopped the trace
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stop {
    pub at: At,
    pub way: Way,
    /// How many parts it goes on through
    pub left: usize,
}

/// Which way the trace follows the power
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Way {
    /// To where it comes from
    Back,
    /// To what it feeds
    Forward,
}

impl RailTrace {
    pub(super) fn map(&self) -> &PowerMap {
        &self.maps[0]
    }

    /// The start with its members on other boards
    pub(super) fn members(&self) -> &[ItemRef] {
        &self.map().rails[self.start].members
    }

    /// The parts it feeds, capacitors left out
    pub(super) fn loads(&self) -> usize {
        let groups = self.groups.iter();
        let groups = groups.filter(|g| !matches!(g.kind, Kind::Capacitors { .. }));
        groups.map(|g| g.loads.len()).sum()
    }
}

/// The trace from the rail `net`; `None` when no power map has it
pub(super) fn trace(
    on: &Selection,
    names: Names<'_>,
    net: &ItemRef,
    (parts_max, further): (usize, &[ItemRef]),
) -> Option<RailTrace> {
    let maps = maps(on).into_iter().map(|(map, ..)| map);
    let mut found = maps.filter_map(|map| Some((map.find_rail(net)?.0, map)));
    let (start, map) = found.next()?;
    let mut walk = Walk {
        map: &map,
        parts_max,
        rails: BTreeSet::new(),
        parts: BTreeSet::new(),
        left: BTreeMap::new(),
    };
    walk.rails
        .extend([(Way::Back, start), (Way::Forward, start)]);
    walk.follow(&[(Way::Back, start), (Way::Forward, start)]);
    for item in further {
        if let Some((rail, _)) = map.find_rail(item) {
            let ways = [(Way::Back, rail), (Way::Forward, rail)];
            let ways: Vec<_> = ways
                .into_iter()
                .filter(|w| walk.rails.contains(w))
                .collect();
            walk.follow(&ways);
        }
    }
    walk.feeders();
    Some(walk.cut(start, names))
}

struct Walk<'a> {
    map: &'a PowerMap,
    parts_max: usize,
    /// The rails reached, each by the way it was
    rails: BTreeSet<(Way, usize)>,
    /// The parts passed, by their place in the map
    parts: BTreeSet<usize>,
    /// How many parts a limit left out at a rail
    left: BTreeMap<(Way, usize), usize>,
}

impl Walk<'_> {
    /// The rails a part leads to from `rail`; `None` when the part does not go that way
    fn far(&self, way: Way, rail: usize, part: &Part) -> Option<BTreeSet<usize>> {
        let is_fed_too = |rail: usize| {
            let mut feeders = self.map.fed_by(rail).into_iter();
            feeders.any(|f| f.item != part.part.item)
        };
        let mut links = Vec::new();
        for output in &part.outputs {
            let (from, to) = (output.from.0, output.to.0);
            links.push((from, to));
            // A battery that a charger fills feeds it back; a filtered rail behind a bead does not
            if output.is_two_way && is_fed_too(to) {
                links.push((to, from));
            }
        }
        let far = links.iter().filter_map(|(from, to)| match way {
            Way::Back => (*to == rail).then_some(*from),
            Way::Forward => (*from == rail).then_some(*to),
        });
        let far: BTreeSet<usize> = far.collect();
        // A converter whose output berc does not know still takes power
        let takes = way == Way::Forward
            && part.inputs.iter().any(|i| i.0 == rail)
            && !part.outputs.iter().any(|o| o.to.0 == rail);
        (!far.is_empty() || takes).then_some(far)
    }

    /// Goes on from rails until every way ends or meets a limit
    fn follow(&mut self, from: &[(Way, usize)]) {
        let count = |rails: &BTreeSet<(Way, usize)>| {
            let rails: BTreeSet<usize> = rails.iter().map(|(_, r)| *r).collect();
            rails.len()
        };
        let rails_max = count(&self.rails) + RAILS_MAX;
        let mut queue: VecDeque<(Way, usize, usize)> =
            from.iter().map(|(way, rail)| (*way, *rail, 0)).collect();
        while let Some((way, rail, depth)) = queue.pop_front() {
            let mut left = 0;
            for (at, part) in self.map.parts.iter().enumerate() {
                let Some(far) = self.far(way, rail, part) else {
                    continue;
                };
                let is_known = match far.is_empty() {
                    true => self.parts.contains(&at),
                    false => far.iter().all(|r| self.rails.contains(&(way, *r))),
                };
                if !is_known && (depth >= self.parts_max || count(&self.rails) >= rails_max) {
                    left += 1;
                    continue;
                }
                self.parts.insert(at);
                for rail in far {
                    if self.rails.insert((way, rail)) {
                        queue.push_back((way, rail, depth + 1));
                    }
                }
            }
            match left {
                0 => self.left.remove(&(way, rail)),
                _ => self.left.insert((way, rail), left),
            };
        }
    }

    /// Adds the parts that feed the rails made from the start beside it: they say why such a rail is on
    fn feeders(&mut self) {
        for (way, rail) in &self.rails {
            if *way == Way::Back || self.rails.contains(&(Way::Back, *rail)) {
                continue;
            }
            let parts = self.map.parts.iter().enumerate();
            let feeders = parts.filter(|(_, p)| self.far(Way::Back, *rail, p).is_some());
            self.parts
                .extend(feeders.map(|(at, _)| at).collect::<Vec<_>>());
        }
    }

    /// The map with the rails and parts of the trace only
    fn cut(self, start: usize, names: Names<'_>) -> RailTrace {
        let map = self.map;
        let followed: BTreeSet<usize> = self.rails.iter().map(|(_, r)| *r).collect();
        let mut kept = followed.clone();
        for part in self.parts.iter().map(|at| &map.parts[*at]) {
            let outputs = part.outputs.iter();
            let outputs = outputs.filter(|o| followed.contains(&o.to.0));
            kept.extend(outputs.map(|o| o.from.0));
            if part.is_converter {
                kept.extend(part.inputs.iter().map(|i| i.0));
            }
        }
        let places: BTreeMap<usize, usize> = kept
            .iter()
            .enumerate()
            .map(|(to, from)| (*from, to))
            .collect();
        let moved = |at: &At| places.get(&at.0).map(|rail| (*rail, at.1));

        let parts = self.parts.iter().map(|at| {
            let mut part = map.parts[*at].clone();
            part.outputs.retain_mut(|o| {
                let is_followed =
                    followed.contains(&o.to.0) || (o.is_two_way && followed.contains(&o.from.0));
                match (moved(&o.from), moved(&o.to)) {
                    (Some(from), Some(to)) if is_followed => {
                        (o.from, o.to) = (from, to);
                        true
                    }
                    _ => false,
                }
            });
            part.inputs = part.inputs.iter().filter_map(moved).collect();
            if !part.is_converter {
                let outputs = &part.outputs;
                part.inputs.retain(|i| outputs.iter().any(|o| o.from == *i));
            }
            part
        });
        let sources = map.sources.iter().filter_map(|source| {
            let mut source = source.clone();
            source.wires.retain(|(at, _)| followed.contains(&at.0));
            for (at, _) in &mut source.wires {
                *at = moved(at)?;
            }
            (!source.wires.is_empty()).then_some(source)
        });
        let rails = kept.iter().map(|rail| {
            let mut rail = map.rails[*rail].clone();
            for place in &mut rail.places {
                place.loads.clear();
            }
            rail
        });
        let mut cut = PowerMap {
            project: map.project.clone(),
            name: map.name.clone(),
            state: map.state.clone(),
            switches: map.switches.clone(),
            boards: Vec::new(),
            sources: sources.collect(),
            parts: parts.collect(),
            rails: rails.collect(),
            backfeeds: Vec::new(),
        };
        let boards: BTreeSet<ItemRef> = cut
            .rails
            .iter()
            .flat_map(|r| &r.members)
            .chain(cut.parts.iter().map(|p| &p.part.item))
            .chain(cut.sources.iter().map(|s| &s.part.item))
            .map(board_of)
            .collect();
        let shown = map.boards.iter().filter(|b| boards.contains(&b.item));
        cut.boards = shown.cloned().collect();

        let forward = self.rails.iter().filter(|(way, _)| *way == Way::Forward);
        let groups = forward.flat_map(|(_, rail)| {
            let groups = hung(names, &map.rails[*rail], &drawn(map, *rail));
            let place = places[rail];
            groups.into_iter().map(move |(on, kind, loads)| Group {
                at: (place, on),
                kind,
                loads,
            })
        });
        let stops = self.left.iter().map(|((way, rail), left)| Stop {
            at: (places[rail], 0),
            way: *way,
            left: *left,
        });
        RailTrace {
            groups: groups.collect(),
            stops: stops.collect(),
            start: places[&start],
            maps: vec![cut],
        }
    }
}

/// The parts at a rail that the map draws for themselves, or that a stop counts
fn drawn(map: &PowerMap, rail: usize) -> BTreeSet<&ItemRef> {
    let sources = map.sources.iter();
    let sources = sources.filter(|s| s.wires.iter().any(|(at, _)| at.0 == rail));
    let parts = map.parts.iter().filter(|p| {
        let mut outputs = p.outputs.iter().map(|o| o.to);
        p.inputs.iter().any(|i| i.0 == rail) || outputs.any(|o| o.0 == rail)
    });
    let sources = sources.map(|s| &s.part.item);
    sources.chain(parts.map(|p| &p.part.item)).collect()
}

/// The fitted parts at a rail by kind and by its place, but for test points, the inductors of
/// converters and the parts in `drawn`
fn hung(
    names: Names<'_>,
    rail: &Rail,
    drawn: &BTreeSet<&ItemRef>,
) -> Vec<(usize, Kind, Vec<Load>)> {
    let Some(net) = net_of(names, rail) else {
        return Vec::new();
    };
    let circuit = names.circuit;
    let on = circuit.on();
    let parts: BTreeSet<PartId> = net_pins(on, net).map(|p| on.pin(p).part).collect();
    // By place and rank; the rank is the order of the boxes
    let mut groups: BTreeMap<(usize, usize), (Kind, Vec<Load>)> = BTreeMap::new();
    for part in parts {
        let class = circuit.analyses.classes.get(part);
        let named = names.part(part);
        if !circuit.view().fitted(part)
            || class == PartClass::TestPoint
            || drawn.contains(&named.item)
            || circuit
                .analyses
                .passive_roles
                .has(part, PassiveRole::PowerInductor)
        {
            continue;
        }
        let place = rail
            .members
            .iter()
            .position(|m| m.board == named.item.board);
        let (rank, kind, what) = sorted(names, net, part);
        let group = groups
            .entry((place.unwrap_or(0), rank))
            .or_insert_with(|| (kind, Vec::new()));
        if let (
            Kind::Capacitors { farads, unknown },
            Kind::Capacitors {
                farads: more,
                unknown: none,
            },
        ) = (&mut group.0, kind)
            && !group.1.is_empty()
        {
            *farads += more;
            *unknown += none;
        }
        group.1.push(Load { part: named, what });
    }
    let groups = groups.into_iter().map(|((place, _), (kind, mut loads))| {
        loads.sort_by(|a, b| natural_cmp(&a.part.name, &b.part.name));
        (place, kind, loads)
    });
    groups.collect()
}

/// The circuit's net of a rail
fn net_of(names: Names<'_>, rail: &Rail) -> Option<NetId> {
    match names.selected.snapshot.resolve(rail.members.first()?)? {
        Subject::Net(board, net) => names.circuit.net(board, net),
        _ => None,
    }
}

/// The kind of a part at a rail with its rank, and what to say of the part
fn sorted(names: Names<'_>, net: NetId, part: PartId) -> (usize, Kind, Option<String>) {
    let analyses = &names.circuit.analyses;
    let class = analyses.classes.get(part);
    let value = names.value(part);
    let edges = || {
        let edges = analyses.conduction.edges_at(net);
        edges.filter(move |e| e.part == part)
    };
    let to_ground = edges().filter(|e| analyses.power.is_ground(e.far(net)));
    let capacitances: Vec<Option<f64>> = to_ground
        .filter_map(|e| match e.element {
            Element::Capacitor(farads) => Some(farads),
            _ => None,
        })
        .collect();
    if !capacitances.is_empty() {
        let farads: Option<f64> = capacitances.iter().copied().sum();
        let kind = Kind::Capacitors {
            farads: farads.unwrap_or(0.0),
            unknown: usize::from(farads.is_none()),
        };
        let what = farads.map(|f| format_si(f, Unit::Farad)).or(value);
        return (4, kind, what);
    }
    let on = names.circuit.on();
    let takes_supply = analyses
        .power_tree
        .loads
        .get(&net)
        .is_some_and(|pins| pins.iter().any(|p| on.pin(*p).part == part));
    if takes_supply && (class.is_ic() || class == PartClass::Unknown) {
        return (0, Kind::Ics, value.or_else(|| names.class(part)));
    }
    if matches!(class, PartClass::Connector { .. }) {
        return (1, Kind::Connectors, value);
    }
    if analyses.passive_roles.has(part, PassiveRole::Pull) {
        let board = names.board_of(on.part(part).pins[0]);
        let pulled: BTreeSet<String> = edges()
            .filter(|e| !analyses.power.is_power_net(e.far(net)))
            .map(|e| names.name_on(e.far(net), board))
            .collect();
        if !pulled.is_empty() {
            let pulled = pulled.into_iter().collect::<Vec<_>>().join(", ");
            let what = match value {
                Some(value) => format!("{value} at {pulled}"),
                None => format!("at {pulled}"),
            };
            return (2, Kind::PullUps, Some(what));
        }
    }
    let what = [names.class(part), value].into_iter().flatten();
    let what = what.collect::<Vec<_>>().join(", ");
    (3, Kind::Other, (!what.is_empty()).then_some(what))
}

#[cfg(test)]
#[path = "rail_tests.rs"]
mod tests;
