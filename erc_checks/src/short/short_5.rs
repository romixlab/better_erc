//! `SHORT-5` Supply pin shorted to ground, or ground pin to a rail

use crate::meta::*;
use crate::package_pins::connected;
use crate::{Ctx, Finding};
use erc_analysis::pins::named_pins;
use erc_analysis::power::{NameRole, RailKind, read_name};
use erc_model::part_data::{UnusedSupply, UnusedTo};
use erc_model::{NetKind, PartId, PinId, Provenance};

pub struct Short5;

static META: CheckMeta = CheckMeta {
    id: "SHORT-5",
    category: "SHORT",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::Rails, Need::PartDb],
    overlaps: &[],
    params: &[],
};

impl Check for Short5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A pin named as a positive supply (`VDD`, `VCC`, `VIN`, `AVDD`; not a reference) on a ground, and a pin
    /// named as a ground (`GND`, `VSS`) or a negative supply (`VEE`, `V-`) on a positive rail. Left out is the
    /// supply pin of a 1-Wire device that the data line can power: on a ground it selects that mode. So is the supply pin
    /// of a function that the board does not use, where the datasheet has it on a ground then.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
        let mut out = Vec::new();
        for p in cx.components() {
            let line_powered = line_powered_supply(cx, p);
            for q in &b.part(p).pins {
                let pin = b.pin(*q);
                let Some(net) = pin.net else { continue };
                if b.net(net).kind == NetKind::Unconnected {
                    continue;
                }
                let name = read_name(&pin.name, false);
                // A rail without a voltage counts as positive for a ground pin unless its name is negative; a negative
                // supply pin needs a rail known to be positive
                let rail = power.rails.get(&net);
                let positive_rail = rail.is_some_and(|r| {
                    r.volts()
                        .map_or_else(|| !read_name(&b.net(net).name, false).negative, |v| v > 0.0)
                });
                let known_positive = rail.and_then(|r| r.volts()).is_some_and(|v| v > 0.0);
                let wrong = match name.role {
                    NameRole::Rail(kind) if kind != RailKind::Reference && !name.negative => {
                        (power.is_ground(net) && !line_powered.contains(q))
                            .then_some("supply pin on a ground")
                    }
                    NameRole::Rail(_) if name.negative => {
                        known_positive.then_some("negative supply pin on a positive rail")
                    }
                    NameRole::Ground(_) => positive_rail.then_some("ground pin on a positive rail"),
                    _ => None,
                };
                let Some(what) = wrong else { continue };
                let rule = function_supply(cx, *q).filter(|_| power.is_ground(net));
                let mut because = String::new();
                if let Some(supply) = rule {
                    let used = is_used(cx, p, supply);
                    let function = &supply.function;
                    because = match supply.to {
                        UnusedTo::Supply => {
                            format!("; it has to be powered even if the {function} is not used")
                        }
                        _ if used => format!("; the {function} is used"),
                        UnusedTo::Ground | UnusedTo::SupplyOrGround => continue,
                    };
                }
                let mut f = cx.finding(&META).pin(*q).part(p).net(net).message(format!(
                    "{} ({}): {what}, {}{because}",
                    b.pin_name(*q),
                    pin.name,
                    b.net(net).name
                ));
                if let Some(supply) = rule {
                    f = f.fact(
                        format!("supply of the {}", supply.function),
                        &pin.name,
                        Provenance::Datasheet {
                            doc: supply.doc.clone(),
                        },
                    );
                }
                out.push(
                    f.fix("rewire the pin; check the symbol's pin numbers against the datasheet pinout")
                        .build(),
                );
            }
        }
        out
    }
}

/// What the datasheet says of a supply pin whose function the board does not use
fn function_supply<'a>(cx: &'a Ctx, pin: PinId) -> Option<&'a UnusedSupply> {
    let part = cx.board().pin(pin).part;
    let supplies = &cx.part_data().get(part)?.data.unused_supplies;
    supplies
        .iter()
        .find(|supply| named_pins(cx.view(), part, &supply.pins).contains(&pin))
}

/// Whether the board connects a signal of the function that a supply is for
fn is_used(cx: &Ctx, part: PartId, supply: &UnusedSupply) -> bool {
    named_pins(cx.view(), part, &supply.signals)
        .into_iter()
        .filter_map(|pin| connected(cx, pin, &[pin]))
        .any(|net| !cx.power().is_ground(net))
}

/// The supply pins that the datasheet ties to ground when the 1-Wire line powers the part
fn line_powered_supply(cx: &Ctx, part: PartId) -> Vec<PinId> {
    cx.part_data()
        .get(part)
        .and_then(|entry| entry.data.one_wire.as_ref()?.supply.as_ref())
        .map(|supply| named_pins(cx.view(), part, std::slice::from_ref(supply)))
        .unwrap_or_default()
}

inventory::submit!(Registered(&Short5));

#[cfg(test)]
mod tests {
    #[test]
    fn supply_pins_on_the_wrong_net() {
        assert_eq!(
            crate::testing::fingerprints(&super::Short5, "short-5_supply_pins_swapped"),
            [
                "SHORT-5:net +3V3|part U2|pin U2.2",
                "SHORT-5:net GND|part U1|pin U1.1",
            ]
        );
    }

    #[test]
    fn supplies_of_unused_functions() {
        // U1: the USB is not used, and its supplies are on ground as the datasheet asks for. U2: its USB is used. U3:
        // these have to be powered even without the USB
        assert_eq!(
            crate::testing::fingerprints(&super::Short5, "short-5_unused_functions"),
            [
                "SHORT-5:net GND|part U2|pin U2.2",
                "SHORT-5:net GND|part U3|pin U3.2",
                "SHORT-5:net GND|part U3|pin U3.3",
            ]
        );
    }

    #[test]
    fn a_1_wire_device_powered_by_its_line() {
        // The supply pins of U2, U3 and U5 are on ground, as the datasheet asks for in this mode
        let found = crate::testing::fingerprints(&super::Short5, "ser-22_parasitic_power");
        assert!(found.is_empty(), "{found:?}");
    }
}
