//! `LAY-27` Fast signal changes its reference plane without a return via

use super::lay_28::{is_set, slow_usb};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::access::is_zero_ohm;
use erc_analysis::board::copper::Groups;
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::path::Hole;
use erc_analysis::board::planes::{NotFilled, pour_name};
use erc_analysis::board::returns::Turn;
use erc_analysis::board::{NM_PER_MM, distance};
use erc_analysis::fast::Bundle;
use erc_model::layout::{BoardData, Layer, LayerRole, PadId, Pt};
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay27;

static META: CheckMeta = CheckMeta {
    id: "LAY-27",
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
            name: "distance",
            default: 5.08,
            unit: "mm",
            doc: "how far from the signal's via the via or capacitor between the two planes may be, middle to middle",
            choices: &[],
        },
        Param {
            name: "stretch",
            default: 1.0,
            unit: "mm",
            doc: "the shortest piece of track between two vias that counts as running along a plane",
            choices: &[],
        },
    ],
};

/// Where the distance to a via comes from; it is for two planes of one net
const DISTANCE_SOURCE: &str =
    "TI SPRAAR7J, High-Speed Interface Layout Guidelines, 2.4: within 200 mil, closer is better";

/// The settings, nm
struct Limits {
    distance: f64,
    stretch: f64,
}

/// A plane on one side of a change, for the message
struct Side {
    layer: Layer,
    /// The net of its pour, or the name of the zone
    name: String,
}

/// The planes a line comes from and goes to, with their nets
type Planes = [(LayerRole, String); 2];

/// A change of planes with nothing near that carries the return current over
struct Found {
    net: NetId,
    at: Pt,
    from: Side,
    to: Side,
    /// Both planes are of one net, so a via joins them; else it takes a capacitor
    is_one_net: bool,
    /// To the nearest via or part that joins the two planes, nm; where it takes several, to the farthest of them
    nearest: Option<f64>,
}

impl Found {
    fn far(&self) -> f64 {
        self.nearest.unwrap_or(f64::INFINITY)
    }

    /// Its two planes, the same whichever way the signal goes
    fn planes(&self) -> [(LayerRole, String); 2] {
        let mut out = [&self.from, &self.to].map(|side| (side.layer.role, side.name.clone()));
        out.sort();
        out
    }
}

/// The parts that let the return current of a fast signal from one of their nets to another: capacitors, net ties and
/// 0 Ω resistors, each with how far its nearest pad is from the holes and the names of its nets
fn links<'l>(cx: &Ctx, board: &BoardCopper<'l>, places: &[Pt]) -> Vec<(f64, BTreeSet<&'l str>)> {
    let layout = board.layout();
    let mut parts: BTreeMap<PartId, (f64, BTreeSet<&'l str>)> = BTreeMap::new();
    for pad in &layout.pads {
        let (Some(part), Some(net)) = (
            layout.footprint(pad.footprint).part,
            pad.net_name.as_deref(),
        ) else {
            continue;
        };
        let off = places.iter().map(|p| distance(*p, pad.at));
        let entry = parts
            .entry(part)
            .or_insert_with(|| (f64::INFINITY, BTreeSet::new()));
        entry.0 = off.fold(entry.0, f64::min);
        entry.1.insert(net);
    }
    let is_link = |part: PartId| {
        let class = cx.classes().get(part);
        cx.fitted(part)
            && (class.is_capacitor()
                || class == PartClass::NetTie
                || is_zero_ohm(cx.view(), cx.classes(), cx.values(), part))
    };
    parts
        .into_iter()
        .filter(|(part, (_, nets))| nets.len() > 1 && is_link(*part))
        .map(|(_, link)| link)
        .collect()
}

/// How far the links are that join two nets, one after the other if need be: two capacitors to ground also join two
/// supplies. To the farthest one of the closest way, nm; `None` where nothing joins them.
fn joined_within(links: &[(f64, BTreeSet<&str>)], nets: [&str; 2]) -> Option<f64> {
    let all: BTreeSet<&str> = links.iter().flat_map(|(_, own)| own).copied().collect();
    let index: BTreeMap<&str, usize> = all.into_iter().zip(0..).collect();
    let [from, to] = [*index.get(nets[0])?, *index.get(nets[1])?];
    let mut groups = Groups::new(index.len());
    let mut by_distance: Vec<&(f64, BTreeSet<&str>)> = links.iter().collect();
    by_distance.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (off, own) in by_distance {
        let mut own = own.iter().filter_map(|net| index.get(net).copied());
        if let Some(first) = own.next() {
            own.for_each(|other| groups.join(first, other));
        }
        if groups.of(from) == groups.of(to) {
            return Some(*off);
        }
    }
    None
}

/// What is wrong at a change of planes; `None` where the return current gets over, or where that cannot be told
fn judged(
    cx: &Ctx,
    board: &BoardCopper,
    net: NetId,
    turn: &Turn,
    limits: &Limits,
) -> Option<Found> {
    let places: Vec<Pt> = turn.holes.iter().map(|(_, at)| *at).collect();
    let name = |pour: usize| board.pours[pour].zone.net_name.as_deref();
    let mut all = Vec::new();
    for (_, from) in &turn.from {
        for (_, to) in &turn.to {
            // A pour without a net, or with one the schematic does not know: nothing says what would join it
            let a = name(*from).filter(|_| board.net_of_pour(*from).is_some())?;
            let b = name(*to).filter(|_| board.net_of_pour(*to).is_some())?;
            all.push(([*from, *to], [a, b]));
        }
    }
    let links = links(cx, board, &places);
    let within = |(pours, nets): &([usize; 2], [&str; 2])| {
        if nets[0] == nets[1] {
            let net = board.net_of_pour(pours[0])?;
            board.joined_within(net, *pours, &places)
        } else {
            joined_within(&links, *nets)
        }
    };
    let ways: Vec<Option<f64>> = all.iter().map(within).collect();
    if ways.iter().flatten().any(|off| *off <= limits.distance) {
        return None;
    }
    let (_, nets) = all.first()?;
    let is_one_net = nets[0] == nets[1];
    let nearest = ways.first().copied().flatten();
    let side = |(layer, pour): &(Layer, usize)| Side {
        layer: layer.clone(),
        name: pour_name(&board.pours[*pour]).to_owned(),
    };
    Some(Found {
        net,
        at: *places.first()?,
        from: side(turn.from.first()?),
        to: side(turn.to.first()?),
        is_one_net,
        nearest,
    })
}

/// The changes of planes along the ways from the first pad of a net to the others, each once
fn changes(
    board: &BoardCopper,
    net: NetId,
    pads: &[PadId],
    limits: &Limits,
) -> Result<Vec<Turn>, NotFilled> {
    let Some((first, others)) = pads.split_first() else {
        return Ok(Vec::new());
    };
    let mut seen: BTreeSet<Vec<Hole>> = BTreeSet::new();
    let mut out = Vec::new();
    for other in others {
        let Some(path) = board.path(net, *first, *other) else {
            continue;
        };
        for turn in board.turns(&path, limits.stretch, limits.distance)? {
            if seen.insert(turn.holes.iter().map(|(hole, _)| *hole).collect()) {
                out.push(turn);
            }
        }
    }
    Ok(out)
}

impl Check for Lay27 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each fast net the ways from one of its pads to the others, and the planes beside them before and after each
    /// hole. Where none of the planes goes on, the return current has to get from one to the other: over a via or a
    /// plated hole close by that joins both when they are of one net, else over a capacitor. One finding for
    /// the lines of a bus or a pair, or for a net of its own, and each two planes they change between, the change
    /// farthest from what joins the planes first. No document at hand says how close a capacitor has to be, so those
    /// are candidates. A USB pair known to be slow is left out.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let nm = |name: &str| cx.param(&META, name) * NM_PER_MM;
        let limits = Limits {
            distance: nm("distance"),
            stretch: nm("stretch"),
        };
        let fast = cx.fast_nets();
        let slow = slow_usb(cx);
        let mut found: BTreeMap<(Bundle<'_>, Planes), Vec<Found>> = BTreeMap::new();
        for net in fast.iter().map(|f| f.net).filter(|net| !slow.contains(net)) {
            let turns = match changes(board, net, board.pads_of(net), &limits) {
                Ok(turns) => turns,
                Err(unfilled) => {
                    cx.note(format!(
                        "LAY-27 leaves out the net {}: {unfilled}",
                        cx.board().net(net).name
                    ));
                    continue;
                }
            };
            for change in turns
                .iter()
                .filter_map(|turn| judged(cx, board, net, turn, &limits))
            {
                let of = (fast.bundle_of(net), change.planes());
                found.entry(of).or_default().push(change);
            }
        }
        found
            .into_values()
            .filter_map(|changes| finding(cx, changes))
            .collect()
    }
}

/// The finding on the changes of a net, a pair or a bus between two planes
fn finding(cx: &Ctx, mut changes: Vec<Found>) -> Option<Finding> {
    changes.sort_by(|a, b| b.far().total_cmp(&a.far()));
    let worst = changes.first()?;
    let layout = cx.board().layout.as_ref()?;
    let u = cx.units();
    let mm = |nm: f64| u.len((nm / NM_PER_MM * 10.0).round() as i64 * 100_000);
    let nets: BTreeSet<NetId> = changes.iter().map(|c| c.net).collect();
    let name = |net: NetId| cx.board().net(net).name.as_str();
    let names: Vec<&str> = nets.iter().map(|n| name(*n)).collect();
    let verb = if names.len() > 1 { "change" } else { "changes" };
    let (from, to) = (&worst.from, &worst.to);
    let joint = if worst.is_one_net { "via" } else { "capacitor" };
    let place = |c: &Found| u.xy(c.at.x, c.at.y);
    let nearest = match worst.nearest {
        Some(off) => format!("at {} the nearest is {} away", place(worst), mm(off)),
        None => format!("at {}, and there is none on the board", place(worst)),
    };
    let more = match changes.len() - 1 {
        0 => String::new(),
        1 => "; the same at 1 more via".to_owned(),
        n => format!("; the same at {n} more vias"),
    };
    let fast = cx.fast_nets().get(worst.net)?;
    let planes: BTreeSet<NetId> = [from, to]
        .iter()
        .filter_map(|side| cx.board().net_by_name(&side.name))
        .collect();
    let board = Provenance::Board {
        file: layout.file.clone(),
    };
    let places: Vec<String> = changes
        .iter()
        .map(|c| {
            let off = c.nearest.map_or("none".to_owned(), mm);
            format!("{} ({}, {off})", place(c), name(c.net))
        })
        .collect();
    let fix = if worst.is_one_net {
        format!(
            "put a via of {} right beside the signal's via, or keep the track at one plane",
            from.name
        )
    } else {
        format!(
            "put a capacitor between {} and {} right beside the signal's via, or keep the track at one plane",
            from.name, to.name
        )
    };
    let source = if worst.is_one_net && !is_set(cx, &META, "distance") {
        Provenance::Datasheet {
            doc: DISTANCE_SOURCE.into(),
        }
    } else {
        cx.param_source(&META, "distance")
    };
    let limit = mm(cx.param(&META, "distance") * NM_PER_MM);
    let pair = worst
        .planes()
        .map(|(layer, net)| format!("{layer:?} {net}"));
    let out = cx
        .finding(&META)
        .nets(nets.iter().copied())
        .related_nets(planes)
        .key(pair.join(" "))
        .message(format!(
            "{} {verb} from the plane {} on {} to {} on {}, with no {joint} between the two planes within {limit}: \
             {nearest}{more}",
            and_list(&names),
            from.name,
            from.layer,
            to.name,
            to.layer,
        ))
        .fact("fast", fast.reason(cx.board()), cx.fast_source(fast))
        .fact(format!("changes, with the nearest {joint}"), places.join(", "), board)
        .fact("distance", limit, source)
        .fix(fix);
    Some(
        if worst.is_one_net {
            out
        } else {
            out.candidate()
        }
        .build(),
    )
}

inventory::submit!(Registered(&Lay27));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    const SHEET: &str = "lay-27_return_vias";

    // From ground to ground and from ground to 3.3 V with nothing near, the same for a pair. Right: a ground via or a
    // capacitor beside the signal's via, a hop of 0.8 mm to the other side and back, and a slow net.
    #[test]
    fn changes_of_planes() {
        let found = fingerprints(&Lay27, SHEET);
        let wanted = [
            "LAY-27:net /CLK_GROUNDS",
            "LAY-27:net /CLK_SUPPLY",
            "LAY-27:net /REF_N|net /REF_P",
        ];
        assert_eq!(found, wanted);
    }

    #[test]
    fn what_would_join_the_planes() {
        let report = report_with(&Lay27, SHEET, &with_project(SHEET));
        let message = |net: &str| {
            let of = |f: &&Finding| f.fingerprint_names().ends_with(net);
            report.findings.iter().find(of).unwrap().message.clone()
        };
        let supply = |f: &&Finding| f.fingerprint_names().ends_with("/CLK_SUPPLY");
        let grounds = message("/CLK_GROUNDS");
        assert!(grounds.contains("no via between"), "{grounds}");
        // No document says how close a capacitor has to be
        assert!(!report.findings.iter().any(|f| supply(&f)));
        let supply = &report.candidates.iter().find(supply).unwrap().message;
        assert!(supply.contains("no capacitor between"), "{supply}");
    }

    // Five lines of a bus go from ground to 3.3 V on the other side with no capacitor near, and come back beside two
    #[test]
    fn a_bus_is_one_finding() {
        const BUS: &str = "lay-27_quad_spi";
        let report = report_with(&Lay27, BUS, &with_project(BUS));
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        let [bus] = &report.candidates[..] else {
            panic!("{:?}", report.candidates)
        };
        assert_eq!(
            bus.fingerprint_names(),
            "LAY-27:net /QSPI_IO0|net /QSPI_IO1|net /QSPI_IO2|net /QSPI_IO3|net /QSPI_SCK"
        );
        assert!(bus.message.contains("at 4 more vias"), "{}", bus.message);
    }

    // The ground via and the capacitor of the right cases are 1.5 mm and more from the signal's vias
    #[test]
    fn by_distance() {
        let mut opts = with_project(SHEET);
        opts.config.set_text("LAY-27.distance", "1").unwrap();
        let found = fingerprints_with(&Lay27, SHEET, &opts);
        for net in ["/CLK_STITCHED", "/CLK_CAPACITOR"] {
            let wanted = format!("LAY-27:net {net}");
            assert!(found.contains(&wanted), "{found:?}");
        }
    }

    #[test]
    fn nets_joined_by_parts() {
        let link = |off: f64, nets: [&'static str; 2]| (off, BTreeSet::from(nets));
        let links = [link(1.0, ["3V3", "GND"]), link(2.0, ["GND", "1V8"])];
        assert_eq!(joined_within(&links, ["GND", "3V3"]), Some(1.0));
        // Over ground, as far as the second capacitor
        assert_eq!(joined_within(&links, ["3V3", "1V8"]), Some(2.0));
        assert_eq!(joined_within(&links, ["3V3", "5V"]), None);
    }
}
