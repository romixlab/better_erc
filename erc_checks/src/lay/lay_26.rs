//! `LAY-26` Fast signal crosses a gap in its reference plane

use super::lay_28::slow_usb;
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::access::is_zero_ohm;
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::path::PITCH_NM;
use erc_analysis::board::planes::{Beside, Break, Crossing, NotFilled, Plane, pour_name};
use erc_analysis::board::{NM_PER_MM, distance};
use erc_model::layout::{BoardData, Layer, LayerRole, PadId, Pt};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay26;

static META: CheckMeta = CheckMeta {
    id: "LAY-26",
    category: "LAY",
    severity: Severity::Warning,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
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
            name: "gap",
            default: 0.2,
            unit: "mm",
            doc: "the shortest gap along the track that counts",
            choices: &[],
        },
        Param {
            name: "detour",
            default: 1.0,
            unit: "mm",
            doc: "how far beside the track the plane may go on around the gap",
            choices: &[],
        },
        Param {
            name: "bridge",
            default: 5.0,
            unit: "mm",
            doc: "how far from the crossing a capacitor or a link between the two planes may be",
            choices: &[],
        },
    ],
};

/// The other plane of a track between two planes carries the return current over a gap of the nearer one when it is
/// at most this many times as far away
const OTHER_PLANE_MAX: f64 = 3.0;

/// The settings, nm
struct Limits {
    gap: f64,
    detour: f64,
    bridge: f64,
}

/// A gap that a fast net runs over
struct Found {
    net: NetId,
    track: LayerRole,
    plane: Layer,
    at: Pt,
    length: f64,
    /// The nets or names of the pours on its two sides
    sides: [String; 2],
    kind: Crossing,
}

/// The lines parallel to a stretch over a gap, `off` nm to one side of it: whether the plane goes on below one of them
fn goes_around(
    board: &BoardCopper,
    beside: &Beside,
    plane: &Plane,
    gap: &Break,
    limits: &Limits,
) -> bool {
    let [Some(a), Some(b)] = gap.sides else {
        return false;
    };
    let net = |i: usize| board.pours[i].zone.net_name.as_deref();
    let (from, to) = (gap.along - PITCH_NM, gap.along + gap.length + PITCH_NM);
    let over: Vec<Pt> = beside
        .stretch
        .places
        .iter()
        .filter(|(along, _)| (from..=to).contains(along))
        .map(|(_, at)| *at)
        .collect();
    let (Some(first), Some(last)) = (over.first(), over.last()) else {
        return false;
    };
    let way = distance(*first, *last);
    if way <= 0.0 {
        return false;
    }
    let (x, y) = (
        (last.x - first.x) as f64 / way,
        (last.y - first.y) as f64 / way,
    );
    let steps = (limits.detour / PITCH_NM).floor().max(0.0) as i32;
    (1..=steps).flat_map(|i| [i, -i]).any(|i| {
        let off = f64::from(i) * PITCH_NM;
        let (dx, dy) = ((-y * off).round() as i64, (x * off).round() as i64);
        over.iter().all(|at| {
            let under = board.pour_at(plane.layer.role, Pt::new(at.x + dx, at.y + dy));
            under.is_some_and(|i| net(i) == net(a) || net(i) == net(b))
        }) && net(a) == net(b)
    })
}

/// A capacitor, a net tie or a 0 Ω resistor from the pour on one side to that on the other, near the crossing
fn is_bridged(cx: &Ctx, board: &BoardCopper, gap: &Break, limits: &Limits) -> bool {
    let [Some(a), Some(b)] = gap.sides else {
        return false;
    };
    let net = |i: usize| board.pours[i].zone.net_name.as_deref();
    let sides = [net(a), net(b)];
    let mut near: BTreeMap<PartId, BTreeSet<Option<&str>>> = BTreeMap::new();
    for pad in &board.layout().pads {
        if let Some(part) = board.layout().footprint(pad.footprint).part
            && distance(pad.at, gap.at) <= limits.bridge
        {
            near.entry(part)
                .or_default()
                .insert(pad.net_name.as_deref());
        }
    }
    near.into_iter().any(|(part, nets)| {
        let joins = sides.iter().all(|s| nets.contains(s));
        joins && cx.fitted(part) && is_link(cx, part)
    })
}

/// Whether a part lets the return current of a fast signal through
fn is_link(cx: &Ctx, part: PartId) -> bool {
    let class = cx.classes().get(part);
    class.is_capacitor()
        || class == PartClass::NetTie
        || is_zero_ohm(cx.view(), cx.classes(), cx.values(), part)
}

/// The gaps that matter along one way of a net
fn crossings(
    cx: &Ctx,
    board: &BoardCopper,
    net: NetId,
    pads: [PadId; 2],
    limits: &Limits,
) -> Result<Vec<Found>, NotFilled> {
    let Some(path) = board.path(net, pads[0], pads[1]) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for beside in board.planes(&path)? {
        let Some(plane) = beside.planes().first().copied().cloned() else {
            continue;
        };
        for gap in &plane.breaks {
            let kind = board.crossing(gap);
            let [Some(a), Some(b)] = gap.sides else {
                continue;
            };
            // Two pours of different nets always have a gap between them, also one shorter than the places looked at
            if kind == Crossing::Gap && gap.length < limits.gap
                || beside.covered(&plane, gap, OTHER_PLANE_MAX)
                || goes_around(board, &beside, &plane, gap, limits)
                || is_bridged(cx, board, gap, limits)
            {
                continue;
            }
            out.push(Found {
                net,
                track: beside.stretch.layer,
                plane: plane.layer.clone(),
                at: gap.at,
                length: gap.length,
                sides: [a, b].map(|i| pour_name(&board.pours[i]).to_owned()),
                kind,
            });
        }
    }
    Ok(out)
}

impl Check for Lay26 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each fast net the ways from one of its pads to the others, and the nearest plane beside each stretch of
    /// them. A place where that plane stops and begins again is a crossing, unless the plane goes on close beside the
    /// track, the plane on the other side of the track covers the place, or a part joins the two sides close by. One
    /// finding for a net, or for the two lines of a pair, at its widest gap. A USB pair known to be slow is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let nm = |name: &str| cx.param(&META, name) * NM_PER_MM;
        let limits = Limits {
            gap: nm("gap"),
            detour: nm("detour"),
            bridge: nm("bridge"),
        };
        let fast = cx.fast_nets();
        let slow = slow_usb(cx);
        let mut found: BTreeMap<NetId, Vec<Found>> = BTreeMap::new();
        for net in fast.iter().map(|f| f.net).filter(|net| !slow.contains(net)) {
            let pads = board.pads_of(net);
            let Some((first, others)) = pads.split_first() else {
                continue;
            };
            let mut own: Vec<Found> = Vec::new();
            for other in others {
                match crossings(cx, board, net, [*first, *other], &limits) {
                    Ok(more) => own.extend(more),
                    Err(unfilled) => {
                        cx.note(format!(
                            "LAY-26 leaves out the net {}: {unfilled}",
                            cx.board().net(net).name
                        ));
                        break;
                    }
                }
            }
            if own.is_empty() {
                continue;
            }
            let subject = fast
                .pair_of(net)
                .map_or(net, |p| p.positive.min(p.negative));
            found.entry(subject).or_default().extend(own);
        }
        found
            .values()
            .filter_map(|gaps| finding(cx, gaps))
            .collect()
    }
}

/// The finding on the gaps of a net or of a pair
fn finding(cx: &Ctx, gaps: &[Found]) -> Option<Finding> {
    let worst = gaps.iter().max_by(|a, b| {
        let key = |f: &Found| (f.kind == Crossing::Split, f.length);
        key(a)
            .partial_cmp(&key(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;
    let layout = cx.board().layout.as_ref()?;
    let u = cx.units();
    let mm = |nm: f64| u.len((nm / NM_PER_MM * 10.0).round() as i64 * 100_000);
    let nets: BTreeSet<NetId> = gaps.iter().map(|g| g.net).collect();
    let names: Vec<&str> = nets
        .iter()
        .map(|n| cx.board().net(*n).name.as_str())
        .collect();
    let place = u.xy(worst.at.x, worst.at.y);
    let verb = if names.len() > 1 { "cross" } else { "crosses" };
    let what = match worst.kind {
        Crossing::Split => format!("the gap between {} and {}", worst.sides[0], worst.sides[1]),
        _ => format!("a gap of {} in {}", mm(worst.length), worst.sides[0]),
    };
    let track = layout
        .copper()
        .into_iter()
        .find(|l| l.role == worst.track)?;
    let fast = cx.fast_nets().get(worst.net)?;
    // A pour without a net goes by its zone's name, which is no net of the board
    let planes: BTreeSet<NetId> = worst
        .sides
        .iter()
        .filter_map(|name| cx.board().net_by_name(name))
        .collect();
    let source = Provenance::Board {
        file: layout.file.clone(),
    };
    Some(
        cx.finding(&META)
            .nets(nets.iter().copied())
            .related_nets(planes)
            .message(format!(
                "{} on {track} {verb} {what} on {} at {place}, with nothing near that joins the two sides",
                names.join(" and "),
                worst.plane
            ))
            .fact("fast", fast.reason(cx.board()), cx.fast_source(fast))
            .fact("gap", mm(worst.length), source)
            .fact("detour", mm(cx.param(&META, "detour") * NM_PER_MM), cx.param_source(&META, "detour"))
            .fact("bridge", mm(cx.param(&META, "bridge") * NM_PER_MM), cx.param_source(&META, "bridge"))
            .fix(
                "route the track around the gap or close the gap under it; where the two planes have to stay apart, \
                 put a capacitor between them right beside the track",
            )
            .build(),
    )
}

inventory::submit!(Registered(&Lay26));

#[cfg(test)]
mod tests {
    use crate::testing::fingerprints;

    // A long slot and a split between two supplies. The pair over the slot is one finding. The slot too short to
    // matter, the split with a capacitor beside the track and the slow net over the slot are right.
    #[test]
    fn gaps_below_fast_tracks() {
        let found = fingerprints(&super::Lay26, "lay-26_split_planes");
        let wanted = [
            "LAY-26:net /CLK_SLOT",
            "LAY-26:net /CLK_SPLIT",
            "LAY-26:net /REF_N|net /REF_P",
        ];
        assert_eq!(found, wanted);
    }
}
