//! `USB-2` No overvoltage protection on Type-C CC or SBU

use super::usb_vbus_ports::{PD_VBUS_MAX, PortVbus, VBUS_MAX, clamped, port_vbus};
use super::{connected, type_c, vbus_nets};
use crate::conn::circuit_protect::{Protector, protectors, volts_shown};
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode, Path};
use erc_analysis::connector::{TypeCPin, type_c_pins};
use erc_analysis::graph::net_pins;
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Usb2;

static META: CheckMeta = CheckMeta {
    id: "USB-2",
    category: "USB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[
        VBUS_MAX,
        PD_VBUS_MAX,
        Param {
            name: "clamp_series_min",
            default: 100.0,
            unit: "ohm",
            doc: "the least series resistance in front of a clamp that counts the pair as protection",
            choices: &[],
        },
        Param {
            name: "series_min",
            default: 10e3,
            unit: "ohm",
            doc: "the series resistance that counts as protection without a clamp",
            choices: &[],
        },
    ],
};

/// An IC pin that a CC or SBU contact reaches, with an absolute maximum below the highest VBUS
struct Exposed {
    contact: PinId,
    pin: PinId,
    /// The net the pin is on
    net: NetId,
    limit: f64,
    /// Document, table and page of the limit
    doc: String,
    source: Provenance,
    /// The protector on the way that does not stop the voltage
    past: Option<Weak>,
}

/// A protector that lets the highest VBUS past
#[derive(Clone)]
struct Weak {
    part: PartId,
    /// What it does, after its name: `may stay closed up to 24 V`
    does: String,
    /// The voltage it opens at, or the diode: what that is, and its value
    shown: (&'static str, String),
    source: Provenance,
}

impl Weak {
    /// One whose switch may stay closed up to `highest`
    fn closed(protector: &Protector, highest: f64, doc: &str) -> Weak {
        Weak {
            part: protector.part,
            does: format!("may stay closed up to {}", format_si(highest, Unit::Volt)),
            shown: ("opens above", volts_shown(highest, doc)),
            source: protector.inner.source(),
        }
    }

    /// The first protector with a diode on `path` beside its switch
    fn on(cx: &Ctx, path: &Path) -> Option<Weak> {
        let conduction = cx.conduction();
        path.edges.iter().find_map(|i| {
            let inner = conduction.inner.edges.get(i)?;
            let edge = &conduction.edges[*i];
            let mut beside = protectors(cx, edge.a).into_iter();
            beside.find(|p| p.part == edge.part && p.far == edge.b)?;
            let words = inner.words(&|pin| cx.board().pin_name(pin));
            Some(Weak {
                part: edge.part,
                does: "passes it on through a diode".to_owned(),
                shown: ("way past the switch", words),
                source: inner.source(),
            })
        })
    }
}

/// A net that the voltage of a contact reaches
struct Reached {
    net: NetId,
    /// The resistors before it
    ohms: f64,
    past: Option<Weak>,
}

/// Whether a clamp holds a net of `path`, its end included, behind at least `series` ohms from the contact, `before` of
/// them before `start`
fn held_on_the_way(cx: &Ctx, (start, before): (NetId, f64), path: &Path, series: f64) -> bool {
    let (mut net, mut ohms) = (start, before);
    path.edges.iter().any(|i| {
        let edge = &cx.conduction().edges[*i];
        if let Element::Resistor(Some(value)) = edge.element {
            ohms += value;
        }
        net = edge.far(net);
        ohms >= series && clamped(cx, net)
    })
}

/// The nets that `volts` at the net of a contact reaches over resistors, ferrites and other parts that pass a direct
/// current, and past the protectors whose circuit does not stop that voltage. A series resistor in front of a clamp, or
/// a large one alone, protects what is behind it.
fn reached(cx: &Ctx, contact: NetId, volts: f64) -> Vec<Reached> {
    let power = cx.power();
    let (clamp_series, series) = (
        cx.param(&META, "clamp_series_min"),
        cx.param(&META, "series_min"),
    );
    let mut out: Vec<Reached> = Vec::new();
    let mut seen: BTreeSet<NetId> = BTreeSet::new();
    // What nothing protects comes first, so that a net behind a protector too counts as that
    let mut open = VecDeque::from([Reached {
        net: contact,
        ohms: 0.0,
        past: None,
    }]);
    while let Some(start) = open.pop_front() {
        if seen.contains(&start.net) {
            continue;
        }
        let paths = cx
            .conduction()
            .reach(power, start.net, Mode::Dc, Limits::default());
        let mut here = vec![(start.net, start.ohms, None)];
        for path in paths {
            // A resistor whose value does not read may be large enough
            let Some(ohms) = path.ohms.map(|ohms| start.ohms + ohms) else {
                continue;
            };
            let from = (start.net, start.ohms);
            let held = ohms >= series || held_on_the_way(cx, from, &path, clamp_series);
            if !held && !power.is_power_net(path.end) {
                here.push((path.end, ohms, Weak::on(cx, &path)));
            }
        }
        for (net, ohms, on_the_way) in here {
            if !seen.insert(net) {
                continue;
            }
            for protector in protectors(cx, net) {
                let far = protector.far;
                let is_held = ohms >= clamp_series && clamped(cx, far);
                if is_held || power.is_power_net(far) {
                    continue;
                }
                if let Some((highest, doc)) = protector.lets_past(cx, volts) {
                    open.push_back(Reached {
                        net: far,
                        ohms,
                        past: Some(Weak::closed(&protector, highest, &doc)),
                    });
                }
            }
            out.push(Reached {
                net,
                ohms,
                past: on_the_way.or_else(|| start.past.clone()),
            });
        }
    }
    out
}

/// The IC pins that the voltage of `contact` reaches ([`reached`]), rated below `volts`
fn exposed(cx: &Ctx, contact: PinId, volts: f64) -> Vec<Exposed> {
    let start = connected(cx, contact).filter(|net| !cx.power().is_power_net(*net));
    let Some(start) = start else {
        return Vec::new();
    };
    let b = cx.board();
    let mut out = Vec::new();
    for Reached { net, past, .. } in reached(cx, start, volts) {
        for pin in net_pins(b, net) {
            let part = b.pin(pin).part;
            if !cx.fitted(part) || !cx.classes().get(part).is_ic() {
                continue;
            }
            let Some(model) = cx.pins().get(pin) else {
                continue;
            };
            let supply = model
                .supply
                .as_ref()
                .and_then(|s| cx.power_tree().volts_max(s.value));
            if let Some(rating) = &model.abs_max
                && let Some(limit) = rating.value.volts(supply)
                && limit < volts
            {
                out.push(Exposed {
                    contact,
                    pin,
                    net,
                    limit,
                    doc: rating.note.clone().unwrap_or_default(),
                    source: rating.source.clone(),
                    past: past.clone(),
                });
            }
        }
    }
    out
}

/// The finding on the pins of one IC that the contacts of one connector reach
fn finding(
    cx: &Ctx,
    connector: PartId,
    part: PartId,
    vbus: &PortVbus,
    pins: &[Exposed],
) -> Finding {
    let b = cx.board();
    let volts = |v: f64| format_si(v, Unit::Volt);
    let list = |of: fn(&Exposed) -> PinId| {
        let mut all: Vec<PinId> = pins.iter().map(of).collect();
        all.sort();
        all.dedup();
        pin_list(cx, &all)
    };
    let lowest = pins.iter().map(|e| e.limit).fold(f64::INFINITY, f64::min);
    let why = if vbus.controllers.is_empty() {
        String::new()
    } else {
        format!(
            " ({} negotiates Power Delivery)",
            designators(cx, vbus.controllers.iter().copied())
        )
    };
    let weak: BTreeMap<PartId, &Weak> = pins
        .iter()
        .filter_map(|e| e.past.as_ref())
        .map(|weak| (weak.part, weak))
        .collect();
    let protection = if pins.iter().any(|e| e.past.is_none()) {
        "with no overvoltage protection".to_owned()
    } else {
        let each = weak.values();
        let each: Vec<String> = each
            .map(|w| format!("{} {}", b.part(w.part).designator, w.does))
            .collect();
        format!(
            "over a protector that does not stop it ({})",
            and_list(&each)
        )
    };
    let mut f = cx
        .finding(&META)
        .part(connector)
        .part(part)
        .pins(pins.iter().map(|e| e.contact))
        .related_pins(pins.iter().map(|e| e.pin))
        .related_nets(pins.iter().map(|e| e.net))
        .related_nets(vbus_nets(cx, connector))
        .related_parts(vbus.controllers.iter().copied())
        .message(format!(
            "Type-C {}: {} {protection} to {}, rated for {} at most, while VBUS can reach {}{why}: \
             a contact shorted to the VBUS contact beside it destroys the part",
            b.part(connector).designator,
            list(|e| e.contact),
            list(|e| e.pin),
            volts(lowest),
            volts(vbus.volts),
        ))
        .fact("highest VBUS", volts(vbus.volts), vbus.source.clone())
        .input("vbus", vbus.volts);
    for weak in weak.values() {
        let (what, value) = &weak.shown;
        let name = format!("{} {what}", b.part(weak.part).designator);
        f = f
            .related_parts([weak.part])
            .fact(&name, value, weak.source.clone())
            .input(name, value);
    }
    for e in pins {
        let name = format!("{} absolute maximum", b.pin_name(e.pin));
        f = f
            .fact(
                &name,
                format!("{} ({})", volts(e.limit), e.doc),
                e.source.clone(),
            )
            .input(name, e.limit);
    }
    f.fix("a Type-C port protector on CC and SBU, whose connector side stands the highest VBUS")
        .build()
}

impl Check for Usb2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The CC and SBU contacts of each Type-C connector whose VBUS can go above what USB allows without Power
    /// Delivery: an IC pin they reach unprotected, with an absolute maximum below that VBUS, is a finding, one per
    /// connector and IC. A pin without a rating in the part database is left out. A port protector whose circuit is
    /// known protects only where it opens below that VBUS and has no diode towards the pin.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            let vbus = port_vbus(cx, connector, &META);
            if vbus.volts <= cx.param(&META, VBUS_MAX.name) {
                continue;
            }
            let mut by_part: BTreeMap<PartId, Vec<Exposed>> = BTreeMap::new();
            for role in [
                TypeCPin::Cc1,
                TypeCPin::Cc2,
                TypeCPin::Sbu { row_b: false },
                TypeCPin::Sbu { row_b: true },
            ] {
                for contact in type_c_pins(b, connector, role) {
                    for e in exposed(cx, contact, vbus.volts) {
                        by_part.entry(b.pin(e.pin).part).or_default().push(e);
                    }
                }
            }
            out.extend(
                by_part
                    .iter()
                    .map(|(part, pins)| finding(cx, connector, *part, &vbus, pins)),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Usb2));

#[cfg(test)]
mod tests {
    #[test]
    fn unprotected_side_contacts() {
        // J1 (20 V by the project file) and J2 (U21 has a UCPD on CC) lead SBU straight to a switch rated for 7 V;
        // J3 (behind a port protector), J4 (5 V only), J5 (resistors and Zeners) and J6 (the same with 22 Ω behind
        // the Zeners) quiet
        let found = crate::testing::fingerprints(&super::Usb2, "usb-2_side_contacts");
        assert_eq!(
            found,
            [
                "USB-2:part J1|part U1|pin J1.A8|pin J1.B8",
                "USB-2:part J2|part U2|pin J2.A8|pin J2.B8"
            ],
            "{found:?}"
        );
    }

    /// The contact CC1 of a port with 20 V on VBUS, over a protector to a pin rated for 6 V; the protector opens at these
    /// voltages and has this left while it is open
    fn behind_a_protector(opens_above: &str, off: &str) -> Vec<(String, String)> {
        const P: &str = "passive";
        const IO: &str = "bidirectional";
        let own = format!(
            r#"
[docs]
D = "Test parts, Rev. A"
[[part]]
name = "OWNPROT"
match = ["OWNPROT*"]
[[part.pin]]
names = ["PORT", "SYS", "VCC", "GND"]
doc = "D p. 1"
[part.circuit]
[[part.circuit.switch]]
between = ["PORT", "SYS"]
on = {{ powered = ["VCC"] }}
off = {off}
opens_above = {{ pins = ["PORT"], volts = {opens_above}, doc = "D p. 2" }}
doc = "D p. 3"
[[part]]
name = "OWNIC"
match = ["OWNIC*"]
[[part.pin]]
names = ["IO"]
abs_max = {{ volts = 6.0 }}
doc = "D p. 4"
"#
        );
        let design = crate::testing::netlist(&[
            (
                "J1",
                "Connector:USB_C_Receptacle_USB2.0_16P",
                "USB_C_Receptacle",
                &[("GND", P, "GND"), ("VBUS", P, "+20V"), ("CC1", IO, "/PORT")],
            ),
            (
                "U1",
                "Power_Protection:OWNPROT",
                "OWNPROT",
                &[
                    ("PORT", IO, "/PORT"),
                    ("SYS", IO, "/SYS"),
                    ("VCC", "power_in", "+3V3"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            (
                "U2",
                "Interface:OWNIC",
                "OWNIC",
                &[
                    ("IO", IO, "/SYS"),
                    ("VCC", "power_in", "+3V3"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            (
                "C1",
                "Device:C",
                "10u",
                &[("1", P, "+20V"), ("2", P, "GND")],
            ),
        ]);
        let mut opts = crate::RunOptions::default();
        opts.config.part_files = [("own.toml".to_owned(), own)].into();
        let report = crate::run_with(&[&super::Usb2], &design, &opts).unwrap();
        let found = report.findings.into_iter();
        found
            .map(|f| (f.fingerprint_names().to_owned(), f.message))
            .collect()
    }

    #[test]
    fn a_protector_protects_only_below_its_voltage() {
        let low = behind_a_protector("{ typ = 6.0, max = 6.2 }", r#""blocks""#);
        assert!(low.is_empty(), "{low:?}");
        let high = behind_a_protector("{ min = 21.0, max = 23.0 }", r#""blocks""#);
        let [(names, message)] = &high[..] else {
            panic!("one finding: {high:?}");
        };
        assert_eq!(names, "USB-2:part J1|part U2|pin J1.3");
        assert!(
            message.contains("U1 may stay closed up to 23 V"),
            "{message}"
        );
    }

    #[test]
    fn a_diode_towards_the_chip_gets_past_an_open_protector() {
        let volts = "{ typ = 6.0, max = 6.2 }";
        // The one of a protector the right way round goes to the port
        let right = behind_a_protector(volts, r#"{ diode_from = "SYS" }"#);
        assert!(right.is_empty(), "{right:?}");
        let found = behind_a_protector(volts, r#"{ diode_from = "PORT" }"#);
        let [(names, message)] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert_eq!(names, "USB-2:part J1|part U2|pin J1.3");
        assert!(
            message.contains("U1 passes it on through a diode"),
            "{message}"
        );
    }
}
