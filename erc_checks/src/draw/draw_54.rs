//! `DRAW-54` Part placed far from the other parts of its nets

use super::links::placed;
use super::near::Index;
use super::{location, sheet_subject};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::scene::Scene;
use erc_model::geometry::DrawnSymbol;
use erc_model::{NetId, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Draw54;

const DISTANCE_MAX: Param = Param {
    name: "distance_max",
    default: 100.0,
    unit: "mm",
    doc: "farthest a part may stand from the nearest other part on one of its signal nets, gap between the symbols",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "DRAW-54",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[DISTANCE_MAX],
};

/// The signal nets of a drawn symbol's live pins: rails and grounds left out
fn signal_nets(cx: &Ctx, s: &DrawnSymbol, part: PartId) -> BTreeSet<NetId> {
    let b = cx.board();
    let power = cx.power();
    let drawn: BTreeSet<&str> = s
        .pins
        .iter()
        .filter(|p| !p.hidden)
        .map(|p| p.number.as_str())
        .collect();
    b.part(part)
        .pins
        .iter()
        .map(|q| b.pin(*q))
        .filter(|q| drawn.contains(q.number.as_str()))
        .filter_map(|q| q.net)
        .filter(|n| !power.is_rail(*n) && !power.is_ground(*n))
        .collect()
}

/// A part's symbol with its signal nets
struct Drawn {
    symbol: usize,
    part: PartId,
    expected: bool,
    nets: BTreeSet<NetId>,
}

/// The nearest symbol of another part sharing a signal net with `me`: its index in `all`, the gap and the net
fn nearest(scene: &Scene, me: &Drawn, all: &[Drawn]) -> Option<(usize, i64, NetId)> {
    let g = scene.geometry;
    let mine = g.symbols[me.symbol].outline();
    all.iter()
        .enumerate()
        .filter(|(_, o)| o.part != me.part)
        .filter_map(|(i, o)| {
            let net = *me.nets.intersection(&o.nets).next()?;
            Some((i, mine.gap(g.symbols[o.symbol].outline()), net))
        })
        .min_by_key(|(_, gap, _)| *gap)
}

fn finding(
    cx: &Ctx,
    scene: &Index,
    me: &Drawn,
    other: &Drawn,
    gap: i64,
    net: NetId,
) -> Option<Finding> {
    let sheet = sheet_subject(cx, scene);
    let item = scene.symbol_item(me.symbol)?;
    let b = cx.board();
    let units = cx.units();
    let max = (cx.param(&META, DISTANCE_MAX.name) * super::MM).round() as i64;
    let mut f = cx
        .finding(&META)
        .subject(sheet)
        .part(me.part)
        .related_parts([other.part])
        .related_nets([net])
        .scene_item(sheet, item)
        .location(location(scene, item, item.rect.center()));
    if let Some(o) = scene.symbol_item(other.symbol) {
        f = f.location(location(scene, o, o.rect.center()));
    }
    Some(
        f.message(format!(
            "{} stands {} from the nearest other part of its nets ({} on {}), more than {}",
            b.part(me.part).designator,
            units.len(gap),
            b.part(other.part).designator,
            b.net(net).name,
            units.num(max)
        ))
        .input("gap", units.len(gap))
        .fix("move the part next to the parts it works with, and wire it to them")
        .build(),
    )
}

impl Check for Draw54 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, the gap from each part (connectors and test points aside) to the nearest symbol of another part on
    /// one of its signal nets, rails and grounds left out; a part with no such partner on its sheet is not judged
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let max = (cx.param(&META, DISTANCE_MAX.name) * super::MM).round() as i64;
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let scene = &Index::new(scene);
            let g = scene.geometry;
            let all: Vec<Drawn> = placed(cx, scene)
                .into_iter()
                .map(|p| Drawn {
                    symbol: p.symbol,
                    part: p.part,
                    expected: p.expected,
                    nets: signal_nets(cx, &g.symbols[p.symbol], p.part),
                })
                .collect();
            // The units of one part are judged together: the part is near its nets when one unit is
            let mut by_part: BTreeMap<PartId, (usize, usize, i64, NetId)> = BTreeMap::new();
            for (k, me) in all.iter().enumerate().filter(|(_, d)| !d.expected) {
                let Some((i, gap, net)) = nearest(scene, me, &all) else {
                    continue;
                };
                let best = by_part.entry(me.part).or_insert((k, i, gap, net));
                if gap < best.2 {
                    *best = (k, i, gap, net);
                }
            }
            for (k, i, gap, net) in by_part.into_values() {
                if gap > max {
                    out.extend(finding(cx, scene, &all[k], &all[i], gap, net));
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Draw54));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with};

    #[test]
    fn scattered_parts() {
        assert_eq!(
            fingerprints(&super::Draw54, "draw-54_scattered_parts"),
            ["DRAW-54:item R5 body|part R5|sheet /"]
        );
    }

    #[test]
    fn farther_limit_is_quiet() {
        let mut opts = crate::RunOptions::default();
        opts.config.set("DRAW-54.distance_max", 200.0).unwrap();
        assert!(fingerprints_with(&super::Draw54, "draw-54_scattered_parts", &opts).is_empty());
    }

    #[test]
    fn message_in_the_run_units() {
        let mut opts = crate::RunOptions::default();
        opts.config.units = Some(crate::Units::Mil);
        let report = crate::testing::report_with(&super::Draw54, "draw-54_scattered_parts", &opts);
        let m = &report.findings[0].message;
        assert!(m.contains(" mil from") && m.contains("TP1 on /SIG"), "{m}");
    }
}
