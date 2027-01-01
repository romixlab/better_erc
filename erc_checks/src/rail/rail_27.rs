//! `RAIL-27` Power selector without a default state

use super::fed::fed_without;
use super::{MAX_FEED, feeds_power, ground_named};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::feed::{Link, power_in_on};
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Rail27;

static META: CheckMeta = CheckMeta {
    id: "RAIL-27",
    category: "RAIL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[MAX_FEED],
};

/// A jumper or header that joins a net to one of its others only once somebody fits or solders it
struct Selector {
    part: PartId,
    /// The net it supplies
    to: NetId,
    /// The nets to choose from
    from: BTreeSet<NetId>,
}

impl Check for Rail27 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets with loads that only selectors bring power to, one finding per net: jumpers drawn open, and headers of
    /// three pins with a source at both ends, where neither the BOM nor a field of the part says what is fitted
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let fitted = cx.view().fitted_components();
        let mut selectors: Vec<Selector> = fitted.flat_map(|part| selector(cx, part)).collect();
        if selectors.is_empty() {
            return Vec::new();
        }
        // A header that chooses nothing is a connector like any other, and may bring power in
        let is_header = |s: &Selector| cx.classes().get(s.part).is_connector();
        let parts =
            |list: &[Selector]| -> BTreeSet<PartId> { list.iter().map(|s| s.part).collect() };
        let without_all = fed_without(cx, &META, &parts(&selectors));
        selectors.retain(|s| {
            let is_choice = s.from.iter().all(|net| without_all.contains_key(net));
            !is_header(s) || is_choice && !without_all.contains_key(&s.to)
        });
        let absent = parts(&selectors);
        let fed = fed_without(cx, &META, &absent);
        let mut by_net: BTreeMap<NetId, Vec<&Selector>> = BTreeMap::new();
        for s in &selectors {
            let has_source = s.from.iter().any(|net| fed.contains_key(net));
            if has_source && !fed.contains_key(&s.to) {
                by_net.entry(s.to).or_default().push(s);
            }
        }
        by_net
            .into_iter()
            .filter_map(|(net, selectors)| finding(cx, net, &selectors, &absent))
            .collect()
    }
}

/// The ways through a part that nothing closes: of a two-pin jumper either side may be the supply, so it gives two
fn selector(cx: &Ctx, part: PartId) -> Vec<Selector> {
    let ways = match cx.classes().get(part) {
        PartClass::Jumper => jumper(cx, part),
        PartClass::Connector {
            kind: None | Some(ConnectorKind::Header),
        } => header(cx, part).into_iter().collect(),
        _ => Vec::new(),
    };
    if ways.is_empty() || says_position(cx, part) || (!is_soldered(cx, part) && has_shunt(cx)) {
        return Vec::new();
    }
    ways
}

fn jumper(cx: &Ctx, part: PartId) -> Vec<Selector> {
    let edges = || cx.conduction().edges.iter().filter(move |e| e.part == part);
    if edges().any(|e| e.element != Element::Switch) {
        return Vec::new();
    }
    let way = |to: NetId, from: BTreeSet<NetId>| Selector { part, to, from };
    let ends: Vec<(NetId, NetId)> = edges().map(|e| (e.a, e.b)).collect();
    match ends[..] {
        // A symbol that does not say whether it is open tells nothing
        [(a, b)] if says_open(cx, part) => {
            vec![way(a, BTreeSet::from([b])), way(b, BTreeSet::from([a]))]
        }
        [(a, b), (c, d)] => {
            let common = if a == c || a == d { a } else { b };
            let mut from = BTreeSet::from([a, b, c, d]);
            from.remove(&common);
            vec![way(common, from)]
        }
        _ => Vec::new(),
    }
}

/// A header of three pins on three nets, the middle one at a voltage that one of the others can give
fn header(cx: &Ctx, part: PartId) -> Option<Selector> {
    let b = cx.board();
    let pins: Vec<PinId> = b.part(part).pins.clone();
    if pins.len() != 3 {
        return None;
    }
    let numbered = |number: &str| {
        let pin = pins.iter().find(|p| b.pin(**p).number == number)?;
        let net = b.pin(*pin).net?;
        (!cx.power().is_ground(net)).then_some(net)
    };
    let (first, to, last) = (numbered("1")?, numbered("2")?, numbered("3")?);
    if first == last || first == to || last == to {
        return None;
    }
    let volts = |net: NetId| cx.power_tree().volts(net);
    let gives = |net: NetId| volts(net).is_none() || volts(net) == volts(to);
    (volts(to).is_none() || gives(first) || gives(last)).then(|| Selector {
        part,
        to,
        from: BTreeSet::from([first, last]),
    })
}

fn finding(
    cx: &Ctx,
    net: NetId,
    selectors: &[&Selector],
    absent: &BTreeSet<PartId>,
) -> Option<Finding> {
    let b = cx.board();
    let feeds_power = feeds_power(cx, &META);
    let pass = |l: &Link| !absent.contains(&l.part) && feeds_power(l);
    let behind = cx.feeds().reach([net], &pass);
    let loads: BTreeSet<PartId> = behind
        .keys()
        .flat_map(|net| power_in_on(cx.view(), *net))
        .filter(|pin| !ground_named(cx, *pin))
        .map(|pin| b.pin(pin).part)
        .collect();
    if loads.is_empty() {
        return None;
    }
    let parts: BTreeSet<PartId> = selectors.iter().map(|s| s.part).collect();
    let from: BTreeSet<NetId> = selectors.iter().flat_map(|s| s.from.clone()).collect();
    let names: Vec<&str> = from.iter().map(|net| b.net(*net).name.as_str()).collect();
    let (who, rail) = (designators(cx, parts.iter().copied()), &b.net(net).name);
    let what = designators(cx, loads.iter().copied());
    let state = if parts
        .iter()
        .all(|part| cx.classes().get(*part).is_connector())
    {
        "nothing says which position is fitted"
    } else if parts.len() == 1 && from.len() == 1 {
        "it is drawn open"
    } else {
        "none of its positions is drawn closed"
    };
    Some(
        cx.finding(&META)
            .net(net)
            .related_parts(parts)
            .related_nets(from.iter().copied())
            .related_parts(loads)
            .message(format!(
                "{rail}, which supplies {what}, gets its power only through {who} from {}, and {state}: a board as built may have no supply there",
                and_list(&names)
            ))
            .input("sources", names.join(", "))
            .fix("a jumper symbol bridged at the default position, a shunt for the header in the BOM, or a 0 Ω resistor fitted at one position and left out at the other")
            .build(),
    )
}

/// Whether the symbol says that a jumper is open
fn says_open(cx: &Ctx, part: PartId) -> bool {
    let symbol = cx.board().part(part).lib_id.to_uppercase();
    symbol.contains("OPEN") || symbol.contains("_NO")
}

/// Whether the jumper is closed with solder, not with a shunt
fn is_soldered(cx: &Ctx, part: PartId) -> bool {
    let symbol = cx.board().part(part).lib_id.to_uppercase();
    symbol.contains("SOLDER")
}

/// Whether a field names the position to fit: `1-2`, `default 2-3`, `closed`
fn says_position(cx: &Ctx, part: PartId) -> bool {
    let fields = &cx.board().part(part).fields;
    let names = fields.iter().map(|f| f.name.as_str());
    names
        .filter(|name| !matches!(*name, "Reference" | "Footprint" | "Datasheet"))
        .filter_map(|name| cx.view().field(part, name))
        .any(names_position)
}

fn names_position(text: &str) -> bool {
    let text = text.to_lowercase();
    let words = ["1-2", "2-3", "default", "closed", "bridged"];
    words.iter().any(|word| text.contains(word))
}

/// Whether the BOM has a shunt for a header: a part without a connected pin that is called so
fn has_shunt(cx: &Ctx) -> bool {
    let b = cx.board();
    let is_loose = |part: PartId| {
        b.part(part)
            .pins
            .iter()
            .all(|pin| b.pin(*pin).net.is_none())
    };
    let called = |part: PartId, field: &str| {
        let text = cx.view().field(part, field).unwrap_or_default();
        let text = text.to_lowercase();
        text.contains("shunt") || text.contains("jumper")
    };
    cx.view().fitted_components().any(|part| {
        cx.view().in_bom(part)
            && is_loose(part)
            && (called(part, "Value") || called(part, "Description"))
    })
}

inventory::submit!(Registered(&Rail27));

#[cfg(test)]
mod tests {
    use super::names_position;

    #[test]
    fn selectors_without_a_default() {
        // The rail of U2 hangs on the header J3 between two sources, that of U4 on two open solder jumpers, that of U5
        // on a solder jumper with three pads, all open. Right: U6 (a solder jumper bridged from 1 to 2), U7 (a
        // bridged one of two pads), U8 (a 0 Ω resistor beside the open jumper), U9 (a header whose field names the
        // position), J8 (a connector that brings in three rails)
        let found = crate::testing::fingerprints(&super::Rail27, "rail-27_power_selectors");
        assert_eq!(
            found,
            [
                "RAIL-27:net +VIN_A",
                "RAIL-27:net +VIN_B",
                "RAIL-27:net +VIN_C",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_shunt_in_the_bom() {
        let found = crate::testing::fingerprints(&super::Rail27, "rail-27_shunt_in_the_bom");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn texts_that_name_a_position() {
        for text in ["JP 1-2", "default: USB", "Closed"] {
            assert!(names_position(text), "{text}");
        }
        for text in ["VIN_SEL", "Conn_01x03", "SolderJumper_3_Open"] {
            assert!(!names_position(text), "{text}");
        }
    }

    #[test]
    fn rails_without_a_voltage_in_their_names() {
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector_Generic:Conn_01x02",
                "PWR",
                &[("Pin_1", "passive", "VIN"), ("Pin_2", "passive", "GND")],
            ),
            (
                "JP1",
                "Jumper:SolderJumper_2_Open",
                "SolderJumper_2_Open",
                &[("A", "passive", "VIN"), ("B", "passive", "VSYS")],
            ),
            (
                "U1",
                "Test:Load",
                "LOAD",
                &[("VDD", "power_in", "VSYS"), ("GND", "power_in", "GND")],
            ),
        ]);
        let report =
            crate::run_with(&[&super::Rail27], &design, &crate::RunOptions::default()).unwrap();
        let [found] = &report.findings[..] else {
            panic!("one finding: {:?}", report.findings);
        };
        assert_eq!(found.fingerprint_names(), "RAIL-27:net VSYS");
    }
}
