//! `LAY-5` Ground pours joined by too few stitching vias

use super::{NM_PER_MM, distance};
use crate::meta::*;
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::copper::{Copper, Groups, Pour, is_teardrop, pad_copper};
use erc_analysis::board::holds;
use erc_model::layout::{BoardData, Layer, LayerRole, Layout, Pt, StackupRole};
use erc_model::{NetId, Provenance};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::SQRT_2;

pub struct Lay5;

static META: CheckMeta = CheckMeta {
    id: "LAY-5",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::Rails,
        Need::Layout,
        Need::Board(BoardData::Copper),
        Need::Board(BoardData::Fills),
        Need::Project("LAY-5.frequency"),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "frequency",
            default: 1000.0,
            unit: "MHz",
            doc: "the highest frequency with real content on the board: 0.35 / rise time of its fastest edges",
            choices: &[],
        },
        Param {
            name: "per_wavelength",
            default: 6.0,
            unit: "",
            doc: "ground vias wanted in each wavelength",
            choices: &[],
        },
        Param {
            name: "epsilon",
            default: 4.3,
            unit: "",
            doc: "relative permittivity of the board, where the stackup of the board file gives none",
            choices: &[],
        },
    ],
};

/// The speed of light, nm per µs: divided by a frequency in MHz it is a wavelength in nm
const LIGHT_NM_PER_US: f64 = 299_792_458.0 * 1e3;

/// How many places are looked at along the via spacing, and at most along the longer side of a pour
const STEPS_PER_SPACING: f64 = 6.0;
const STEPS_MAX: f64 = 200.0;

/// Two ground layers of one net, one after the other in the stack
struct Pair<'p, 'l> {
    net: &'l str,
    layers: [Layer; 2],
    pours: [Vec<&'p Pour<'l>>; 2],
}

/// The place in the overlap of two pours that is farthest from any ground via
struct Gap {
    layers: [Layer; 2],
    at: Pt,
    /// To the nearest via that joins the copper there, nm; `None` without one
    reach: Option<f64>,
    /// The two layers have vias between them, but none in the pieces of copper at the place
    island: bool,
}

/// Copper through the board that joins the two layers of a pair
struct Stitch {
    at: Pt,
    /// By layer: which of the pair's pours it touches, itself or through others that they touch
    touches: [Vec<bool>; 2],
}

impl Stitch {
    fn joins(&self, pieces: [usize; 2]) -> bool {
        self.touches[0][pieces[0]] && self.touches[1][pieces[1]]
    }
}

/// Copper closer than this touches, nm
const TOUCHING_NM: f64 = 1_000.0;

/// Two fills of one net closer than this are one piece of copper, nm: twice the 5 µm that KiCad draws curves to
const JOINT_NM: f64 = 10_000.0;

/// The ground nets with pours on two layers or more, a pair for each two layers that follow one another
fn pairs<'p, 'l>(
    cx: &Ctx,
    layout: &'l Layout,
    pours: &'p [Pour<'l>],
) -> Vec<(NetId, Pair<'p, 'l>)> {
    let layers = layout.copper();
    let mut nets: BTreeMap<&'l str, Vec<&'p Pour<'l>>> = BTreeMap::new();
    for pour in pours {
        let zone = pour.zone;
        if let Some(net) = zone.net_name.as_deref()
            && !is_teardrop(zone)
        {
            nets.entry(net).or_default().push(pour);
        }
    }
    let mut out = Vec::new();
    for (net, own) in nets {
        let Some(id) = cx.board().net_by_name(net) else {
            continue;
        };
        if !cx.power().is_ground(id) {
            continue;
        }
        let poured: Vec<(Layer, Vec<&'p Pour<'l>>)> = layers
            .iter()
            .map(|layer| {
                let on = own.iter().copied().filter(|p| p.layer.role == layer.role);
                (layer.clone(), on.collect())
            })
            .filter(|(_, on): &(_, Vec<_>)| !on.is_empty())
            .collect();
        out.extend(poured.windows(2).map(|two| {
            let pair = Pair {
                net,
                layers: [two[0].0.clone(), two[1].0.clone()],
                pours: [two[0].1.clone(), two[1].1.clone()],
            };
            (id, pair)
        }));
    }
    out
}

/// By pour of one layer: the piece of copper it belongs to. The fills of two zones of a net that meet are one piece.
fn joined(pours: &[&Pour]) -> Vec<usize> {
    let mut groups = Groups::new(pours.len());
    for (i, pour) in pours.iter().enumerate() {
        for (j, other) in pours[..i].iter().enumerate() {
            let near = pour.area.nearest_area(&other.area, JOINT_NM, &|_| true);
            if near.is_some() {
                groups.join(i, j);
            }
        }
    }
    (0..pours.len()).map(|i| groups.of(i)).collect()
}

/// Vias and plated holes of the net that join the two layers of a pair
fn stitches(layout: &Layout, pair: &Pair) -> Vec<Stitch> {
    let of_net = |net: &Option<String>| net.as_deref() == Some(pair.net);
    let vias = layout
        .vias
        .iter()
        .filter(|v| of_net(&v.net_name) && pair.layers.iter().all(|l| v.on(l.role)))
        .map(|v| (v.at, vec![Copper::via(v)]));
    let holes = layout
        .pads
        .iter()
        .filter(|p| p.kind == "thru_hole" && of_net(&p.net_name))
        .map(|p| (p.at, pad_copper(p)));
    let pieces = [0, 1].map(|side: usize| joined(&pair.pours[side]));
    vias.chain(holes)
        .map(|(at, copper)| Stitch {
            at,
            touches: [0, 1].map(|side: usize| {
                let touched: BTreeSet<usize> = pair.pours[side]
                    .iter()
                    .zip(&pieces[side])
                    .filter(|(p, _)| p.area.nearest_of(&copper, TOUCHING_NM).is_some())
                    .map(|(_, piece)| *piece)
                    .collect();
                pieces[side].iter().map(|p| touched.contains(p)).collect()
            }),
        })
        .collect()
}

/// Which pour of each layer has copper of the net at a place, when both have: a fill, or the outline of a zone
/// without a current fill, with no zone of another net and no rule area there
fn both_poured(layout: &Layout, pair: &Pair, at: Pt) -> Option<[usize; 2]> {
    let taken = |layer: LayerRole| {
        layout.zones.iter().any(|z| {
            z.net_name.as_deref() != Some(pair.net) && z.on(layer) && holds(&z.outline, at)
        })
    };
    let piece = |pours: &[&Pour]| {
        pours
            .iter()
            .position(|p| p.area.holds(at) && (p.filled || !taken(p.layer.role)))
    };
    Some([piece(&pair.pours[0])?, piece(&pair.pours[1])?])
}

/// The place in the overlap of a pair's pours farthest from its vias, on a grid of `spacing` / [`STEPS_PER_SPACING`].
/// In a piece of a fill as long as `spacing`, only the vias that touch it count; for a shorter one, every via.
fn widest_gap(layout: &Layout, pair: &Pair, spacing: f64) -> Option<Gap> {
    let around = |pours: &[&Pour]| {
        let boxes = pours.iter().map(|p| p.area.bbox());
        boxes.reduce(Rect::union)
    };
    let shared = around(&pair.pours[0])?.intersection(around(&pair.pours[1])?)?;
    let longer = |r: Rect| r.width().max(r.height()) as f64;
    let step = (spacing / STEPS_PER_SPACING)
        .max(longer(shared) / STEPS_MAX)
        .max(1.0) as i64;
    let stitches = stitches(layout, pair);
    let on_its_own = |pieces: [usize; 2]| {
        [0, 1].iter().all(|side: &usize| {
            let pour = pair.pours[*side][pieces[*side]];
            pour.filled && longer(pour.area.bbox()) >= spacing
        })
    };
    let mut worst: Option<Gap> = None;
    // From the middle of the first step, off the outlines, which often run through round numbers
    let mut x = shared.min.x + step / 2;
    while x < shared.max.x {
        let mut y = shared.min.y + step / 2;
        while y < shared.max.y {
            let at = Pt::new(x, y);
            y += step;
            let Some(pieces) = both_poured(layout, pair, at) else {
                continue;
            };
            let own = on_its_own(pieces);
            let reach = stitches
                .iter()
                .filter(|s| !own || s.joins(pieces))
                .map(|s| distance(s.at, at))
                .min_by(f64::total_cmp);
            let far = |reach: Option<f64>| reach.unwrap_or(f64::INFINITY);
            if worst.as_ref().is_none_or(|w| far(reach) > far(w.reach)) {
                worst = Some(Gap {
                    layers: pair.layers.clone(),
                    at,
                    reach,
                    island: reach.is_none() && !stitches.is_empty(),
                });
            }
        }
        x += step;
    }
    worst
}

/// The permittivity the wavelength is taken with: the highest of the stackup's, else the setting, and its source
fn epsilon(cx: &Ctx, layout: &Layout) -> (f64, Provenance) {
    let stated = layout
        .stackup
        .iter()
        .filter(|l| l.role == StackupRole::Dielectric)
        .filter_map(|l| l.epsilon_r)
        .filter(|e| *e >= 1.0)
        .max_by(f64::total_cmp);
    match stated {
        Some(e) => (
            e,
            Provenance::Board {
                file: layout.file.clone(),
            },
        ),
        None => (
            cx.param(&META, "epsilon").max(1.0),
            cx.param_source(&META, "epsilon"),
        ),
    }
}

impl Check for Lay5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each ground net with pours on two layers or more: a place where both of two pours that follow one another
    /// in the stack have copper, farther from every via and plated hole joining them than the middle of a square of
    /// vias `per_wavelength` to the wavelength would be. In a piece of a fill
    /// as long as the via spacing only its own vias count. One finding for a net, at its widest gap. A zone without
    /// a current fill counts by its outline, less the zones of other nets and rule areas.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(layout) = cx.board().layout.as_ref() else {
            return Vec::new();
        };
        let megahertz = cx.param(&META, "frequency");
        let wanted = cx.param(&META, "per_wavelength");
        if megahertz <= 0.0 || wanted <= 0.0 {
            return Vec::new();
        }
        let (epsilon, epsilon_source) = epsilon(cx, layout);
        let spacing = LIGHT_NM_PER_US / megahertz / epsilon.sqrt() / wanted;
        // The middle of a square of four vias `spacing` apart
        let allowed = spacing / SQRT_2;
        let mut widest: BTreeMap<NetId, Gap> = BTreeMap::new();
        for (net, pair) in pairs(cx, layout, cx.pours()) {
            let Some(gap) = widest_gap(layout, &pair, spacing) else {
                continue;
            };
            let reach = gap.reach.unwrap_or(f64::INFINITY);
            let known = widest.get(&net).map(|g| g.reach.unwrap_or(f64::INFINITY));
            if reach > allowed && known.is_none_or(|k| reach > k) {
                widest.insert(net, gap);
            }
        }
        let u = cx.units();
        let mm = |nm: f64| u.len((nm / NM_PER_MM * 10.0).round() as i64 * 100_000);
        widest
            .into_iter()
            .map(|(net, gap)| {
                let name = &cx.board().net(net).name;
                let [upper, lower] = &gap.layers;
                let place = u.xy(gap.at.x, gap.at.y);
                let what = match gap.reach {
                    Some(reach) => format!(
                        "the {name} pours on {upper} and {lower} have no via between them within {} of {place}",
                        mm(reach)
                    ),
                    None if gap.island => format!(
                        "the pieces of the {name} pours on {upper} and {lower} at {place} have no via between them"
                    ),
                    None => format!("no via joins the {name} pours on {upper} and {lower}"),
                };
                cx.finding(&META)
                    .net(net)
                    .message(format!(
                        "{what}; at {megahertz} MHz they need one at least every {}",
                        mm(spacing)
                    ))
                    .fact(
                        "frequency",
                        format!("{megahertz} MHz"),
                        cx.param_source(&META, "frequency"),
                    )
                    .fact("permittivity", epsilon, epsilon_source.clone())
                    .fact(
                        "vias per wavelength",
                        wanted,
                        cx.param_source(&META, "per_wavelength"),
                    )
                    .fix(
                        "ground vias on a grid of this spacing over the pours, along the board edge and beside each \
                         via of a fast signal that changes layers",
                    )
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Lay5));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    // 1 GHz: a via every 24 mm. /GND pours on both sides, 80 by 30 mm, with vias at the left end only. Right: the
    // pours of /AGND, with vias on a 20 mm grid; /VOUT, no ground, with no via at all.
    const SCHEMATIC: &str = "lay-5_ground_stitching";

    #[test]
    fn a_wide_gap() {
        let found = fingerprints(&super::Lay5, SCHEMATIC);
        assert_eq!(found, ["LAY-5:net /GND"], "{found:?}");
    }

    // /GND on the top is filled in two pieces. The right one, 26 by 26 mm, has vias all round it but none in it.
    #[test]
    fn an_island() {
        const ISLANDS: &str = "lay-5_ground_islands";
        let report = report_with(&super::Lay5, ISLANDS, &with_project(ISLANDS));
        let found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(found, ["LAY-5:net /GND"], "{found:?}");
        assert!(
            report.findings[0]
                .message
                .contains("the pieces of the /GND pours")
        );
    }

    // The same with the right piece as the fill of a second /GND zone, which meets the fill around it that has the vias
    #[test]
    fn fills_that_meet() {
        const FILLS: &str = "lay-5_touching_fills";
        let report = report_with(&super::Lay5, FILLS, &with_project(FILLS));
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }

    // Zones that were filled and hold no polygon came out empty: there are no pours to join
    #[test]
    fn fills_without_copper() {
        let mut design = crate::testing::design(SCHEMATIC);
        for zone in &mut design.boards[0].layout.as_mut().unwrap().zones {
            assert!(!zone.filled, "never filled in the file");
            zone.filled = true;
        }
        let report = crate::run_with(&[&super::Lay5], &design, &with_project(SCHEMATIC)).unwrap();
        assert!(report.findings.is_empty(), "{:?}", report.findings);
    }

    #[test]
    fn by_frequency() {
        for (value, nets) in [
            ("100", &[][..]),
            ("3000", &["LAY-5:net /AGND", "LAY-5:net /GND"][..]),
        ] {
            let mut opts = with_project(SCHEMATIC);
            opts.config.set_text("LAY-5.frequency", value).unwrap();
            let found = fingerprints_with(&super::Lay5, SCHEMATIC, &opts);
            assert_eq!(found, nets, "{value} MHz");
        }
    }

    #[test]
    fn not_run_without_a_frequency() {
        let report = report_with(&super::Lay5, SCHEMATIC, &RunOptions::default());
        assert!(report.findings.is_empty());
        assert!(report.not_run().any(|n| n.check == "LAY-5"));
    }
}
