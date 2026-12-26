//! `USB-7` More than one Rd or Rp on a CC line

use super::usb_vbus_ports::{CcController, cc_controllers, cc_lines};
use super::{cc_path, cc_path_unpowered, type_c};
use crate::conn::circuit_protect::{DeadBatteryRd, dead_battery_rd};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::feed::LinkKind;
use erc_analysis::graph::net_pins;
use erc_analysis::power_states::Conducts;
use erc_analysis::pull::{Pull, pulls};
use erc_analysis::value::format_si;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};
use std::collections::{BTreeMap, BTreeSet};

pub struct Usb7;

static META: CheckMeta = CheckMeta {
    id: "USB-7",
    category: "USB",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "rd",
            default: 5100.0,
            unit: "ohm",
            doc: "the sink termination Rd",
            choices: &[],
        },
        Param {
            name: "tolerance",
            default: 0.2,
            unit: "",
            doc: "how far a pull-down may be from `rd` and still be an Rd, as a fraction",
            choices: &[],
        },
        Param {
            name: "rp_max",
            default: 100e3,
            unit: "ohm",
            doc: "the largest pull-up taken for an Rp (56 kΩ is the largest the standard has)",
            choices: &[],
        },
    ],
};

/// The resistors that always pull a CC line, with their values
#[derive(Default)]
struct Fixed {
    up: BTreeMap<PartId, f64>,
    down: BTreeMap<PartId, f64>,
}

/// The resistors from the nets of a CC line to a rail and to a ground. One that something switches, or whose value
/// does not read, is left out.
fn fixed(cx: &Ctx, line: &BTreeSet<NetId>) -> Fixed {
    let mut out = Fixed::default();
    let ohms = |part: PartId| Some((part, cx.values().get(part).value?));
    for net in line {
        let on = pulls(
            cx.view(),
            cx.classes(),
            cx.values(),
            cx.power(),
            cx.feeds(),
            *net,
        );
        // A pull behind a series part is on another net of the line, or behind a part the line does not pass
        let own = |p: &&Pull| p.via.is_none();
        out.up
            .extend(on.up.iter().filter(own).filter_map(|p| ohms(p.part)));
        out.down
            .extend(on.down.iter().filter(own).filter_map(|p| ohms(p.part)));
    }
    out
}

/// Whether a jumper joins two nets of the line: it may be left open, so what is behind it may not be on the line
fn over_jumper(cx: &Ctx, line: &BTreeSet<NetId>) -> bool {
    cx.feeds()
        .links
        .iter()
        .any(|l| l.kind == LinkKind::Jumper && line.contains(&l.a) && line.contains(&l.b))
}

/// Two terminations on one CC line
enum Double {
    /// A fixed Rd and the controllers that switch their own on
    Controller(Vec<PartId>, Vec<CcController>),
    /// Fixed pull-downs, with the resistance they make together
    Rd(Vec<PartId>, f64),
    /// Fixed pull-ups
    Rp(Vec<PartId>),
    /// A fixed Rd and the Rd that a part shows at this pin while the board has no supply, with their resistance
    /// together
    DeadBattery(Vec<PartId>, PinId, DeadBatteryRd, f64),
}

/// The parts that show an Rd of their own beside a fixed one while the board has no supply. A resistor behind the open
/// switch of a port protector is not on the line then.
fn beside_dead_battery(cx: &Ctx, contact: NetId, is_rd: &dyn Fn(f64) -> bool) -> Vec<Double> {
    let b = cx.board();
    let line = cc_path_unpowered(cx, contact);
    let mut fixed = fixed(cx, &line).down;
    fixed.retain(|_, ohms| is_rd(*ohms));
    if fixed.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut done: BTreeSet<PartId> = BTreeSet::new();
    for pin in line.iter().flat_map(|net| net_pins(b, *net)) {
        let part = b.pin(pin).part;
        if !cx.fitted(part) || done.contains(&part) {
            continue;
        }
        let Some(own) = dead_battery_rd(cx, pin).filter(|own| own.conducts != Conducts::No) else {
            continue;
        };
        done.insert(part);
        let own_ohms = own.ohms.unwrap_or(cx.param(&META, "rd"));
        let together = 1.0 / (1.0 / own_ohms + fixed.values().map(|v| 1.0 / v).sum::<f64>());
        let fixed = fixed.keys().copied().collect();
        out.push(Double::DeadBattery(fixed, pin, own, together));
    }
    out
}

/// The terminations of the line of a CC contact on `contact` that are there twice
fn doubles(cx: &Ctx, contact: NetId, line: &BTreeSet<NetId>) -> Vec<Double> {
    let (rd, tolerance) = (cx.param(&META, "rd"), cx.param(&META, "tolerance"));
    let rp_max = cx.param(&META, "rp_max");
    let pulls = fixed(cx, line);
    let mut out = Vec::new();
    let is_rd = |ohms: f64| (ohms - rd).abs() <= rd * tolerance;
    let terminations: Vec<PartId> = pulls
        .down
        .iter()
        .filter(|(_, v)| is_rd(**v))
        .map(|(p, _)| *p)
        .collect();
    let controllers = cc_controllers(cx, line);
    let together = 1.0 / pulls.down.values().map(|v| 1.0 / v).sum::<f64>();
    if !terminations.is_empty() && !controllers.is_empty() {
        // Without the fixed Rd that of a port protector is alone too, so one finding says it
        out.push(Double::Controller(terminations, controllers));
    } else {
        let too_low = together < rd * (1.0 - tolerance);
        if !terminations.is_empty() && pulls.down.len() >= 2 && too_low {
            out.push(Double::Rd(pulls.down.keys().copied().collect(), together));
        }
        out.extend(beside_dead_battery(cx, contact, &is_rd));
    }
    let up: Vec<PartId> = pulls
        .up
        .iter()
        .filter(|(_, v)| **v <= rp_max)
        .map(|(p, _)| *p)
        .collect();
    if up.len() >= 2 {
        out.push(Double::Rp(up));
    }
    out
}

/// The finding on a doubled termination of the CC contact `contact` on `net`
fn finding(cx: &Ctx, (contact, net): (PinId, NetId), double: Double) -> Finding {
    let b = cx.board();
    let name = &b.net(net).name;
    let port = b.pin(contact).part;
    let mut f = cx
        .finding(&META)
        .net(net)
        .related_parts([port])
        .related_pins([contact]);
    let j = &b.part(port).designator;
    let rd = format_si(cx.param(&META, "rd"), Unit::Ohm);
    let (resistors, message, fix, params) = match double {
        Double::Controller(resistors, controllers) => {
            let pins: Vec<PinId> = controllers.iter().map(|c| c.pin).collect();
            for c in &controllers {
                let source = if c.ucpd {
                    Provenance::Derived {
                        rule: "a UCPD switches its own Rd onto its CC pins".into(),
                    }
                } else {
                    Provenance::Assumed {
                        rule: "an IC's pin named CC terminates the line itself".into(),
                    }
                };
                f = f.part(c.part).related_pins([c.pin]).fact(
                    format!("{} termination", b.pin_name(c.pin)),
                    "Rd",
                    source,
                );
            }
            let message = format!(
                "{name} of Type-C {j} has the fixed Rd {} beside {}, which switches on an Rd of its own: two in \
                 parallel are about half of {rd}, and a source may take the port for a powered cable",
                designators(cx, resistors.iter().copied()),
                pin_list(cx, &pins),
            );
            (
                resistors,
                message,
                "no fixed Rd where a controller terminates CC; its dead-battery Rd covers the unpowered board",
                &["rd", "tolerance"][..],
            )
        }
        Double::Rd(resistors, together) => {
            let message = format!(
                "{name} of Type-C {j} has the pull-downs {}, together {}, where {rd} is the whole Rd: a source may \
                 take the port for a powered cable",
                designators(cx, resistors.iter().copied()),
                format_si(together, Unit::Ohm),
            );
            (
                resistors,
                message,
                "one 5.1 kΩ resistor from each CC pin to GND",
                &["rd", "tolerance"][..],
            )
        }
        Double::DeadBattery(resistors, pin, own, together) => {
            let part = b.pin(pin).part;
            let shows = match &own.conducts {
                Conducts::NotKnown(why) => {
                    f = f.severity(Severity::Warning);
                    format!(
                        "which may show an Rd of its own while the board has no supply (not known: {})",
                        why.text(b)
                    )
                }
                _ => "which shows an Rd of its own while the board has no supply".to_owned(),
            };
            let shown = own.ohms.map_or_else(
                || "of no stated resistance".to_owned(),
                |ohms| format_si(ohms, Unit::Ohm),
            );
            f = f.part(part).related_pins([pin]).fact(
                format!("{} Rd without a supply", b.pin_name(pin)),
                shown,
                own.source,
            );
            let message = format!(
                "{name} of Type-C {j} has the fixed Rd {} beside {}, {shows}: together about {}, where {rd} is the \
                 whole Rd, and a source may take the port for a powered cable",
                designators(cx, resistors.iter().copied()),
                pin_list(cx, &[pin]),
                format_si(together, Unit::Ohm),
            );
            (
                resistors,
                message,
                "one Rd while the board has no supply: no fixed Rd where a controller terminates CC, or the Rd of the \
                 port protector left off as its datasheet says",
                &["rd", "tolerance"][..],
            )
        }
        Double::Rp(resistors) => {
            let message = format!(
                "{name} of Type-C {j} has the pull-ups {}: together they advertise more current than either is \
                 meant to",
                designators(cx, resistors.iter().copied()),
            );
            (
                resistors,
                message,
                "one Rp on each CC pin, for the current the port can give",
                &["rp_max"][..],
            )
        }
    };
    f = f.parts(resistors.iter().copied()).message(message).fix(fix);
    for part in &resistors {
        let value = cx.values().get(*part);
        if let (Some(ohms), Some(source)) = (value.value, &value.source) {
            f = f.fact(
                &b.part(*part).designator,
                format_si(ohms, Unit::Ohm),
                source.clone(),
            );
        }
    }
    for param in params {
        let value = cx.param(&META, param);
        let shown = if *param == "tolerance" {
            value.to_string()
        } else {
            format_si(value, Unit::Ohm)
        };
        f = f.fact(*param, shown, cx.param_source(&META, param));
    }
    f.build()
}

impl Check for Usb7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each CC line of a Type-C connector, through series resistors and port protectors: a fixed Rd beside an IC pin
    /// that terminates CC itself, several pull-downs that make less than an Rd, two pull-ups, or a fixed Rd beside the
    /// one that a port protector shows without a supply. One finding per line, also where it joins two connectors. A pull-up beside a pull-down is `IO-16`'s to judge.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        let mut done: BTreeSet<NetId> = BTreeSet::new();
        for connector in type_c(cx, false).into_iter().chain(type_c(cx, true)) {
            for (contact, net) in cc_lines(cx, connector) {
                if done.contains(&net) {
                    continue;
                }
                let line = cc_path(cx, net);
                done.extend(&line);
                if over_jumper(cx, &line) {
                    continue;
                }
                out.extend(
                    doubles(cx, net, &line)
                        .into_iter()
                        .map(|double| finding(cx, (contact, net), double)),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Usb7));

#[cfg(test)]
mod tests {
    use crate::Severity;
    use crate::project_file::ProjectFile;
    use crate::testing::Row;
    use erc_model::{BoardId, BoardLink, Design, LinkMap, Provenance};

    const P: &str = "passive";

    /// The connector between two boards
    const HEADER: Row = (
        "J9",
        "Connector_Generic:Conn_01x02",
        "Conn_01x02",
        &[("Pin_1", P, "GND"), ("Pin_2", P, "/AUX")],
    );

    /// The pins of a resistor on the other board
    const LOAD: &[(&str, &str, &str)] = &[("1", P, "/AUX"), ("2", P, "GND")];

    #[test]
    fn doubled_terminations() {
        // J1 has a fixed Rd beside U1's UCPD, J2 two Rd on CC1, J3 two Rp on CC1, J9 a fixed Rd beside U9's
        // UCPD behind the port protector U10; J4 (one Rd), J5 (UCPD alone), J6
        // (one Rp) and J7 with J8 (one line with an Rp and an Rd) quiet
        let found = crate::testing::fingerprints(&super::Usb7, "usb-7_two_terminations");
        assert_eq!(
            found,
            [
                "USB-7:net /CC1_1|part R11|part U1",
                "USB-7:net /CC1_2|part R21|part R23",
                "USB-7:net /CC1_3|part R31|part R33",
                "USB-7:net /CC1_9|part R91|part U9",
                "USB-7:net /CC2_1|part R12|part U1"
            ],
            "{found:?}"
        );
    }

    /// A port with a 5.1 kΩ Rd on `rd`, behind a TPD6S300A whose RPD_G1 is on `rpd`; R2 joins /RPD to the contact over
    /// 1 kΩ. The header J9 goes to another board.
    fn port_with_a_protector(rd: &str, rpd: &str) -> Design {
        crate::testing::netlist(&[
            (
                "J1",
                "Connector:USB_C_Receptacle_USB2.0_16P",
                "USB_C_Receptacle",
                &[
                    ("GND", P, "GND"),
                    ("VBUS", P, "+5V"),
                    ("CC1", "bidirectional", "/C_CC1"),
                ],
            ),
            (
                "U1",
                "Regulator_Linear:LDO",
                "LDO 3.3V",
                &[
                    ("VIN", "power_in", "+5V"),
                    ("GND", "power_in", "GND"),
                    ("VOUT", "power_out", "+3V3"),
                ],
            ),
            (
                "U2",
                "Power_Protection:TPD6S300A",
                "TPD6S300A",
                &[
                    ("C_CC1", "bidirectional", "/C_CC1"),
                    ("CC1", "bidirectional", "/CC1"),
                    ("RPD_G1", P, rpd),
                    ("VPWR", "power_in", "+3V3"),
                    ("GND", "power_in", "GND"),
                ],
            ),
            ("R1", "Device:R", "5.1k", &[("1", P, rd), ("2", P, "GND")]),
            (
                "R2",
                "Device:R",
                "1k",
                &[("1", P, "/RPD"), ("2", P, "/C_CC1")],
            ),
            HEADER,
        ])
    }

    fn beside_a_protector(rd: &str, rpd: &str) -> Vec<(String, Severity)> {
        let design = port_with_a_protector(rd, rpd);
        let report = crate::run_with(&[&super::Usb7], &design, &crate::RunOptions::default());
        let found = report.unwrap().findings.into_iter();
        found
            .map(|f| (f.fingerprint_names().to_owned(), f.severity))
            .collect()
    }

    #[test]
    fn an_open_strap_shows_no_rd_with_a_linked_board_taken_off() {
        // RPD_G1 is alone on its net, with the display as without it
        let mut design = port_with_a_protector("/C_CC1", "/OPEN");
        let load = ("R1", "Device:R", "10k", LOAD);
        let mut display = crate::testing::netlist(&[HEADER, load]).boards.remove(0);
        display.name = "display".to_owned();
        design.boards.push(display);
        let [a, b] = [0, 1].map(|id: usize| {
            let j9 = design.boards[id].part_by_designator("J9").unwrap();
            (BoardId::from_index(id), j9)
        });
        design.links.push(BoardLink {
            a,
            b,
            map: LinkMap::ByNumber,
            source: Provenance::Datasheet {
                doc: "test".to_owned(),
            },
        });
        let states = "[states.bare]\ndetached = [\"display\"]\n";
        let opts = crate::RunOptions {
            config: ProjectFile::parse("t.berc.toml", states).unwrap().config,
            ..crate::RunOptions::default()
        };
        let report = crate::run_with(&[&super::Usb7], &design, &opts).unwrap();
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }

    #[test]
    fn the_rd_of_a_protector_beside_a_fixed_one() {
        let names = "USB-7:net /C_CC1|part R1|part U2".to_owned();
        let found = beside_a_protector("/C_CC1", "/C_CC1");
        assert_eq!(found, [(names.clone(), Severity::Error)]);
        // RPD_G1 on ground turns the Rd inside off, and the switch is open to a resistor on the system side
        assert!(beside_a_protector("/C_CC1", "GND").is_empty());
        assert!(beside_a_protector("/CC1", "/C_CC1").is_empty());
        // Over 1 kΩ it is not known whether the two pins count as joined
        let found = beside_a_protector("/C_CC1", "/RPD");
        assert_eq!(found, [(names, Severity::Warning)]);
    }
}
