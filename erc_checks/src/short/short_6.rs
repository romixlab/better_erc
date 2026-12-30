//! `SHORT-6` Input shorted to ground or power without a resistor

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::power::{NameRole, read_name};
use erc_model::{EcadPinType, PartClass, PinId};

pub struct Short6;

static META: CheckMeta = CheckMeta {
    id: "SHORT-6",
    category: "SHORT",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

impl Check for Short6 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// IO pins of fitted ICs straight on a rail or a ground: a pin that can drive becomes a short when it drives the
    /// other level. An IO is what the symbol types bidirectional or tri-state, and a GPIO of an MCU with pin data
    /// that it types as an input ([`gpio_drawn_as_input`]). A pin that is a supply on the part's package belongs on
    /// its rail ([`is_supply`]). On a regulator or load switch the symbol's type may be all that is wrong: a warning,
    /// but not on a pin named as an IO ([`io_name`]), which firmware sets over the part's bus.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        let power = cx.power();
        let mut out = Vec::new();
        for p in cx.view().fitted_components() {
            let class = classes.get(p);
            if !(class.is_ic() || class == PartClass::Unknown) {
                continue;
            }
            for q in &b.part(p).pins {
                let pin = b.pin(*q);
                let Some(net) = pin.net else { continue };
                let io = matches!(
                    pin.etype.get(),
                    Some(EcadPinType::Bidirectional | EcadPinType::TriState)
                ) || gpio_drawn_as_input(cx, *q);
                if !io || !power.is_power_net(net) || is_supply(cx, *q, power.is_ground(net)) {
                    continue;
                }
                let to = if power.is_ground(net) {
                    "ground"
                } else {
                    "rail"
                };
                let power_ic = matches!(class, PartClass::Regulator { .. } | PartClass::LoadSwitch);
                let severity = if power_ic && !io_name(&pin.name) {
                    Severity::Warning
                } else {
                    META.severity
                };
                out.push(
                    cx.finding(&META)
                        .severity(severity)
                        .pin(*q)
                        .part(p)
                        .net(net)
                        .message(format!(
                            "{} ({}, {}) is tied straight to the {to} {}: a short when it drives the other level",
                            b.pin_name(*q),
                            pin.name,
                            pin.etype.get().map_or("?", |t| t.name()),
                            b.net(net).name
                        ))
                        .fix("tie through 1-10 kΩ, or leave it open and set it to analog or output-low in firmware (LEAK-3)")
                        .build(),
                );
            }
        }
        out
    }
}

/// Whether the symbol types a GPIO of an MCU as an input that firmware can turn into an output. One with a role at
/// reset (`PB8-BOOT0`) is left alone: a direct tie that sets the boot mode is common.
fn gpio_drawn_as_input(cx: &Ctx, pin: PinId) -> bool {
    let mcu = cx.mcu_pins();
    cx.board().pin(pin).etype.get() == Some(&EcadPinType::Input)
        && mcu.pins.contains_key(&pin)
        && mcu.at_reset(pin).is_empty()
}

/// Whether a pin that its symbol types as an IO is a supply or a ground. An MCU's package decides where the vendor's
/// pin data knows it: pin 31 of an STM32G0B1CET6 is PC7, of an STM32G0B1CET6N VDDIO2, whatever the symbol names there.
/// Else a name that offers a supply of the net's kind beside a GPIO (`VDDIO2/PC7` on a rail) leaves it open.
fn is_supply(cx: &Ctx, pin: PinId, grounded: bool) -> bool {
    if cx.mcu_pins().pins.contains_key(&pin) {
        return false;
    }
    let mut others = cx.mcu_pins().other_pinouts.iter().flat_map(|o| &o.pins);
    if others.any(|o| o.pin == pin && o.has.is_none()) {
        return true;
    }
    let name = &cx.board().pin(pin).name;
    matches!(
        read_name(name, false).role,
        NameRole::Rail(_) | NameRole::Ground(_)
    ) || offers_supply(name, grounded)
}

/// Whether one of the names of a pin is that of a ground, or else of a rail: `VDDIO2/PC7`, `PC7(VDDIO2)`
fn offers_supply(name: &str, grounded: bool) -> bool {
    name.split(['/', '(', ')', ',', ' '])
        .map(|n| read_name(n, false).role)
        .any(|role| match role {
            NameRole::Rail(_) => !grounded,
            NameRole::Ground(_) => grounded,
            _ => false,
        })
}

/// Whether one of a pin's names is that of a general-purpose IO: `GPIO1`, `GPIO_3`, `IO2`, `GP0`
fn io_name(name: &str) -> bool {
    name.split('/').any(|n| {
        let n = n.trim().to_uppercase();
        ["GPIO", "GP", "IO"].iter().any(|stem| {
            n.strip_prefix(stem).is_some_and(|rest| {
                let digits = rest.trim_start_matches('_');
                (digits.is_empty() && *stem == "GPIO")
                    || (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
            })
        })
    })
}

inventory::submit!(Registered(&Short6));

#[cfg(test)]
mod tests {
    #[test]
    fn ios_tied_hard() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short6, "short-6_io_tied_to_rail"),
            ["SHORT-6:net GND|part U1|pin U1.3"]
        );
    }

    #[test]
    fn pins_of_a_power_controller_warn() {
        // U1 is a load switch with its mode pin typed bidirectional on ground, U2 a controller with an IO there, U3 a
        // power controller with its GPIO1 on a rail
        let report = crate::testing::report_with(
            &super::Short6,
            "short-6_power_controller",
            &crate::RunOptions::default(),
        );
        let mut found: Vec<_> = report
            .findings
            .iter()
            .map(|f| (f.subject_names().join(" "), f.severity()))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                (
                    "net +3V3 part U3 pin U3.5".to_owned(),
                    crate::Severity::Error
                ),
                (
                    "net GND part U1 pin U1.4".to_owned(),
                    crate::Severity::Warning
                ),
                (
                    "net GND part U2 pin U2.2".to_owned(),
                    crate::Severity::Error
                ),
            ]
        );
    }

    #[test]
    fn supplies_shared_with_an_io() {
        // U1, an STM32G0B1CET6N whose symbol names PC7 at its VDDIO2 pin, U2 the same with VDDIO2/PC7 and VSS/PC6, U4 a
        // part of no known package with VDDIO2/PC7: supplies on their rails. U3, an STM32G0B1CET6, has PC7 there. U5, the same part, has PB2 drawn as
        // an input on ground, and PA14-BOOT0 as well, which has a role at reset.
        assert_eq!(
            crate::testing::fingerprints(&super::Short6, "short-6_shared_supply_pins"),
            [
                "SHORT-6:net +3V3|part U3|pin U3.31",
                "SHORT-6:net GND|part U5|pin U5.21"
            ]
        );
    }

    #[test]
    fn names_that_offer_a_supply() {
        for name in ["VDDIO2/PC7", "PC7(VDDIO2)", "PC7/VDDIO2"] {
            assert!(super::offers_supply(name, false), "{name}");
            assert!(!super::offers_supply(name, true), "{name}");
        }
        assert!(super::offers_supply("VSS/PC6", true));
        assert!(!super::offers_supply("PC7/USART3_TX", false));
        assert!(!super::offers_supply("GPIO1", false));
    }

    #[test]
    fn io_names() {
        for name in ["GPIO1", "GPIO_3", "GPIO", "MODE/GPIO2", "IO4", "GP0"] {
            assert!(super::io_name(name), "{name}");
        }
        for name in ["MODE", "SDA", "IOUT", "GPAD", "IO", "ION"] {
            assert!(!super::io_name(name), "{name}");
        }
    }

    #[test]
    fn sense_and_control_nets_are_no_rails() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short6, "short-6_sense_nets"),
            [
                "SHORT-6:net +3V3|part U1|pin U1.6",
                "SHORT-6:net /+5V_S|part U2|pin U2.3"
            ]
        );
    }
}
