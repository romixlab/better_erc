//! `I2C-18` I2C bus segment without its own pull-ups

use super::{lines, names};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::i2c::BusIdx;
use erc_model::NetId;
use erc_model::part_data::PullSide;
use std::collections::BTreeSet;

pub struct I2c18;

static META: CheckMeta = CheckMeta {
    id: "I2C-18",
    category: "I2C",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &["I2C-1"],
    params: &[Param {
        name: "max_internal_pull_up",
        default: 10_000.0,
        unit: "ohm",
        doc: "a pull-up inside a translator, buffer or device counts for its segment up to this resistance",
        choices: &[],
    }],
};

/// Whether a part other than a controller pulls `line` up inside (a DDC translator does, for both its sides), by a
/// pull whose resistance is not stated or at most `max` ohms. A controller's internal pull-ups are too weak for a bus.
fn pulled_up_inside(cx: &Ctx, line: NetId, max: f64) -> bool {
    let b = cx.board();
    net_pins(b, line)
        .filter(|p| !cx.classes().get(b.pin(*p).part).is_programmable())
        .filter_map(|p| cx.pins().get(p)?.pull.as_ref())
        .filter(|pull| pull.value.side == PullSide::Up)
        .any(|pull| {
            let ohms = pull.value.ohms.as_ref().and_then(|f| f.max.or(f.typ));
            ohms.is_none_or(|v| v <= max)
        })
}

/// Whether both lines of a segment are pulled up inside parts on it
fn held_inside(cx: &Ctx, segment: &BTreeSet<BusIdx>, max: f64) -> bool {
    segment.iter().any(|i| {
        lines(&cx.i2c().buses[*i])
            .iter()
            .all(|line| pulled_up_inside(cx, *line, max))
    })
}

impl Check for I2c18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A direct segment of a logical bus split by translators, buffers, isolators or discrete translators that has
    /// no pull-up pair of its own, fitted or inside a part ([`held_inside`]). Muxes are not recognised yet.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let max = cx.param(&META, "max_internal_pull_up");
        let mut out = Vec::new();
        for logical in &i2c.same_bus_segments {
            let Some(first) = logical.first() else {
                continue;
            };
            let segments = i2c.segments_of_logical_bus(*first);
            if segments.len() < 2 {
                continue;
            }
            for s in &segments {
                if !i2c.pull_ups(s).is_empty() || held_inside(cx, s, max) {
                    continue;
                }
                let others: Vec<&str> = segments
                    .iter()
                    .filter(|o| *o != s)
                    .flat_map(|o| o.iter().map(|i| i2c.buses[*i].name.as_str()))
                    .collect();
                out.push(
                    cx.finding(&META)
                        .nets(s.iter().flat_map(|i| lines(&i2c.buses[*i])))
                        .message(format!(
                            "I2C bus {} has no pull-ups of its own: the translator, buffer or isolator to {} does not pass the other side's",
                            names(cx, s),
                            others.join(", ")
                        ))
                        .fix("a pull-up pair per segment, to that segment's rail")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&I2c18));

#[cfg(test)]
mod tests {
    #[test]
    fn segments_without_pull_ups() {
        let found = crate::testing::fingerprints(&super::I2c18, "i2c-18_discrete_translator");
        assert_eq!(found, ["I2C-18:net /SCL_1V8|net /SDA_1V8"], "{found:?}");
        let found = crate::testing::fingerprints(&super::I2c18, "i2c-18_isolated_segment");
        assert_eq!(found, ["I2C-18:net /SCL_ISO|net /SDA_ISO"], "{found:?}");
    }

    /// U1 is a TPD12S016, which pulls up the DDC lines of both sides (SLLSE96F p. 15 and 16); U4 is a translator
    /// that nothing is known of, with pull-ups on one side
    #[test]
    fn pulled_up_by_the_translator() {
        let found = crate::testing::fingerprints(&super::I2c18, "i2c-18_internal_pull_ups");
        assert_eq!(found, ["I2C-18:net /SCL_T|net /SDA_T"], "{found:?}");
    }
}
