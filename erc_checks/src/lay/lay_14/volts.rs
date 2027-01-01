//! The distance between two nets by the voltage between them, on every layer and through the board, against Table 6-1
//! of IPC-2221B. A net whose voltage nothing states is looked at where a part on it is rated for a high one: the
//! rating only bounds the voltage, so what stands too close then is a candidate.

use super::inside::{Gap, gap, height, pairs};
use super::{Body, COATING, FACTOR, FROM_VOLTS, Item, META, items, named, pads_box, pins};
use crate::conn::conn_12_rating::connector_voltage;
use crate::gnd::isolation::{Isolation, is_circuit_ground};
use crate::lvl::level_links;
use crate::meta::Severity;
use crate::rate::rate_17_capacitors::{RatedVoltage, rated_voltage};
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::surface::Surface;
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::layout::{FootprintId, LayerKind, LayerRole, Layout};
use erc_model::{NetId, NetKind, PartClass, PartId, Provenance, Subject, Unit};
use std::collections::{BTreeMap, BTreeSet};

/// The table gives its distances to a hundredth of a millimetre, and 0.13 mm stands for 5 mil: this much less than the
/// distance is no finding, nm
const TABLE_ROUNDING_NM: f64 = 5_000.0;

/// A column of Table 6-1 of IPC-2221B that stands for a kind of place
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    /// Conductors inside the board
    Inner,
    /// Conductors on the outside under a permanent polymer coating, the solder mask
    Covered,
    /// Leads and terminations of parts without a coating
    Lead,
    /// The same under a conformal coating
    CoatedLead,
}

/// Table 6-1: up to this many volts, then mm for B1, B4, A6 and A7
const TABLE: [(f64, [f64; 4]); 9] = [
    (15.0, [0.05, 0.05, 0.13, 0.13]),
    (30.0, [0.05, 0.05, 0.25, 0.13]),
    (50.0, [0.1, 0.13, 0.4, 0.13]),
    (100.0, [0.1, 0.13, 0.5, 0.13]),
    (150.0, [0.2, 0.4, 0.8, 0.4]),
    (170.0, [0.2, 0.4, 0.8, 0.4]),
    (250.0, [0.2, 0.4, 0.8, 0.4]),
    (300.0, [0.2, 0.4, 0.8, 0.8]),
    (500.0, [0.25, 0.8, 1.5, 0.8]),
];

/// What each volt above 500 V adds, mm
const ABOVE: [f64; 4] = [0.0025, 0.00305, 0.00305, 0.00305];

impl Column {
    fn name(self) -> &'static str {
        match self {
            Column::Inner => "B1",
            Column::Covered => "B4",
            Column::Lead => "A6",
            Column::CoatedLead => "A7",
        }
    }

    /// The distance at a voltage, mm
    fn distance(self, volts: f64) -> f64 {
        let i = self as usize;
        match TABLE.iter().find(|(up_to, _)| volts <= *up_to) {
            Some((_, distances)) => distances[i],
            None => {
                let (last, distances) = TABLE[TABLE.len() - 1];
                distances[i] + (volts - last) * ABOVE[i]
            }
        }
    }
}

/// The sides of the isolation barriers, which [`super::inside`] and the surface look at
pub(super) struct Sides<'s> {
    pub isolation: &'s Isolation,
    pub domains: &'s BTreeMap<NetId, NetId>,
    /// The board has a barrier
    pub split: bool,
}

impl Sides<'_> {
    /// Whether the voltage between two nets follows from their own: both are measured against one ground
    fn together(&self, a: NetId, b: NetId) -> bool {
        !self.split
            || self
                .domains
                .get(&a)
                .is_some_and(|d| self.domains.get(&b) == Some(d))
    }

    /// Whether a barrier is known to lie between two nets
    fn apart(&self, a: NetId, b: NetId) -> bool {
        let (a, b) = (self.domains.get(&a), self.domains.get(&b));
        a.zip(b)
            .is_some_and(|(a, b)| self.isolation.apart(*a, *b))
    }
}

/// What is known of the voltage of a net
enum Level {
    /// It stays between these two
    Known {
        low: f64,
        high: f64,
        source: Provenance,
    },
    /// Nothing states it, and the part is rated for so much
    Rated {
        part: PartId,
        volts: f64,
        name: String,
        source: Provenance,
    },
}

/// What a finding is about
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum About {
    Nets(NetId, NetId),
    Part(PartId),
}

/// Copper of two nets that is closer than the table asks
struct Short {
    gap: Gap,
    volts: f64,
    column: Column,
    required: f64,
}

/// The nets with a known voltage: grounds, rails, and what a pin of a programmable part is on, which its supply bounds
fn known(cx: &Ctx) -> BTreeMap<NetId, Level> {
    let b = cx.board();
    let mut out = BTreeMap::new();
    for net in (0..b.nets.len()).map(NetId::from_index) {
        if b.net(net).kind == NetKind::Unconnected {
            continue;
        }
        if cx.power().is_ground(net) {
            if is_circuit_ground(cx, net) {
                let source = Provenance::Derived {
                    rule: "ground".to_owned(),
                };
                let (low, high) = (0.0, 0.0);
                out.insert(net, Level::Known { low, high, source });
            }
            continue;
        }
        if let Some(fact) = cx.power_tree().voltage(net) {
            let (span, _) = fact.value;
            let (low, high) = (span.min, span.max);
            let source = fact.source.clone();
            out.insert(net, Level::Known { low, high, source });
            continue;
        }
        let bounded = net_pins(b, net)
            .filter(|p| {
                let part = b.pin(*p).part;
                cx.fitted(part) && cx.classes().get(part).is_programmable()
            })
            .find_map(|p| level_links::rail(cx, p));
        if let Some(rail) = bounded {
            let level = Level::Known {
                low: 0.0,
                high: rail.volts,
                source: rail.source,
            };
            out.insert(net, level);
        }
    }
    out
}

/// The voltage that a relay's contacts, a fuse or a terminal block is rated for, with the nets it holds for
fn rating(cx: &Ctx, part: PartId) -> Option<(RatedVoltage, BTreeSet<NetId>)> {
    let b = cx.board();
    match cx.classes().get(part) {
        PartClass::Relay => {
            let entry = cx.part_data().get(part)?;
            let volts = entry.data.figures.get("contact_switch_voltage")?.max?;
            let contacts = entry.data.contacts.iter();
            let pads = contacts.flat_map(|c| {
                [
                    Some(&c.common),
                    c.normally_open.as_ref(),
                    c.normally_closed.as_ref(),
                ]
            });
            let nets = pads
                .flatten()
                .flat_map(|number| b.pins_by_number(part, number))
                .filter_map(|p| b.pin(p).net)
                .collect();
            let rated = RatedVoltage {
                volts,
                name: "contact_switch_voltage".to_owned(),
                source: Provenance::PartDb {
                    file: entry.file.clone(),
                    entry: entry.entry.clone(),
                },
            };
            Some((rated, nets))
        }
        PartClass::Fuse { .. } => Some((rated_voltage(cx, part)?, part_nets(b, part))),
        PartClass::Connector {
            kind: Some(ConnectorKind::TerminalBlock),
        } => Some((connector_voltage(cx, part)?, part_nets(b, part))),
        _ => None,
    }
}

/// The lowest rating of the capacitors from a net to a ground: the net stays below it
fn held_below(cx: &Ctx, net: NetId) -> Option<f64> {
    let b = cx.board();
    net_pins(b, net)
        .map(|p| b.pin(p).part)
        .filter(|p| cx.fitted(*p) && matches!(cx.classes().get(*p), PartClass::Capacitor { .. }))
        .filter(|p| part_nets(b, *p).iter().any(|n| cx.power().is_ground(*n)))
        .filter_map(|p| Some(rated_voltage(cx, p)?.volts))
        .min_by(f64::total_cmp)
}

/// Adds the nets that only the rating of a part bounds. A part with a known voltage on one of its nets says how it is
/// used, and its rating says nothing more.
fn add_rated(cx: &Ctx, levels: &mut BTreeMap<NetId, Level>) {
    let b = cx.board();
    let mut rated: BTreeMap<NetId, Level> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        let Some((rating, nets)) = rating(cx, part) else {
            continue;
        };
        let live = |net: &&NetId| {
            !cx.power().is_ground(**net) && b.net(**net).kind != NetKind::Unconnected
        };
        if nets.iter().filter(live).any(|n| levels.contains_key(n)) {
            continue;
        }
        for net in nets.iter().filter(live) {
            let volts = held_below(cx, *net).map_or(rating.volts, |v| v.min(rating.volts));
            let lower = match rated.get(net) {
                Some(Level::Rated { volts: known, .. }) => volts < *known,
                _ => true,
            };
            if lower {
                let level = Level::Rated {
                    part,
                    volts,
                    name: rating.name.clone(),
                    source: rating.source.clone(),
                };
                rated.insert(*net, level);
            }
        }
    }
    levels.append(&mut rated);
}

/// The most volts that can lie between two nets, and what a finding on them is about. `None` where that is not known,
/// or where a barrier lies between the two.
fn between(
    sides: &Sides,
    levels: &BTreeMap<NetId, Level>,
    a: NetId,
    b: NetId,
) -> Option<(f64, About)> {
    if a == b {
        return None;
    }
    match (levels.get(&a)?, levels.get(&b)?) {
        (
            Level::Known { low, high, .. },
            Level::Known {
                low: other_low,
                high: other_high,
                ..
            },
        ) => {
            let volts = (high - other_low).max(other_high - low);
            let about = About::Nets(a.min(b), a.max(b));
            sides.together(a, b).then_some((volts, about))
        }
        (Level::Rated { part, volts, .. }, Level::Known { .. })
        | (Level::Known { .. }, Level::Rated { part, volts, .. }) => {
            (!sides.apart(a, b)).then_some((*volts, About::Part(*part)))
        }
        (Level::Rated { .. }, Level::Rated { .. }) => None,
    }
}

/// The column for two pieces of copper, each on its layer
fn column(cx: &Ctx, layout: &Layout, items: [&Item; 2], layers: [LayerRole; 2]) -> Column {
    let (true, Some(side)) = (layers[0] == layers[1], layers[0].side()) else {
        return Column::Inner;
    };
    let bare = |i: &Item| match i.body {
        Body::Pad(p) => layout.pad(p).on_side(LayerKind::Mask, side),
        _ => false,
    };
    if !items.into_iter().all(bare) {
        Column::Covered
    } else if cx.choice(&META, COATING) == "conformal" {
        Column::CoatedLead
    } else {
        Column::Lead
    }
}

/// The footprint that two pieces of copper are both pads of
fn own_pads(layout: &Layout, a: &Item, b: &Item) -> Option<FootprintId> {
    let (Body::Pad(a), Body::Pad(b)) = (a.body, b.body) else {
        return None;
    };
    let footprint = layout.pad(a).footprint;
    (footprint == layout.pad(b).footprint).then_some(footprint)
}

/// What is too close, by what it is about
#[derive(Default)]
struct Found {
    shorts: Vec<(About, Short)>,
    /// The pads of one footprint on two nets, how far they are apart, nm: the part's maker chose that
    pads: BTreeMap<(FootprintId, NetId, NetId), f64>,
}

/// Everything that is closer than the table asks, on each layer and from layer to layer
fn search(
    cx: &Ctx,
    layout: &Layout,
    surface: &Surface,
    levels: &BTreeMap<NetId, Level>,
    hot: &dyn Fn(NetId, NetId) -> Option<(f64, About)>,
) -> Found {
    let Some(copper) = cx.copper() else {
        return Found::default();
    };
    let own: BTreeMap<NetId, NetId> = levels.keys().map(|n| (*n, *n)).collect();
    let factor = cx.param(&META, FACTOR);
    let nets: Vec<NetId> = levels.keys().copied().collect();
    let highest = nets
        .iter()
        .flat_map(|a| nets.iter().filter_map(|b| Some(hot(*a, *b)?.0)))
        .max_by(f64::total_cmp);
    let Some(highest) = highest else {
        return Found::default();
    };
    let layers: Vec<(LayerRole, Vec<Item>)> = copper
        .layers
        .iter()
        .map(|l| (l.role, items(cx, layout, &own, l.role)))
        .collect();
    let mut found = Found::default();
    let mut unknown = false;
    for (i, (top, on_top)) in layers.iter().enumerate() {
        for (below, on_below) in &layers[i..] {
            let same = top == below;
            let height = height(copper, *top, *below);
            let Some(height) = height else {
                unknown |= !on_top.is_empty() && !on_below.is_empty();
                continue;
            };
            let outside = same && top.side().is_some();
            let widest = if outside { Column::Lead } else { Column::Inner };
            let reach = widest.distance(highest) * factor * NM_PER_MM;
            if height >= reach {
                continue;
            }
            let other = (!same).then_some(&on_below[..]);
            pairs(on_top, other, reach, |a, b| {
                let Some((volts, about)) = hot(a.net, b.net) else {
                    return;
                };
                let layers = [*top, *below];
                let column = column(cx, layout, [a, b], layers);
                let required = column.distance(volts) * factor * NM_PER_MM;
                let within = required - TABLE_ROUNDING_NM;
                let Some(gap) = gap(surface, (a, b), layers, height, within) else {
                    return;
                };
                if let Some(footprint) = own_pads(layout, a, b) {
                    let key = (footprint, a.net.min(b.net), a.net.max(b.net));
                    let known = found.pads.entry(key).or_insert(f64::INFINITY);
                    *known = known.min(gap.distance);
                } else {
                    let short = Short {
                        gap,
                        volts,
                        column,
                        required,
                    };
                    found.shorts.push((about, short));
                }
            });
        }
    }
    if unknown {
        cx.note(
            "LAY-14: the distance through the board between nets with a high voltage between them is not judged: the \
             board file does not state the thickness of every layer of its stackup"
                .to_owned(),
        );
    }
    found
}

/// The worst place of each finding, leaving out the way into a part whose own pads are no farther apart
fn worst(layout: &Layout, found: Found) -> BTreeMap<About, Short> {
    let mut out: BTreeMap<About, Short> = BTreeMap::new();
    for (about, short) in found.shorts {
        let [a, b] = short.gap.items.map(|(net, _)| net);
        let middle = short.gap.near.middle();
        let forced = found.pads.iter().any(|((f, one, two), gap)| {
            (*one, *two) == (a.min(b), a.max(b))
                && short.gap.distance >= gap - TABLE_ROUNDING_NM
                && pads_box(layout, *f).is_some_and(|pads| pads.contains(middle))
        });
        let share = |s: &Short| s.gap.distance / s.required;
        if !forced && out.get(&about).is_none_or(|o| share(&short) < share(o)) {
            out.insert(about, short);
        }
    }
    out
}

/// The nets with more than `from_volts` between them that are closer than IPC-2221 asks: a warning for two nets of
/// known voltage, a candidate for each part that only its rating tells about
pub(super) fn findings(
    cx: &Ctx,
    layout: &Layout,
    surface: &Surface,
    sides: &Sides,
) -> Vec<Finding> {
    let mut levels = known(cx);
    add_rated(cx, &mut levels);
    let from = cx.param(&META, FROM_VOLTS);
    let hot =
        |a: NetId, b: NetId| between(sides, &levels, a, b).filter(|(volts, _)| *volts > from);
    let found = search(cx, layout, surface, &levels, &hot);
    worst(layout, found)
        .iter()
        .map(|(about, short)| finding(cx, layout, &levels, *about, short))
        .collect()
}

fn finding(
    cx: &Ctx,
    layout: &Layout,
    levels: &BTreeMap<NetId, Level>,
    about: About,
    short: &Short,
) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let gap = &short.gap;
    let middle = gap.near.middle();
    let measured = u.len(gap.distance.round() as i64);
    let required = u.len(short.required.round() as i64);
    let volts = format_si(short.volts, Unit::Volt);
    let nets = gap.items.map(|(net, _)| net);
    let [one, two] = nets.map(|n| &b.net(n).name);
    let place = format!(
        "{measured} apart {}, and IPC-2221 asks for {required} at {volts}: {} and {}, at {}",
        gap.place(),
        named(cx, layout, gap.items[0]),
        named(cx, layout, gap.items[1]),
        u.xy(middle.x, middle.y)
    );
    let pins = pins(cx, layout, gap.items.map(|(_, body)| body));
    let mut out = cx.finding(&META);
    for net in nets {
        match levels.get(&net) {
            Some(Level::Known { low, high, source }) => {
                let value = if low == high {
                    format_si(*high, Unit::Volt)
                } else {
                    format!(
                        "{} to {}",
                        format_si(*low, Unit::Volt),
                        format_si(*high, Unit::Volt)
                    )
                };
                out = out.fact(b.net(net).name.clone(), value, source.clone());
            }
            Some(Level::Rated { name, source, .. }) => {
                out = out.fact(name.clone(), volts.clone(), source.clone());
            }
            None => {}
        }
    }
    let times = match cx.param(&META, FACTOR) {
        1.0 => String::new(),
        factor => format!(", times {factor}"),
    };
    let rule = format!("IPC-2221B Table 6-1 {}{times}", short.column.name());
    out = out
        .fact(
            "measured",
            measured,
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact("required", required, Provenance::Derived { rule })
        .related_parts(
            pins.iter()
                .map(|p| b.pin(*p).part)
                .collect::<BTreeSet<_>>(),
        )
        .related_pins(pins);
    match about {
        About::Nets(a, b) => out
            .severity(Severity::Warning)
            .nets([a, b])
            .key("voltage")
            .message(format!("copper of {one} and of {two} is {place}"))
            .fix("more distance between the two nets, as a clearance rule of the board for the high-voltage net")
            .build(),
        About::Part(part) => out
            .subject(Subject::Part(cx.board_id, part))
            .related_nets(nets)
            .key("rating")
            .message(format!(
                "{} is rated for up to {volts} and nothing states the voltage of its nets; copper of {one} and of \
                 {two} is {place}",
                b.part(part).designator
            ))
            .fix("state the voltage of the net under `[nets]` in the project file, and keep the distance it needs")
            .candidate()
            .build(),
    }
}

#[cfg(test)]
mod tests {
    use super::Column;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    // Four layers; /HV has 48 V. Too close: a track of /HV 0.1 mm from one of /LOGIC on the top; a zone of /HV on inner
    // layer 1, 0.08 mm under a track of /GND; on inner layer 2 a track of /LINE, which only the 125 V of the relay's
    // contacts bound, 0.15 mm from one of /GND. Right: tracks of /HV and /GND 0.2 mm apart on the bottom.
    const SCHEMATIC: &str = "lay-14_voltage_distance";

    #[test]
    fn distances_of_the_table() {
        for (column, volts, wanted) in [
            (Column::Inner, 48.0, 0.1),
            (Column::Covered, 48.0, 0.13),
            (Column::Lead, 30.0, 0.25),
            (Column::Lead, 30.1, 0.4),
            (Column::CoatedLead, 260.0, 0.8),
            (Column::Inner, 600.0, 0.5),
            (Column::Covered, 1000.0, 2.325),
        ] {
            let found = column.distance(volts);
            assert!(
                (found - wanted).abs() < 1e-9,
                "{column:?} {volts} V: {found}"
            );
        }
    }

    #[test]
    fn nets_by_their_voltage() {
        let found = fingerprints(&super::super::Lay14, SCHEMATIC);
        assert_eq!(
            found,
            [
                "LAY-14:net /GND|net /HV",
                "LAY-14:net /HV|net /LOGIC",
                "LAY-14:part K1",
            ],
            "{found:?}"
        );
        let report = report_with(&super::super::Lay14, SCHEMATIC, &with_project(SCHEMATIC));
        assert_eq!(report.findings.len(), 2, "{:?}", report.findings);
    }

    #[test]
    fn quiet_below_the_voltage_that_counts() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set_text("LAY-14.from_volts", "60").unwrap();
        let found = fingerprints_with(&super::super::Lay14, SCHEMATIC, &opts);
        assert_eq!(found, ["LAY-14:part K1"], "{found:?}");
    }

    #[test]
    fn a_stated_voltage_replaces_the_rating() {
        let mut opts = with_project(SCHEMATIC);
        let facts = opts.config.nets.entry("/LINE".to_owned()).or_default();
        facts.voltage = Some(crate::project_file::nets::NetVoltage::fixed(12.0));
        let found = fingerprints_with(&super::super::Lay14, SCHEMATIC, &opts);
        assert!(
            !found.contains(&"LAY-14:part K1".to_owned()),
            "{found:?}"
        );
    }
}
