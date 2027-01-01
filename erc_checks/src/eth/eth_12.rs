//! `ETH-12` PHY reset released early, or without a pull

use super::eth_ports::{carries_supply, joined};
use super::eth_straps::{datasheet, pin_of};
use crate::boot::boot_pins::{Level, Tie, level};
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::finding::FindingBuilder;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::interface::is_mdio;
use erc_analysis::pins::{Drive, PinUse, named_pins};
use erc_analysis::value::format_si;
use erc_model::class::SwitchKind;
use erc_model::part_data::{LateClock, RefClkPin, ResetHold};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Eth12;

static META: CheckMeta = CheckMeta {
    id: "ETH-12",
    category: "ETH",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
        Need::Conduction,
    ],
    overlaps: &["SEQ-8"],
    params: &[],
};

/// The clock source of a PHY that gives none while an MCU is in reset
enum Clock {
    /// An MCU's clock output
    Mcu(PinId),
    /// A clock output that the part data says software has to set up
    SetUp(PinId),
    /// An oscillator that a pull holds off until a pin of an MCU enables it
    Gated { enable: PinId, by: PinId },
}

/// What holds a reset pin while no firmware runs
enum Reset {
    /// Nothing holds it low: it is released with the supply
    Released { by: Vec<PartId> },
    /// Low, delayed, or set by another part
    Kept,
}

impl Check for Eth12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The Ethernet PHYs clocked by an MCU, or by an oscillator that an MCU has to enable, whose reset pin nothing holds
    /// low until then; and those whose reset a resistor and a capacitor alone release before the time that the
    /// datasheet asks for. Other ICs with such a clock and a reset that nothing holds are candidates: whether they
    /// take a clock that starts after their reset, only their datasheets tell.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !is_phy(cx, part) {
                out.extend(other_part(cx, part));
                continue;
            }
            let early = released_early(cx, part);
            let Some((input, clock)) = clock_inputs(cx, part)
                .into_iter()
                .find_map(|pin| Some((pin, late_clock(cx, pin)?)))
            else {
                out.extend(early);
                continue;
            };
            let before = out.len();
            let resets = cx.pins().of_part(cx.view(), part, |what| {
                what == PinUse::Reset { active_low: true }
            });
            for pin in resets {
                if let Reset::Released { by } = reset(cx, pin) {
                    out.push(late_finding(cx, pin, &by, input, &clock).build());
                }
            }
            // A reset that rises ahead of the clock is one fault, however long the datasheet wants it held
            if out.len() == before {
                out.extend(early);
            }
        }
        out
    }
}

/// An IC with the management interface of a PHY that is no MCU, or one whose part data describes a PHY
fn is_phy(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let class = cx.classes().get(part);
    let data = cx.part_data().get(part);
    let known = data.is_some_and(|entry| entry.data.ethernet_phy.is_some());
    known
        || (class.is_ic()
            && !class.is_programmable()
            && b.part(part)
                .pins
                .iter()
                .any(|pin| is_mdio(&b.pin(*pin).name)))
}

/// The candidate on an IC that is no PHY and no MCU, with its reference from a clock that starts late and a reset input
/// that is released before
fn other_part(cx: &Ctx, part: PartId) -> Option<Finding> {
    let class = cx.classes().get(part);
    if !class.is_ic() || class.is_programmable() || class == PartClass::Oscillator {
        return None;
    }
    // The master clock of an audio codec may come and go
    let is_reference = |pin: &PinId| {
        let name = cx.board().pin(*pin).name.to_uppercase();
        !name.contains("MCLK")
    };
    let (input, clock) = clock_inputs(cx, part)
        .into_iter()
        .filter(is_reference)
        .find_map(|pin| Some((pin, late_clock(cx, pin)?)))?;
    // `SRCLR` of a shift register clears it: its clock only moves data
    let clears = |pin: &PinId| cx.board().pin(*pin).name.to_uppercase().contains("CLR");
    let mut resets = cx
        .pins()
        .of_part(cx.view(), part, |what| {
            what == PinUse::Reset { active_low: true }
        })
        .filter(|pin| !clears(pin));
    let (reset, by) = resets.find_map(|pin| match reset(cx, pin) {
        Reset::Released { by } => Some((pin, by)),
        Reset::Kept => None,
    })?;
    Some(
        late_finding(cx, reset, &by, input, &clock)
            .candidate()
            .build(),
    )
}

/// The pins a PHY takes its clock at
fn clock_inputs(cx: &Ctx, part: PartId) -> BTreeSet<PinId> {
    let mut out: BTreeSet<PinId> = cx
        .pins()
        .of_part(cx.view(), part, |what| {
            matches!(what, PinUse::ClockIn | PinUse::CrystalIn)
        })
        .collect();
    if let Some(entry) = cx.part_data().get(part) {
        let reference = entry.data.pins.iter();
        out.extend(
            reference
                .filter(|data| data.rmii_ref_clk == Some(RefClkPin::In))
                .filter_map(|data| pin_of(cx, part, data)),
        );
    }
    out
}

/// The one source on the line of a clock input, when it waits for an MCU. `None` with a crystal, a free-running
/// oscillator or a part on the line that may give a clock.
fn late_clock(cx: &Ctx, input: PinId) -> Option<Clock> {
    let b = cx.board();
    let own = b.pin(input).part;
    let net = connected(cx, input)?;
    let far = cx
        .conduction()
        .reach(cx.power(), net, Mode::Ac, Limits::default());
    let nets: BTreeSet<NetId> = far.into_iter().map(|path| path.end).chain([net]).collect();
    let pins = nets
        .into_iter()
        .filter(|net| !cx.power().is_power_net(*net))
        .flat_map(|net| net_pins(b, net));
    let mut found: Option<Clock> = None;
    for pin in pins {
        let part = b.pin(pin).part;
        if part == own || !cx.fitted(part) {
            continue;
        }
        let class = cx.classes().get(part);
        if class == PartClass::Crystal {
            return None;
        }
        if waits_for_software(cx, pin) {
            found = found.or(Some(Clock::SetUp(pin)));
        } else if class == PartClass::Oscillator {
            found = Some(gated(cx, part)?);
        } else if class.is_programmable() {
            if gives_clock(cx, pin) {
                found = found.or(Some(Clock::Mcu(pin)));
            }
        } else if class.is_ic() && cx.pins().drive(pin) != Some(Drive::Input) {
            return None;
        }
    }
    found
}

/// Whether the part data lists the pin as a clock output that software has to set up
fn waits_for_software(cx: &Ctx, pin: PinId) -> bool {
    late_output(cx, pin).is_some()
}

/// The entry of the part data on a clock output that software has to set up
fn late_output<'c>(cx: &'c Ctx<'_>, pin: PinId) -> Option<&'c LateClock> {
    let part = cx.board().pin(pin).part;
    let clocks = &cx.part_data().get(part)?.data.late_clocks;
    clocks.iter().find(|clock| {
        // One name at a time: a list gives only the pins that agree best
        let mut names = clock.outputs.iter().map(std::slice::from_ref);
        names.any(|name| named_pins(cx.view(), part, name).contains(&pin))
    })
}

/// Whether an MCU's pin has a clock output among its functions: `MCO` of an STM32, `GPOUT` of an RP2350
fn gives_clock(cx: &Ctx, pin: PinId) -> bool {
    cx.mcu_pins().pins.get(&pin).is_some_and(|mcu| {
        mcu.signals
            .iter()
            .any(|s| s.signal.starts_with("MCO") || s.signal.starts_with("GPOUT"))
    })
}

/// The enable of an oscillator that a pull holds off and a pin of an MCU drives
fn gated(cx: &Ctx, oscillator: PartId) -> Option<Clock> {
    let b = cx.board();
    let of = |what: PinUse| what.runs_high().is_some();
    let mut enables = cx.pins().of_part(cx.view(), oscillator, of);
    enables.find_map(|enable| {
        let on_high = cx.pins().what(enable)?.runs_high()?;
        let level = level(cx, connected(cx, enable)?);
        let share = level.share()?;
        let off = if on_high { share < 0.5 } else { share > 0.5 };
        let by = level.others(cx, enable).find(|pin| {
            let class = cx.classes().get(b.pin(*pin).part);
            class.is_programmable() && cx.pins().drive(*pin) != Some(Drive::Input)
        })?;
        off.then_some(Clock::Gated { enable, by })
    })
}

/// What a reset pin does before firmware runs. A capacitor to ground delays it by a time that may be enough.
fn reset(cx: &Ctx, pin: PinId) -> Reset {
    let Some(net) = connected(cx, pin) else {
        return Reset::Released { by: Vec::new() };
    };
    if cx.power().is_rail(net) {
        return Reset::Released { by: Vec::new() };
    }
    let level = level(cx, net);
    let delayed = level.nets.iter().any(|net| {
        cx.conduction().edges_at(*net).any(|edge| {
            matches!(edge.element, Element::Capacitor(_)) && cx.power().is_ground(edge.far(*net))
        })
    });
    let low = level.share().is_some_and(|share| share < 0.5) || cx.power().is_ground(net);
    if low || delayed || level.set_by_part(cx, pin) || supervised(cx, &level, pin) {
        return Reset::Kept;
    }
    let by = level.up.iter().flat_map(|tie| tie.parts.clone()).collect();
    Reset::Released { by }
}

/// Whether an IC other than an MCU may hold the reset, such as a supervisor with an open-drain output, or a connector
/// brings it from another board
fn supervised(cx: &Ctx, level: &Level, pin: PinId) -> bool {
    level.others(cx, pin).any(|other| {
        let class = cx.classes().get(cx.board().pin(other).part);
        class.is_connector()
            || (class.is_ic()
                && !class.is_programmable()
                && cx.pins().drive(other) != Some(Drive::Input))
    })
}

/// The finding on a reset that only passive parts act on and that ends before the time the datasheet asks for
fn released_early(cx: &Ctx, phy: PartId) -> Option<Finding> {
    let entry = cx.part_data().get(phy)?;
    entry.data.pins.iter().find_map(|data| {
        let hold = data.reset_hold.as_ref()?;
        let pin = pin_of(cx, phy, data)?;
        let release = release(cx, phy, pin, hold)?;
        (release.seconds < hold.seconds).then(|| too_early(cx, pin, hold, &release))
    })
}

/// When a resistor and a capacitor let a reset rise
struct Release {
    /// After the supply is valid
    seconds: f64,
    parts: Vec<PartId>,
    rail: Option<NetId>,
}

/// The time by which a reset has risen that nothing but resistors, capacitors, diodes and buttons act on. The supply
/// is taken to rise at once and the pull-up inside the PHY is left out, so the real time is shorter. `None` where
/// something else may hold the reset, or a value is missing.
fn release(cx: &Ctx, phy: PartId, pin: PinId, hold: &ResetHold) -> Option<Release> {
    let at_once = |rail| {
        Some(Release {
            seconds: 0.0,
            parts: Vec::new(),
            rail,
        })
    };
    let Some(net) = connected(cx, pin) else {
        return at_once(None);
    };
    if cx.power().is_rail(net) {
        return supplies(cx, phy)
            .contains(&net)
            .then(|| at_once(Some(net)))?;
    }
    if cx.power().is_ground(net) {
        return None;
    }
    let level = level(cx, net);
    let acts = |other: PinId| {
        let class = cx.classes().get(cx.board().pin(other).part);
        !(class.is_resistor()
            || class.is_capacitor()
            || class.is_dc_tie()
            || matches!(
                class,
                PartClass::Diode { .. }
                    | PartClass::TestPoint
                    | PartClass::Switch {
                        kind: Some(SwitchKind::Momentary)
                    }
            ))
    };
    if level.others(cx, pin).any(acts) || !level.down.is_empty() {
        return None;
    }
    let mut parts: Vec<PartId> = Vec::new();
    let mut farads = 0.0;
    for net in &level.nets {
        for edge in cx.conduction().edges_at(*net) {
            if let Element::Capacitor(value) = edge.element {
                // One to a supply lifts the reset with it, which is another circuit
                if !cx.power().is_ground(edge.far(*net)) {
                    return None;
                }
                farads += value?;
                parts.push(edge.part);
            }
        }
    }
    let [
        Tie {
            to,
            parts: resistors,
            ohms,
        },
    ] = &level.up[..]
    else {
        // Without a resistor outside, the pull-up inside charges the capacitor with a current of wide spread
        return if level.up.is_empty() && parts.is_empty() {
            at_once(None)
        } else {
            None
        };
    };
    // A rail that is no supply of the PHY may come up later
    if !supplies(cx, phy).contains(to) {
        return None;
    }
    let seconds = if parts.is_empty() {
        0.0
    } else {
        let volts = cx.power().volts(*to).filter(|v| *v > hold.released_at)?;
        (*ohms)? * farads * (volts / (volts - hold.released_at)).ln()
    };
    parts.extend(resistors.iter().copied());
    Some(Release {
        seconds,
        parts,
        rail: Some(*to),
    })
}

/// The nets on the supply pins of a part, with what beads and ties join to them
fn supplies(cx: &Ctx, part: PartId) -> BTreeSet<NetId> {
    cx.pins()
        .of_part(cx.view(), part, |what| what == PinUse::Supply)
        .filter_map(|pin| cx.board().pin(pin).net)
        .flat_map(|net| joined(cx, net, carries_supply, |n| cx.power().is_ground(n)))
        .collect()
}

/// `0.86 ms`
fn time(seconds: f64) -> String {
    format!("{:.3}", seconds * 1e3)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
        + " ms"
}

fn too_early(cx: &Ctx, pin: PinId, hold: &ResetHold, release: &Release) -> Finding {
    let b = cx.board();
    let who = pin_list(cx, &[pin]);
    let wanted = time(hold.seconds);
    let message = if release.seconds > 0.0 {
        format!(
            "{} release {who} within {} of the supply, and the datasheet wants the reset held for at least {wanted}",
            designators(cx, release.parts.iter().copied()),
            time(release.seconds)
        )
    } else {
        format!(
            "nothing holds {who} low at power-up, and the datasheet wants the reset held for at least {wanted} after \
             the supply is valid"
        )
    };
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .related_parts(release.parts.iter().copied())
        .related_nets(release.rail)
        .message(message)
        .fact("least reset time", wanted, datasheet(&hold.doc))
        .fact(
            "reset ends by",
            format_si(hold.released_at, Unit::Volt),
            datasheet(&hold.doc),
        );
    for part in &release.parts {
        let value = cx.values().get(*part);
        let name = b.part(*part).designator.as_str();
        if let Some(source) = &value.source {
            f = f.fact(name, &value.text, source.clone());
        }
        f = f.input(name, &value.text);
    }
    f.fix(format!(
        "a larger capacitor on the reset, a supervisor, or a GPIO with a pull-down that releases it after {}",
        time(hold.seconds)
    ))
    .build()
}

/// The finding on a reset that is released before the clock runs
fn late_finding<'c, 'a>(
    cx: &'c Ctx<'a>,
    reset: PinId,
    by: &[PartId],
    input: PinId,
    clock: &Clock,
) -> FindingBuilder<'c, 'a> {
    let b = cx.board();
    let one = |pin: PinId| pin_list(cx, &[pin]);
    let part = b.pin(reset).part;
    let phy = is_phy(cx, part);
    let mut f = cx.finding(&META).pin(reset).related_pins([input]);
    let (source, fact) = match clock {
        Clock::Mcu(pin) => {
            f = f.related_pins([*pin]);
            (
                format!("{}, which gives none before firmware sets it up", one(*pin)),
                (
                    format!("clock output of {}", b.pin_name(*pin)),
                    Provenance::Vendor {
                        name: "MCU pin data".into(),
                    },
                ),
            )
        }
        Clock::SetUp(pin) => {
            f = f.related_pins([*pin]);
            let source = late_output(cx, *pin).map_or_else(
                || Provenance::Derived {
                    rule: "the part data of its source".into(),
                },
                |clock| datasheet(&clock.doc),
            );
            (
                format!("{}, which gives none before software sets it up", one(*pin)),
                (format!("clock output {}", one(*pin)), source),
            )
        }
        Clock::Gated { enable, by } => {
            let oscillator = b.pin(*enable).part;
            f = f.related_pins([*enable, *by]).related_parts([oscillator]);
            (
                format!(
                    "{}, off until {} enables it at {}",
                    b.part(oscillator).designator,
                    one(*by),
                    one(*enable)
                ),
                (
                    format!("enable of {}", b.part(oscillator).designator),
                    Provenance::Derived {
                        rule: "the pull on its enable".into(),
                    },
                ),
            )
        }
    };
    let rail = connected(cx, reset).filter(|net| cx.power().is_rail(*net));
    let how = if let Some(rail) = rail {
        format!("{} holds up", b.net(rail).name)
    } else if by.is_empty() {
        "nothing on the board holds".to_owned()
    } else {
        format!("{} holds up", designators(cx, by.iter().copied()))
    };
    f.related_parts(by.iter().copied())
        .related_nets(rail)
        .message(format!(
            "{how} {}, so {} leaves its reset with the supply, while its clock at {} comes from {source}: it \
             reads its straps and starts its PLL without a clock",
            one(reset),
            if phy {
                "the PHY"
            } else {
                b.part(part).designator.as_str()
            },
            one(input),
        ))
        .fact(fact.0, "off in reset", fact.1)
        .fix(
            "a pull-down on the reset and a GPIO that releases it once the clock runs, or a crystal or a \
             free-running oscillator",
        )
}

inventory::submit!(Registered(&Eth12));

#[cfg(test)]
mod tests {
    #[test]
    fn resets_ahead_of_the_clock() {
        // U1 takes the MCU's MCO with its reset pulled up, U2 an oscillator that is off until the MCU enables it with
        // nothing on its reset. Right: U3 like U1 with a pull-down. U4 on a free-running oscillator and U5 on a
        // crystal have a clock in time, but only a pull-up on the reset that the datasheet wants held for 25 ms
        let found = crate::testing::fingerprints(&super::Eth12, "eth-12_reset_before_clock");
        assert_eq!(
            found,
            [
                "ETH-12:pin U1.15",
                "ETH-12:pin U2.15",
                "ETH-12:pin U4.15",
                "ETH-12:pin U5.15"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn resets_of_too_short_a_time() {
        // U1: 10 kΩ and 100 nF, 0.86 ms; U3: a pull-up alone. Right: U2 with 10 µF, 86 ms; U4, which an MCU resets
        let found = crate::testing::fingerprints(&super::Eth12, "eth-12_reset_time");
        assert_eq!(found, ["ETH-12:pin U1.19", "ETH-12:pin U3.19"], "{found:?}");
    }

    #[test]
    fn clocks_that_wait_for_software() {
        // U1 takes CLKOUT0 of the AM62x U10, U2 a blank Si5351, both with the reset pulled up. U5, a USB hub on the
        // same generator, is a candidate. Right: U3 like U1 with a pull-down, U4 on WKUP_CLKOUT0, which runs after reset
        let found = crate::testing::fingerprints(&super::Eth12, "eth-12_software_clocks");
        assert_eq!(
            found,
            ["ETH-12:pin U1.15", "ETH-12:pin U2.15", "ETH-12:pin U5.26"],
            "{found:?}"
        );
    }

    #[test]
    fn a_clear_of_a_shift_register_is_no_reset() {
        // The reset of the candidate U5 gets the name that a shift register gives its clear
        let sheet =
            include_str!("../../../test_schematics/sources/eth-12_software_clocks.kicad_sch");
        let pin = |name: &str| {
            format!("(name \"{name}\" (effects (font (size 1.27 1.27)))) (number \"26\"")
        };
        let renamed = sheet.replace(&pin("~{RESET}"), &pin("~{SRCLR}"));
        assert_ne!(renamed, sheet);
        let found = crate::testing::fingerprints_of(&super::Eth12, &renamed);
        assert!(!found.iter().any(|f| f.contains("U5")), "{found:?}");
    }

    #[test]
    fn times() {
        assert_eq!(super::time(25e-3), "25 ms");
        assert_eq!(super::time(0.857e-3), "0.857 ms");
    }
}
