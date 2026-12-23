//! `HS-8` Protection part with too much capacitance for the line it is on

use super::hs_12::{Bus, lane};
use super::hs_hdmi::{HdmiContact, hdmi_contact};
use super::pair_links::{MAX_HOPS, UsbPort, is_usb_connector, line_paths, usb_ports};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Mode};
use erc_analysis::connector::{TypeCPin, type_c_pin};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Hs8;

static META: CheckMeta = CheckMeta {
    id: "HS-8",
    category: "HS",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        MAX_HOPS,
        Param {
            name: "series_max",
            default: 100.0,
            unit: "ohm",
            doc: "the largest resistance between a USB transceiver and a protection part on its line",
            choices: &[],
        },
        Param {
            name: "high_speed_rate",
            default: 480e6,
            unit: "bit/s",
            doc: "the bit rate from which a USB 2.0 port is judged",
            choices: &[],
        },
        Param {
            name: "usb2_max",
            default: 4e-12,
            unit: "F",
            doc: "the highest capacitance that protection parts may add to a line of a USB 2.0 high-speed port",
            choices: &[],
        },
        Param {
            name: "hdmi_max",
            default: 1.2e-12,
            unit: "F",
            doc: "the highest capacitance that protection parts may add to a TMDS line of HDMI",
            choices: &[],
        },
        Param {
            name: "lane_max",
            default: 0.5e-12,
            unit: "F",
            doc: "the highest capacitance that protection parts may add to a line of a USB 3 or PCIe lane",
            choices: &[],
        },
    ],
};

/// The bus a net belongs to, the setting with its limit, and the connector or IC its line goes to
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Line {
    bus: &'static str,
    limit: &'static str,
    at: Option<PartId>,
}

/// A protection part on one net of a line
#[derive(Clone, Copy)]
struct Shunt<'a> {
    part: PartId,
    net: NetId,
    entry: &'a str,
    figure: &'a Figure,
}

impl Shunt<'_> {
    fn farads(&self) -> f64 {
        farads(self.figure).unwrap_or_default()
    }
}

/// The capacitance a part adds to each line: the typical one, else the highest
fn farads(figure: &Figure) -> Option<f64> {
    figure.typ.or(figure.max)
}

/// The protection parts that load the lines of one port in the same way
#[derive(Default)]
struct Load<'a> {
    parts: BTreeSet<PartId>,
    nets: BTreeSet<NetId>,
    /// By database entry, for the parts on one line
    figures: BTreeMap<&'a str, &'a Figure>,
}

impl Check for Hs8 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Parts whose data states the capacitance they add to a line, on USB 2.0 ports known to run at high speed, HDMI
    /// pairs, and USB 3 and PCIe lanes: those above the limit on their own, else all of a line that are above it
    /// together
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut loads: BTreeMap<(Line, Vec<&str>), Load> = BTreeMap::new();
        for ((line, _), shunts) in shunts(cx) {
            let limit = cx.param(&META, line.limit);
            let mut groups: Vec<(Vec<&str>, Vec<Shunt>)> = shunts
                .iter()
                .filter(|s| s.farads() > limit)
                .map(|s| (vec![s.entry], vec![*s]))
                .collect();
            if groups.is_empty() && total(&shunts) > limit * (1.0 + ROUNDING) {
                let one_each: BTreeMap<PartId, &str> =
                    shunts.iter().map(|s| (s.part, s.entry)).collect();
                let mut entries: Vec<&str> = one_each.into_values().collect();
                entries.sort_unstable();
                groups.push((entries, shunts));
            }
            for (entries, shunts) in groups {
                let load = loads.entry((line, entries)).or_default();
                load.parts.extend(shunts.iter().map(|s| s.part));
                load.nets.extend(shunts.iter().map(|s| s.net));
                load.figures
                    .extend(shunts.iter().map(|s| (s.entry, s.figure)));
            }
        }
        loads
            .into_iter()
            .map(|((line, entries), load)| finding(cx, line, &entries, load))
            .collect()
    }
}

/// The share of a limit that a sum may be above it by rounding alone
const ROUNDING: f64 = 1e-9;

/// The capacitance of the parts together, each part once
fn total(shunts: &[Shunt]) -> f64 {
    let each: BTreeMap<PartId, f64> = shunts.iter().map(|s| (s.part, s.farads())).collect();
    each.values().sum()
}

/// The protection parts with a stated capacitance on the lines that are judged, by line: its bus, and the net that
/// stands for all nets of the line
fn shunts<'a>(cx: &'a Ctx) -> BTreeMap<(Line, NetId), Vec<Shunt<'a>>> {
    let b = cx.board();
    let usb = usb_lines(cx);
    let mut out: BTreeMap<(Line, NetId), Vec<Shunt>> = BTreeMap::new();
    for part in cx.view().fitted_components() {
        let Some(entry) = cx.part_data().get(part) else {
            continue;
        };
        let figure = entry.data.figures.get("line_capacitance");
        let Some(figure) = figure.filter(|f| farads(f).is_some()) else {
            continue;
        };
        let nets: BTreeSet<NetId> = b
            .part(part)
            .pins
            .iter()
            .filter_map(|p| b.pin(*p).net)
            .filter(|n| !cx.power().is_power_net(*n))
            .collect();
        for net in nets {
            let line = usb.get(&net).copied().or_else(|| lane_line(cx, net, part));
            let Some(line) = line else {
                continue;
            };
            out.entry((line, whole_line(cx, net)))
                .or_default()
                .push(Shunt {
                    part,
                    net,
                    entry: entry.entry.as_str(),
                    figure,
                });
        }
    }
    out
}

/// The first of the nets that chokes, series capacitors, fuses and 0 Ω links make one line with `net`. A resistor
/// parts two loads, and so does a switch: it connects one of several lines at a time.
fn whole_line(cx: &Ctx, net: NetId) -> NetId {
    let max_hops = cx.param(&META, "max_hops") as usize;
    let edges = &cx.conduction().edges;
    line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops)
        .into_iter()
        .filter(|path| {
            path.edges.iter().all(|i| match edges[*i].element {
                Element::Resistor(ohms) => ohms.is_some_and(|r| r <= 0.0),
                Element::Switch | Element::PassGate => false,
                _ => true,
            })
        })
        .map(|path| path.end)
        .min()
        .unwrap_or(net)
}

/// The lines of the USB 2.0 ports that run at high speed, by the project file's speed of a line, else by the part
/// data of the transceivers
fn usb_lines(cx: &Ctx) -> BTreeMap<NetId, Line> {
    let max_hops = cx.param(&META, "max_hops") as usize;
    let series_max = cx.param(&META, "series_max");
    let mut out = BTreeMap::new();
    for port in usb_ports(cx, max_hops) {
        let nets: BTreeSet<NetId> = port
            .lines
            .iter()
            .flat_map(|l| line_paths(cx, l.net, &[Mode::Logic], max_hops))
            .filter(|p| p.ohms.is_none_or(|o| o <= series_max))
            .map(|p| p.end)
            .collect();
        let fast = rate(cx, &port, &nets).is_some_and(|r| r >= cx.param(&META, "high_speed_rate"));
        if !fast {
            continue;
        }
        for net in nets {
            out.entry(net).or_insert(Line {
                bus: "USB 2.0 high-speed",
                limit: "usb2_max",
                at: Some(port.far),
            });
        }
    }
    out
}

/// The bit rate a port may run at; `None` when an IC at one end does not state it
fn rate(cx: &Ctx, port: &UsbPort, nets: &BTreeSet<NetId>) -> Option<f64> {
    let stated = nets
        .iter()
        .filter_map(|n| cx.project_net(*n)?.speed)
        .reduce(f64::max);
    if stated.is_some() {
        return stated;
    }
    let of = |part: PartId| cx.part_data().get(part)?.data.figures.get("usb_rate")?.max;
    let own = of(port.phy)?;
    if cx.classes().get(port.far).is_connector() {
        Some(own)
    } else {
        Some(own.min(of(port.far)?))
    }
}

/// The HDMI pair or lane a net is one line of, by an HDMI connector's contact, the net's name or the name of a pin on
/// it that is not the protection part's
fn lane_line(cx: &Ctx, net: NetId, protection: PartId) -> Option<Line> {
    let b = cx.board();
    let max_hops = cx.param(&META, "max_hops") as usize;
    let others = || net_pins(b, net).filter(move |p| b.pin(*p).part != protection);
    let name = b.net(net).name.rsplit('/').next().unwrap_or_default();
    let superspeed = others().any(|p| {
        is_usb_connector(cx.classes().get(b.pin(p).part))
            && type_c_pin(b.pin(p)) == Some(TypeCPin::SuperSpeed)
    });
    let (bus, limit) = if others().any(|p| hdmi_contact(cx, p) == Some(HdmiContact::Tmds)) {
        ("HDMI", "hdmi_max")
    } else if superspeed {
        ("USB 3", "lane_max")
    } else {
        let (bus, _) = lane(name).or_else(|| others().find_map(|p| lane(&b.pin(p).name)))?;
        if bus == Bus::Sata {
            return None;
        }
        (bus.name(), "lane_max")
    };
    let at = line_paths(cx, net, &[Mode::Logic, Mode::Ac], max_hops)
        .iter()
        .flat_map(|path| net_pins(b, path.end))
        .map(|p| b.pin(p).part)
        .find(|p| *p != protection && cx.fitted(*p) && cx.classes().get(*p).is_connector());
    Some(Line { bus, limit, at })
}

/// The finding on parts of one kind above the limit, or on several that are above it together: `entries` has one name
/// for each part on a line
fn finding(cx: &Ctx, line: Line, entries: &[&str], load: Load) -> Finding {
    let b = cx.board();
    let limit = cx.param(&META, line.limit);
    let sum: f64 = entries
        .iter()
        .filter_map(|entry| farads(load.figures.get(entry)?))
        .sum();
    let (has, most) = (format_si(sum, Unit::Farad), format_si(limit, Unit::Farad));
    let at = line.at.map_or_else(String::new, |part| {
        format!(" at {}", b.part(part).designator)
    });
    let names = designators(cx, load.parts.iter().copied());
    let together = if entries.len() > 1 { " together" } else { "" };
    let kinds: Vec<&str> = load.figures.keys().copied().collect();
    let fix = if entries.len() > 1 {
        "keep one protection part on each line, the one at the connector".to_owned()
    } else {
        format!(
            "take a protection part that its datasheet rates for {}, and place it at the connector",
            line.bus
        )
    };
    let mut f = cx
        .finding(&META)
        .parts(load.parts)
        .nets(load.nets)
        .related_parts(line.at)
        .message(format!(
            "{names} ({}): {has}{together} on each protected line of the {} link{at}, over the {most} that such a line takes",
            kinds.join(", "),
            line.bus
        ));
    for (entry, figure) in load.figures {
        let own = farads(figure).unwrap_or_default();
        f = f
            .fact(
                format!("{entry} line capacitance"),
                format_si(own, Unit::Farad),
                Provenance::Datasheet {
                    doc: figure.doc.clone(),
                },
            )
            .input(format!("{entry}.line_capacitance"), own);
    }
    f.fact(
        format!("{} limit", line.bus),
        most,
        cx.param_source(&META, line.limit),
    )
    .input(line.limit, limit)
    .fix(fix)
    .build()
}

inventory::submit!(Registered(&Hs8));

#[cfg(test)]
mod tests {
    #[test]
    fn protection_capacitance() {
        // 152 pF parts on the high-speed ports J1 (by U1's data) and J4 (by the project file) and on a pair of the
        // HDMI connector J5, 0.8 pF on the USB 3 lane at J6. Right: 0.8 pF at J2 and on the other HDMI pairs, and
        // 152 pF at the full-speed port J3. At the HDMI connector J7, two parts of 0.8 pF on pair 0 are over the limit
        // together; pair 1 has one of them
        let found = crate::testing::fingerprints(&super::Hs8, "hs-8_line_capacitance");
        assert_eq!(
            found,
            [
                "HS-8:net /A_DM|net /A_DP|part D1|part D2",
                "HS-8:net /D_DM|net /D_DP|part D6|part D7",
                "HS-8:net /E_D0_N|net /E_D0_P|part D8|part D9",
                "HS-8:net /F_TX_N|net /F_TX_P|part D11",
                "HS-8:net /G_D0_N|net /G_D0_P|part D12|part D13",
            ],
            "{found:?}"
        );
    }
}
