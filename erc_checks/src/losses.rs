//! What the checks on losses share (`RATE-21`, `RAIL-26`, `DEC-6`, `DEC-9`, `PIN-10`, `PIN-13`): the current through a
//! part in series with a supply, and out of a regulator, from what the project file states.
//!
//! Only a stated current counts. A rail's current goes through a series part when the part is the only way in: the
//! rail has no regulator of its own and no path around the part. A second supply behind a diode of its own is no way
//! around, because it may be off. In front of the part, the net's current counts when nothing else takes any of it and
//! the net is on the way from the supply to the part: what is stated for a branch beside the part flows in that branch.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::meta::CheckMeta;
use crate::project_file::nets::toml_key;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS, SourceKind};
use erc_analysis::graph::net_pins;
use erc_analysis::power_tree::ConverterKind;
use erc_analysis::value::format_si;
use erc_model::class::DiodeKind;
use erc_model::part_data::Figure;
use erc_model::system::primary_name;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

/// The largest current the project states for one net of a rail
pub(crate) struct Stated {
    pub net: NetId,
    pub amperes: f64,
    source: Provenance,
}

impl Stated {
    /// The largest current stated for one of the nets
    pub(crate) fn largest(cx: &Ctx, nets: &BTreeSet<NetId>) -> Option<Stated> {
        let (net, amperes) = nets
            .iter()
            .filter_map(|n| Some((*n, cx.project_net(*n)?.current?)))
            .filter(|(_, amperes)| *amperes > 0.0)
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        let name = primary_name(&cx.board().net(net).name);
        Some(Stated {
            net,
            amperes,
            source: Provenance::ProjectFile {
                file: cx.config().file.clone().unwrap_or_default(),
                key: format!("nets.{}.current", toml_key(name)),
            },
        })
    }

    /// `1.5 A of +3V3`
    pub(crate) fn describe(&self, cx: &Ctx) -> String {
        format!(
            "{} of {}",
            format_si(self.amperes, Unit::Ampere),
            cx.board().net(self.net).name
        )
    }

    /// Adds the current to a finding's facts and inputs
    pub(crate) fn state<'c, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'a>,
    ) -> FindingBuilder<'c, 'a> {
        let name = &cx.board().net(self.net).name;
        f.related_nets([self.net])
            .fact(
                format!("{name} current"),
                format_si(self.amperes, Unit::Ampere),
                self.source.clone(),
            )
            .input(format!("{name} current"), self.amperes)
    }
}

/// The current through a part in series with a supply
pub(crate) struct SeriesCurrent {
    pub stated: Stated,
    /// The net on the supply's side
    pub from: NetId,
    /// The net on the load's side
    pub to: NetId,
}

/// Whether a link carries a supply on; a switching node belongs to a converter, not to a rail
fn carries(cx: &Ctx, l: &Link) -> bool {
    let nodes = &cx.power().switching_nodes;
    !nodes.contains(&l.a)
        && !nodes.contains(&l.b)
        && (l.kind != LinkKind::Resistor || l.ohms.is_none_or(|ohms| ohms <= MAX_FEED_OHMS))
}

/// The nets joined to `net` by anything but a diode, not through the part `without`
pub(crate) fn rail_of(cx: &Ctx, net: NetId, without: Option<PartId>) -> BTreeSet<NetId> {
    rail_beside(cx, net, &without.into_iter().collect())
}

/// [`rail_of`] without several parts
fn rail_beside(cx: &Ctx, net: NetId, without: &BTreeSet<PartId>) -> BTreeSet<NetId> {
    cx.feeds()
        .region([net], &|l: &Link| {
            !without.contains(&l.part) && l.kind != LinkKind::Diode && carries(cx, l)
        })
        .into_keys()
        .collect()
}

/// The largest current the project states for a net itself, without the rest of its rail
pub(crate) fn net_current(cx: &Ctx, net: NetId) -> Option<Stated> {
    Stated::largest(cx, &BTreeSet::from([net]))
}

/// What brings power to a rail
#[derive(Default)]
struct Fed {
    /// A supply made on the board, or a battery
    made: bool,
    /// A connector, which brings power in or takes it out
    connector: bool,
    /// Another rail, through a diode
    diode: bool,
}

impl Fed {
    fn of(cx: &Ctx, rail: &BTreeSet<NetId>, without: &BTreeSet<PartId>) -> Fed {
        let mut fed = Fed::default();
        for net in rail {
            fed.made |= cx.power_tree().made_by(*net).is_some();
            for source in cx.feeds().sources_on(*net) {
                match source.kind {
                    SourceKind::Connector => fed.connector = true,
                    SourceKind::Regulator
                    | SourceKind::LoadSwitch
                    | SourceKind::PowerOut
                    | SourceKind::Battery => fed.made = true,
                }
            }
            fed.diode |= cx.feeds().links_at(*net).any(|l| {
                !without.contains(&l.part) && l.forward == Some(*net) && !rail.contains(&l.a)
            });
        }
        fed
    }

    /// Whether power comes from this rail to `load` through a part of the kind between them
    fn feeds(&self, load: &Fed, kind: LinkKind) -> bool {
        if load.made {
            return false;
        }
        let outside = self.connector || self.diode;
        let beside_supply = load.diode && kind != LinkKind::Diode;
        self.made || (outside && !load.connector && !beside_supply)
    }
}

/// The current through a two-terminal part in series with a supply. `None` when the project states none, when the
/// direction is not clear, and when some of the stated current may take another way.
pub(crate) fn series_current(cx: &Ctx, part: PartId) -> Option<SeriesCurrent> {
    parallel_current(cx, &BTreeSet::from([part]))
}

/// The current through two-terminal parts in parallel, all of them together, as [`series_current`] has it for one.
/// `None` when they are not all between the same two nets, too.
pub(crate) fn parallel_current(cx: &Ctx, parts: &BTreeSet<PartId>) -> Option<SeriesCurrent> {
    let single = |part: &PartId| {
        let mut links = cx.feeds().links.iter().filter(|l| l.part == *part);
        let (Some(link), None) = (links.next(), links.next()) else {
            return None;
        };
        let channels = cx.conduction().edges.iter().filter(|e| e.part == *part);
        (channels.count() == 1).then_some(link)
    };
    let links: Vec<&Link> = parts.iter().map(single).collect::<Option<_>>()?;
    let first = *links.first()?;
    links
        .iter()
        .all(|l| BTreeSet::from([l.a, l.b]) == BTreeSet::from([first.a, first.b]))
        .then(|| current_through(cx, first, parts))?
}

/// The current through a transistor that switches a supply, as [`series_current`] has it for a two-terminal part.
/// `None` for a package with several transistors too.
pub(crate) fn switched_current(cx: &Ctx, part: PartId) -> Option<SeriesCurrent> {
    let mut links = cx.feeds().links.iter().filter(|l| l.part == part);
    let (Some(link), None) = (links.next(), links.next()) else {
        return None;
    };
    let transistors = cx
        .conduction()
        .edges
        .iter()
        .filter(|e| e.part == part && matches!(e.element, Element::Transistor { .. }));
    if link.kind != LinkKind::Transistor || transistors.count() != 1 {
        return None;
    }
    current_through(cx, link, &BTreeSet::from([part]))
}

/// The stated current of the load behind one transistor of a package with several, from its drain or collector to its
/// source or emitter net. The current stated for the supply does not count, because the others of the package may take
/// a part of it. `None` when another transistor may feed the load too.
pub(crate) fn switched_current_in(
    cx: &Ctx,
    part: PartId,
    (a, b): (NetId, NetId),
) -> Option<SeriesCurrent> {
    let parts = BTreeSet::from([part]);
    let transistors = || {
        cx.conduction()
            .edges
            .iter()
            .filter(|e| matches!(e.element, Element::Transistor { .. }))
    };
    let is_own = |e: &Edge| e.part == part && (e.a, e.b) == (a, b);
    if transistors().filter(|e| is_own(e)).count() != 1 {
        return None;
    }
    // The feeds have no link for a package whose pins are `D1`, `S1`, `D2`, `S2`
    let link = Link {
        part,
        kind: LinkKind::Transistor,
        a,
        b,
        ohms: None,
        forward: None,
    };
    let SeriesCurrent { from, to, .. } = current_through(cx, &link, &parts)?;
    let load = rail_beside(cx, to, &parts);
    let beside = transistors().filter(|e| !is_own(e)).any(|e| {
        let far = match (load.contains(&e.a), load.contains(&e.b)) {
            (true, false) => e.b,
            (false, true) => e.a,
            _ => return false,
        };
        !cx.power().is_ground(far)
    });
    if beside {
        return None;
    }
    Some(SeriesCurrent {
        stated: Stated::largest(cx, &load)?,
        from,
        to,
    })
}

/// The stated current through a link that is, with the others of `parts` in parallel, the only way between its two
/// rails
fn current_through(cx: &Ctx, link: &Link, parts: &BTreeSet<PartId>) -> Option<SeriesCurrent> {
    if !carries(cx, link) {
        return None;
    }
    let around = cx.feeds().region([link.a], &|l: &Link| {
        !parts.contains(&l.part) && carries(cx, l)
    });
    if around.contains_key(&link.b) {
        return None;
    }
    let ends = [(link.a, link.b), (link.b, link.a)];
    ends.into_iter()
        .filter(|(from, _)| link.other(*from).is_some())
        .find_map(|(from, to)| {
            let (supply, load) = (rail_beside(cx, from, parts), rail_beside(cx, to, parts));
            if !Fed::of(cx, &supply, parts).feeds(&Fed::of(cx, &load, parts), link.kind) {
                return None;
            }
            let taken = Stated::largest(cx, &load);
            let before: BTreeSet<NetId> = supply
                .iter()
                .copied()
                .filter(|net| cx.project_net(*net).is_some_and(|n| n.current.is_some()))
                .filter(|net| on_the_way(cx, &supply, *net, from, parts))
                .collect();
            let given = Stated::largest(cx, &before).filter(|_| only_way_out(cx, &supply, parts));
            let stated = taken
                .into_iter()
                .chain(given)
                .max_by(|a, b| a.amperes.total_cmp(&b.amperes))?;
            Some(SeriesCurrent { stated, from, to })
        })
}

/// Whether what flows from the supply of a rail to its net `from`, where `parts` are, passes `net`: without `net` no
/// supply is joined to `from`. Any other net of the rail is in a branch beside them.
fn on_the_way(
    cx: &Ctx,
    rail: &BTreeSet<NetId>,
    net: NetId,
    from: NetId,
    parts: &BTreeSet<PartId>,
) -> bool {
    if net == from {
        return true;
    }
    let past = cx.feeds().region([from], &|l: &Link| {
        !parts.contains(&l.part)
            && l.kind != LinkKind::Diode
            && l.a != net
            && l.b != net
            && carries(cx, l)
    });
    !past.into_keys().any(|n| {
        net_pins(cx.board(), n).any(|pin| {
            let other = cx.board().pin(pin).part;
            !parts.contains(&other)
                && cx.fitted(other)
                && !takes_nothing(cx, rail, n, other)
                && supplies_rail(cx, n, pin, other)
        })
    })
}

/// Whether all current of a rail leaves through `parts`: one supply is on it, and besides that nothing that takes
/// more than a measuring divider does
fn only_way_out(cx: &Ctx, rail: &BTreeSet<NetId>, parts: &BTreeSet<PartId>) -> bool {
    let mut supplies = BTreeSet::new();
    rail.iter().all(|net| {
        net_pins(cx.board(), *net).all(|pin| {
            let other = cx.board().pin(pin).part;
            if parts.contains(&other) || !cx.fitted(other) || takes_nothing(cx, rail, *net, other) {
                return true;
            }
            let supply = supplies_rail(cx, *net, pin, other);
            if supply {
                supplies.insert(other);
            }
            supply
        })
    }) && supplies.len() <= 1
}

fn supplies_rail(cx: &Ctx, net: NetId, pin: PinId, part: PartId) -> bool {
    cx.feeds().sources_on(net).iter().any(|s| s.pin == pin)
        || cx
            .power_tree()
            .converters
            .iter()
            .any(|c| c.part == part && c.output == Some(net))
        || cx
            .feeds()
            .links_at(net)
            .any(|l| l.part == part && l.forward == Some(net))
}

/// Whether a part takes no steady current worth counting from `net` out of the rail
fn takes_nothing(cx: &Ctx, rail: &BTreeSet<NetId>, net: NetId, part: PartId) -> bool {
    let inside = cx
        .feeds()
        .links_at(net)
        .any(|l| l.part == part && rail.contains(&l.a) && rail.contains(&l.b));
    inside
        || match cx.classes().get(part) {
            PartClass::Capacitor { .. } | PartClass::TestPoint => true,
            PartClass::Diode {
                kind: Some(DiodeKind::Zener | DiodeKind::Tvs { .. }),
            } => true,
            PartClass::Resistor => cx
                .values()
                .get(part)
                .value
                .is_some_and(|ohms| ohms > MAX_FEED_OHMS),
            // The inductor of the converter that makes the rail
            PartClass::Inductor => cx
                .conduction()
                .edges_at(net)
                .any(|e| e.part == part && cx.power().switching_nodes.contains(&e.far(net))),
            _ => false,
        }
}

/// The nets of a regulator's output rail. `None` when another supply is on the rail too.
pub(crate) fn own_rail(cx: &Ctx, regulator: PartId, output: NetId) -> Option<BTreeSet<NetId>> {
    let rail = rail_of(cx, output, None);
    let alone = rail.iter().all(|net| {
        cx.power_tree()
            .converters
            .iter()
            .all(|c| c.output != Some(*net) || c.part == regulator)
            && cx
                .feeds()
                .sources_on(*net)
                .iter()
                .all(|s| s.part == regulator || s.kind == SourceKind::Connector)
    });
    alone.then_some(rail)
}

/// The current out of a regulator at its output net: the largest one the project states for a net of its rail.
/// `None` when another supply is on the rail too.
pub(crate) fn output_current(cx: &Ctx, regulator: PartId, output: NetId) -> Option<Stated> {
    Stated::largest(cx, &own_rail(cx, regulator, output)?)
}

/// The two ends of a part in series with a supply, whether or not the project states a current
pub(crate) struct SupplySide {
    /// The net on the supply's side
    pub from: NetId,
    /// The net on the load's side
    pub to: NetId,
    /// The nets joined to `from` by anything but a diode
    pub rail: BTreeSet<NetId>,
    /// Another rail feeds this one through a diode
    pub behind_diode: bool,
}

/// Which side of a two-terminal part its supply is on. `None` when that is not clear, and with a way around the part.
pub(crate) fn supply_side(cx: &Ctx, part: PartId) -> Option<SupplySide> {
    let mut links = cx.feeds().links.iter().filter(|l| l.part == part);
    let (Some(link), None) = (links.next(), links.next()) else {
        return None;
    };
    let parts = BTreeSet::from([part]);
    let around = cx
        .feeds()
        .region([link.a], &|l: &Link| l.part != part && carries(cx, l));
    if !carries(cx, link) || around.contains_key(&link.b) {
        return None;
    }
    [(link.a, link.b), (link.b, link.a)]
        .into_iter()
        .filter(|(from, _)| link.other(*from).is_some())
        .find_map(|(from, to)| {
            let rail = rail_beside(cx, from, &parts);
            let supply = Fed::of(cx, &rail, &parts);
            let load = Fed::of(cx, &rail_beside(cx, to, &parts), &parts);
            supply.feeds(&load, link.kind).then_some(SupplySide {
                from,
                to,
                rail,
                behind_diode: supply.diode,
            })
        })
}

/// The hottest ambient the project states, °C
pub(crate) fn hottest_ambient(cx: &Ctx) -> Option<(f64, Provenance)> {
    let (_, max) = cx.config().intent.ambient?;
    let source = Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: "intent.ambient".to_owned(),
    };
    Some((max, source))
}

/// The lowest on-resistance that the datasheet of a MOSFET guarantees at any gate voltage: never too high while the
/// gate voltage is not known
pub(crate) fn least_on_ohms<'c>(cx: &'c Ctx, part: PartId) -> Option<(f64, &'c Figure)> {
    let figures = &cx.part_data().get(part)?.data.figures;
    ["rds_on", "rds_on_4v5", "rds_on_10v"]
        .iter()
        .filter_map(|key| figures.get(*key))
        .filter_map(|figure| Some((figure.max?, figure)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Where a figure of the check's own comes from: the project's setting, else an assumption
pub(crate) fn assumed(cx: &Ctx, meta: &CheckMeta, param: &str) -> Provenance {
    match cx.param_source(meta, param) {
        set @ Provenance::ProjectFile { .. } => set,
        _ => Provenance::Assumed {
            rule: format!("{}.{param}", meta.id),
        },
    }
}

pub(crate) fn datasheet(figure: &Figure) -> Provenance {
    Provenance::Datasheet {
        doc: figure.doc.clone(),
    }
}

/// A computed value to three digits (`41.2 mA`)
pub(crate) fn about(value: f64, unit: Unit) -> String {
    format_si(format!("{value:.2e}").parse().unwrap_or(value), unit)
}

/// The heat of a linear regulator at the current the project states
pub(crate) struct LinearHeat {
    pub watts: f64,
    pub load: Stated,
    /// The nominal voltages it rests on, with their nets and sources
    pub volts: Vec<(NetId, f64, Provenance)>,
}

/// What a linear regulator turns into heat: the drop between its input and output times its stated output current.
/// `None` for another part, without a stated current, and where a voltage is not known.
pub(crate) fn linear_heat(cx: &Ctx, part: PartId) -> Option<LinearHeat> {
    let tree = cx.power_tree();
    let mut own = tree
        .converters
        .iter()
        .filter(|c| c.part == part && c.kind == ConverterKind::Linear);
    // Of a part with two regulators neither share of the heat is the whole
    let (Some(converter), None) = (own.next(), own.next()) else {
        return None;
    };
    let (input, output) = (converter.power_input?, converter.output?);
    let (from, made) = (tree.voltage(input)?, tree.voltage(output)?);
    let (high, low) = (from.value.0.nominal, made.value.0.nominal);
    let load = output_current(cx, part, output).filter(|_| high > low)?;
    Some(LinearHeat {
        watts: (high - low) * load.amperes,
        load,
        volts: vec![
            (input, high, from.source.clone()),
            (output, low, made.source.clone()),
        ],
    })
}
