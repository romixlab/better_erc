//! `LAY-41` Fast track along the edge of its plane

use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::board::NM_PER_MM;
use erc_analysis::board::edge::{AtEdge, Look};
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::planes::{NotFilled, pour_name};
use erc_analysis::fast::Bundle;
use erc_model::layout::{BoardData, LayerRole};
use erc_model::{NetId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay41;

static META: CheckMeta = CheckMeta {
    id: "LAY-41",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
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
            default: 2.286,
            unit: "mm",
            doc: "how far the middle of a fast track has to stay from the edge of its plane",
            choices: &[],
        },
        Param {
            name: "length",
            default: 10.0,
            unit: "mm",
            doc: "how much of a net may run closer to the edge than that",
            choices: &[],
        },
        Param {
            name: "opening",
            default: 5.0,
            unit: "mm",
            doc: "how far the plane has to stay away beside the track: a smaller opening is no edge",
            choices: &[],
        },
    ],
};

/// The pieces of a net's tracks beside the edge of their plane
struct Found {
    net: NetId,
    pieces: Vec<(LayerRole, AtEdge)>,
}

impl Found {
    /// nm
    fn length(&self) -> f64 {
        self.pieces.iter().map(|(_, p)| p.length).sum()
    }

    /// The plane at whose edge the most of it runs: layer, and net or name
    fn plane<'l>(&self, board: &BoardCopper<'l>) -> Option<(LayerRole, &'l str)> {
        let mut lengths: BTreeMap<(LayerRole, &'l str), f64> = BTreeMap::new();
        for (_, piece) in &self.pieces {
            *lengths.entry(plane_of(board, piece)).or_default() += piece.length;
        }
        let longest = lengths.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
        longest.map(|(plane, _)| plane)
    }

    /// The piece closest to the edge of a plane, with the layer of the track
    fn closest(
        &self,
        board: &BoardCopper,
        plane: (LayerRole, &str),
    ) -> Option<&(LayerRole, AtEdge)> {
        let at = self
            .pieces
            .iter()
            .filter(|(_, p)| plane_of(board, p) == plane);
        at.min_by(|a, b| a.1.off.total_cmp(&b.1.off))
    }
}

fn plane_of<'l>(board: &BoardCopper<'l>, piece: &AtEdge) -> (LayerRole, &'l str) {
    (piece.plane.role, pour_name(&board.pours[piece.pour]))
}

/// The pieces along the ways from the first pad of a net to the others, each once
fn pieces(
    board: &BoardCopper,
    net: NetId,
    look: &Look,
) -> Result<Vec<(LayerRole, AtEdge)>, NotFilled> {
    let Some((first, others)) = board.pads_of(net).split_first() else {
        return Ok(Vec::new());
    };
    let mut seen: BTreeSet<(LayerRole, i64, i64)> = BTreeSet::new();
    let mut out = Vec::new();
    for other in others {
        let Some(path) = board.path(net, *first, *other) else {
            continue;
        };
        for beside in board.planes(&path)? {
            let layer = beside.stretch.layer;
            for piece in board.along_edge(&beside, look) {
                // The ways to two pads share their first part
                if seen.insert((layer, piece.at.x, piece.at.y)) {
                    out.push((layer, piece));
                }
            }
        }
    }
    Ok(out)
}

impl Check for Lay41 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each fast net the ways from one of its pads to the others, and the plane beside them. The pieces that have
    /// the edge of that plane closer beside them than `distance` are added up. A net counts when they are longer
    /// than `length` together. One finding for the lines of a bus or a pair at the edge of one plane, or for a net of
    /// its own.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let nm = |name: &str| cx.param(&META, name) * NM_PER_MM;
        let look = Look {
            within: nm("distance"),
            opening: nm("opening"),
        };
        let allowed = nm("length");
        let fast = cx.fast_nets();
        let mut found: BTreeMap<(Bundle<'_>, (LayerRole, &str)), Vec<Found>> = BTreeMap::new();
        for net in fast.iter().map(|f| f.net) {
            let own = match pieces(board, net, &look) {
                Ok(pieces) => Found { net, pieces },
                Err(unfilled) => {
                    cx.note(format!(
                        "LAY-41 leaves out the net {}: {unfilled}",
                        cx.board().net(net).name
                    ));
                    continue;
                }
            };
            if own.length() > allowed
                && let Some(plane) = own.plane(board)
            {
                let of = (fast.bundle_of(net), plane);
                found.entry(of).or_default().push(own);
            }
        }
        found
            .into_iter()
            .filter_map(|((_, plane), lines)| finding(cx, board, plane, lines))
            .collect()
    }
}

/// The finding on a net or on the lines of a pair or a bus at the edge of a plane
fn finding(
    cx: &Ctx,
    board: &BoardCopper,
    plane: (LayerRole, &str),
    mut lines: Vec<Found>,
) -> Option<Finding> {
    let name = |line: &Found| cx.board().net(line.net).name.as_str();
    let names: Vec<&str> = lines.iter().map(name).collect();
    lines.sort_by(|a, b| b.length().total_cmp(&a.length()));
    let longest = lines.first()?;
    let closest_of = |line: &Found| line.closest(board, plane).cloned();
    let (role, closest) = lines
        .iter()
        .filter_map(closest_of)
        .min_by(|a, b| a.1.off.total_cmp(&b.1.off))?;
    let track = board.layers.iter().find(|l| l.role == role)?;
    let u = cx.units();
    let mm = |nm: f64| u.len((nm / NM_PER_MM * 10.0).round() as i64 * 100_000);
    let limit = |name: &str| mm(cx.param(&META, name) * NM_PER_MM);
    let (verb, most) = if names.len() > 1 {
        ("run", "up to ")
    } else {
        ("runs", "")
    };
    let fast = cx.fast_nets().get(longest.net)?;
    let source = Provenance::Board {
        file: board.layout().file.clone(),
    };
    // With several lines, which one each figure is of
    let listed = |figure: &dyn Fn(&Found) -> Option<f64>| {
        let each = lines.iter().filter_map(|l| {
            let value = mm(figure(l)?);
            Some(if lines.len() > 1 {
                format!("{} {value}", name(l))
            } else {
                value
            })
        });
        each.collect::<Vec<String>>().join(", ")
    };
    let lengths = listed(&|l| Some(l.length()));
    let offs = listed(&|l| closest_of(l).map(|(_, piece)| piece.off));
    Some(
        cx.finding(&META)
            .nets(lines.iter().map(|l| l.net))
            .related_nets(cx.board().net_by_name(plane.1))
            .message(format!(
                "{} {verb} along the edge of the plane beside the track for {most}{}, closer than {}: the closest \
                 place is on {track} at {}, {} from the edge of {} on {}",
                and_list(&names),
                mm(longest.length()),
                limit("distance"),
                u.xy(closest.at.x, closest.at.y),
                mm(closest.off),
                plane.1,
                closest.plane,
            ))
            .fact("fast", fast.reason(cx.board()), cx.fast_source(fast))
            .fact("length at the edge", lengths, source.clone())
            .fact("from the edge", offs, source)
            .fact("distance", limit("distance"), cx.param_source(&META, "distance"))
            .fact("length", limit("length"), cx.param_source(&META, "length"))
            .fact("opening", limit("opening"), cx.param_source(&META, "opening"))
            .fix(
                "move the track away from the edge, or let the plane reach farther past it, with a row of ground vias \
                 along its edge",
            )
            .build(),
    )
}

inventory::submit!(Registered(&Lay41));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    const SHEET: &str = "lay-41_plane_edge";

    // A clock along the edge of the board, one along a large opening in the plane, and a pair. Right: a clock in the
    // middle of the plane, one that runs straight at the edge, one beside a row of pins, and a slow net.
    #[test]
    fn tracks_along_an_edge() {
        let found = fingerprints(&Lay41, SHEET);
        let wanted = [
            "LAY-41:net /CLK_EDGE",
            "LAY-41:net /CLK_OPENING",
            "LAY-41:net /REF_N|net /REF_P",
        ];
        assert_eq!(found, wanted);
    }

    #[test]
    fn how_much_and_how_close() {
        let report = report_with(&Lay41, SHEET, &with_project(SHEET));
        let edge = report
            .findings
            .iter()
            .find(|f| f.fingerprint_names().ends_with("/CLK_EDGE"))
            .unwrap();
        let off = edge.facts.iter().find(|f| f.name == "from the edge");
        let off = off.unwrap().value.as_str();
        assert!(["0.9 mm", "1 mm", "1.1 mm"].contains(&off), "{off}");
    }

    // The clock and two data lines of a bus run 0.7 to 1.9 mm from the edge, the other two 5 mm and more
    #[test]
    fn a_bus_is_one_finding() {
        let found = fingerprints(&Lay41, "lay-41_quad_spi");
        let wanted = ["LAY-41:net /QSPI_IO0|net /QSPI_IO1|net /QSPI_SCK"];
        assert_eq!(found, wanted);
    }

    #[test]
    fn by_length() {
        let mut opts = with_project(SHEET);
        opts.config.set_text("LAY-41.length", "60").unwrap();
        let found = fingerprints_with(&Lay41, SHEET, &opts);
        assert!(found.is_empty(), "{found:?}");
    }
}
