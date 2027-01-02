//! `LAY-3` Courtyard missing or uneven around its part

use crate::libraries::{FootprintModels, ModelFile, OVERHANG_MAX_MM, READ};
use crate::meta::*;
use crate::{Ctx, Finding, Units};
use erc_analysis::outline::{pad_copper, shape_points};
use erc_model::footprint::LocalFootprint;
use erc_model::layout::{BoardData, FootprintId, LayerKind, Side, mm_to_nm};
use erc_model::{PartClass, PartId, Provenance, natural_cmp};
use std::collections::BTreeMap;

pub struct Lay3;

const UNEVEN: Param = Param {
    name: "uneven",
    default: 0.5,
    unit: "mm",
    doc: "how much more room a courtyard may leave on one side of the part than on another",
    choices: &[],
};

static META: CheckMeta = CheckMeta {
    id: "LAY-3",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Courtyard),
        Need::Board(BoardData::Library),
        Need::Libraries,
    ],
    overlaps: &[],
    params: &[UNEVEN, READ],
};

/// How far the pads may reach out of the courtyard before it is a fault, mm
const PADS_OUT_MM: f64 = 0.05;

/// The step that margins are rounded to, so that the same footprint turned on the board gives the same text, mm
const ROUND_MM: f64 = 0.01;

/// The sides of a footprint as its library file draws it, in the order of [`margins`]
const SIDE_NAMES: [&str; 4] = ["left", "right", "top", "bottom"];

/// An upright box: its smallest and its largest corner, mm, y down
#[derive(Clone, Copy, Debug, PartialEq)]
struct Extent {
    min: [f64; 2],
    max: [f64; 2],
}

impl Extent {
    fn around(points: impl IntoIterator<Item = [f64; 2]>) -> Option<Extent> {
        points
            .into_iter()
            .map(|p| Extent { min: p, max: p })
            .reduce(Extent::union)
    }

    fn union(self, o: Extent) -> Extent {
        Extent {
            min: [self.min[0].min(o.min[0]), self.min[1].min(o.min[1])],
            max: [self.max[0].max(o.max[0]), self.max[1].max(o.max[1])],
        }
    }

    fn overlaps(self, o: Extent) -> bool {
        (0..2).all(|k| self.min[k] < o.max[k] && o.min[k] < self.max[k])
    }
}

/// The room that `outer` leaves around `inner` on each side, rounded, mm; negative where `inner` reaches out
fn margins(outer: Extent, inner: Extent) -> [f64; 4] {
    [
        inner.min[0] - outer.min[0],
        outer.max[0] - inner.max[0],
        inner.min[1] - outer.min[1],
        outer.max[1] - inner.max[1],
    ]
    .map(|mm| (mm / ROUND_MM).round() * ROUND_MM)
}

fn smallest(margins: [f64; 4]) -> f64 {
    margins.into_iter().fold(f64::INFINITY, f64::min)
}

fn largest(margins: [f64; 4]) -> f64 {
    margins.into_iter().fold(f64::NEG_INFINITY, f64::max)
}

/// What is wrong with a courtyard
#[derive(Clone, Copy, Debug, PartialEq)]
enum Verdict {
    /// Pads reach out of it: the margins around the pads
    PadsOut([f64; 4]),
    /// It leaves more room on one side than on another: the margins around body and pads
    Uneven([f64; 4]),
}

fn judge(courtyard: Extent, pads: Extent, body: Extent, uneven: f64) -> Option<Verdict> {
    let around_pads = margins(courtyard, pads);
    if smallest(around_pads) < -PADS_OUT_MM {
        return Some(Verdict::PadsOut(around_pads));
    }
    let around_all = margins(courtyard, pads.union(body));
    let differ = largest(around_all) - smallest(around_all);
    (differ > uneven + ROUND_MM / 2.0).then_some(Verdict::Uneven(around_all))
}

impl Verdict {
    fn text(self, units: Units) -> String {
        let len = |mm: f64| units.len(mm_to_nm(mm));
        match self {
            Verdict::PadsOut(around) => {
                let out: Vec<String> = SIDE_NAMES
                    .iter()
                    .zip(around)
                    .filter(|(_, mm)| *mm < -PADS_OUT_MM)
                    .map(|(side, mm)| format!("{} on the {side}", len(-mm)))
                    .collect();
                format!("the pads reach out of the courtyard by {}", out.join(", "))
            }
            Verdict::Uneven(around) => {
                let room: Vec<String> = SIDE_NAMES
                    .iter()
                    .zip(around)
                    .map(|(side, mm)| format!("{} on the {side}", len(mm)))
                    .collect();
                format!(
                    "the courtyard is uneven around body and pads: {}",
                    room.join(", ")
                )
            }
        }
    }
}

/// Whether a part of this class has a courtyard that should be even. A connector, a switch or a battery holder leaves
/// room for the other half, and of a part of unknown class nothing is known.
fn is_judged(class: PartClass) -> bool {
    !(class.is_connector()
        || class.is_switch()
        || class.is_mechanical()
        || matches!(
            class,
            PartClass::Battery
                | PartClass::TestPoint
                | PartClass::NetTie
                | PartClass::Jumper
                | PartClass::Unknown
        ))
}

/// The box around all shown models of a footprint; `None` where one is not read, or reaches out of the courtyard, which
/// `LIB-23` reports
fn body(models: &FootprintModels) -> Option<Extent> {
    let boxes: Option<Vec<Extent>> = models
        .models
        .iter()
        .map(|m| match m.file {
            ModelFile::Placed {
                overhang_mm: Some(out),
                extents: Some(e),
                ..
            // The models' y axis points up, a footprint's down
            } if out <= OVERHANG_MAX_MM => Some(Extent {
                min: [e.min[0], -e.max[1]],
                max: [e.max[0], -e.min[1]],
            }),
            _ => None,
        })
        .collect();
    boxes?.into_iter().reduce(Extent::union)
}

/// The boxes of a footprint's courtyard and of its pads. `None` without one of them, and for a footprint that brings a
/// rule area: a module with an antenna leaves room in front of it.
fn drawn(f: &LocalFootprint) -> Option<(Extent, Extent)> {
    if !f.footprint.zones.is_empty() {
        return None;
    }
    let courtyard = f
        .footprint
        .graphics
        .iter()
        .filter(|s| s.layer.is(LayerKind::Courtyard, Side::Front))
        .flat_map(|s| shape_points(&s.geom).0);
    let pads = f.pads.iter().flat_map(pad_copper).flatten();
    Some((Extent::around(courtyard)?, Extent::around(pads)?))
}

impl Check for Lay3 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library footprint whose courtyard leaves out a pad, or leaves much more room on one side of body and pads
    /// than on another: one finding over all its parts. A missing courtyard is `LIB-12`, a body out of it `LIB-23`.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let uneven = cx.param(&META, UNEVEN.name);
        let models = cx.footprint_models();
        let mut found: BTreeMap<(&str, String), Vec<PartId>> = BTreeMap::new();
        for (i, f) in layout.footprints.iter().enumerate() {
            let judged = |p: &PartId| b.is_component(*p) && is_judged(cx.classes().get(*p));
            let Some(part) = f.part.filter(judged) else {
                continue;
            };
            let Some(body) = models.get(i).and_then(body) else {
                continue;
            };
            let local = layout.local_footprint(FootprintId::from_index(i));
            // A model beside its pads has a fault of its own
            let Some((courtyard, pads)) = drawn(&local).filter(|(_, pads)| body.overlaps(*pads))
            else {
                continue;
            };
            if let Some(verdict) = judge(courtyard, pads, body, uneven) {
                found
                    .entry((f.lib_id.as_str(), verdict.text(cx.units())))
                    .or_default()
                    .push(part);
            }
        }
        found
            .into_iter()
            .map(|((lib_id, what), mut parts)| {
                parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
                let refs: Vec<&str> = parts
                    .iter()
                    .map(|p| b.part(*p).designator.as_str())
                    .collect();
                cx.finding(&META)
                    .message(format!("{lib_id} ({}): {what}", refs.join(", ")))
                    .parts(parts)
                    .fact(
                        "courtyard",
                        &what,
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .fact(
                        UNEVEN.name,
                        format!("{uneven} mm"),
                        cx.param_source(&META, UNEVEN.name),
                    )
                    .input("footprint", lib_id)
                    .input("courtyard", &what)
                    .fix(
                        "draw the courtyard in the library with the same margin around body and pads (0.25 mm for \
                         most parts), and update the board from the library",
                    )
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lay3));

#[cfg(test)]
mod tests {
    use super::{Extent, Lay3, Verdict, judge};

    // L1, L2: 0.5 mm of room, 1.5 mm on the right; L2 turned on the back. L6: the pads 0.35 mm out. L3: even (right).
    // L4: the body out of the courtyard, for LIB-23 (right). L5: without a courtyard, for LIB-12 (right). J1: uneven
    // too, but a connector (right).
    #[test]
    fn uneven_courtyards() {
        assert_eq!(
            crate::testing::fingerprints(&Lay3, "lay-3_uneven_courtyards"),
            ["LAY-3:part L1|part L2", "LAY-3:part L6"]
        );
    }

    #[test]
    fn margins_that_differ() {
        let half = |x: f64, y: f64| Extent {
            min: [-x, -y],
            max: [x, y],
        };
        let (pads, body) = (half(1.0, 0.5), half(0.8, 0.8));
        assert_eq!(judge(half(1.25, 1.05), pads, body, 0.5), None);
        // Exactly the limit is not past it
        assert_eq!(judge(half(1.75, 1.05), pads, body, 0.5), None);
        let wide = judge(half(1.85, 1.05), pads, body, 0.5);
        assert!(matches!(wide, Some(Verdict::Uneven(_))), "{wide:?}");
        let small = judge(half(0.9, 1.05), pads, body, 0.5);
        assert!(matches!(small, Some(Verdict::PadsOut(_))), "{small:?}");
    }
}
