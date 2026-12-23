//! `LVL-12` Level shifter direction pin floating, or fixed against the signal's direction

use super::control_pins::{
    Control, always_on, control, fixed_level, held_text, may_be_open, open_source,
};
use super::signal_direction::{Wrong, against};
use crate::meta::*;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::pins::PinUse;
use erc_model::{PartId, PinId, Provenance};
use std::collections::BTreeMap;

pub struct Lvl12;

static META: CheckMeta = CheckMeta {
    id: "LVL-12",
    category: "LVL",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[Param {
        name: "series_max",
        default: 1000.0,
        unit: "ohm",
        doc: "the largest series resistor a signal is followed through to the pin that drives it",
        choices: &[],
    }],
};

impl Check for Lvl12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every direction pin of a translator: open, or on controller pins alone without a pull, unless the part data
    /// allows it open; and one at a fixed level, when that level points a channel at another driver or leaves a
    /// controller's input without one. A part whose outputs are not on all the time may share its lines and is not
    /// compared.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for part in cx.view().fitted_components() {
            if !cx.classes().get(part).is_translator() {
                continue;
            }
            let pins: Vec<PinId> = cx
                .pins()
                .of_part(cx.view(), part, |u| u == PinUse::Direction)
                .collect();
            out.extend(pins.iter().filter_map(|pin| floating(cx, *pin)));
            out.extend(reversed(cx, part, &pins));
        }
        out
    }
}

/// The finding on a direction pin that floats, always or until firmware runs
fn floating(cx: &Ctx, pin: PinId) -> Option<Finding> {
    if may_be_open(cx, pin) {
        return None;
    }
    let name = pin_list(cx, &[pin]);
    let f = cx.finding(&META).pin(pin);
    let f = match control(cx, pin) {
        Control::Open => f.message(format!(
            "direction pin {name} floats: nothing drives or pulls it"
        )),
        Control::Firmware(drivers) => f
            .severity(Severity::Warning)
            .related_pins(drivers.iter().copied())
            .message(format!(
                "direction pin {name} floats until firmware sets {}: it has no pull",
                pin_list(cx, &drivers)
            )),
        Control::Held(_) | Control::Other => return None,
    };
    Some(
        f.fact("open direction pin", "not allowed", open_source(cx, pin))
            .fix("a pull to the level at which the translator drives no other output, or a tie where the direction never changes")
            .build(),
    )
}

/// A pin of side A or B, with the digits before and after the letter (`1A2` is `1`, `A`, `2`); `None` for others
fn side(name: &str) -> Option<(String, char, String)> {
    let name: String = name
        .to_uppercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let name = name
        .strip_suffix('Y')
        .filter(|rest| !rest.is_empty())
        .unwrap_or(&name);
    let digits = |c: char| c.is_ascii_digit();
    let rest = name.trim_start_matches(digits);
    let letter = rest.chars().next().filter(|c| matches!(c, 'A' | 'B'))?;
    let after = &rest[1..];
    after
        .chars()
        .all(digits)
        .then(|| (name[..name.len() - rest.len()].into(), letter, after.into()))
}

/// Whether a direction pin sets the channel: the only one of the part, the one of the channel's bank (`1DIR` for
/// `1A2`), or the one with the channel's number (`DIR2` for `A2`) where each channel has its own. With fewer `DIR`
/// pins than channels, which of them a pin sets, and with what level, differs from part to part: only the part data
/// tells.
fn governs(dir: &str, dirs: usize, channels: usize, before: &str, after: &str) -> bool {
    if dirs == 1 {
        return true;
    }
    let dir = dir.to_uppercase();
    match dir.split_once("DIR") {
        Some((bank, "")) => !bank.is_empty() && bank == before,
        Some(("", channel)) => dirs == channels && before.is_empty() && channel == after,
        _ => false,
    }
}

/// The direction pins that set one channel, and the document that says so. The channel goes from A to B while an odd
/// number of them is high; a single one drives A to B when it is high.
struct Setters<'a> {
    pins: Vec<PinId>,
    doc: Option<&'a str>,
}

/// The direction pins of the channel at `side_a`: those that the part data gives for the channel, else the one that
/// its name ties to it
fn setters<'a>(
    cx: &'a Ctx,
    part: PartId,
    side_a: PinId,
    all: &[PinId],
    channels: usize,
) -> Option<Setters<'a>> {
    let b = cx.board();
    let name = &b.pin(side_a).name;
    let stated = cx
        .part_data()
        .get(part)
        .map(|entry| entry.data.directions.as_slice())
        .unwrap_or_default();
    if !stated.is_empty() {
        let same = |own: &String| own.eq_ignore_ascii_case(name);
        let group = stated.iter().find(|d| d.channels.iter().any(same))?;
        let pins: Vec<PinId> = group
            .pins
            .iter()
            .filter_map(|own| {
                all.iter()
                    .copied()
                    .find(|p| b.pin(*p).name.eq_ignore_ascii_case(own))
            })
            .collect();
        return (pins.len() == group.pins.len()).then_some(Setters {
            pins,
            doc: Some(&group.doc),
        });
    }
    let (before, _, after) = side(name)?;
    let pin = all
        .iter()
        .copied()
        .find(|p| governs(&b.pin(*p).name, all.len(), channels, &before, &after))?;
    Some(Setters {
        pins: vec![pin],
        doc: None,
    })
}

/// The channels that one set of direction pins at fixed levels points against their signals
struct Reversed<'a> {
    doc: Option<&'a str>,
    a_to_b: bool,
    wrong: Vec<Wrong>,
}

/// The findings on direction pins at fixed levels that point a channel against its signal, one for each set of pins
fn reversed(cx: &Ctx, part: PartId, all: &[PinId]) -> Vec<Finding> {
    let b = cx.board();
    if !always_on(cx, part) {
        return Vec::new();
    }
    let series_max = cx.param(&META, "series_max");
    let channels: Vec<&Edge> = cx
        .conduction()
        .edges
        .iter()
        .filter(|edge| edge.part == part && edge.element == Element::Buffered)
        .collect();
    let mut found: BTreeMap<Vec<PinId>, Reversed> = BTreeMap::new();
    for edge in &channels {
        let letter = |p: PinId| side(&b.pin(p).name).map(|(_, letter, _)| letter);
        let (side_a, side_b) = match (letter(edge.pins.0), letter(edge.pins.1)) {
            (Some('A'), Some('B')) => (edge.pins.0, edge.pins.1),
            (Some('B'), Some('A')) => (edge.pins.1, edge.pins.0),
            _ => continue,
        };
        let Some(set) = setters(cx, part, side_a, all, channels.len()) else {
            continue;
        };
        let levels: Option<Vec<bool>> = set.pins.iter().map(|p| fixed_level(cx, *p)).collect();
        let Some(levels) = levels else {
            continue;
        };
        let a_to_b = levels.iter().filter(|high| **high).count() % 2 == 1;
        let (input, output) = if a_to_b {
            (side_a, side_b)
        } else {
            (side_b, side_a)
        };
        for (pin, output) in [(output, true), (input, false)] {
            if let Some(by) = against(cx, pin, output, series_max) {
                found
                    .entry(set.pins.clone())
                    .or_insert_with(|| Reversed {
                        doc: set.doc,
                        a_to_b,
                        wrong: Vec::new(),
                    })
                    .wrong
                    .push(Wrong { pin, output, by });
            }
        }
    }
    found
        .into_iter()
        .map(|(pins, reversed)| reversed_finding(cx, &pins, &reversed))
        .collect()
}

fn reversed_finding(cx: &Ctx, pins: &[PinId], reversed: &Reversed) -> Finding {
    let b = cx.board();
    let mut to = Vec::new();
    let mut through = Vec::new();
    let held: Vec<String> = pins
        .iter()
        .map(|pin| {
            let level = match control(cx, *pin) {
                Control::Held(held) => {
                    let text = held_text(cx, &held);
                    to.push(held.to);
                    through.extend(held.through);
                    text
                }
                _ => "left to the pull inside the part".into(),
            };
            format!("{} is {level}", pin_list(cx, &[*pin]))
        })
        .collect();
    let wrong = &reversed.wrong;
    let way = if reversed.a_to_b { "A to B" } else { "B to A" };
    let texts: Vec<String> = wrong.iter().map(|w| w.text(cx)).collect();
    let mut f = cx
        .finding(&META)
        .pins(pins.iter().copied())
        .nets(wrong.iter().filter_map(|w| b.pin(w.pin).net))
        .related_pins(wrong.iter().flat_map(|w| [w.pin, w.by.pin]))
        .related_nets(to)
        .related_parts(through)
        .message(format!(
            "direction pin {}, which drives {way} against the signal: {}",
            held.join(" and "),
            texts.join("; ")
        ))
        .fact(
            "direction",
            way,
            reversed.doc.map_or_else(
                || Provenance::Assumed {
                    rule: "a high direction pin drives A to B, as usual on translators".into(),
                },
                |doc| Provenance::Datasheet { doc: doc.into() },
            ),
        );
    for w in wrong {
        f = f.fact(
            pin_list(cx, &[w.by.pin]),
            if w.output { "drives" } else { "listens" },
            w.source(cx),
        );
    }
    f.fix("the direction pin at the other level, or the two sides swapped")
        .build()
}

inventory::submit!(Registered(&Lvl12));

#[cfg(test)]
mod tests {
    use super::{governs, side};

    #[test]
    fn sides_and_their_direction_pins() {
        let named = |n: &str| {
            let (before, letter, after) = side(n)?;
            Some(format!("{before}|{letter}|{after}"))
        };
        assert_eq!(named("A").as_deref(), Some("|A|"));
        assert_eq!(named("1B2").as_deref(), Some("1|B|2"));
        assert_eq!(named("B1Y").as_deref(), Some("|B|1"));
        assert_eq!(named("DIR"), None);
        assert_eq!(named("AGND"), None);
        assert!(governs("DIR", 1, 2, "", "2"));
        assert!(governs("1DIR", 2, 4, "1", "2") && !governs("1DIR", 2, 4, "2", "1"));
        assert!(governs("DIR2", 4, 4, "", "2") && !governs("DIR2", 4, 4, "", "1"));
        assert!(!governs("DIR2", 2, 8, "", "2"));
    }

    #[test]
    fn direction_pins() {
        // U2 open, U3 on a GPIO alone, U4 tied so that B drives the MCU's TX, U5 pulled so that the MCU's RX faces an
        // input and the module's TXD an output. Right: U6 (tied with the signal), U7 (a GPIO with a pull), U8 (its MCU
        // pin can be TX or RX), U9 (pulled inside the part). The bank digit first: U14 with
        // 1DIR open. Two DIR pins for eight channels: U15 with both high, which turns channel 5 against the MCU's TX.
        // Right: U13 (DIR2 low) and U17 (both high, the TX on channel 4)
        let found = crate::testing::fingerprints(&super::Lvl12, "lvl-12_direction_pins");
        assert_eq!(
            found,
            [
                "LVL-12:net /AX5_TX|pin U15.11|pin U15.2",
                "LVL-12:net /GNSS_TXD|net /USART1_RX|pin U5.5",
                "LVL-12:net /USART1_TX|pin U4.5",
                "LVL-12:pin U14.2",
                "LVL-12:pin U2.5",
                "LVL-12:pin U3.5"
            ],
            "{found:?}"
        );
    }
}
