//! `LVL-7` Part with several power rails and no banks defined

use crate::gnd::isolation::{circuit_grounds, has_barrier};
use crate::meta::*;
use crate::rail::ground_named;
use crate::{Ctx, Finding};
use erc_analysis::feed::power_in_on;
use erc_analysis::pins::PinUse;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Lvl7;

static META: CheckMeta = CheckMeta {
    id: "LVL-7",
    category: "LVL",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// A pin name in capitals, letters and digits only: `VCC(A)` is `VCCA`
fn plain(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Whether a pin with this use reads or drives a signal of a bank. Analog pins are left out: their voltage is no logic
/// level. So are the controls of a translator (direction, output enable): they say nothing about the banks of its lines.
fn is_line(what: Option<PinUse>) -> bool {
    !matches!(
        what,
        Some(
            PinUse::Supply
                | PinUse::Ground
                | PinUse::PowerOutput
                | PinUse::InternalSupply
                | PinUse::Reference
                | PinUse::AnalogInput
                | PinUse::AnalogOutput
                | PinUse::Sense
                | PinUse::Feedback
                | PinUse::Compensation
                | PinUse::SoftStart
                | PinUse::Setting
                | PinUse::Thermistor
                | PinUse::Channel
                | PinUse::SwitchNode
                | PinUse::Bootstrap
                | PinUse::ExposedPad
                | PinUse::NoConnect
                | PinUse::Direction
                | PinUse::OutputEnable { .. }
                | PinUse::Enable { .. }
        )
    )
}

/// Whether a supply pin's name (in [`plain`] form) says that it feeds I/O: `VCCIO`, `VDDIO2`, `IOVDD`, `VIO`
fn feeds_io(name: &str) -> bool {
    name == "VIO"
        || ["IOVDD", "VDDIO", "VCCIO"]
            .iter()
            .any(|io| name.contains(io))
}

/// Whether no digital line follows a supply pin, by its use and its name among the part's `supplies` (all in
/// [`plain`] form): references, analog and PLL supplies, the backup battery beside `VDD`, a regulator's input, a
/// display's panel drive and charge pump, a core supply beside a supply for the I/O
fn feeds_no_lines(what: Option<PinUse>, name: &str, supplies: &[String], fpga: bool) -> bool {
    let has = |other: &str| supplies.iter().any(|s| s == other);
    let has_io = supplies.iter().any(|s| s != "VIO" && feeds_io(s));
    let numbered = |stem: &str, end: &str| {
        name.strip_prefix(stem)
            .and_then(|rest| rest.strip_suffix(end))
            .is_some_and(|n| n.len() == 1 && n.starts_with(|c: char| c.is_ascii_digit()))
    };
    let analog = matches!(name, "VDDA" | "AVDD" | "AVCC" | "ADCAVDD" | "VREGAVDD")
        || numbered("VDD", "A")
        || name.contains("PLL")
        || name == "VPHY"
        || fpga && name.starts_with("VCCA");
    let core = matches!(name, "VCORE" | "VDDCORE" | "VCCINT" | "VDDCR")
        || has_io && matches!(name, "DVDD" | "VDD10" | "VDD11" | "VDD12" | "VDD18")
        || has_io && fpga && name == "VCC";
    let battery = name == "VBAT" && has("VDD");
    let regulator = matches!(name, "VDDLDO" | "VDDSMPS" | "VREGIN" | "VREGVIN");
    let pump = matches!(name, "C1N" | "C1P" | "C2N" | "C2P" | "VCOMH")
        || has("VCOMH") && has("VDD") && matches!(name, "VCC" | "VBAT");
    matches!(what, Some(PinUse::InternalSupply | PinUse::Reference))
        || analog
        || core
        || battery
        || regulator
        || pump
}

/// The rails among a part's `supplies` (pin and rail) that its lines may follow: without the pins of
/// [`feeds_no_lines`] and those the part feeds from an output of its own, unless an I/O supply sits on that output (a
/// USB bridge's `VCCIO` on its `3V3OUT`). A part with no other supply keeps all
fn line_rails(cx: &Ctx, part: PartId, supplies: &[(PinId, NetId)]) -> BTreeSet<NetId> {
    let b = cx.board();
    let names: Vec<String> = supplies
        .iter()
        .map(|(p, _)| plain(&b.pin(*p).name))
        .collect();
    let fpga = cx.classes().get(part) == PartClass::Fpga;
    let own_output = |net: NetId| {
        b.part(part).pins.iter().any(|p| {
            let pin = b.pin(*p);
            pin.net == Some(net) && pin.etype.get() == Some(&EcadPinType::PowerOut)
        })
    };
    let kept: BTreeSet<NetId> = supplies
        .iter()
        .zip(&names)
        .filter(|((pin, net), name)| {
            (feeds_io(name) || !own_output(*net))
                && !feeds_no_lines(cx.pins().what(*pin), name, &names, fpga)
        })
        .map(|((_, net), _)| *net)
        .collect();
    if kept.is_empty() {
        supplies.iter().map(|(_, net)| *net).collect()
    } else {
        kept
    }
}

/// Whether every line of a part has a supply it follows: the part data or the part's only supply states it, or the
/// part has a `VCCA` and a `VCCB` and names its lines by their side (`A1`, `B1Y`, `1A2`). A part without such lines
/// has none to judge.
///
/// A pin of no known use that the symbol types passive is no line (`CAPP`, a pin for a capacitor), as long as the symbol
/// types other lines as inputs or outputs: it then tells its digital pins apart.
fn banks_known(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let pins = &b.part(part).pins;
    let supply = |side: &str| {
        pins.iter()
            .any(|p| cx.pins().what(*p) == Some(PinUse::Supply) && plain(&b.pin(*p).name) == side)
    };
    let sides = supply("VCCA") && supply("VCCB") && !cx.classes().get(part).is_programmable();
    let known = |pin: PinId| {
        let name = plain(&b.pin(pin).name);
        let side = name.trim_start_matches(|c: char| c.is_ascii_digit());
        cx.pins().get(pin).is_some_and(|p| p.supply.is_some())
            || sides && side.starts_with(['A', 'B'])
    };
    let lines: Vec<PinId> = pins
        .iter()
        .copied()
        .filter(|p| is_line(cx.pins().what(*p)))
        .collect();
    let directed = lines.iter().any(|p| {
        matches!(
            b.pin(*p).etype.get(),
            Some(
                EcadPinType::Input
                    | EcadPinType::Output
                    | EcadPinType::Bidirectional
                    | EcadPinType::TriState
            )
        )
    });
    let passive = |pin: PinId| {
        cx.pins().what(pin).is_none() && b.pin(pin).etype.get() == Some(&EcadPinType::Passive)
    };
    lines
        .into_iter()
        .filter(|p| !(directed && passive(*p)))
        .all(known)
}

/// Whether a part's `rails` are the supplies of the sides of its isolation barrier, one each: an isolator, an isolated
/// transceiver or an isolated gate driver has them by design. `grounds` counts the circuit grounds it is on: a dual
/// gate driver has three, and a part with its barrier bridged has one, yet two sides. More rails than sides put two
/// supplies on one side, and nothing says which of them its signals follow.
fn one_per_side(rails: usize, grounds: usize) -> bool {
    rails <= grounds.max(2)
}

impl Check for Lvl7 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A fitted part (not a regulator or load switch, whose rails are input and output) with power-input pins on
    /// two or more rails that its lines may follow ([`line_rails`]), unless its banks are known ([`banks_known`]) or the rails are those of the sides of an
    /// isolation barrier ([`one_per_side`]): the level checks cannot tell which supply its signal pins follow.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            let class = cx.classes().get(part);
            if class.is_regulator() || class == PartClass::LoadSwitch || class.is_connector() {
                continue;
            }
            let supplies: Vec<(PinId, NetId)> = b
                .part(part)
                .pins
                .iter()
                .filter(|p| !ground_named(cx, **p))
                .filter_map(|p| {
                    let net = b.pin(*p).net?;
                    (power.is_rail(net) && power_in_on(cx.view(), net).contains(p))
                        .then_some((*p, net))
                })
                .collect();
            let rails = line_rails(cx, part, &supplies);
            if rails.len() < 2 || banks_known(cx, part) {
                continue;
            }
            let grounds = circuit_grounds(cx, &b.part(part).pins).len();
            if one_per_side(rails.len(), grounds) && has_barrier(cx, part) {
                continue;
            }
            let names: Vec<&str> = rails.iter().map(|n| b.net(*n).name.as_str()).collect();
            out.push(
                cx.finding(&META)
                    .part(part)
                    .nets(rails.iter().copied())
                    .message(format!(
                        "{} is supplied from {} rails ({}) and nothing says which supply its signal pins follow",
                        b.part(part).designator,
                        rails.len(),
                        names.join(", ")
                    ))
                    .fix("add bank data to the library part (a pin property, a unit per bank, or a pin file via IMP-10)")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Lvl7));

#[cfg(test)]
mod tests {
    use super::{Lvl7, one_per_side};
    use crate::testing::fingerprints;

    #[test]
    fn parts_on_several_rails() {
        // U2 is a translator with VCCA, VCCB, A1 and B1: its pin names define its banks. No line of the MCU U1
        // follows VDDA
        let found = fingerprints(&Lvl7, "lvl-7_several_rails");
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn supplies_no_line_follows() {
        // Quiet: U1 has one VDD beside VDDA, VBAT and its core supply, U3 has IOVDD beside its core's DVDD. U2 has
        // VDDIO2, and U4 has VCC and DVDD with no supply named for its I/O. U5 feeds its VCCIO from its own 3V3OUT;
        // U6 feeds a core supply only
        let found = fingerprints(&Lvl7, "lvl-7_supplies_without_signals");
        assert_eq!(
            found,
            [
                "LVL-7:net +1V8|net +3V3|part U2",
                "LVL-7:net +1V8|net +3V3|part U4",
                "LVL-7:net +3V3_USB|net +5V|part U5"
            ],
            "{found:?}"
        );
    }

    /// What the check finds on a converter with `extra` as its last pin. The part file states that the pins of its bus
    /// follow `IOVDD`.
    fn converter(extra: (&str, &str, &str)) -> Vec<String> {
        let pins = [
            ("AVDD1", "power_in", "+3V3_A"),
            ("IOVDD", "power_in", "+1V8"),
            ("AGND", "power_in", "GND"),
            ("AIN1P", "input", "/IN_P"),
            ("AINN", "input", "/IN_N"),
            ("REFP", "input", "/VREF"),
            ("REFN", "input", "GND"),
            ("VCM", "output", "/VCM"),
            ("CAPA", "passive", "/CAP"),
            ("~{CS}", "input", "/CS"),
            ("SCLK", "input", "/SCLK"),
            ("DOUT", "tri_state", "/DOUT"),
            extra,
        ];
        let mut opts = crate::RunOptions::default();
        let own = "[docs]\nD = \"D\"\n[[part]]\nname = \"AFX100\"\nmatch = [\"AFX100*\"]\n\
            [[part.pin]]\nnames = [\"CS\", \"SCLK\", \"DOUT\"]\nsupply = \"IOVDD\"\ndoc = \"D p. 1\"\n";
        opts.config
            .part_files
            .insert("own.toml".to_owned(), own.to_owned());
        let design = crate::testing::netlist(&[("U1", "Fixture:AFX100", "AFX100", &pins)]);
        let report = crate::run_with(&[&Lvl7], &design, &opts).unwrap();
        report
            .findings
            .iter()
            .map(|f| f.fingerprint_names().to_owned())
            .collect()
    }

    #[test]
    fn analog_pins_are_no_lines() {
        let found = converter(("CAPD", "passive", "/CAPD"));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn digital_pin_without_a_stated_supply() {
        let found = converter(("GPIO0", "bidirectional", "/GPIO0"));
        assert_eq!(found, ["LVL-7:net +1V8|net +3V3_A|part U1"]);
    }

    #[test]
    fn supply_names() {
        let quiet = |name: &str, all: &[&str], fpga: bool| {
            let all: Vec<String> = all.iter().map(|s| (*s).to_owned()).collect();
            super::feeds_no_lines(None, name, &all, fpga)
        };
        assert!(quiet("VDD1A", &["VDDIO", "VDD1A"], false));
        assert!(quiet("VDD18", &["VDDIO", "VDD18"], false));
        assert!(quiet("VCC", &["VCC", "VCOMH", "VDD"], false));
        assert!(quiet("VCC", &["VCC", "VCCIO1A"], true));
        // A supply of its own for some lines
        assert!(!quiet("VDDIO2", &["VDD", "VDDIO2"], false));
        assert!(!quiet("VCC", &["VCC", "VIO"], false));
        assert!(!quiet("VCCA", &["VCCA", "VCC5V"], false));
        assert!(!quiet("VBAT", &["VBAT", "VCC"], false));
        assert!(!quiet("DVDD", &["DVDD", "VCC"], false));
    }

    #[test]
    fn isolators_have_a_supply_per_side() {
        // I2C isolators, some with both grounds on one net, and digital isolators
        for case in [
            "dec-2_too_little_on_a_rail",
            "gnd-1_split_grounds",
            "gnd-2_isolated_converters",
            "gnd-4_net_across_barrier",
            "gnd-5_parts_across_barrier",
            "gnd-6_barrier_ratings",
            "lvl-14_channel_directions",
        ] {
            let found = fingerprints(&Lvl7, case);
            assert!(found.is_empty(), "{case}: {found:?}");
        }
    }

    #[test]
    fn isolated_transceivers_have_a_supply_per_side() {
        // U5, U6 and U7 are isolated. U1 and U2 have VCC and VIO on one ground
        let found = fingerprints(&Lvl7, "ser-23_bus_ground");
        assert_eq!(
            found,
            [
                "LVL-7:net +3V3|net +5V|part U1",
                "LVL-7:net +3V3|net +5V|part U2"
            ]
        );
    }

    #[test]
    fn rails_and_sides() {
        assert!(one_per_side(2, 2));
        // Both sides on one ground
        assert!(one_per_side(2, 1));
        // A dual gate driver: input side and two outputs
        assert!(one_per_side(3, 3));
        // VCC and VIO on the logic side, and the bus side's supply
        assert!(!one_per_side(3, 2));
    }
}
