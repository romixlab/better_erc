//! `DRAW-41` Wire bending right at a pin or a power symbol: its first or last segment shorter than one major grid
//! step, or across the pin's axis

use super::near::Index;
use super::{PIN_LEAD, at, nm, one};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::PartClass;
use erc_model::geometry::DrawnSymbol;

pub struct Draw41;

static META: CheckMeta = CheckMeta {
    id: "DRAW-41",
    category: "DRAW",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[PIN_LEAD],
};

impl Check for Draw41 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Follows the wire from each pin along the pin's axis, from its end point however long the pin. No wire that
    /// way, with one on the pin, leaves across the axis: a corner or a tee right at the tip; a straight run that bends or branches before the lead is up bends too soon. A run that ends on a
    /// pin or a label has no bend, however short: `DRAW-29` looks at the short ones between two pins. A test point's
    /// tip may touch a wire from any side: it marks a point on the net, it does not lead anywhere.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let lead = nm(cx, &META, &PIN_LEAD);
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let scene = &Index::new(scene);
            let g = scene.geometry;
            for (r, p) in scene.pins() {
                let Some(item) = scene.pin_item(r) else {
                    continue;
                };
                let mut wires = scene.wires_at(p.at);
                let on_pin = wires.any(|w| !g.wires[w].segment().is_empty());
                let end = scene.run_end(p.at, p.outward);
                let run = (end.x - p.at.x).abs() + (end.y - p.at.y).abs();
                let what = if !on_pin || (run == 0 && test_point(cx, &g.symbols[r.symbol])) {
                    continue;
                } else if run == 0 {
                    format!(
                        "{} leaves across its axis ({})",
                        at(cx, item, p.at),
                        p.outward.name()
                    )
                } else if run < lead && scene.bends_at(end, p.outward) {
                    format!("{} bends {} out", at(cx, item, p.at), cx.units().len(run))
                } else {
                    continue;
                };
                out.push(
                    one(cx, &META, scene, item, p.at)
                        .message(what)
                        .fix("run the wire straight out of the pin before the first bend")
                        .build(),
                );
            }
        }
        out
    }
}

/// Whether the symbol is a test point
fn test_point(cx: &Ctx, s: &DrawnSymbol) -> bool {
    let part = cx.board().part_by_designator(&s.reference);
    part.is_some_and(|p| cx.classes().get(p) == PartClass::TestPoint)
}

inventory::submit!(Registered(&Draw41));

#[cfg(test)]
mod tests {
    #[test]
    fn fires_on_its_sheet() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw41, "draw-41_pin_lead"),
            // R1.1 runs the default 1.27 mm before its bend and passes; R6.1 bends after 0.635 mm
            [
                "DRAW-41:item R2.1 pin|sheet /",
                "DRAW-41:item R4.2 pin|sheet /",
                "DRAW-41:item R5.2 pin|sheet /",
                "DRAW-41:item R6.1 pin|sheet /"
            ]
        );
    }

    #[test]
    fn test_point_tips_touch_any_wire() {
        assert_eq!(
            crate::testing::fingerprints(&super::Draw41, "draw-41_test_points"),
            ["DRAW-41:item H1.1 pin|sheet /"]
        );
    }
}
