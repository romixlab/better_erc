//! `ETH-14` Multi-level strap dividers that leave their window, straps that need a divider and have none, and
//! capacitors on multi-level straps

use super::eth_straps::{StrapPin, datasheet, driven, leds, phys};
use crate::component::{candidates, field};
use crate::mem::line_nets;
use crate::meta::*;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::named_pins;
use erc_analysis::pull::pulls;
use erc_analysis::value::format_si;
use erc_model::part_data::{Figure, PullSide, StrapWindow};
use erc_model::{NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Eth14;

static META: CheckMeta = CheckMeta {
    id: "ETH-14",
    category: "ETH",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[Param {
        name: "max_capacitor",
        default: 100e-12,
        unit: "F",
        doc: "largest capacitor on a multi-level strap that is not reported: less only filters the line",
        choices: &[],
    }],
};

impl Check for Eth14 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The strap pins of Ethernet PHYs that the part database gives voltage windows for: a divider whose voltage,
    /// with the internal pull and every stated tolerance, is not inside one window, a pin without a resistor against
    /// its internal pull when no window takes the level that pull gives, and a capacitor on the pin
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for phy in &phys(cx) {
            for strap in phy.straps.iter().filter(|s| !s.strap.windows.is_empty()) {
                let Some(net) = connected(cx, strap.pin) else {
                    out.extend(unstrapped(cx, strap));
                    continue;
                };
                if cx.power().is_power_net(net) {
                    continue;
                }
                if !may_be_strapped(cx, strap, net) {
                    out.extend(unstrapped(cx, strap));
                }
                out.extend(divider(cx, strap, net));
                out.extend(capacitor(cx, strap, net));
            }
        }
        out
    }
}

/// A resistance with its lowest and highest value
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ohms {
    min: f64,
    pub nominal: f64,
    max: f64,
}

/// The resistors from a strap pin to one side, the internal pull included
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Side {
    /// Conductances: with every resistance at its highest, its nominal and its lowest value
    least: f64,
    nominal: f64,
    most: f64,
}

impl Side {
    fn with(self, ohms: Ohms) -> Side {
        Side {
            least: self.least + 1.0 / ohms.max,
            nominal: self.nominal + 1.0 / ohms.nominal,
            most: self.most + 1.0 / ohms.min,
        }
    }
}

/// The voltage at a pin as a share of the supply: at its lowest, nominal and highest
fn shares(up: Side, down: Side) -> [f64; 3] {
    let share = |up: f64, down: f64| up / (up + down);
    [
        share(up.least, down.most),
        share(up.nominal, down.nominal),
        share(up.most, down.least),
    ]
}

/// The tolerance a resistor states, in percent: its `Tolerance` field, its value, or the widest of its part
/// numbers in the parts snapshot
fn tolerance(cx: &Ctx, part: PartId) -> Option<(f64, Provenance)> {
    let value = cx.values().get(part);
    let percent = |text: &str| -> Option<f64> {
        let number = text.trim_matches([' ', '±', '%', '+', '-']);
        number.parse().ok().filter(|p| (0.0..100.0).contains(p))
    };
    field(cx, part, "Tolerance")
        .and_then(|f| Some((percent(&f.text)?, f.source)))
        .or_else(|| Some((value.tolerance?, value.source.clone()?)))
        .or_else(|| {
            candidates(cx, part)
                .iter()
                .filter_map(|c| Some((c.tolerance_pct(value.value)?, c.source("tolerance"))))
                .max_by(|a, b| a.0.total_cmp(&b.0))
        })
}

/// The internal pull with the spread the datasheet gives
pub(super) fn internal(figure: &Figure) -> Option<Ohms> {
    let nominal = figure.typ.or(figure.max).or(figure.min)?;
    Some(Ohms {
        min: figure.min.unwrap_or(nominal),
        nominal,
        max: figure.max.unwrap_or(nominal),
    })
}

/// The net of the supply that the strap's windows refer to
pub(super) fn supply(cx: &Ctx, strap: &StrapPin) -> Option<NetId> {
    let b = cx.board();
    let name = strap.data.supply.as_ref()?;
    let pins = named_pins(cx.view(), b.pin(strap.pin).part, std::slice::from_ref(name));
    let nets: BTreeSet<NetId> = pins.iter().filter_map(|p| b.pin(*p).net).collect();
    match nets.into_iter().collect::<Vec<NetId>>()[..] {
        [net] => Some(net),
        _ => None,
    }
}

/// Whether anything on the pin's line may hold it against its internal pull: any path to a rail or a ground but a
/// capacitor and a resistor on the internal pull's own side, a push-pull output, or a part on the line other than
/// an IC, a resistor, a capacitor, a series part and a test point, such as a connector or a switch
fn may_be_strapped(cx: &Ctx, strap: &StrapPin, net: NetId) -> bool {
    let Some(pull) = &strap.data.pull else {
        return true;
    };
    let b = cx.board();
    let own_side = |far: NetId| match pull.side {
        PullSide::Up => cx.power().is_rail(far),
        PullSide::Down => cx.power().is_ground(far),
    };
    let held = |line: NetId| {
        cx.conduction()
            .edges_at(line)
            .filter(|e| !cx.classes().get(e.part).is_ic())
            .any(|e| {
                let far = e.far(line);
                let harmless = match e.element {
                    Element::Capacitor(_) => true,
                    Element::Resistor(_) => own_side(far),
                    _ => false,
                };
                cx.power().is_power_net(far) && !harmless
            })
    };
    let other_part = |line: NetId| {
        net_pins(b, line).any(|p| {
            let part = b.pin(p).part;
            let class = cx.classes().get(part);
            cx.fitted(part)
                && !(class.is_ic()
                    || class.is_resistor()
                    || class.is_capacitor()
                    || class.is_dc_tie()
                    || class == PartClass::TestPoint)
        })
    };
    driven(cx, strap.pin, net)
        || line_nets(cx, net)
            .into_iter()
            .any(|line| held(line) || other_part(line))
}

/// The finding on a strap pin that only its internal pull holds, when no window of the strap takes that level
fn unstrapped(cx: &Ctx, strap: &StrapPin) -> Option<Finding> {
    let pull = strap.data.pull.as_ref()?;
    let (level, need) = match pull.side {
        PullSide::Up => (1.0, "pull-down"),
        PullSide::Down => (0.0, "pull-up"),
    };
    let windows = &strap.strap.windows;
    if windows.iter().any(|w| (w.min..=w.max).contains(&level)) {
        return None;
    }
    Some(
        cx.finding(&META)
            .pin(strap.pin)
            .message(format!(
                "strap {} has no {need} resistor: the internal pull alone gives a level that is in no window of the strap",
                pin_list(cx, &[strap.pin])
            ))
            .fact(
                "strap windows",
                window_list(windows),
                datasheet(&strap.data.doc),
            )
            .fact(
                "internal pull",
                if level > 0.0 { "up" } else { "down" },
                datasheet(&pull.doc),
            )
            .fix("the resistors that the datasheet's strap table gives for the mode wanted")
            .build(),
    )
}

/// The windows of a strap, for a fact
fn window_list(windows: &[StrapWindow]) -> String {
    windows
        .iter()
        .map(|w| format!("{} to {}", w.min, w.max))
        .collect::<Vec<String>>()
        .join(", ")
}

/// The finding on a pull-up, with or without a pull-down, that puts the pin outside every window or lets it leave
/// the one it is meant for. A pin with an LED, a pull behind a series part or a pull to another rail is not judged.
fn divider(cx: &Ctx, strap: &StrapPin, net: NetId) -> Option<Finding> {
    let pull = strap.data.pull.as_ref()?;
    let inside = internal(pull.ohms.as_ref()?)?;
    let supply = supply(cx, strap)?;
    let found = pulls(
        cx.view(),
        cx.classes(),
        cx.values(),
        cx.power(),
        cx.feeds(),
        net,
    );
    let behind = found.up.iter().chain(&found.down).any(|p| p.via.is_some());
    let other_rail = found.up.iter().any(|p| p.to != supply);
    if found.up.is_empty()
        || !found.switched.is_empty()
        || behind
        || other_rail
        || !leds(cx, net).is_empty()
    {
        return None;
    }
    let mut stated = Vec::new();
    let mut side = |parts: &mut dyn Iterator<Item = PartId>| -> Option<Side> {
        let mut out = Side::default();
        for part in parts {
            let nominal = cx.values().get(part).value.filter(|v| *v > 0.0)?;
            let spread = tolerance(cx, part);
            let share = spread.as_ref().map_or(0.0, |(percent, _)| percent / 100.0);
            out = out.with(Ohms {
                min: nominal * (1.0 - share),
                nominal,
                max: nominal * (1.0 + share),
            });
            stated.push((part, spread));
        }
        Some(out)
    };
    let mut up = side(&mut found.up.iter().map(|p| p.part))?;
    let mut down = side(&mut found.down.iter().map(|p| p.part))?;
    let [_, alone, _] = shares(up, down);
    match pull.side {
        PullSide::Up => up = up.with(inside),
        PullSide::Down => down = down.with(inside),
    }
    let [low, nominal, high] = shares(up, down);
    let windows = &strap.strap.windows;
    if windows.iter().any(|w| low >= w.min && high <= w.max) {
        return None;
    }
    let pin = pin_list(cx, &[strap.pin]);
    let rail = &cx.board().net(supply).name;
    let resistors: Vec<PartId> = stated.iter().map(|(part, _)| *part).collect();
    let meant = windows.iter().any(|w| alone >= w.min && alone <= w.max);
    let without = if found.down.is_empty() || !meant {
        String::new()
    } else {
        format!("; the resistors alone would give {alone:.3}, inside a window")
    };
    let mut f = cx
        .finding(&META)
        .pin(strap.pin)
        .parts(resistors.iter().copied())
        .related_nets([supply])
        .message(format!(
            "strap {pin}: {} and the internal pull give {nominal:.3} of {rail}, {low:.3} to {high:.3} over the tolerances, not inside one window of the strap{without}",
            designators(cx, resistors)
        ))
        .fact(
            "strap windows",
            window_list(windows),
            datasheet(&strap.data.doc),
        )
        .fact(
            "internal pull",
            format!(
                "{} to {}",
                format_si(inside.min, Unit::Ohm),
                format_si(inside.max, Unit::Ohm)
            ),
            datasheet(&pull.doc),
        );
    for (part, spread) in stated {
        let name = designators(cx, [part]);
        let value = cx.values().get(part);
        if let Some(source) = &value.source {
            f = f.fact(&name, &value.text, source.clone());
        }
        f = f.input(&name, &value.text);
        if let Some((percent, source)) = spread {
            let percent = format!("{percent} %");
            f = f
                .fact(format!("{name} tolerance"), &percent, source)
                .input(format!("{name}.tolerance"), percent);
        }
    }
    Some(
        f.fix("the resistor pair that the datasheet's strap table gives for the mode wanted, with 1 % tolerance")
            .build(),
    )
}

/// The finding on a capacitor from the pin to a rail or a ground
fn capacitor(cx: &Ctx, strap: &StrapPin, net: NetId) -> Option<Finding> {
    let max = cx.param(&META, "max_capacitor");
    let capacitors: BTreeSet<PartId> = cx
        .conduction()
        .edges_at(net)
        .filter(|e| {
            matches!(e.element, Element::Capacitor(Some(farads)) if farads > max)
                && cx.power().is_power_net(e.far(net))
        })
        .map(|e| e.part)
        .collect();
    if capacitors.is_empty() {
        return None;
    }
    let pin: PinId = strap.pin;
    let mut f = cx
        .finding(&META)
        .pin(pin)
        .parts(capacitors.iter().copied())
        .message(format!(
            "{} on the multi-level strap {}: the pin may still be charging when the PHY reads it at reset",
            designators(cx, capacitors.iter().copied()),
            pin_list(cx, &[pin])
        ))
        .fact("strap", "read at reset", datasheet(&strap.data.doc))
        .fact(
            "largest capacitor",
            format_si(max, Unit::Farad),
            cx.param_source(&META, "max_capacitor"),
        )
        .input("max_capacitor", max);
    for part in capacitors {
        let value = cx.values().get(part);
        let name = designators(cx, [part]);
        if let Some(source) = &value.source {
            f = f.fact(&name, &value.text, source.clone());
        }
        f = f.input(name, &value.text);
    }
    Some(f.fix("no capacitor on the strap pin").build())
}

inventory::submit!(Registered(&Eth14));

#[cfg(test)]
mod tests {
    use super::{Ohms, Side, shares};

    fn ohms(nominal: f64, spread: f64) -> Ohms {
        Ohms {
            min: nominal * (1.0 - spread),
            nominal,
            max: nominal * (1.0 + spread),
        }
    }

    #[test]
    fn strap_dividers() {
        // Right: the datasheet's pairs on U1.33, U1.35 and U1.38, 10 pF on U1.35; U2.33 open. U4.38
        // has the pair of mode 2, which that pin does not have, and U3.38 has no resistor at all
        let found = crate::testing::fingerprints(&super::Eth14, "eth-14_strap_dividers");
        assert_eq!(
            found,
            [
                "ETH-14:part C1|pin U2.38",
                "ETH-14:part R12|part R13|pin U4.38",
                "ETH-14:part R6|part R7|pin U2.35",
                "ETH-14:part R8|part R9|pin U3.35",
                "ETH-14:pin U3.38",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_divider_with_the_internal_pull() {
        let up = Side::default().with(ohms(10e3, 0.0));
        let alone = Side::default().with(ohms(3.3e3, 0.0));
        assert!((shares(up, alone)[1] - 0.248).abs() < 1e-3);
        let [low, nominal, high] = shares(up, alone.with(ohms(9e3, 0.25)));
        assert!((low - 0.181).abs() < 1e-3, "{low}");
        assert!((nominal - 0.195).abs() < 1e-3, "{nominal}");
        assert!((high - 0.203).abs() < 1e-3, "{high}");
        // No pull-down of its own
        assert_eq!(shares(up, Side::default()), [1.0; 3]);
    }
}
