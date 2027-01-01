//! `LAY-35` Small part with uneven copper on its two pads

use super::{NM_PER_MM, distance, side_name};
use crate::meta::*;
use crate::text::designators;
use crate::{Ctx, Finding};
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::solder::Edge;
use erc_analysis::package::{CaseSize, Package};
use erc_model::layout::{BoardData, Footprint, LayerKind, LayerRole, Layout, Pad, PadId, Side};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::BTreeMap;

pub struct Lay35;

static META: CheckMeta = CheckMeta {
    id: "LAY-35",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
        Need::Board(BoardData::Fills),
        Need::CurrentFills,
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "size",
            default: 2.0,
            unit: "",
            doc: "the largest case size that is looked at, by its imperial code",
            choices: &["0201", "0402", "0603"],
        },
        Param {
            name: "share",
            default: 0.5,
            unit: "",
            doc: "share of a pad's edge from which copper over it counts as solid",
            choices: &[],
        },
        Param {
            name: "ratio",
            default: 3.0,
            unit: "",
            doc: "how many times as much copper as the other pad the solid one has at least",
            choices: &[],
        },
    ],
};

/// How much farther apart than the length of the body the middles of the two pads of a chip are at most, mm
const REACH_MM: f64 = 0.1;

/// The settings
struct Limits {
    size: CaseSize,
    share: f64,
    ratio: f64,
}

impl Limits {
    fn of(cx: &Ctx) -> Limits {
        let size = cx.choice(&META, "size");
        Limits {
            size: CaseSize::parse(size).expect("each word of `size` is a case code"),
            share: cx.param(&META, "share"),
            ratio: cx.param(&META, "ratio"),
        }
    }
}

/// A part with one pad solid in copper and little of it at the other
struct Uneven {
    part: PartId,
    solid: Edge,
    thin: Edge,
}

impl Uneven {
    /// How many times as much copper the solid pad has
    fn ratio(&self) -> f64 {
        self.solid.joined / self.thin.joined
    }
}

/// The two surface pads of a part of at most this case size; `None` for any other part. A part whose footprint name
/// gives no size counts by the distance between its pads.
fn small_pair(layout: &Layout, f: &Footprint, most: CaseSize) -> Option<[PadId; 2]> {
    let is_copper = |id: &PadId| layout.pad(*id).has(LayerKind::Copper);
    let copper: Vec<PadId> = f.pads.iter().copied().filter(is_copper).collect();
    let [a, b] = copper[..] else {
        return None;
    };
    let (one, other) = (layout.pad(a), layout.pad(b));
    let plain = |p: &Pad| p.kind == "smd" && !p.number.is_empty();
    if !plain(one) || !plain(other) || one.number == other.number {
        return None;
    }
    let named = Package::from_footprint(&f.lib_id)
        .and_then(|p| p.size)
        .and_then(CaseSize::parse);
    let small = match named {
        Some(size) => size <= most,
        None => distance(one.at, other.at) <= (most.length_mm() + REACH_MM) * NM_PER_MM,
    };
    small.then_some([a, b])
}

/// Whether a part is a chip that the oven solders
fn is_chip(class: PartClass) -> bool {
    !class.is_connector()
        && !class.is_mechanical()
        && !matches!(
            class,
            PartClass::TestPoint | PartClass::NetTie | PartClass::Jumper | PartClass::Switch { .. }
        )
}

/// The solid pad's net, and how the copper at the two pads differs; `None` where it does not, or where a pad has no
/// copper yet. A via at the thin pad draws heat away there too.
fn uneven(
    board: &BoardCopper,
    f: &Footprint,
    part: PartId,
    limits: &Limits,
) -> Option<(NetId, Uneven)> {
    let layer = LayerRole::on(LayerKind::Copper, f.side);
    let pads = small_pair(board.layout(), f, limits.size)?;
    let [first, second] = pads.map(|id| board.edge(id, layer));
    let (first, second) = (first?, second?);
    let ((id, solid), (other, thin)) = if first.joined >= second.joined {
        ((pads[0], first), (pads[1], second))
    } else {
        ((pads[1], second), (pads[0], first))
    };
    let found = Uneven { part, solid, thin };
    let is_uneven = thin.joined > 0.0
        && solid.share() >= limits.share
        && found.ratio() >= limits.ratio
        && board.joined(other).vias.is_empty();
    let net = board.layout().pad(id).net?;
    is_uneven.then_some((net, found))
}

/// The finding on the parts of one side with their solid pads on one net
fn finding(cx: &Ctx, layout: &Layout, net: NetId, side: Side, parts: &[Uneven]) -> Option<Finding> {
    let worst = parts
        .iter()
        .max_by(|a, b| a.ratio().total_cmp(&b.ratio()))?;
    let percent = |edge: Edge| format!("{:.0} %", edge.share() * 100.0);
    let length = |edge: Edge| cx.units().len(edge.joined.round() as i64);
    let b = cx.board();
    let who = designators(cx, parts.iter().map(|u| u.part));
    let example = match parts {
        [_] => String::new(),
        _ => format!(", at {} for example", b.part(worst.part).designator),
    };
    Some(
        cx.finding(&META)
            .parts(parts.iter().map(|u| u.part))
            .related_nets([net])
            .message(format!(
                "{who} on the {}: copper goes on over {} of the edge of the pad on {}, and over {} at the other \
                 pad{example}",
                side_name(side),
                percent(worst.solid),
                b.net(net).name,
                percent(worst.thin)
            ))
            .fact(
                "copper",
                format!("{} against {}", length(worst.solid), length(worst.thin)),
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .fact(
                "ratio",
                format!("{:.1}, looked at from {}", worst.ratio(), cx.param(&META, "ratio")),
                cx.param_source(&META, "ratio"),
            )
            .fix(
                "join the pad to the pour with thermal spokes, fewer or narrower ones where it has them, or lead tracks \
                 of like width to both pads",
            )
            .candidate()
            .build(),
    )
}

impl Check for Lay35 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The fitted two-pad parts of at most `size` with copper over at least `share` of one pad's edge, and at least
    /// `ratio` times as much as at the other pad. Only candidates, one per net of the solid pads and side: no
    /// standard gives a limit.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let limits = Limits::of(cx);
        let layout = board.layout();
        let mut groups: BTreeMap<(NetId, Side), Vec<Uneven>> = BTreeMap::new();
        for f in &layout.footprints {
            let Some(part) = f
                .part
                .filter(|p| cx.fitted(*p) && is_chip(cx.classes().get(*p)))
            else {
                continue;
            };
            if let Some((net, found)) = uneven(board, f, part, &limits) {
                groups.entry((net, f.side)).or_default().push(found);
            }
        }
        groups
            .iter()
            .filter_map(|((net, side), parts)| finding(cx, layout, *net, *side, parts))
            .collect()
    }
}

inventory::submit!(Registered(&Lay35));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::report_with;

    const SCHEMATIC: &str = "lay-35_uneven_copper";

    fn candidates(opts: &RunOptions) -> Vec<String> {
        let report = report_with(&super::Lay35, SCHEMATIC, opts);
        assert!(report.findings.is_empty());
        let names = |f: &crate::Finding| f.fingerprint_names().to_owned();
        report.candidates.iter().map(names).collect()
    }

    // C1, C2: one pad solid in the pour, a thin track at the other. C8: the same, its size known from the pads alone.
    // Right: C3 (thermal spokes), C4 (tracks of one width), C5 (0805), C6 (no track yet), C7 (a via at the thin pad),
    // C9 (not fitted).
    #[test]
    fn uneven_copper() {
        let mut opts = RunOptions::default();
        assert_eq!(candidates(&opts), ["LAY-35:part C1|part C2|part C8"]);
        // C1 is an 0402, C2 an 0603
        opts.config.set_text("LAY-35.size", "0402").unwrap();
        assert_eq!(candidates(&opts), ["LAY-35:part C1|part C8"]);
    }
}
