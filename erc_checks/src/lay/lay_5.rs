//! `LAY-5` Ground pours joined by too few stitching vias

use super::{NM_PER_MM, distance};
use crate::meta::*;
use crate::{Ctx, Finding};
use draw_check::Rect;
use erc_analysis::board::copper::{Area, Copper, Groups, Pour, is_teardrop, pad_copper};
use erc_analysis::board::graph::{BoardCopper, NetCopper};
use erc_analysis::board::holds;
use erc_analysis::board::strips::{Reach, Squares};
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
        Param {
            name: "strip",
            default: 3.0,
            unit: "mm",
            doc: "the widest copper that counts as a strip, which needs vias of its own",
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

/// Ground copper that hangs on the other layers at one end, or not at all
struct Loose {
    layer: Layer,
    kind: Hanging,
    /// Its far end, and how far that is from where it is tied; of a piece tied nowhere its middle and its longer side
    reach: Reach,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hanging {
    /// A piece of a pour that nothing joins to the other layers
    Nowhere,
    /// A piece that is joined to them at one place
    OnePlace,
    /// A strip of a pour with copper far from any via in it and from wider copper
    Strip,
    /// A wide piece with copper far from its nearest via
    Far,
}

/// How far copper may reach, nm
struct Allowed {
    /// The widest copper that counts as a strip
    strip: f64,
    /// From the place where copper is held that hangs at one end
    hanging: f64,
    /// From the nearest via in wide copper: to the middle of a square of them
    wide: f64,
}

/// The copper of a ground net that reaches farther than `allowed` from where it is tied to other layers. Only fills are
/// looked at. The largest piece of the net is what the others hang on: of it only the strips count.
fn loose(board: &BoardCopper, id: NetId, name: &str, allowed: &Allowed) -> Vec<Loose> {
    let Some(net) = board.net(id).filter(|n| n.filled) else {
        return Vec::new();
    };
    let mut pieces: Vec<(&Layer, BTreeSet<usize>)> = Vec::new();
    for layer in &board.layers {
        let on: Vec<usize> = (0..board.pours.len())
            .filter(|i| {
                let pour = &board.pours[*i];
                pour.layer.role == layer.role
                    && pour.zone.net_name.as_deref() == Some(name)
                    && !is_teardrop(pour.zone)
            })
            .collect();
        let pours: Vec<&Pour> = on.iter().map(|i| &board.pours[*i]).collect();
        let mut of_layer: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for (i, piece) in on.iter().zip(joined(&pours)) {
            of_layer.entry(piece).or_default().insert(*i);
        }
        pieces.extend(of_layer.into_values().map(|piece| (layer, piece)));
    }
    let size = |piece: &BTreeSet<usize>| -> f64 {
        piece
            .iter()
            .map(|i| board.pours[*i].area.covers_mm2())
            .sum()
    };
    let largest = pieces
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| size(&a.1).total_cmp(&size(&b.1)))
        .map(|(i, _)| i);
    let mut out: Vec<Loose> = pieces
        .iter()
        .enumerate()
        .flat_map(|(i, (layer, piece))| {
            let found = of_piece(board, net, piece, allowed, largest == Some(i));
            found.into_iter().map(move |(kind, reach)| Loose {
                layer: (*layer).clone(),
                kind,
                reach,
            })
        })
        .collect();
    out.sort_by(|a, b| b.reach.length.total_cmp(&a.reach.length));
    out
}

/// What of a piece of pours on one layer reaches too far from where it is tied; of the largest one only its strips
fn of_piece(
    board: &BoardCopper,
    net: &NetCopper,
    piece: &BTreeSet<usize>,
    allowed: &Allowed,
    is_largest: bool,
) -> Vec<(Hanging, Reach)> {
    let areas: Vec<&Area> = piece.iter().map(|i| &board.pours[*i].area).collect();
    let Some(bbox) = areas.iter().map(|a| a.bbox()).reduce(Rect::union) else {
        return Vec::new();
    };
    // No way in it is longer than this, unless it winds
    let longer = bbox.width().max(bbox.height()) as f64;
    if longer < allowed.hanging {
        return Vec::new();
    }
    let ties = board.ties(net, piece);
    let tied = Rect::around(ties.iter().copied());
    if tied.is_none() && !is_largest {
        let reach = Reach {
            at: bbox.center(),
            length: longer,
        };
        return vec![(Hanging::Nowhere, reach)];
    }
    let Some(squares) = Squares::of(&areas) else {
        return Vec::new();
    };
    let is_one_place = tied.is_some_and(|t| (t.width().max(t.height()) as f64) <= allowed.strip);
    if is_one_place && !is_largest {
        let far = squares.farthest(&ties);
        let far = far.filter(|r| r.length > allowed.hanging);
        return far.map(|r| (Hanging::OnePlace, r)).into_iter().collect();
    }
    let strips = squares.strips(&ties, allowed.strip).unwrap_or_default();
    let mut out: Vec<(Hanging, Reach)> = strips
        .into_iter()
        .filter(|r| r.length > allowed.hanging)
        .map(|r| (Hanging::Strip, r))
        .collect();
    if !is_largest
        && let Some(far) = squares.farthest(&ties).filter(|r| r.length > allowed.wide)
        // The end of a strip is said already
        && out.iter().all(|(_, r)| distance(r.at, far.at) > r.length)
    {
        out.push((Hanging::Far, far));
    }
    out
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
    /// as long as the via spacing only its own vias count. A zone without a current fill counts by its outline, less
    /// the zones of other nets and rule areas. Then, in the fills of these nets, the copper that reaches farther than
    /// half the via spacing from where it is held: pieces held at one place at most, and narrow strips; and wide pieces
    /// with copper as far from a via as the two pours may have. One finding for a net.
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
        let mut found: BTreeMap<NetId, Found> = BTreeMap::new();
        for (net, pair) in pairs(cx, layout, cx.pours()) {
            let of_net = found.entry(net).or_default();
            let Some(gap) = widest_gap(layout, &pair, spacing) else {
                continue;
            };
            let reach = gap.reach.unwrap_or(f64::INFINITY);
            let known = of_net.gap.as_ref();
            let known = known.map(|g| g.reach.unwrap_or(f64::INFINITY));
            if reach > allowed && known.is_none_or(|k| reach > k) {
                of_net.gap = Some(gap);
            }
        }
        // Copper that hangs at one end resonates at half the length of copper held at both
        let reach = Allowed {
            strip: cx.param(&META, "strip") * NM_PER_MM,
            hanging: spacing / 2.0,
            wide: allowed,
        };
        if let Some(board) = cx.copper() {
            for (net, of_net) in &mut found {
                let Some(name) = board.net_name(*net) else {
                    continue;
                };
                of_net.loose = loose(board, *net, name, &reach);
                // The widest gap between the layers says the same of the copper around it
                if let Some(gap) = &of_net.gap {
                    let is_other = |l: &Loose| {
                        gap.layers.iter().all(|g| g.role != l.layer.role)
                            || (l.kind != Hanging::Far
                                && distance(gap.at, l.reach.at) > l.reach.length.max(spacing))
                    };
                    of_net.loose.retain(is_other);
                }
            }
        }
        let rule = Rule {
            megahertz,
            wanted,
            epsilon,
            epsilon_source,
            spacing,
        };
        found
            .iter()
            .filter_map(|(net, of_net)| finding(cx, *net, of_net, &rule))
            .collect()
    }
}

/// What is wrong with the pours of a ground net
#[derive(Default)]
struct Found {
    gap: Option<Gap>,
    /// The one that reaches farthest first
    loose: Vec<Loose>,
}

/// The spacing of vias that the highest frequency asks for
struct Rule {
    megahertz: f64,
    wanted: f64,
    epsilon: f64,
    epsilon_source: Provenance,
    /// nm
    spacing: f64,
}

/// The finding on a ground net; `None` where nothing is wrong with it
fn finding(cx: &Ctx, net: NetId, found: &Found, rule: &Rule) -> Option<Finding> {
    let name = &cx.board().net(net).name;
    let u = cx.units();
    let mm = |nm: f64| u.len((nm / NM_PER_MM * 10.0).round() as i64 * 100_000);
    let megahertz = rule.megahertz;
    let between = found.gap.as_ref().map(|gap| {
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
        format!("{what}; at {megahertz} MHz they need one at least every {}", mm(rule.spacing))
    });
    let hanging = found.loose.first().map(|worst| {
        let Loose { layer, kind, reach } = worst;
        let (place, length) = (u.xy(reach.at.x, reach.at.y), mm(reach.length));
        let what = match kind {
            Hanging::Nowhere => format!(
                "a piece of the {name} pour on {layer} at {place}, {length} long, is joined to no other layer"
            ),
            Hanging::OnePlace => format!(
                "a piece of the {name} pour on {layer} is joined to the other layers at one place and reaches \
                 {length} from there, to {place}"
            ),
            Hanging::Strip => format!(
                "a strip of the {name} pour on {layer} has copper {length} from its nearest via and from wider \
                 copper, at {place}"
            ),
            Hanging::Far => format!(
                "a piece of the {name} pour on {layer} reaches {length} from its nearest via, to {place}"
            ),
        };
        let more = match found.loose.len() - 1 {
            0 => String::new(),
            1 => ", and 1 more like it".to_owned(),
            n => format!(", and {n} more like it"),
        };
        let half = mm(rule.spacing / 2.0);
        let limit = match kind {
            Hanging::Nowhere | Hanging::OnePlace => {
                format!("copper held at one end may be {half} long")
            }
            Hanging::Strip => format!("that may be {half} at most"),
            Hanging::Far => format!("it needs a via at least every {}", mm(rule.spacing)),
        };
        format!("{what}{more}; at {megahertz} MHz {limit}")
    });
    let fix = if between.is_some() {
        "ground vias on a grid of this spacing over the pours, along the board edge and beside each via of a fast \
         signal that changes layers"
    } else {
        "a ground via at the far end of the copper, or a rule area that keeps the pour out of there"
    };
    let message: Vec<String> = between.into_iter().chain(hanging).collect();
    if message.is_empty() {
        return None;
    }
    let mut out = cx
        .finding(&META)
        .net(net)
        .message(message.join(". Also "))
        .fact(
            "frequency",
            format!("{megahertz} MHz"),
            cx.param_source(&META, "frequency"),
        )
        .fact("permittivity", rule.epsilon, rule.epsilon_source.clone())
        .fact(
            "vias per wavelength",
            rule.wanted,
            cx.param_source(&META, "per_wavelength"),
        );
    if found.loose.iter().any(|l| l.kind == Hanging::Strip) {
        out = out.fact(
            "strip",
            mm(cx.param(&META, "strip") * NM_PER_MM),
            cx.param_source(&META, "strip"),
        );
    }
    Some(out.fix(fix).build())
}

inventory::submit!(Registered(&Lay5));

#[cfg(test)]
mod tests {
    use crate::RunOptions;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};
    use erc_model::layout::{Layout, Pt, Zone, ZoneFill};
    use erc_model::pt_mm;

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

    // No place where both layers have copper is too far from a via, so that what hangs at one end is left: a
    // strip of /GND 15 mm long, a piece of /AGND with one via at its end, a piece of /DGND with none. Right: the strip
    // of /PGND, with a via at its end too.
    #[test]
    fn copper_held_at_one_end() {
        const FINGERS: &str = "lay-5_ground_fingers";
        let report = report_with(&super::Lay5, FINGERS, &with_project(FINGERS));
        let mut found: Vec<(&str, &str)> = report
            .findings
            .iter()
            .map(|f| (f.fingerprint_names(), f.message.as_str()))
            .collect();
        found.sort_unstable();
        let wanted = [
            ("LAY-5:net /AGND", "at one place"),
            ("LAY-5:net /DGND", "joined to no other layer"),
            ("LAY-5:net /GND", "and from wider copper"),
        ];
        assert_eq!(found.len(), wanted.len(), "{found:?}");
        for ((name, message), (net, what)) in found.iter().zip(wanted) {
            assert_eq!(*name, net);
            assert!(message.contains(what), "{message}");
            assert!(!message.contains(". Also "), "{message}");
        }
    }

    /// The message on a ground net of the board with the fingers, after a change of its layout
    fn message(net: &str, change: impl Fn(&mut Layout)) -> String {
        const FINGERS: &str = "lay-5_ground_fingers";
        let mut design = crate::testing::design(FINGERS);
        change(design.boards[0].layout.as_mut().unwrap());
        let report = crate::run_with(&[&super::Lay5], &design, &with_project(FINGERS)).unwrap();
        let name = format!("LAY-5:net {net}");
        let own = report
            .findings
            .iter()
            .find(|f| f.fingerprint_names() == name);
        own.unwrap_or_else(|| panic!("{:?}", report.findings))
            .message
            .clone()
    }

    fn is_on(zone: &Zone, net: &str, layer: &str) -> bool {
        zone.net_name.as_deref() == Some(net) && zone.fills.iter().any(|f| *f.layer.name == *layer)
    }

    // Without its large pour on the top the only via of /AGND is the one of the small piece there. The plane on the
    // bottom is what that piece hangs on, and hangs nowhere itself.
    #[test]
    fn the_largest_piece_hangs_on_nothing() {
        let found = message("/AGND", |layout| {
            let is_right = |z: &Zone| z.outline.iter().all(|p| p.x > 120_000_000);
            layout
                .zones
                .retain(|z| !(is_on(z, "/AGND", "F.Cu") && is_right(z)));
        });
        assert!(found.contains("on F.Cu is joined"), "{found}");
        assert!(!found.contains("more like it"), "{found}");
    }

    // /GND on the top, 30 by 20 mm, with two vias at its left end, where alone the larger pour on the bottom is below
    #[test]
    fn a_wide_piece_with_all_vias_at_one_end() {
        let found = message("/GND", |layout| {
            let top: &[(f64, f64)] = &[
                (101.0, 101.0),
                (131.0, 101.0),
                (131.0, 121.0),
                (101.0, 121.0),
            ];
            let bottom: &[(f64, f64)] = &[
                (101.0, 60.0),
                (190.0, 60.0),
                (190.0, 99.0),
                (106.0, 99.0),
                (106.0, 121.0),
                (101.0, 121.0),
            ];
            for (layer, corners) in [("F.Cu", top), ("B.Cu", bottom)] {
                let corners: Vec<Pt> = corners.iter().map(|(x, y)| pt_mm(*x, *y)).collect();
                for zone in layout.zones.iter_mut().filter(|z| is_on(z, "/GND", layer)) {
                    let on = zone.fills[0].layer.clone();
                    zone.fills = vec![ZoneFill::new(on, &corners).unwrap()];
                }
            }
            let is_left = |at: Pt| at.x < 110_000_000;
            layout
                .vias
                .retain(|v| v.net_name.as_deref() != Some("/GND") || is_left(v.at));
        });
        assert!(found.contains("from its nearest via, to"), "{found}");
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
