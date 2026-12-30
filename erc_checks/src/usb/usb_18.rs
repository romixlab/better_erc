//! `USB-18` CC or SBU protection clamps in range or loads the line

use super::usb_vbus::cc_pulls;
use super::usb_vbus_ports::{PD_VBUS_MAX, PortVbus, VBUS_MAX, cc_controllers, port_vbus};
use super::{cc_path, connected, type_c, vbus_nets};
use crate::component::SAME_REL;
use crate::conn::circuit_protect::{Threshold, protectors, volts_shown};
use crate::conn::protect::{NO_OHMS, Stated, clamps_on, joined, named, net_names, stays_off_at};
use crate::meta::*;
use crate::rate::rate_11_supply::part_number;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::connector::{TypeCPin, is_plug, type_c_pins};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Usb18;

static META: CheckMeta = CheckMeta {
    id: "USB-18",
    category: "USB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &["USB-2"],
    params: &[
        VBUS_MAX,
        PD_VBUS_MAX,
        Param {
            name: "vconn_max",
            default: 5.5,
            unit: "V",
            doc: "the highest VCONN that a CC contact carries (USB Type-C)",
            choices: &[],
        },
        Param {
            name: "cc_capacitance_max",
            default: 600e-12,
            unit: "F",
            doc: "the most capacitance on a CC line for Power Delivery signalling (cReceiver)",
            choices: &[],
        },
        Param {
            name: "cc_capacitance_min",
            default: 200e-12,
            unit: "F",
            doc: "the least capacitance on a CC line for Power Delivery signalling (cReceiver)",
            choices: &[],
        },
    ],
};

/// What a clamp right on a contact has to stay off at
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Seen {
    /// VCONN, in normal operation
    Vconn,
    /// VBUS, through a short to the contact beside it
    VbusShort,
}

/// Whether VCONN can be on a CC contact: the VCONN contact of a plug, or a controller with a connected VCONN pin on
/// the line
fn carries_vconn(cx: &Ctx, connector: PartId, role: TypeCPin, net: NetId) -> bool {
    let b = cx.board();
    if is_plug(b, connector) {
        return role == TypeCPin::Cc2;
    }
    matches!(role, TypeCPin::Cc1 | TypeCPin::Cc2)
        && cc_controllers(cx, &cc_path(cx, net)).iter().any(|c| {
            b.part(c.part).pins.iter().any(|p| {
                b.pin(*p).name.to_uppercase().starts_with("VCONN") && connected(cx, *p).is_some()
            })
        })
}

/// The clamps of one part number on the contacts of a connector that conduct below a voltage the contact sees
struct Low {
    floor: Stated,
    seen: BTreeSet<Seen>,
    parts: BTreeSet<PartId>,
    contacts: BTreeSet<PinId>,
}

/// The clamps with no resistor between them and a CC or SBU contact, by part number, that conduct in range
fn low_clamps<'a>(cx: &Ctx<'a>, connector: PartId, vbus: &PortVbus) -> BTreeMap<&'a str, Low> {
    let vconn = cx.param(&META, "vconn_max");
    // Without a higher VBUS a short puts no more than 5 V on the contact
    let short = (vbus.volts > cx.param(&META, VBUS_MAX.name)).then_some(vbus.volts);
    let mut out: BTreeMap<&str, Low> = BTreeMap::new();
    for role in [
        TypeCPin::Cc1,
        TypeCPin::Cc2,
        TypeCPin::Sbu { row_b: false },
        TypeCPin::Sbu { row_b: true },
    ] {
        for contact in type_c_pins(cx.board(), connector, role) {
            let Some(net) = connected(cx, contact).filter(|n| !cx.power().is_power_net(*n)) else {
                continue;
            };
            let vconn = carries_vconn(cx, connector, role, net).then_some(vconn);
            for clamp in joined(cx, net, NO_OHMS)
                .into_keys()
                .flat_map(|n| clamps_on(cx, n))
            {
                let Some(floor) = stays_off_at(cx, &clamp).filter(|_| !clamp.reversed) else {
                    continue;
                };
                let seen: BTreeSet<Seen> = [(Seen::Vconn, vconn), (Seen::VbusShort, short)]
                    .into_iter()
                    .filter(|(_, volts)| volts.is_some_and(|v| floor.volts < v * (1.0 - SAME_REL)))
                    .map(|(seen, _)| seen)
                    .collect();
                if seen.is_empty() {
                    continue;
                }
                let low = out
                    .entry(part_number(cx, clamp.part))
                    .or_insert_with(|| Low {
                        floor,
                        seen: BTreeSet::new(),
                        parts: BTreeSet::new(),
                        contacts: BTreeSet::new(),
                    });
                low.seen.extend(seen);
                low.parts.insert(clamp.part);
                low.contacts.insert(contact);
            }
        }
    }
    out
}

fn low_finding(cx: &Ctx, connector: PartId, vbus: &PortVbus, low: &Low) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let vconn = cx.param(&META, "vconn_max");
    let contacts: Vec<PinId> = low.contacts.iter().copied().collect();
    let mut why = Vec::new();
    let mut f = cx
        .finding(&META)
        .part(connector)
        .parts(low.parts.iter().copied())
        .related_pins(contacts.iter().copied())
        .fact(
            "standoff voltage",
            low.floor.shown(),
            low.floor.source.clone(),
        )
        .input("standoff", low.floor.volts);
    if low.seen.contains(&Seen::Vconn) {
        why.push(format!("VCONN goes up to {}", volts(vconn)));
        f = f
            .fact(
                "highest VCONN",
                volts(vconn),
                cx.param_source(&META, "vconn_max"),
            )
            .input("vconn", vconn);
    }
    if low.seen.contains(&Seen::VbusShort) {
        why.push(format!(
            "a short to the VBUS contact beside it puts up to {} there, which drives the clamp until it fails",
            volts(vbus.volts)
        ));
        f = f
            .related_nets(vbus_nets(cx, connector))
            .related_parts(vbus.controllers.iter().copied())
            .fact("highest VBUS", volts(vbus.volts), vbus.source.clone())
            .input("vbus", vbus.volts);
    }
    let verb = if low.parts.len() == 1 {
        "stays"
    } else {
        "stay"
    };
    f.message(format!(
        "Type-C {}: {} on {} {verb} off only up to {}, but {}",
        b.part(connector).designator,
        named(cx, &low.parts),
        pin_list(cx, &contacts),
        volts(low.floor.volts),
        why.join(", and "),
    ))
    .fix("protection with a standoff voltage above the highest VBUS on CC and SBU, or a Type-C port protector")
    .build()
}

/// A port protector that may cut VCONN off, with the contacts it stands behind
struct Cuts {
    /// It is surely closed only below this
    lowest: f64,
    threshold: Threshold,
    source: Provenance,
    contacts: BTreeSet<PinId>,
}

/// The protectors on the CC lines that carry VCONN whose circuit may open below the highest VCONN, by part
fn cuts_vconn(cx: &Ctx, connector: PartId) -> BTreeMap<PartId, Cuts> {
    let vconn = cx.param(&META, "vconn_max");
    let mut out: BTreeMap<PartId, Cuts> = BTreeMap::new();
    for role in [TypeCPin::Cc1, TypeCPin::Cc2] {
        for contact in type_c_pins(cx.board(), connector, role) {
            let Some(net) = connected(cx, contact).filter(|n| !cx.power().is_power_net(*n)) else {
                continue;
            };
            if !carries_vconn(cx, connector, role, net) {
                continue;
            }
            let line = cc_path(cx, net);
            for protector in line.iter().flat_map(|n| protectors(cx, *n)) {
                let threshold = protector.threshold(cx);
                let Some((lowest, threshold)) = threshold.and_then(|t| Some((t.lowest?, t))) else {
                    continue;
                };
                if lowest >= vconn * (1.0 - SAME_REL) {
                    continue;
                }
                let cuts = out.entry(protector.part).or_insert_with(|| Cuts {
                    lowest,
                    threshold: threshold.clone(),
                    source: protector.inner.source(),
                    contacts: BTreeSet::new(),
                });
                if lowest < cuts.lowest {
                    cuts.lowest = lowest;
                    cuts.threshold = threshold;
                    cuts.source = protector.inner.source();
                }
                cuts.contacts.insert(contact);
            }
        }
    }
    out
}

fn cuts_finding(cx: &Ctx, connector: PartId, part: PartId, cuts: &Cuts) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let vconn = cx.param(&META, "vconn_max");
    let contacts: Vec<PinId> = cuts.contacts.iter().copied().collect();
    let name = &b.part(part).designator;
    cx.finding(&META)
        .part(connector)
        .part(part)
        .related_pins(contacts.iter().copied())
        .message(format!(
            "Type-C {}: {name} on {} may open from {} on, but VCONN goes up to {}: it cuts off the supply of an active \
             cable",
            b.part(connector).designator,
            pin_list(cx, &contacts),
            volts(cuts.lowest),
            volts(vconn),
        ))
        .fact(
            format!("lowest voltage at which {name} opens"),
            volts_shown(cuts.lowest, &cuts.threshold.doc),
            cuts.source.clone(),
        )
        .fact(
            "highest VCONN",
            volts(vconn),
            cx.param_source(&META, "vconn_max"),
        )
        .input("opens", cuts.lowest)
        .input("vconn", vconn)
        .fix("a line of the port protector that is made for CC and stays closed up to the highest VCONN")
        .build()
}

/// What loads one CC line
#[derive(Default)]
struct Load {
    farads: f64,
    parts: BTreeSet<PartId>,
}

/// The capacitors to ground on a CC line, and the clamps, protectors and controllers whose capacitance the part
/// database has
fn load(cx: &Ctx, line: &BTreeSet<NetId>) -> Load {
    let mut out = Load::default();
    for net in line {
        for edge in cx.conduction().edges_at(*net) {
            if let Element::Capacitor(Some(farads)) = edge.element
                && cx.power().is_ground(edge.far(*net))
            {
                out.farads += farads;
                out.parts.insert(edge.part);
            }
        }
        for clamp in clamps_on(cx, *net) {
            let farads = cx
                .part_data()
                .get(clamp.part)
                .and_then(|entry| entry.data.figures.get("line_capacitance"))
                .and_then(|f| f.typ.or(f.max));
            if let Some(farads) = farads {
                out.farads += farads;
                out.parts.insert(clamp.part);
            }
        }
    }
    for part in parts_on(cx, line) {
        if let Some(farads) = cc_figure(cx, part).and_then(|f| f.typ.or(f.max)) {
            out.farads += farads;
            out.parts.insert(part);
        }
    }
    out
}

/// The fitted parts with a pin on a line
fn parts_on(cx: &Ctx, line: &BTreeSet<NetId>) -> BTreeSet<PartId> {
    let b = cx.board();
    line.iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part))
        .collect()
}

/// What a protector or controller puts on a CC line, by its part data
fn cc_figure<'c>(cx: &'c Ctx, part: PartId) -> Option<&'c Figure> {
    cx.part_data().get(part)?.data.figures.get("cc_capacitance")
}

/// The most capacitance on a CC line at a UCPD, whose guide asks for a capacitor there: `None` when a part on the line
/// has one that nothing states
fn at_most(cx: &Ctx, line: &BTreeSet<NetId>, ucpd: &BTreeSet<PartId>) -> Option<f64> {
    let mut sum = 0.0;
    for net in line {
        for edge in cx.conduction().edges_at(*net) {
            if let Element::Capacitor(farads) = edge.element {
                sum += farads?;
            }
        }
    }
    for part in parts_on(cx, line) {
        let class = cx.classes().get(part);
        if ucpd.contains(&part)
            || class.is_connector()
            || class.is_resistor()
            || class.is_dc_tie()
            || matches!(class, PartClass::Capacitor { .. } | PartClass::TestPoint)
        {
            continue;
        }
        let entry = cx.part_data().get(part)?;
        let figures = &entry.data.figures;
        let figure = figures
            .get("cc_capacitance")
            .or_else(|| figures.get("line_capacitance"))?;
        sum += figure.max.or(figure.typ)?;
    }
    Some(sum)
}

/// The finding on the CC lines of a connector at the UCPD of an MCU that carry too little capacitance, if any. With a
/// fixed Rd or Rp on the board the UCPD may only measure the line and send no messages, so such a port is left out.
fn too_little(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let pulls = cc_pulls(cx, connector);
    if !pulls.up.is_empty() || !pulls.down.is_empty() {
        return None;
    }
    let b = cx.board();
    let min = cx.param(&META, "cc_capacitance_min");
    let farads = |v: f64| format_si(v, Unit::Farad);
    let roles: &[TypeCPin] = if is_plug(b, connector) {
        &[TypeCPin::Cc1]
    } else {
        &[TypeCPin::Cc1, TypeCPin::Cc2]
    };
    let mut under: BTreeMap<NetId, f64> = BTreeMap::new();
    let mut controllers: BTreeSet<PartId> = BTreeSet::new();
    for contact in roles
        .iter()
        .flat_map(|role| type_c_pins(b, connector, *role))
    {
        let Some(net) = connected(cx, contact).filter(|n| !cx.power().is_power_net(*n)) else {
            continue;
        };
        let line = cc_path(cx, net);
        let own = cc_controllers(cx, &line);
        if own.is_empty() || own.iter().any(|c| !c.ucpd) {
            continue;
        }
        let own: BTreeSet<PartId> = own.into_iter().map(|c| c.part).collect();
        if let Some(sum) = at_most(cx, &line, &own).filter(|sum| *sum < min * (1.0 - SAME_REL)) {
            under.insert(net, sum);
            controllers.extend(own);
        }
    }
    let highest = under.values().copied().reduce(f64::max)?;
    let nets: BTreeSet<NetId> = under.keys().copied().collect();
    let has = if highest > 0.0 {
        format!("carry at most {}", farads(highest))
    } else {
        "carry no capacitor".to_owned()
    };
    let mut f = cx
        .finding(&META)
        .part(connector)
        .nets(nets.iter().copied())
        .related_parts(controllers.iter().copied())
        .message(format!(
            "Type-C {}: the CC lines to {} {has} ({}), less than the {} that Power Delivery signalling needs: noise \
             gets into the messages",
            b.part(connector).designator,
            designators(cx, controllers),
            net_names(cx, &nets),
            farads(min),
        ))
        .fact(
            "least capacitance on a CC line",
            farads(min),
            cx.param_source(&META, "cc_capacitance_min"),
        );
    for (net, sum) in &under {
        f = f.input(&b.net(*net).name, *sum);
    }
    Some(
        f.fix(
            "390 pF to ground on each CC line at the connector (ST AN5225), less what a port protector there adds",
        )
        .build(),
    )
}

/// The finding on the CC lines of a connector with a controller that carry too much capacitance, if any
fn capacitance(cx: &Ctx, connector: PartId) -> Option<Finding> {
    let b = cx.board();
    let max = cx.param(&META, "cc_capacitance_max");
    let farads = |v: f64| format_si(v, Unit::Farad);
    let mut over: BTreeMap<NetId, Load> = BTreeMap::new();
    let is_plug = is_plug(b, connector);
    for role in [TypeCPin::Cc1, TypeCPin::Cc2] {
        // A plug signals on its one CC contact
        if is_plug && role == TypeCPin::Cc2 {
            continue;
        }
        for contact in type_c_pins(b, connector, role) {
            if let Some(net) = connected(cx, contact).filter(|n| !cx.power().is_power_net(*n)) {
                let line = cc_path(cx, net);
                // Without a controller nothing signals on the line
                if cc_controllers(cx, &line).is_empty() {
                    continue;
                }
                let load = load(cx, &line);
                if load.farads > max * (1.0 + SAME_REL) {
                    over.insert(net, load);
                }
            }
        }
    }
    let highest = over.values().map(|l| l.farads).fold(0.0, f64::max);
    if over.is_empty() {
        return None;
    }
    let nets: BTreeSet<NetId> = over.keys().copied().collect();
    let parts: BTreeSet<PartId> = over.values().flat_map(|l| &l.parts).copied().collect();
    let mut f = cx
        .finding(&META)
        .part(connector)
        .nets(nets.iter().copied())
        .related_parts(parts.iter().copied())
        .message(format!(
            "Type-C {}: {} put {} on {}, more than the {} that Power Delivery signalling allows on a CC line",
            b.part(connector).designator,
            designators(cx, parts),
            farads(highest),
            net_names(cx, &nets),
            farads(max),
        ))
        .fact(
            "most capacitance on a CC line",
            farads(max),
            cx.param_source(&META, "cc_capacitance_max"),
        );
    for (net, load) in &over {
        f = f.input(&b.net(*net).name, load.farads);
    }
    Some(
        f.fix("less capacitance on CC, 200 pF to 600 pF in all: one capacitor per line, and protection with a few picofarads")
            .build(),
    )
}

impl Check for Usb18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The protection on the CC and SBU contacts of each Type-C connector: a TVS or zener right on a contact that
    /// conducts below VCONN or below the highest VBUS, one finding per connector and part number, a port protector whose
    /// circuit opens below VCONN on a line that carries it, one per connector and part, and the capacitance to ground of
    /// the CC lines, one finding per connector for too much and one for too little
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            let vbus = port_vbus(cx, connector, &META);
            out.extend(
                low_clamps(cx, connector, &vbus)
                    .values()
                    .map(|low| low_finding(cx, connector, &vbus, low)),
            );
            out.extend(
                cuts_vconn(cx, connector)
                    .iter()
                    .map(|(part, cuts)| cuts_finding(cx, connector, *part, cuts)),
            );
            out.extend(capacitance(cx, connector));
            out.extend(too_little(cx, connector));
        }
        out
    }
}

inventory::submit!(Registered(&Usb18));

#[cfg(test)]
mod tests {
    #[test]
    fn low_clamps_and_capacitance() {
        // J1 (20 V by the project file) with 5 V clamps on CC and SBU; J2 (5 V, a plug) with one on VCONN; J3 with
        // a controller, 470 pF and a 152 pF clamp per CC line. Quiet: J4 (20 V, 24 V clamps, a controller, 330 pF), J5
        // (5 V, 5 V clamps)
        let found = crate::testing::fingerprints(&super::Usb18, "usb-18_cc_protection");
        assert_eq!(
            found,
            [
                "USB-18:net /CC1_3|net /CC2_3|part J3",
                "USB-18:part D1|part D2|part D3|part D4|part J1",
                "USB-18:part D5|part J2",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_ucpd_port_without_capacitors() {
        // J1 straight to U1. Right: J2 with 220 pF and the protector U2, J3 with 390 pF
        let found = crate::testing::fingerprints(&super::Usb18, "usb-18_ucpd_capacitance");
        assert_eq!(found, ["USB-18:net /CC1_1|net /CC2_1|part J1"], "{found:?}");
    }

    #[test]
    fn ports_with_a_resistor_on_cc() {
        // No port has a capacitor. J2 has 22 Ω in series with its lines; J3 has a fixed Rp and is left out
        let found = crate::testing::fingerprints(&super::Usb18, "usb-20_dead_battery");
        let has = |port: &str| found.iter().any(|f| f.ends_with(&format!("|part {port}")));
        assert!(has("J2"), "{found:?}");
        assert!(!has("J3"), "{found:?}");
    }

    /// The findings on a port whose CC1 goes to an MCU's UCPD with this capacitor on it, behind the protector `U2` or
    /// not
    fn at_a_ucpd(capacitor: &str, protected: bool) -> Vec<String> {
        at_a_ucpd_with(capacitor, protected, None)
    }

    /// [`at_a_ucpd`] with a resistor of this value from CC1 to ground
    fn at_a_ucpd_with(capacitor: &str, protected: bool, rd: Option<&str>) -> Vec<String> {
        const P: &str = "passive";
        const IO: &str = "bidirectional";
        let pads = [("1", P, "/C_CC1"), ("2", P, "GND")];
        let controller = [
            (
                "PA8/UCPD1_CC1",
                IO,
                if protected { "/CC1" } else { "/C_CC1" },
            ),
            ("VDD", "power_in", "+3V3"),
            ("GND", "power_in", "GND"),
        ];
        let mut rows: Vec<crate::testing::Row> = vec![
            (
                "J1",
                "Connector:USB_C_Receptacle_USB2.0_16P",
                "USB_C_Receptacle",
                &[("GND", P, "GND"), ("VBUS", P, "+5V"), ("CC1", IO, "/C_CC1")],
            ),
            ("U1", "MCU_Fixture:MCU_UCPD", "MCU_UCPD", &controller),
        ];
        if protected {
            rows.push((
                "U2",
                "Power_Protection:TPD6S300A",
                "TPD6S300A",
                &[
                    ("C_CC1", IO, "/C_CC1"),
                    ("CC1", IO, "/CC1"),
                    ("VPWR", "power_in", "+3V3"),
                    ("GND", "power_in", "GND"),
                ],
            ));
        }
        if !capacitor.is_empty() {
            rows.push(("C1", "Device:C", capacitor, &pads));
        }
        if let Some(ohms) = rd {
            rows.push(("R1", "Device:R", ohms, &pads));
        }
        let design = crate::testing::netlist(&rows);
        let report = crate::run_with(&[&super::Usb18], &design, &crate::RunOptions::default());
        let found = report.unwrap().findings;
        found.into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn a_ucpd_line_needs_its_capacitor() {
        for (capacitor, protected, has) in [
            ("", false, "carry no capacitor"),
            ("100p", false, "carry at most 100 pF"),
            // 120 pF of the protector at most
            ("", true, "carry at most 120 pF"),
        ] {
            let found = at_a_ucpd(capacitor, protected);
            let [found] = &found[..] else {
                panic!("one finding for {capacitor:?}: {found:?}");
            };
            assert!(found.contains(has), "{found}");
        }
        // Right, or a capacitor without a value
        for (capacitor, protected) in [("390p", false), ("220p", true), ("C", false)] {
            let found = at_a_ucpd(capacitor, protected);
            assert!(found.is_empty(), "{capacitor}: {found:?}");
        }
        // A fixed Rd: the UCPD may only measure the line
        let found = at_a_ucpd_with("", false, Some("5.1k"));
        assert!(found.is_empty(), "{found:?}");
    }

    /// A port whose CC1 goes through a TPD6S300A, with these pins on its two sides, to a controller that feeds VCONN;
    /// D1 of the protector is on `clamped`
    fn behind_a_protector(vbus: &str, sides: [&str; 2], clamped: &str) -> Vec<String> {
        const P: &str = "passive";
        const IO: &str = "bidirectional";
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector:USB_C_Receptacle_USB2.0_16P",
                "USB_C_Receptacle",
                &[("GND", P, "GND"), ("VBUS", P, vbus), ("CC1", IO, "/C_CC1")],
            ),
            (
                "U1",
                "Interface:PORT_CONTROLLER",
                "PORT_CONTROLLER",
                &[
                    ("CC1", IO, "/CC1"),
                    ("VCONN", "power_in", "+5V"),
                    ("VDD", "power_in", "+3V3"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            (
                "U2",
                "Power_Protection:TPD6S300A",
                "TPD6S300A",
                &[
                    (sides[0], IO, "/C_CC1"),
                    (sides[1], IO, "/CC1"),
                    ("D1", IO, clamped),
                    ("VPWR", "power_in", "+3V3"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            ("C1", "Device:C", "10u", &[("1", P, "+5V"), ("2", P, "GND")]),
            ("C2", "Device:C", "10u", &[("1", P, vbus), ("2", P, "GND")]),
        ]);
        let report = crate::run_with(&[&super::Usb18], &design, &crate::RunOptions::default());
        let found = report.unwrap().findings;
        found
            .iter()
            .map(|f| format!("{}: {}", f.fingerprint_names(), f.message))
            .collect()
    }

    #[test]
    fn a_protector_that_opens_below_vconn_is_reported() {
        // C_CC1 opens from 5.75 V on, C_SBU1 from 4.35 V on
        let right = behind_a_protector("+5V", ["C_CC1", "CC1"], "/OTHER");
        assert!(right.is_empty(), "{right:?}");
        let found = behind_a_protector("+5V", ["C_SBU1", "SBU1"], "/OTHER");
        let [found] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert!(found.starts_with("USB-18:part J1|part U2: "), "{found}");
        assert!(found.contains("may open from 4.35 V on"), "{found}");
    }

    #[test]
    fn the_clamp_of_a_chip_has_the_voltage_of_its_circuit() {
        // D1 stays off up to 7 V: enough for VCONN, too little beside VBUS at 20 V
        let low = behind_a_protector("+5V", ["C_CC1", "CC1"], "/C_CC1");
        assert!(low.is_empty(), "{low:?}");
        let found = behind_a_protector("+20V", ["C_CC1", "CC1"], "/C_CC1");
        let [found] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert!(found.starts_with("USB-18:part J1|part U2: "), "{found}");
        assert!(found.contains("off only up to 7 V"), "{found}");
    }
}
