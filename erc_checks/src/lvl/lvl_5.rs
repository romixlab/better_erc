//! `LVL-5` Bidirectional level shifter on unidirectional signals

use super::auto_direction::{Channel, Hold, ListenerPull, channels, listener_pulls, pulls};
use super::lvl_11;
use crate::meta::*;
use crate::text::{and_list, designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::value::format_si;
use erc_model::part_data::PullSide;
use erc_model::{PartId, Unit};
use std::collections::BTreeMap;

pub struct Lvl5;

static META: CheckMeta = CheckMeta {
    id: "LVL-5",
    category: "LVL",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "pull_min",
            default: 50e3,
            unit: "ohm",
            doc: "the least resistor to a rail or ground on a channel whose weak output holds the level",
            choices: &[],
        },
        Param {
            name: "series_max",
            default: 1000.0,
            unit: "ohm",
            doc: "the largest series resistor a signal is followed through",
            choices: &[],
        },
    ],
};

/// What is wrong with a channel
struct Misused<'c> {
    channel: &'c Channel,
    /// The resistors its weak output works against, with their ohms
    pulls: Vec<(PartId, f64)>,
    /// The pulls inside the parts that listen, where they make the load too heavy
    inner: Vec<ListenerPull<'c>>,
}

impl Check for Lvl5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The channels of auto-direction translators whose signal always goes the same way, or whose weak output has a
    /// resistor to work against. One finding per translator; a line that `LVL-11` reports is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let channels = channels(cx, cx.param(&META, "series_max"));
        let mut by_part: BTreeMap<PartId, Vec<Misused>> = BTreeMap::new();
        for channel in &channels {
            if lvl_11::reports(cx, channel) {
                continue;
            }
            let (pulls, inner) = strong_pulls(cx, channel);
            if channel.output().is_some() || !pulls.is_empty() || !inner.is_empty() {
                by_part.entry(channel.part).or_default().push(Misused {
                    channel,
                    pulls,
                    inner,
                });
            }
        }
        by_part
            .into_iter()
            .map(|(part, misused)| finding(cx, part, &misused))
            .collect()
    }
}

/// The resistors on either end of a channel that its weak output cannot hold a level against, and the pulls inside the
/// listening parts where these, alone or together with the resistors, are as strong
fn strong_pulls<'c>(cx: &'c Ctx, channel: &Channel) -> (Vec<(PartId, f64)>, Vec<ListenerPull<'c>>) {
    let (mut strong, mut strong_inner) = (Vec::new(), Vec::new());
    if channel.hold != Hold::Output {
        return (strong, strong_inner);
    }
    let least = cx.param(&META, "pull_min");
    for side in &channel.sides {
        // The output works against the pull-ups while it is low and against the pull-downs while it is high
        for way in [PullSide::Up, PullSide::Down] {
            let mut outer = pulls(cx, &side.signal.nets);
            outer.retain(|(_, _, to)| cx.power().is_ground(*to) == (way == PullSide::Down));
            let mut inner = listener_pulls(cx, &side.signal);
            inner.retain(|pull| pull.pull.side == way);
            let siemens: f64 = outer
                .iter()
                .map(|(_, ohms, _)| ohms)
                .chain(inner.iter().map(|pull| &pull.ohms))
                .map(|ohms| 1.0 / ohms)
                .sum();
            let together = !inner.is_empty() && siemens > 1.0 / least;
            strong.extend(
                outer
                    .into_iter()
                    .filter(|(_, ohms, _)| together || *ohms < least)
                    .map(|(part, ohms, _)| (part, ohms)),
            );
            if together {
                strong_inner.extend(inner);
            }
        }
    }
    (strong, strong_inner)
}

impl Misused<'_> {
    /// `U2.7 (B1) is always an output`, `the weak outputs U2.3 (A1) and U2.7 (B1) work against R4
    /// (10 kΩ)`
    fn texts(&self, cx: &Ctx) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(side) = self.channel.output() {
            out.push(format!("{} is always an output", pin_list(cx, &[side.pin])));
        }
        if !self.pulls.is_empty() || !self.inner.is_empty() {
            let who: Vec<String> = self
                .pulls
                .iter()
                .map(|(part, ohms)| {
                    format!(
                        "{} ({})",
                        designators(cx, [*part]),
                        format_si(*ohms, Unit::Ohm)
                    )
                })
                .chain(self.inner.iter().map(|pull| pull.text(cx)))
                .collect();
            let pins = self.channel.sides.each_ref().map(|side| side.pin);
            out.push(format!(
                "the weak outputs {} work against {}",
                pin_list(cx, &pins),
                and_list(&who)
            ));
        }
        out
    }
}

fn finding(cx: &Ctx, part: PartId, misused: &[Misused]) -> Finding {
    let b = cx.board();
    let texts: Vec<String> = misused.iter().flat_map(|m| m.texts(cx)).collect();
    let mut f = cx
        .finding(&META)
        .part(part)
        .message(format!(
            "{} finds the direction of each signal by itself, the wrong kind for these: {}",
            b.part(part).designator,
            and_list(&texts)
        ))
        .fact(
            "translator type",
            cx.classes().get(part),
            cx.classes().fact(part).source.clone(),
        );
    for m in misused {
        f = m
            .channel
            .state(cx, f)
            .related_pins(m.channel.sides.iter().map(|side| side.pin))
            .related_nets(m.channel.nets(cx))
            .related_parts(m.pulls.iter().map(|(part, _)| *part));
        if let Some(side) = m.channel.output() {
            f = f.input(b.pin_name(side.pin), "output");
        }
        f = m.inner.iter().fold(f, |f, pull| pull.state(cx, f));
        for (part, ohms) in &m.pulls {
            f = f.input(format!("{}.ohms", b.part(*part).designator), ohms);
        }
    }
    f.fix("a translator with fixed directions or a direction pin; an auto-direction part only for lines that go both ways")
        .build()
}

inventory::submit!(Registered(&Lvl5));

#[cfg(test)]
mod tests {
    #[test]
    fn one_way_signals() {
        // U2 (push-pull) carries a UART and a boot strap with a 10 kΩ pull-down, U3 (accelerated) a UART between two
        // parts on the board. Right: U4 (SWDIO, both ways), U5 (nothing tells the direction), U6 (fixed directions),
        // U7 (I2C)
        let found = crate::testing::fingerprints(&super::Lvl5, "lvl-5_one_way_signals");
        assert_eq!(found, ["LVL-5:part U2", "LVL-5:part U3"], "{found:?}");
    }

    #[test]
    fn a_pull_inside_the_listener_counts() {
        // B1 of U4 has R2 (100 kΩ) and the 68 kΩ inside LI of U5 to ground, 40 kΩ together. B2 has the 68 kΩ inside HI
        // alone. LVL-11 has the line of U2 with R1, so LVL-5 names B2 of U2 only
        let report = crate::testing::report_with(
            &super::Lvl5,
            "lvl-11_receiver_pulls",
            &crate::RunOptions::default(),
        );
        let found: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        assert_eq!(found.len(), 2, "{found:?}");
        let inner = "the pull-down inside U5.6";
        assert!(found.iter().any(|m| m.contains(inner)), "{found:?}");
        assert!(
            !found.iter().any(|m| m.contains("inside U5.5")),
            "{found:?}"
        );
    }

    #[test]
    fn pulls_to_both_sides_do_not_add_up() {
        // R2 (100 kΩ) goes to +5V here and the 68 kΩ inside LI of U5 to ground: the output works against one at a time
        let sheet =
            include_str!("../../../test_schematics/sources/lvl-11_receiver_pulls.kicad_sch");
        let changed = sheet
            .replace(
                r#"(lib_id "power:GND") (at 142.24 130.81 0)"#,
                r#"(lib_id "power:+5V") (at 142.24 130.81 0)"#,
            )
            .replace(
                r#"(property "Value" "GND" (at 142.24 130.81 0)"#,
                r#"(property "Value" "+5V" (at 142.24 130.81 0)"#,
            );
        assert_ne!(changed, sheet);
        let report = crate::testing::report_of(&super::Lvl5, &changed);
        let found: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        assert!(!found.is_empty());
        assert!(
            !found.iter().any(|m| m.contains("work against")),
            "{found:?}"
        );
    }
}
