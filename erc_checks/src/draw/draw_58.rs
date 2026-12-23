//! `DRAW-58` Blocks of a sheet joined by labels where a placement would wire them

use super::arrange::{self, SheetPlan};
use super::sheet_subject;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::Scene;
use erc_model::{NetId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw58;

const SAVED_MIN: Param = Param {
    name: "saved_min",
    default: 3.0,
    unit: "",
    doc: "fewest joins by label between blocks that the proposed placement must turn into wires or buses",
    choices: &[],
};

const SHARE_MIN: Param = Param {
    name: "share_min",
    default: 0.3,
    unit: "",
    doc: "smallest share of a sheet's joins by label between blocks that the proposed placement must save",
    choices: &[],
};

/// Block pairs the finding names
const CHANGES_SHOWN: usize = 3;

static META: CheckMeta = CheckMeta {
    id: "DRAW-58",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses],
    overlaps: &[],
    params: &[
        arrange::PLACES_MAX,
        arrange::BUS_MEMBERS,
        arrange::STARTS,
        arrange::PASSES,
        SAVED_MIN,
        SHARE_MIN,
    ],
};

/// The check's settings, which the arrangement reads its own from
pub(super) fn meta() -> &'static CheckMeta {
    &META
}

impl Check for Draw58 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the joins by label between blocks as drawn against those the arrangement (`TOOL-22`) leaves: a
    /// finding when it saves `saved_min` of them or more, and at least `share_min` of the sheet's.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let saved_min = cx.param(&META, SAVED_MIN.name).max(1.0) as usize;
        let share_min = cx.param(&META, SHARE_MIN.name);
        let mut out = Vec::new();
        for (plan, scene) in cx.arranged().iter().zip(cx.scenes()) {
            let after = plan.proposal.joins;
            let saved = plan.joins.saturating_sub(after);
            if saved < saved_min || (saved as f64) < share_min * plan.joins as f64 {
                continue;
            }
            let sheet = sheet_subject(cx, scene);
            let shown = changes(plan);
            let (nets, pins) = named(cx, scene, plan, &shown.nets);
            out.push(
                cx.finding(&META)
                    .subject(sheet)
                    .related_parts(super::draw_39::named_parts(cx, plan, &shown.blocks))
                    .related_nets(nets)
                    .related_pins(pins)
                    .message(format!(
                        "{} joins by label between blocks; placed as proposed, {after} are left: {}",
                        plan.joins, shown.text
                    ))
                    .fix(format!(
                        "place the blocks side by side as `berc arrange {}` proposes and wire them",
                        plan.file
                    ))
                    .input("joins", plan.joins)
                    .input("after", after)
                    .build(),
            );
        }
        out
    }
}

/// What the finding says of the nets the proposal wires
struct Changes {
    /// The block sets with the most of them: `U1001 and U1002 (MUX_S0, MUX_S1, MUX_OUT)`
    text: String,
    /// The blocks the text names, sorted, each once
    blocks: Vec<usize>,
    /// The nets the text names, by index into the plan's
    nets: BTreeSet<usize>,
}

fn changes(plan: &SheetPlan) -> Changes {
    let mut by_blocks: BTreeMap<&[usize], Vec<usize>> = BTreeMap::new();
    for d in &plan.proposal.nets {
        let n = &plan.nets[d.net];
        if d.joins < n.joins {
            by_blocks.entry(&n.blocks).or_default().push(d.net);
        }
    }
    let mut ranked: Vec<(String, &[usize], Vec<usize>)> = by_blocks
        .into_iter()
        .map(|(blocks, nets)| (super::draw_39::places(plan, blocks, false), blocks, nets))
        .collect();
    ranked.sort_by(|a, b| b.2.len().cmp(&a.2.len()).then_with(|| a.0.cmp(&b.0)));
    let more = ranked.len().saturating_sub(CHANGES_SHOWN);
    ranked.truncate(CHANGES_SHOWN);
    let shown: Vec<String> = ranked
        .iter()
        .map(|(at, _, nets)| {
            let names: Vec<&str> = nets.iter().map(|n| plan.nets[*n].name.as_str()).collect();
            format!("{at} ({})", names.join(", "))
        })
        .collect();
    let tail = if more > 0 {
        format!(", and {more} more")
    } else {
        String::new()
    };
    let blocks: BTreeSet<usize> = ranked.iter().flat_map(|r| r.1.iter().copied()).collect();
    Changes {
        text: format!("{}{tail}", shown.join("; ")),
        blocks: blocks.into_iter().collect(),
        nets: ranked.iter().flat_map(|r| r.2.iter().copied()).collect(),
    }
}

/// What the names of these nets of the sheet are on the board: the net of a label, else the pin (`U1.3`) that a net
/// without one goes by
fn named(
    cx: &Ctx,
    scene: &Scene,
    plan: &SheetPlan,
    nets: &BTreeSet<usize>,
) -> (BTreeSet<NetId>, Vec<PinId>) {
    let b = cx.board();
    let of_label = |label: usize| {
        let drawn = &scene.geometry.labels[label];
        let mut labels = b.labels.iter();
        labels
            .find(|l| {
                Some(l.sheet) == scene.sheet && l.kind == drawn.kind && l.at == Some(drawn.at)
            })?
            .net
    };
    let of_pin = |name: &str| {
        let (part, number) = name.rsplit_once('.')?;
        b.pins_by_number(b.part_by_designator(part)?, number).next()
    };
    let (labelled, bare): (Vec<_>, Vec<_>) = nets
        .iter()
        .map(|n| &plan.nets[*n])
        .partition(|n| n.label.is_some());
    (
        labelled.iter().filter_map(|n| of_label(n.label?)).collect(),
        bare.iter().filter_map(|n| of_pin(&n.name)).collect(),
    )
}

inventory::submit!(Registered(&Draw58));

#[cfg(test)]
mod tests {
    use crate::testing::report_with;

    #[test]
    fn the_nets_it_names_are_related() {
        let case = "draw-58_labels_between_blocks";
        let report = report_with(&super::Draw58, case, &crate::RunOptions::default());
        let [f] = &report.findings[..] else {
            panic!("one sheet, one finding: {:?}", report.findings);
        };
        let nets: Vec<&str> = f
            .related
            .iter()
            .filter(|s| s.kind == "net")
            .map(|s| s.name.trim_start_matches('/'))
            .collect();
        for net in ["RX", "TX", "EN", "FAULT"] {
            assert!(f.message.contains(net), "{}", f.message);
            assert!(nets.contains(&net), "{net} is not among {nets:?}");
        }
        assert_eq!(nets.len(), 4, "{nets:?}");
    }
}
