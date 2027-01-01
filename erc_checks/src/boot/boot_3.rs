//! `BOOT-3` Strapping pin pulled to an unwanted mode

use super::boot_3_led::{Lit, lit};
use super::boot_pins::{Level, Tie, WrongStrap, level, role_source, with_role, wrong_straps};
use crate::meta::*;
use crate::mux::mux_pins::shown;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::{ResetRole, StrapLevel};
use erc_model::{PartId, PinId, Provenance, Unit};

pub struct Boot3;

static META: CheckMeta = CheckMeta {
    id: "BOOT-3",
    category: "BOOT",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::BootPins,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "high_share",
            default: 0.7,
            unit: "",
            doc: "share of the rail from which BOOT0 reads high, for a pin with a pull-up and a pull-down",
            choices: &[],
        },
        Param {
            name: "strong_pull_down",
            default: 10e3,
            unit: "ohm",
            doc: "largest resistance to ground that holds a boot pin low against the chip's internal pull-up, or to a rail that holds a strap high against an internal pull-down",
            choices: &[],
        },
        Param {
            name: "low_share",
            default: 0.3,
            unit: "",
            doc: "share of the pin's supply up to which a strap with an LED on it reads low",
            choices: &[],
        },
        Param {
            name: "led_forward",
            default: 2.0,
            unit: "V",
            doc: "forward voltage of a red, orange, amber or yellow LED without part data, at the small current of a pull resistor or less",
            choices: &[],
        },
        Param {
            name: FUSES,
            default: 0.0,
            unit: "",
            doc: "override_straps: production burns the fuses that set the flash voltage in place of its strap, EFUSE_SDIO_FORCE of an ESP32 or EFUSE_VDD_SPI_FORCE of an ESP32-S3; as_delivered: no fuse is burned",
            choices: &["as_delivered", "override_straps"],
        },
    ],
};

const FUSES: &str = "fuses";

/// Whether the project states that burned fuses set what some straps set as delivered
pub(super) fn fuses_override(cx: &Ctx) -> bool {
    cx.choice(&META, FUSES) == "override_straps"
}

impl Check for Boot3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The boot pins whose resistors select another memory than the flash: BOOT0 of an STM32 high, QSPI_SS of an
    /// RP2350 low. So do the straps of other parts at the level that the part data calls wrong. And those an LED keeps
    /// from their right level. A pin that a push-pull output, a latching switch or a jumper header sets too is chosen
    /// on the board and left alone.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let high = with_role(cx, ResetRole::Boot0).filter_map(|pin| {
            let held = held(cx, pin)?;
            // Without a resistor an LED may still work against the pull inside the chip
            if held
                .share()
                .is_none_or(|share| share < cx.param(&META, "high_share"))
            {
                return by_led(cx, pin, &held, &BOOT0_HIGH, role_source());
            }
            finding(
                cx,
                pin,
                Level::strongest(&held.up)?,
                &BOOT0_HIGH,
                role_source(),
            )
        });
        let low = with_role(cx, ResetRole::BootLow).filter_map(|pin| {
            let held = held(cx, pin)?;
            if !holds(cx, &held.down, &held.up) {
                return by_led(cx, pin, &held, &QSPI_SS_LOW, role_source());
            }
            finding(
                cx,
                pin,
                Level::strongest(&held.down)?,
                &QSPI_SS_LOW,
                role_source(),
            )
        });
        let straps = wrong_straps(cx);
        let straps = straps.iter().filter_map(|strap| wrong_strap(cx, strap));
        high.chain(low).chain(straps).collect()
    }
}

/// What a level at reset does, for the message
struct Effect<'t> {
    high: bool,
    starts: &'t str,
    /// The same without the level
    then: &'t str,
    /// The pin's role, the value of the fact
    role: &'t str,
    fix: &'t str,
}

const BOOT0_HIGH: Effect = Effect {
    high: true,
    starts: "BOOT0 is high at reset and the chip starts its ROM bootloader or SRAM instead of the flash",
    then: "the chip starts its ROM bootloader or SRAM instead of the flash",
    role: "BOOT0, read with the option bytes as delivered",
    fix: "a pull-down on the pin, and a signal that idles high on another pin",
};

const QSPI_SS_LOW: Effect = Effect {
    high: false,
    starts: "it is low at reset and the chip starts its USB bootloader instead of the flash",
    then: "the chip starts its USB bootloader instead of the flash",
    role: "low starts the USB bootloader",
    fix: "no pull-down: the chip's own pull-up starts the flash, a button to ground the bootloader",
};

/// Whether the ties to one side hold a pin there: none to the other side, and a resistor strong enough for the pull
/// inside the part
fn holds(cx: &Ctx, ties: &[Tie], against: &[Tie]) -> bool {
    against.is_empty()
        && Level::strongest(ties)
            .and_then(|tie| tie.ohms)
            .is_some_and(|ohms| ohms <= cx.param(&META, "strong_pull_down"))
}

/// The finding on a strap that a resistor strong enough for the pull inside the part holds at its wrong level, or that
/// an LED keeps from the right one
fn wrong_strap(cx: &Ctx, strap: &WrongStrap) -> Option<Finding> {
    let held = held(cx, strap.pin)?;
    let high = strap.wrong.level == StrapLevel::High;
    let (ties, against) = if high {
        (&held.up, &held.down)
    } else {
        (&held.down, &held.up)
    };
    let level = if high { "high" } else { "low" };
    let effect = Effect {
        high,
        starts: &format!("it is {level} at reset and {}", strap.wrong.effect),
        then: &strap.wrong.effect,
        role: &format!("a strap, read at reset ({})", strap.doc),
        fix: "the strap's other level, or the other function of the line on a pin that is no strap",
    };
    if !holds(cx, ties, against) {
        return by_led(cx, strap.pin, &held, &effect, strap.source.clone());
    }
    finding(
        cx,
        strap.pin,
        Level::strongest(ties)?,
        &effect,
        strap.source.clone(),
    )
}

/// The finding on a boot pin that an LED with its resistor keeps between the two levels, or takes to the wrong one
fn by_led(
    cx: &Ctx,
    pin: PinId,
    held: &Level,
    effect: &Effect,
    source: Provenance,
) -> Option<Finding> {
    let b = cx.board();
    let share = cx.param(
        &META,
        if effect.high {
            "low_share"
        } else {
            "high_share"
        },
    );
    let Lit {
        led,
        resistors,
        to,
        volts,
        supply,
        forward,
        forward_source,
    } = lit(cx, pin, held, effect.high, |name| {
        (cx.param(&META, name), cx.param_source(&META, name))
    })?;
    let right = if effect.high {
        volts <= supply * share
    } else {
        volts >= supply * share
    };
    if right {
        return None;
    }
    let level = if effect.high { "high" } else { "low" };
    let volt = |v: f64| format_si((v * 100.0).round() / 100.0, Unit::Volt);
    let mut f = cx
        .finding(&META)
        .severity(Severity::Warning)
        .net(b.pin(pin).net?)
        .pin(pin)
        .related_parts(std::iter::once(led).chain(resistors.iter().copied()))
        .related_nets([to])
        .message(format!(
            "{} stands at about {} of its {} at reset, because the LED {} to {} is on it: it may read {level}, and then {}",
            shown(b, pin),
            volt(volts),
            volt(supply),
            b.part(led).designator,
            b.net(to).name,
            effect.then,
        ))
        .fact(format!("{} at reset", shown(b, pin)), effect.role, source)
        .fact(
            format!("{} forward voltage", b.part(led).designator),
            volt(forward),
            forward_source,
        )
        .input("high", effect.high)
        .input("forward", forward);
    for part in resistors {
        f = value_fact(cx, f, part);
    }
    Some(
        f.fix("the LED on a pin that is no strap, or behind a transistor; else the LED to the other supply line, so that it pulls the pin to its right level")
            .build(),
    )
}

/// What the resistors on a pin's net do, when nothing else sets its level
fn held(cx: &Ctx, pin: PinId) -> Option<Level> {
    let held = level(cx, cx.board().pin(pin).net?);
    (!held.set_by_part(cx, pin)).then_some(held)
}

fn finding(
    cx: &Ctx,
    pin: PinId,
    tie: &Tie,
    effect: &Effect,
    source: Provenance,
) -> Option<Finding> {
    let b = cx.board();
    let net = b.pin(pin).net?;
    let to = &b.net(tie.to).name;
    let holds = if tie.parts.is_empty() {
        format!("is on {to}")
    } else {
        format!(
            "is pulled to {to} by {}",
            designators(cx, tie.parts.iter().copied())
        )
    };
    let mut f = cx
        .finding(&META)
        .net(net)
        .pin(pin)
        .related_parts(tie.parts.iter().copied())
        .related_nets([tie.to])
        .message(format!("{} {holds}: {}", shown(b, pin), effect.starts))
        .fact(format!("{} at reset", shown(b, pin)), effect.role, source)
        .input("high", effect.high);
    for part in &tie.parts {
        f = value_fact(cx, f, *part);
    }
    Some(f.fix(effect.fix).build())
}

/// Adds a resistor's value as a fact and an input of the verdict
fn value_fact<'c, 'a>(
    cx: &Ctx,
    f: crate::finding::FindingBuilder<'c, 'a>,
    part: PartId,
) -> crate::finding::FindingBuilder<'c, 'a> {
    let name = &cx.board().part(part).designator;
    let value = cx.values().get(part);
    match (value.value, &value.source) {
        (Some(ohms), Some(source)) => f
            .fact(name, format_si(ohms, Unit::Ohm), source.clone())
            .input(format!("{name}.value"), ohms),
        _ => f,
    }
}

inventory::submit!(Registered(&Boot3));

#[cfg(test)]
mod tests {
    #[test]
    fn straps_from_the_part_data() {
        // IO0 of U1 pulled low, IO12 of U2 pulled up. Right: U3 with IO0 pulled up beside a button and IO12 pulled
        // down, U4 whose IO12 a transceiver drives, which is MUX-4's
        let found = crate::testing::fingerprints(&super::Boot3, "boot-3_module_straps");
        assert_eq!(
            found,
            ["BOOT-3:net /MODE|pin U1.25", "BOOT-3:net /SD_D2|pin U2.14"],
            "{found:?}"
        );
    }

    #[test]
    fn straps_with_an_led() {
        // D1 of U1 to ground holds IO0 under its high level, D2 of U2 to the rail lifts IO45 above its low level.
        // Right: U3 with the two LEDs the other way round, U4 with a green LED of unknown forward voltage, U5 whose
        // IO45 reads nothing on a module with PSRAM
        let schematic = "boot-3_strap_with_led";
        let found = crate::testing::fingerprints(&super::Boot3, schematic);
        let boot = "BOOT-3:net /STAT_1|pin U1.27";
        assert_eq!(found, [boot, "BOOT-3:net /STAT_2|pin U2.26"], "{found:?}");
        // The fuse replaces the strap of the flash voltage, not that of the boot mode
        let mut opts = crate::testing::with_project(schematic);
        opts.config
            .set("BOOT-3.fuses", 1.0)
            .expect("a choice of the check");
        let found = crate::testing::fingerprints_with(&super::Boot3, schematic, &opts);
        assert_eq!(found, [boot], "{found:?}");
    }

    #[test]
    fn led_on_boot0_without_a_resistor() {
        // A red LED and 1 kΩ from the rail lift BOOT0 to about 1.3 V, against a pull-down of 40 kΩ inside the chip
        let names: Vec<String> = (1..=44).map(|number| format!("X{number}")).collect();
        let nets: Vec<String> = (1..=44)
            .map(|number| format!("unconnected-(U1-X{number}-Pad{number})"))
            .collect();
        let mut pins: Vec<(&str, &str, &str)> = names
            .iter()
            .zip(&nets)
            .map(|(name, net)| (name.as_str(), "passive", net.as_str()))
            .collect();
        // The vendor's data knows the part by its GPIOs
        pins[9].0 = "PA0";
        pins[22] = ("VSS", "power_in", "GND");
        pins[23] = ("VDD", "power_in", "+3V3");
        pins[43] = ("BOOT0", "input", "BOOT0");
        let design = crate::testing::netlist(&[
            ("U1", "MCU_ST_STM32F1:STM32F103C8Tx", "STM32F103C8T6", &pins),
            (
                "D1",
                "Device:LED",
                "red",
                &[("K", "passive", "BOOT0"), ("A", "passive", "LED_A")],
            ),
            (
                "R1",
                "Device:R",
                "1k",
                &[("1", "passive", "LED_A"), ("2", "passive", "+3V3")],
            ),
        ]);
        let data = "[docs]\nX = \"Example\"\n[[part]]\nname = \"STM32F103x8/xB\"\n\
                    match = [\"STM32F103?[8B]*\"]\n[[part.pin]]\nnames = [\"BOOT0\"]\n\
                    supply = \"VDD\"\n\
                    pull = { side = \"down\", ohms = { typ = 40e3, doc = \"X p. 1\" }, doc = \"X p. 1\" }\n\
                    doc = \"X p. 1\"\n";
        let mut opts = crate::RunOptions::default();
        opts.config
            .part_files
            .insert("own.toml".to_owned(), data.to_owned());
        let report = crate::run_with(&[&super::Boot3], &design, &opts).unwrap();
        let found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(found, ["BOOT-3:net BOOT0|pin U1.44"], "{found:?}");
    }

    #[test]
    fn boot_pins_at_the_wrong_level() {
        // The I2C pull-up R1 on PB8-BOOT0 of U1, BOOT0 of U2 on the rail, a strong pull-up R3 against the pull-down
        // R4 on U3, QSPI_SS of U4 pulled down. Right or not judged: U5 pulled down, U6 with a jumper header, U7 of a
        // family that ignores the pin as delivered, U8 pulled up like a flash's chip select. U10 behind 10 kΩ and U11
        // with two pull-ups stand at 0.91 and 0.71 of the rail; the button of U12 only pulls low while it is pressed.
        // Right: U13 with a button to the rail, U14 with a DIP switch to ground
        let found = crate::testing::fingerprints(&super::Boot3, "boot-3_wrong_boot_level");
        assert_eq!(
            found,
            [
                "BOOT-3:net /+3V3|pin U2.94",
                "BOOT-3:net /KEY|pin U12.94",
                "BOOT-3:net /LONG|pin U10.94",
                "BOOT-3:net /PAIR|pin U11.94",
                "BOOT-3:net /QSPI_SS1|pin U4.60",
                "BOOT-3:net /SCL|pin U1.61",
                "BOOT-3:net /STRAP|pin U3.61",
            ],
            "{found:?}"
        );
    }
}
