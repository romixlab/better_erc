//! `HS-1` PCIe, USB 3 or DP lane with wrong AC coupling capacitors

use super::hs_12::{Bus, Direction, far_lane, lane, names_own_lanes, symbol_text};
use super::pair_links::{MAX_HOPS, end_net, is_usb_connector, line_paths};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::rate::rate_11_supply::database;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode, Path};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::is_high_speed_lane;
use erc_analysis::names::diff_half;
use erc_analysis::value::format_si;
use erc_model::{EcadPinType, NetId, PartId, PinId, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs1;

static META: CheckMeta = CheckMeta {
    id: "HS-1",
    category: "HS",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        MAX_HOPS,
        Param {
            name: "pcie_min",
            default: 75e-9,
            unit: "F",
            doc: "the smallest coupling capacitor of a PCIe lane",
            choices: &[],
        },
        Param {
            name: "pcie_gen3_min",
            default: 176e-9,
            unit: "F",
            doc: "the smallest coupling capacitor of a PCIe lane whose transmitter supports 8 GT/s by its part data",
            choices: &[],
        },
        Param {
            name: "pcie_max",
            default: 265e-9,
            unit: "F",
            doc: "the largest coupling capacitor of a PCIe lane",
            choices: &[],
        },
        Param {
            name: "lane_min",
            default: 75e-9,
            unit: "F",
            doc: "the smallest coupling capacitor of a USB 3 or DisplayPort lane and of DisplayPort AUX",
            choices: &[],
        },
        Param {
            name: "lane_max",
            default: 265e-9,
            unit: "F",
            doc: "the largest coupling capacitor of a USB 3 or DisplayPort main lane",
            choices: &[],
        },
        Param {
            name: "aux_max",
            default: 200e-9,
            unit: "F",
            doc: "the largest coupling capacitor of DisplayPort AUX",
            choices: &[],
        },
        Param {
            name: "sata_max",
            default: 12e-9,
            unit: "F",
            doc: "the largest coupling capacitor of a SATA lane",
            choices: &[],
        },
    ],
};

/// The transmitters of 8 GT/s and more take larger capacitors, in transfers per second
const GEN3_RATE: f64 = 8e9;

const DISPLAY_PORT: &str = "DisplayPort";
const AUX: &str = "DisplayPort AUX";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    /// A transmitter's line without a capacitor
    Missing,
    /// A transmitter's line with several in series
    Doubled,
    /// A capacitor between a receiver and a connector, whose other side has its own
    Receiver,
    /// One capacitor in a line, of a value outside the range of the bus
    Value,
}

/// The part whose pins are judged, the part at the far end, the bus and what is wrong
type Link = (PartId, PartId, &'static str, Fault);

/// A line of a link: the pin at its far end and the capacitors on the way
struct Lane {
    far: PinId,
    caps: Vec<PartId>,
}

impl Check for Hs1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The lane pins of the ICs by their names, followed through capacitors, resistors, chokes and switches to
    /// another IC's lane pin, a USB connector, or a connector whose contacts are named for PCIe or DisplayPort.
    /// A finding needs two lines of a link.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let max_hops = cx.param(&META, "max_hops") as usize;
        let mut wrong: BTreeMap<Link, BTreeMap<PinId, Lane>> = BTreeMap::new();
        for part in cx.view().fitted_components() {
            if !names_own_lanes(cx, part) {
                continue;
            }
            for &pin in &b.part(part).pins {
                let (Some((bus, direction)), Some(net)) = (own_lane(cx, pin), end_net(cx, pin))
                else {
                    continue;
                };
                let paths = line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops);
                // A switch for DP++ leads around the capacitors of AUX
                let coupled: BTreeSet<NetId> = paths
                    .iter()
                    .filter(|path| !capacitors(cx, path).is_empty())
                    .map(|path| path.end)
                    .collect();
                for path in paths {
                    let caps = capacitors(cx, &path);
                    if caps.is_empty() && coupled.contains(&path.end) {
                        continue;
                    }
                    for far in net_pins(b, path.end) {
                        let to = b.pin(far).part;
                        if to == part || !cx.fitted(to) {
                            continue;
                        }
                        let Some(fault) = fault(cx, (pin, bus, direction), far, &caps) else {
                            continue;
                        };
                        let caps = caps.clone();
                        wrong
                            .entry((part, to, bus, fault))
                            .or_default()
                            .entry(pin)
                            .or_insert(Lane { far, caps });
                    }
                }
            }
        }
        wrong
            .into_iter()
            .filter(|(_, lanes)| lanes.len() >= 2)
            .map(|(link, lanes)| finding(cx, link, &lanes))
            .collect()
    }
}

/// The bus and direction of an IC's lane pin; a DisplayPort lane only when the symbol types it as an output
fn own_lane(cx: &Ctx, pin: PinId) -> Option<(&'static str, Direction)> {
    let p = cx.board().pin(pin);
    match lane(&p.name) {
        Some((Bus::Pcie, direction)) => return Some(("PCIe", direction)),
        Some((Bus::Usb3, direction)) => return Some(("USB 3", direction)),
        Some((Bus::Sata, direction)) => return Some(("SATA", direction)),
        None => {}
    }
    if is_aux(&p.name) {
        // Both ends have capacitors, as both send
        return Some((AUX, Direction::Tx));
    }
    let output = matches!(p.etype.get(), Some(EcadPinType::Output));
    (output && is_main_link(&p.name) && is_high_speed_lane(&p.name))
        .then_some((DISPLAY_PORT, Direction::Tx))
}

/// Whether a pin name is a line of DisplayPort's AUX channel: `AUX_CH+`, `DP_AUX_P`, `AUXN`
fn is_aux(name: &str) -> bool {
    let upper = name.to_uppercase();
    let mut words = upper.split(|c: char| !c.is_ascii_alphanumeric());
    words.any(|word| matches!(word, "AUXP" | "AUXN"))
        || (diff_half(name).is_some() && upper.split('_').any(|word| word.starts_with("AUX")))
}

/// Whether a pin name has a word of DisplayPort's main link: `ML0`, `ML_LANE0`
fn is_main_link(name: &str) -> bool {
    name.to_uppercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| word.starts_with("ML"))
}

/// The capacitors on a path
fn capacitors(cx: &Ctx, path: &Path) -> Vec<PartId> {
    let edges = &cx.conduction().edges;
    path.edges
        .iter()
        .map(|i| &edges[*i])
        .filter(|e| matches!(e.element, Element::Capacitor(_)))
        .map(|e| e.part)
        .collect()
}

/// Whether a part is a chip, which has no coupling capacitors inside; a module may
fn is_chip(cx: &Ctx, part: PartId) -> bool {
    cx.classes().get(part).is_ic() && !symbol_text(cx, part).contains("module")
}

/// What is wrong with a line from an IC's lane pin to `far` over so many capacitors
fn fault(
    cx: &Ctx,
    (pin, bus, direction): (PinId, &str, Direction),
    far: PinId,
    caps: &[PartId],
) -> Option<Fault> {
    let b = cx.board();
    let (own, to) = (b.pin(pin).part, b.pin(far).part);
    let name = &b.pin(far).name;
    let connector = cx.classes().get(to).is_connector();
    let ends_there = if !connector {
        // Two ICs, seen from the transmitter
        let received =
            lane(name).is_some_and(|(far_bus, d)| far_bus.name() == bus && d == Direction::Rx);
        received && names_own_lanes(cx, to) && end_net(cx, far).is_some()
    } else if bus == "PCIe" {
        matches!(lane(name), Some((Bus::Pcie, _)))
    } else if bus == "USB 3" {
        is_usb_connector(cx.classes().get(to)) && far_lane(cx, far).is_some()
    } else if bus == "SATA" {
        matches!(lane(name), Some((Bus::Sata, _)))
    } else {
        let text = symbol_text(cx, to);
        let on_contact = if bus == AUX {
            is_aux(name)
        } else {
            is_main_link(name)
        };
        on_contact && (text.contains("displayport") || text.contains("display port"))
    };
    if !ends_there {
        return None;
    }
    if bus == "SATA" {
        // Both sides of a connector may have capacitors, so only their value is judged
        return matches!(caps, [cap] if is_off_range(cx, own, bus, *cap)).then_some(Fault::Value);
    }
    if direction == Direction::Rx {
        return (connector && bus == "PCIe" && !caps.is_empty()).then_some(Fault::Receiver);
    }
    match caps {
        [] if is_chip(cx, own) && (connector || is_chip(cx, to)) => Some(Fault::Missing),
        [] => None,
        [cap] => is_off_range(cx, own, bus, *cap).then_some(Fault::Value),
        _ => Some(Fault::Doubled),
    }
}

/// The settings with the smallest and the largest capacitor in a line that `own` is on
fn limits(cx: &Ctx, own: PartId, bus: &str) -> (Option<&'static str>, &'static str) {
    match bus {
        "PCIe" if supports_gen3(cx, own) => (Some("pcie_gen3_min"), "pcie_max"),
        "PCIe" => (Some("pcie_min"), "pcie_max"),
        "SATA" => (None, "sata_max"),
        AUX => (Some("lane_min"), "aux_max"),
        _ => (Some("lane_min"), "lane_max"),
    }
}

/// Whether the part data says that the PCIe transmitters of a part support 8 GT/s
fn supports_gen3(cx: &Ctx, part: PartId) -> bool {
    let lanes = cx
        .part_data()
        .get(part)
        .and_then(|entry| entry.data.pcie_lanes.as_ref());
    lanes.is_some_and(|lanes| lanes.rate_max >= GEN3_RATE)
}

/// Whether the value of a capacitor is outside the range of the bus; unknown values are not
fn is_off_range(cx: &Ctx, own: PartId, bus: &str, cap: PartId) -> bool {
    let (min, max) = limits(cx, own, bus);
    let min = min.map_or(0.0, |name| cx.param(&META, name));
    // A value read from text may be off its limit by rounding
    let range = min * (1.0 - 1e-9)..=cx.param(&META, max) * (1.0 + 1e-9);
    let value = cx.values().get(cap).value;
    value.is_some_and(|farads| !range.contains(&farads))
}

fn finding(cx: &Ctx, (part, to, bus, fault): Link, lanes: &BTreeMap<PinId, Lane>) -> Finding {
    let b = cx.board();
    let ways: Vec<String> = lanes
        .iter()
        .map(|(pin, l)| format!("{} to {}", shown(b, *pin), shown(b, l.far)))
        .collect();
    let caps: BTreeSet<PartId> = lanes.values().flat_map(|l| l.caps.clone()).collect();
    let cap_names = designators(cx, caps.iter().copied());
    let (own, far) = (&b.part(part).designator, &b.part(to).designator);
    let ways = and_list(&ways);
    let (message, fix) = match fault {
        Fault::Missing => (
            format!("{bus} lines that {own} sends to {far} have no AC coupling capacitors: {ways}"),
            format!("one capacitor in each line that {own} sends, both of a pair side by side"),
        ),
        Fault::Doubled => (
            format!(
                "{bus} lines that {own} sends to {far} have several AC coupling capacitors in series ({cap_names}): {ways}"
            ),
            "keep one capacitor in each line".to_owned(),
        ),
        Fault::Receiver => (
            format!(
                "{bus} lines that {own} receives from {far} have AC coupling capacitors ({cap_names}): {ways}; the transmitter behind the connector has its own"
            ),
            format!("connect the receive lines of {own} to {far} without capacitors"),
        ),
        Fault::Value => {
            let values: BTreeSet<String> = caps
                .iter()
                .filter_map(|cap| cx.values().get(*cap).value)
                .map(|farads| format_si(farads, Unit::Farad))
                .collect();
            let values: Vec<String> = values.into_iter().collect();
            let (min, max) = limits(cx, part, bus);
            let shown = |name| format_si(cx.param(&META, name), Unit::Farad);
            let range = match min {
                Some(min) => format!("{} to {}", shown(min), shown(max)),
                None => format!("at most {}", shown(max)),
            };
            let whose = if min == Some("pcie_gen3_min") {
                "a transmitter for 8 GT/s"
            } else {
                "the bus"
            };
            let fix = match bus {
                "PCIe" => "220 nF in each line, which every PCIe rate takes",
                "SATA" => "10 nF in each line",
                _ => "100 nF in each line",
            };
            (
                format!(
                    "{bus} lines between {own} and {far} have AC coupling capacitors of {} ({cap_names}), {whose} takes {range}: {ways}",
                    and_list(&values)
                ),
                fix.to_owned(),
            )
        }
    };
    let mut f = cx.finding(&META);
    if fault == Fault::Value {
        let (min, max) = limits(cx, part, bus);
        for name in min.into_iter().chain([max]) {
            let shown = format_si(cx.param(&META, name), Unit::Farad);
            f = f.fact(name, shown, cx.param_source(&META, name));
        }
        if min == Some("pcie_gen3_min")
            && let Some(entry) = cx.part_data().get(part)
        {
            f = f.fact("PCIe rate", "8 GT/s or more", database(entry));
        }
    }
    f.parts([part, to])
        .nets(lanes.keys().filter_map(|p| b.pin(*p).net))
        .related_parts(caps)
        .related_pins(lanes.iter().flat_map(|(pin, l)| [*pin, l.far]))
        .message(message)
        .fix(fix)
        .build()
}

inventory::submit!(Registered(&Hs1));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_link_names() {
        assert!(is_main_link("DP_ML0_P") && is_main_link("ML_Lane0+"));
        assert!(!is_main_link("HTML") && !is_main_link("DP_AUX_P"));
        assert!(is_aux("DP_AUX_P") && is_aux("AUX_CH+") && is_aux("AUXN"));
        assert!(!is_aux("AUX") && !is_aux("AUX_IN_L1") && !is_aux("ML_LANE0+"));
    }

    #[test]
    fn coupling_capacitors() {
        // U2 sends to U1 without capacitors, U3 to the slot J1 without and receives with them, U5 to U6 over two,
        // U7 to the USB receptacle J3 and U9 to the DisplayPort connector J5 without. Right: U4 at J2, U8 at J4,
        // U10 at J6, and the module U11, which may have them inside
        let found = crate::testing::fingerprints(&Hs1, "hs-1_coupling_capacitors");
        assert_eq!(
            found,
            [
                "HS-1:net /A_BACK_N|net /A_BACK_P|part U1|part U2",
                "HS-1:net /B_RX_N|net /B_RX_P|part J1|part U3",
                "HS-1:net /B_TX_N|net /B_TX_P|part J1|part U3",
                "HS-1:net /D_TX_N|net /D_TX_P|part U5|part U6",
                "HS-1:net /E_TX_N|net /E_TX_P|part J3|part U7",
                "HS-1:net /G_ML_N|net /G_ML_P|part J5|part U9",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn capacitor_values() {
        // U1 sends to U2 over 10 nF. Right: back over 220 nF, U3 to U4 over 100 nF, and back over capacitors without a
        // value
        let found = crate::testing::fingerprints(&Hs1, "hs-1_capacitor_values");
        assert_eq!(
            found,
            ["HS-1:net /A_TX_N|net /A_TX_P|part U1|part U2"],
            "{found:?}"
        );
    }

    #[test]
    fn capacitor_values_by_bus() {
        // U1, which supports 8 GT/s, sends to J1 over 100 nF; U3 to the USB connector J3 over 10 nF; U5 to the
        // DisplayPort connector J5 over 1 µF, with AUX over nothing; U7 to the SATA connector J7 over 100 nF.
        // Right: U2 like U1 over 220 nF, U4 over 100 nF, U6 over 100 nF with a switch around the capacitors of AUX,
        // U8 over 10 nF
        let found = crate::testing::fingerprints(&Hs1, "hs-1_values_by_bus");
        assert_eq!(
            found,
            [
                "HS-1:net /A_TX_N|net /A_TX_P|part J1|part U1",
                "HS-1:net /C_TX_N|net /C_TX_P|part J3|part U3",
                "HS-1:net /E_AUX_N|net /E_AUX_P|part J5|part U5",
                "HS-1:net /E_ML_N|net /E_ML_P|part J5|part U5",
                "HS-1:net /G_RX_N|net /G_RX_P|net /G_TX_N|net /G_TX_P|part J7|part U7",
            ],
            "{found:?}"
        );
    }
}
