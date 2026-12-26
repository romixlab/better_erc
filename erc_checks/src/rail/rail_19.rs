//! `RAIL-19` Analog supply on the digital rail without a filter

use super::{designators, ground_named, pin_list};
use crate::lay::lay_25::is_voltage_reference;
use crate::meta::*;
use crate::short::described;
use crate::{Ctx, Finding};
use erc_analysis::analog::{AmpPin, amp_pin};
use erc_analysis::feed::power_in_on;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId};
use std::collections::BTreeSet;

pub struct Rail19;

static META: CheckMeta = CheckMeta {
    id: "RAIL-19",
    category: "RAIL",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// An analog supply or reference input by its name: `VDDA`, `AVDD`, `AVCC`, `ADC_AVDD`, `VDDA2`, `VREF+`,
/// `VREFP`, `VDD_ANA` (not `VCCA`, a translator's A side)
pub(crate) fn analog_supply_name(name: &str) -> bool {
    let n = name.to_uppercase();
    n.split(['/', '_', '-', ' '])
        .chain(std::iter::once(n.as_str()))
        .any(|w| {
            let base = w.trim_end_matches(|c: char| c.is_ascii_digit());
            matches!(
                base,
                "VDDA" | "AVDD" | "AVCC" | "VREF+" | "VREFP" | "VDDANA" | "AVDDA"
            )
        })
        || (n.starts_with("VDD") && n.split('_').any(|w| w == "ANA" || w == "ANALOG"))
}

/// Whether a part has analog circuits only, so that its supply pin puts no switching noise on a rail: an op-amp or a
/// voltage reference without a digital line, or an IC whose every signal pin is known to be analog. The output of an IC
/// that its description calls an amplifier, such as a current-sense amplifier, is; a gate driver has the same pin names.
/// A comparator switches its output, and a regulator passes on the current of its load: both count as digital, and so
/// does an IC with a pin of no known use or with a supply pin named for logic.
fn analog_only(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let text = described(cx, part);
    let amplifier = text.contains("amplifier") && !text.contains("driver");
    let uses = || {
        b.part(part).pins.iter().map(|pin| {
            cx.pins().what(*pin).or_else(|| {
                let pin = b.pin(*pin);
                let role = amp_pin(&pin.name, pin.etype.get().copied());
                (amplifier && role.is_some_and(|(role, _)| role == AmpPin::Out))
                    .then_some(PinUse::AnalogOutput)
            })
        })
    };
    let digital = |what: PinUse| {
        matches!(
            what,
            PinUse::Data
                | PinUse::Gpio
                | PinUse::ChipSelect { .. }
                | PinUse::ClockIn
                | PinUse::ClockOut
                | PinUse::Interrupt
        )
    };
    let signal = |what: PinUse| {
        matches!(
            what,
            PinUse::AnalogInput | PinUse::AnalogOutput | PinUse::Sense
        )
    };
    let quiet = |what: PinUse| {
        matches!(
            what,
            PinUse::Supply
                | PinUse::Ground
                | PinUse::Reference
                | PinUse::Setting
                | PinUse::Compensation
                | PinUse::Enable { .. }
                | PinUse::Standby { .. }
                | PinUse::ExposedPad
                | PinUse::NoConnect
        )
    };
    // `DVDD`, `IOVDD`: a converter whose symbol leaves out the lines of its bus
    let logic_supply = b.part(part).pins.iter().any(|pin| {
        let name = b.pin(*pin).name.to_ascii_uppercase();
        [
            "DVDD", "DVCC", "VDDD", "VCCD", "VDDIO", "VCCIO", "IOVDD", "IOVCC", "VIO", "VLOGIC",
        ]
        .iter()
        .any(|logic| name.starts_with(logic))
    });
    if logic_supply {
        return false;
    }
    match cx.classes().get(part) {
        PartClass::Opamp => !uses().flatten().any(digital),
        PartClass::Ic if is_voltage_reference(cx, part) => !uses().flatten().any(digital),
        PartClass::Ic => {
            uses().flatten().any(signal)
                && uses().all(|what| what.is_some_and(|what| signal(what) || quiet(what)))
        }
        _ => false,
    }
}

impl Check for Rail19 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The nets of analog supply pins (by name) with, on the same net or behind 0 Ω resistors, jumpers or net
    /// ties only, the power pins of digital supplies: power inputs not named analog or ground, of parts that are not
    /// [`analog_only`]
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let feeds = cx.feeds();
        let mut out = Vec::new();
        let analog = |p: PinId| {
            let pin = b.pin(p);
            cx.fitted(pin.part)
                && analog_supply_name(&pin.name)
                && pin.etype.get() != Some(&EcadPinType::PowerOut)
        };
        for i in 0..b.nets.len() {
            let net = NetId::from_index(i);
            if !power.is_rail(net) {
                continue;
            }
            let analog_pins: Vec<PinId> = net_pins(b, net).filter(|p| analog(*p)).collect();
            if analog_pins.is_empty() {
                continue;
            }
            let region = feeds.reach([net], &|l| l.transparent());
            let mut digital: Vec<PinId> = Vec::new();
            let mut digital_nets: BTreeSet<NetId> = BTreeSet::new();
            let mut ties: BTreeSet<PartId> = BTreeSet::new();
            for (n, path) in &region {
                let d: Vec<PinId> = power_in_on(cx.view(), *n)
                    .into_iter()
                    .filter(|p| !analog(*p) && !ground_named(cx, *p))
                    .filter(|p| !analog_only(cx, b.pin(*p).part))
                    .collect();
                if !d.is_empty() {
                    digital.extend(d);
                    digital_nets.insert(*n);
                    ties.extend(path.iter().copied());
                }
            }
            if digital.is_empty() {
                continue;
            }
            let how = if ties.is_empty() {
                "on the same net".to_string()
            } else {
                format!("through {} only", designators(cx, ties.iter().copied()))
            };
            let digital_net_names: Vec<&str> = digital_nets
                .iter()
                .map(|n| b.net(*n).name.as_str())
                .collect();
            out.push(
                cx.finding(&META)
                    .net(net)
                    .nets(digital_nets.iter().copied())
                    .pins(analog_pins.iter().copied())
                    .parts(ties.iter().copied())
                    .related_parts(digital.iter().map(|p| b.pin(*p).part))
                    .message(format!(
                        "analog supply {} on {} shares {} with the digital supply pins of {} {how}: no ferrite, RC or regulator filters it",
                        pin_list(cx, &analog_pins),
                        b.net(net).name,
                        digital_net_names.join(", "),
                        designators(cx, digital.iter().map(|p| b.pin(*p).part)),
                    ))
                    .fix("a ferrite or a small RC with the decoupling on the pin side, or a separate LDO; keep a 0 Ω footprint as the option")
                    .build(),
            );
        }
        out
    }
}

inventory::submit!(Registered(&Rail19));

#[cfg(test)]
mod tests {
    use super::analog_supply_name;

    #[test]
    fn analog_names() {
        for n in [
            "VDDA", "AVDD", "ADC_AVDD", "VREF+", "VDDA2", "VDD_ANA", "AVCC",
        ] {
            assert!(analog_supply_name(n), "{n}");
        }
        for n in ["VDD", "VCCA", "VREF", "IOVDD", "DVDD", "VDDIO"] {
            assert!(!analog_supply_name(n), "{n}");
        }
    }

    #[test]
    fn unfiltered_analog_supply() {
        let found =
            crate::testing::fingerprints(&super::Rail19, "rail-19_unfiltered_analog_supply");
        assert_eq!(
            found,
            [
                "RAIL-19:net +3V3|net +3V3_VDDA|part R1|pin U2.2",
                "RAIL-19:net +3V3|pin U1.2"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn analog_parts_on_an_analog_rail() {
        // The converter U1 shares +3V3_A with an op-amp, a current-sense amplifier and a voltage reference. U5 shares
        // +3V3_B with an op-amp and an EEPROM, U8 shares +3V3_C with a comparator
        let found = crate::testing::fingerprints(&super::Rail19, "rail-19_analog_rail");
        assert_eq!(
            found,
            ["RAIL-19:net +3V3_B|pin U5.1", "RAIL-19:net +3V3_C|pin U8.1"],
            "{found:?}"
        );
    }
}
