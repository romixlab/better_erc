//! One peripheral of an MCU in two roles of which it has one at a time, for `MUX-7`: an SPI as SPI and as I2S, a USB
//! controller on a ULPI PHY and on its own data pins

use super::mux_7::{Carried, META, PARTS_MAX};
use super::mux_pins::{functions, reached, shown, usb_links};
use crate::{Ctx, Finding};
use erc_analysis::conduction::Mode;
use erc_analysis::graph::net_pins;
use erc_model::{PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// The pins of a ULPI PHY that tell it by its names. The MCU's signals are `ULPI_` and the same.
const ULPI: [&str; 3] = ["DIR", "NXT", "STP"];

/// The signal that tells an SPI in its SPI mode. The data and select pins of the I2S mode are the same ones, and a
/// schematic may give them their SPI name.
const SPI_CLOCK: &str = "SCK";

/// A pin of each role of one peripheral
#[derive(Default)]
struct Roles {
    first: Option<PinId>,
    second: Option<PinId>,
}

/// The findings on peripherals in both of their roles
pub(super) fn both_roles(cx: &Ctx, carried: &BTreeMap<PinId, Carried>) -> Vec<Finding> {
    let mut out = spi_and_i2s(cx, carried);
    out.extend(ulpi_and_own_phy(cx));
    out
}

fn spi_and_i2s(cx: &Ctx, carried: &BTreeMap<PinId, Carried>) -> Vec<Finding> {
    let b = cx.board();
    let mut used: BTreeMap<(PartId, &str), Roles> = BTreeMap::new();
    for (pin, c) in carried {
        let (peripheral, signal) = (c.signal.peripheral.as_str(), c.signal.signal.as_str());
        if !peripheral.starts_with("SPI") {
            continue;
        }
        let roles = used.entry((b.pin(*pin).part, peripheral)).or_default();
        if signal == SPI_CLOCK {
            roles.first.get_or_insert(*pin);
        } else if signal.starts_with("I2S_") {
            roles.second.get_or_insert(*pin);
        }
    }
    used.into_iter()
        .filter_map(|((part, peripheral), roles)| {
            let of = [("SPI", roles.first?), ("I2S", roles.second?)];
            Some(finding(
                cx,
                part,
                peripheral,
                of,
                "another SPI for one of the two, on pins that have it",
            ))
        })
        .collect()
}

/// The USB controllers with a ULPI PHY and with their own D+ on another part. A switch that chooses between the two
/// ends the line, so a board that uses one at a time by a switch is not judged.
fn ulpi_and_own_phy(cx: &Ctx) -> Vec<Finding> {
    let b = cx.board();
    let mut out = Vec::new();
    let mut seen: BTreeSet<(PartId, &str)> = BTreeSet::new();
    let ulpi = ulpi_ends(cx);
    for link in usb_links(cx, Mode::Dc, PARTS_MAX) {
        let own: BTreeSet<&str> = functions(cx, link.dp)
            .unwrap_or_default()
            .iter()
            .filter(|s| s.signal == "DP")
            .map(|s| s.peripheral.as_str())
            .collect();
        let Some(peripheral) = own.first().copied().filter(|_| own.len() == 1) else {
            continue;
        };
        let on_phy = ulpi
            .iter()
            .find(|(pin, on)| b.pin(*pin).part == link.mcu && *on == peripheral);
        if let Some((pin, _)) = on_phy
            && seen.insert((link.mcu, peripheral))
        {
            out.push(finding(
                cx,
                link.mcu,
                peripheral,
                [("a ULPI PHY", *pin), ("its own data lines", link.dp)],
                "one USB port on this controller, or an MCU with a second one",
            ));
        }
    }
    out
}

/// The MCU pins on the control lines of ULPI PHYs, with the peripheral that has the line's signal there
fn ulpi_ends<'a>(cx: &'a Ctx) -> Vec<(PinId, &'a str)> {
    let b = cx.board();
    let mut out = Vec::new();
    for phy in cx.view().fitted_components() {
        let class = cx.classes().get(phy);
        if !class.is_ic() || class.is_programmable() {
            continue;
        }
        let named = |name: &str| {
            b.part(phy)
                .pins
                .iter()
                .copied()
                .find(|p| b.pin(*p).name.eq_ignore_ascii_case(name))
        };
        let Some(lines) = ULPI
            .iter()
            .map(|name| Some((*name, named(name)?)))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        for (name, pin) in lines {
            let wanted = format!("ULPI_{name}");
            let nets = b
                .pin(pin)
                .net
                .map(|net| reached(cx, net, Mode::Dc, PARTS_MAX));
            for end in nets.into_iter().flatten().flat_map(|net| net_pins(b, net)) {
                let signal = functions(cx, end)
                    .unwrap_or_default()
                    .iter()
                    .find(|s| s.signal == wanted);
                out.extend(signal.map(|s| (end, s.peripheral.as_str())));
            }
        }
    }
    out
}

fn finding(
    cx: &Ctx,
    part: PartId,
    peripheral: &str,
    roles: [(&str, PinId); 2],
    fix: &str,
) -> Finding {
    let b = cx.board();
    let places = roles.map(|(role, pin)| format!("{role} ({})", shown(b, pin)));
    let mut f = cx
        .finding(&META)
        .part(part)
        .nets(roles.iter().filter_map(|(_, pin)| b.pin(*pin).net))
        .related_pins(roles.iter().map(|(_, pin)| *pin))
        .message(format!(
            "{} of {} serves both {} and {}: one block, which runs as one of the two at a time",
            peripheral,
            b.part(part).designator,
            places[0],
            places[1]
        ));
    for (_, pin) in roles {
        f = f.fact(
            format!("{} peripheral", shown(b, pin)),
            peripheral,
            Provenance::Vendor {
                name: "MCU pin data".into(),
            },
        );
    }
    f.fix(fix).build()
}
