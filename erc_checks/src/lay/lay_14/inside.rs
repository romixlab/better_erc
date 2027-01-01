//! The distance between the two sides of an isolation barrier inside the board: on one inner layer, and from layer to
//! layer

use super::{Barrier, Body, INSIDE, Item, META, ROUNDING_NM, items, layer_word, named, pins};
use crate::gnd::isolation::Isolation;
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::copper::Near;
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::surface::Surface;
use erc_model::layout::{LayerRole, Layout};
use erc_model::{NetId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// Two pieces of copper, each on its layer, where they come closest
pub(super) struct Gap {
    /// Through the board as well as along it, nm
    pub distance: f64,
    pub near: Near,
    pub layers: [LayerRole; 2],
    pub items: [(NetId, Body); 2],
}

impl Gap {
    /// Where it is, for a message: `on inner layer 1`, `from the top to inner layer 1`
    pub fn place(&self) -> String {
        let [one, two] = self.layers.map(layer_word);
        if one == two {
            format!("on {one}")
        } else {
            format!("from {one} to {two}")
        }
    }
}

/// Visits each two items of a layer, or of two layers, whose boxes are closer than `reach` nm. Both lists are in the
/// order of [`items`].
pub(super) fn pairs<'i, 'c>(
    one: &'i [Item<'c>],
    two: Option<&'i [Item<'c>]>,
    reach: f64,
    mut visit: impl FnMut(&'i Item<'c>, &'i Item<'c>),
) {
    for (i, a) in one.iter().enumerate() {
        for b in two.unwrap_or(&one[i + 1..]) {
            if (b.bbox.min.x - a.bbox.max.x) as f64 >= reach {
                break;
            }
            if (a.bbox.separation(b.bbox) as f64) < reach {
                visit(a, b);
            }
        }
    }
}

/// From one copper layer to another, nm, 0 for one layer. Between the two outsides the thickness of the board will do
/// where the stackup does not say.
pub(super) fn height(copper: &BoardCopper, a: LayerRole, b: LayerRole) -> Option<f64> {
    if a == b {
        return Some(0.0);
    }
    let through = || {
        a.side().zip(b.side())?;
        copper.layout().thickness.map(|t| t as f64)
    };
    copper.height(a, b).or_else(through)
}

/// How far two items on layers `height` nm apart are from each other, when that is less than `within` nm. Nothing
/// where a cutout lies between them, and nothing of a zone that counts by its outline.
pub(super) fn gap(
    surface: &Surface,
    (a, b): (&Item, &Item),
    layers: [LayerRole; 2],
    height: f64,
    within: f64,
) -> Option<Gap> {
    let drawn = |i: &Item| matches!(i.body, Body::Outline);
    if drawn(a) || drawn(b) || height >= within {
        return None;
    }
    let aside = (within * within - height * height).sqrt();
    let clear = |n: &Near| surface.open(n.from, n.to, 0.0);
    let near = a.extent.nearest(&b.extent, aside, &clear)?;
    let distance = near.gap.max(0.0).hypot(height);
    (distance < within && clear(&near)).then_some(Gap {
        distance,
        near,
        layers,
        items: [(a.net, a.body), (b.net, b.body)],
    })
}

/// For each barrier, the closest copper of its two sides on one inner layer or from layer to layer, where it is closer
/// than `inner_distance`
pub(super) fn findings(
    cx: &Ctx,
    layout: &Layout,
    isolation: &Isolation,
    surface: &Surface,
    domains: &BTreeMap<NetId, NetId>,
) -> Vec<Finding> {
    let Some(copper) = cx.copper() else {
        return Vec::new();
    };
    let required = cx.param(&META, INSIDE) * NM_PER_MM;
    let layers: Vec<(LayerRole, Vec<Item>)> = copper
        .layers
        .iter()
        .map(|l| (l.role, items(cx, layout, domains, l.role)))
        .collect();
    let mut closest: BTreeMap<Barrier, Gap> = BTreeMap::new();
    let mut unknown = false;
    for (i, (top, on_top)) in layers.iter().enumerate() {
        for (below, on_below) in &layers[i..] {
            let same = top == below;
            if same && top.side().is_some() {
                continue;
            }
            let height = height(copper, *top, *below);
            let Some(height) = height else {
                unknown |= !on_top.is_empty() && !on_below.is_empty();
                continue;
            };
            if height >= required - ROUNDING_NM {
                continue;
            }
            let other = (!same).then_some(&on_below[..]);
            pairs(on_top, other, required, |a, b| {
                if !isolation.apart(a.domain, b.domain) {
                    return;
                }
                let barrier = (a.domain.min(b.domain), a.domain.max(b.domain));
                let known = closest.get(&barrier).map_or(required, |g| g.distance);
                let within = known.min(required - ROUNDING_NM);
                if let Some(gap) = gap(surface, (a, b), [*top, *below], height, within) {
                    closest.insert(barrier, gap);
                }
            });
        }
    }
    if unknown {
        cx.note(
            "LAY-14: the distance through the board between the two sides of an isolation barrier is not judged: the \
             board file does not state the thickness of every layer of its stackup"
                .to_owned(),
        );
    }
    closest
        .iter()
        .map(|(barrier, gap)| {
            let grounds = [barrier.0, barrier.1].map(|d| isolation.ground(cx, d));
            finding(cx, layout, grounds, gap)
        })
        .collect()
}

fn finding(cx: &Ctx, layout: &Layout, grounds: [NetId; 2], gap: &Gap) -> Finding {
    let b = cx.board();
    let u = cx.units();
    let [one, two] = grounds.map(|g| &b.net(g).name);
    let measured = u.len(gap.distance.round() as i64);
    let required = u.len((cx.param(&META, INSIDE) * NM_PER_MM).round() as i64);
    let source = cx.param_source(&META, INSIDE);
    let stated = matches!(source, Provenance::ProjectFile { .. });
    let middle = gap.near.middle();
    let pins = pins(cx, layout, gap.items.map(|(_, body)| body));
    let asked = if stated {
        "is required"
    } else {
        "is the least that IEC 62368-1 asks of reinforced insulation between two layers"
    };
    let out = cx
        .finding(&META)
        .nets(grounds)
        .key("inside")
        .message(format!(
            "inside the board copper on the {one} side and on the {two} side of the barrier is {measured} apart \
             {}, and {required} {asked}: {} and {}, at {}",
            gap.place(),
            named(cx, layout, gap.items[0]),
            named(cx, layout, gap.items[1]),
            u.xy(middle.x, middle.y)
        ))
        .fix("keep a strip along the whole barrier free of copper on all layers")
        .related_nets(gap.items.map(|(net, _)| net))
        .related_parts(
            pins.iter()
                .map(|p| b.pin(*p).part)
                .collect::<BTreeSet<_>>(),
        )
        .related_pins(pins)
        .fact(
            "measured",
            measured,
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact("required", required, source);
    if stated {
        out.build()
    } else {
        out.candidate().build()
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    // Four layers, 0.2 mm between the top and inner layer 1. Too close: a track of /GND_ISO on the top runs over the
    // plane of /GND on inner layer 1, and the planes of both on inner layer 2 are 0.3 mm apart. Right: the planes on
    // inner layer 1, 1 mm apart.
    const SCHEMATIC: &str = "lay-14_barrier_inside";

    #[test]
    fn through_the_board() {
        let found = fingerprints(&super::super::Lay14, SCHEMATIC);
        assert_eq!(found, ["LAY-14:net /GND|net /GND_ISO"], "{found:?}");
        let report = report_with(&super::super::Lay14, SCHEMATIC, &with_project(SCHEMATIC));
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        let message = &report.candidates[0].message;
        assert!(
            message.contains("0.2 mm apart from the top to inner layer 1"),
            "{message}"
        );
    }

    #[test]
    fn an_error_by_the_distance_of_the_project() {
        let mut opts = with_project(SCHEMATIC);
        opts.config
            .set_text("LAY-14.inner_distance", "0.4")
            .unwrap();
        let report = report_with(&super::super::Lay14, SCHEMATIC, &opts);
        assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
        opts.config
            .set_text("LAY-14.inner_distance", "0.2")
            .unwrap();
        let found = fingerprints_with(&super::super::Lay14, SCHEMATIC, &opts);
        assert!(found.is_empty(), "{found:?}");
    }
}
