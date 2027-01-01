//! `LAY-42` Clock beside a line that leaves the board

use super::NM_PER_MM;
use crate::conn::conn_1::external;
use crate::conn::protect::net_names;
use crate::conn::{connectors, contacts};
use crate::meta::*;
use crate::text::first_of;
use crate::{Ctx, Finding};
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::conduction::Element;
use erc_analysis::fast::{FastNet, Link, Role};
use erc_model::layout::{BoardData, LayerRole, Pt};
use erc_model::{NetId, PartId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay42;

static META: CheckMeta = CheckMeta {
    id: "LAY-42",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::Layout,
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "gap",
            default: 0.5,
            unit: "mm",
            doc: "the distance between the two tracks up to which they are listed",
            choices: &[],
        },
        Param {
            name: "length",
            default: 10.0,
            unit: "mm",
            doc: "the shortest way side by side that counts",
            choices: &[],
        },
    ],
};

/// What a pair of a fast link keeps from a clock or another periodic signal, nm: 50 mil (TI SPRAAR7J, 3.1)
const PAIR_TO_CLOCK_NM: f64 = 1_270_000.0;
const PAIR_SOURCE: &str = "TI SPRAAR7J, 3.1";

/// A resistor in series below this still passes the fast signal to the connector, Ω
const SERIES_OHMS_MAX: f64 = 1_000.0;

/// The most zones a note names
const NAMES_MAX: usize = 6;

/// A fast net that runs along a line to a connector
struct Beside {
    fast: NetId,
    line: NetId,
    /// Side by side, over all layers, nm
    length: f64,
    /// Where they are closest: edge to edge, nm, the place, and the layers of the line and of the fast net
    gap: f64,
    at: Pt,
    layers: [LayerRole; 2],
    /// Closer than the source of a fast pair allows
    is_ruled: bool,
}

/// The nets that go to the contacts of a connector with no filter between: on behind a fuse or a link, not behind a
/// bead, an inductor or a resistor. No ground and no rail that is made on this board.
fn lines_out(cx: &Ctx, connector: PartId) -> BTreeSet<NetId> {
    let is_line = |net: NetId| !cx.power().is_ground(net) && cx.power_tree().made_by(net).is_none();
    let passes = |element: Element| match element {
        Element::Resistor(Some(ohms)) => ohms <= 0.0,
        Element::Short | Element::Fuse => true,
        _ => false,
    };
    let contacts = contacts(cx, connector).into_iter().map(|(_, net)| net);
    joined(
        cx,
        contacts.filter(|net| is_line(*net)).collect(),
        |element, far| passes(element) && is_line(far),
    )
}

/// The nets that a fast signal on a contact of the connector comes from: over a resistor, a capacitor or a link in
/// series too. Such a net belongs to the lines of the connector and is no stranger beside them.
fn lines_in(cx: &Ctx, connector: PartId) -> BTreeSet<NetId> {
    let is_signal = |net: NetId| !cx.power().is_power_net(net);
    let contacts = contacts(cx, connector).into_iter().map(|(_, net)| net);
    joined(
        cx,
        contacts.filter(|net| is_signal(*net)).collect(),
        |element, far| {
            let passes = match element {
                Element::Resistor(Some(ohms)) => ohms < SERIES_OHMS_MAX,
                Element::Capacitor(_)
                | Element::Inductor
                | Element::Ferrite
                | Element::Short
                | Element::Fuse => true,
                _ => false,
            };
            passes && is_signal(far)
        },
    )
}

/// The nets that parts in series join to the first ones, where `goes` lets the way on over an element to its far net
fn joined(
    cx: &Ctx,
    first: BTreeSet<NetId>,
    goes: impl Fn(Element, NetId) -> bool,
) -> BTreeSet<NetId> {
    let mut open: Vec<NetId> = first.iter().copied().collect();
    let mut out = first;
    while let Some(net) = open.pop() {
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            if goes(edge.element, far) && out.insert(far) {
                open.push(far);
            }
        }
    }
    out
}

/// Whether a line is one of a pair whose link keeps a distance from clocks by its source
fn is_ruled_pair(cx: &Ctx, line: NetId) -> bool {
    cx.fast_nets().pair_of(line).is_some_and(|pair| {
        matches!(
            pair.link,
            Link::Usb2
                | Link::Usb3
                | Link::Pcie
                | Link::Sata
                | Link::Hdmi
                | Link::Sgmii
                | Link::Mipi
        )
    })
}

/// The stretches of the fast nets along one line, those of one fast net added up
fn beside(
    board: &BoardCopper,
    by_name: &BTreeMap<&str, &FastNet>,
    line: NetId,
    near: f64,
) -> BTreeMap<NetId, Beside> {
    let same = board
        .along(line, near)
        .into_iter()
        .map(|a| (a.net, a.length, a.gap, a.at, [a.layer, a.layer]));
    let over = board
        .stacked(line, near)
        .into_iter()
        .map(|s| (s.net, s.length, s.gap, s.at, s.layers));
    let mut out: BTreeMap<NetId, Beside> = BTreeMap::new();
    for (name, length, gap, at, layers) in same.chain(over) {
        let Some(fast) = by_name.get(name) else {
            continue;
        };
        let entry = out.entry(fast.net).or_insert(Beside {
            fast: fast.net,
            line,
            length: 0.0,
            gap,
            at,
            layers,
            is_ruled: false,
        });
        entry.length += length;
        if gap < entry.gap {
            (entry.gap, entry.at, entry.layers) = (gap, at, layers);
        }
    }
    out
}

/// The clocks closer to a line of a fast pair than its source allows, on the same layer
fn too_close(board: &BoardCopper, by_name: &BTreeMap<&str, &FastNet>, line: NetId) -> Vec<Beside> {
    board
        .along(line, PAIR_TO_CLOCK_NM)
        .into_iter()
        .filter_map(|a| {
            let fast = by_name.get(a.net).filter(|f| f.role == Role::Clock)?;
            Some(Beside {
                fast: fast.net,
                line,
                length: a.length,
                gap: a.gap,
                at: a.at,
                layers: [a.layer, a.layer],
                is_ruled: true,
            })
        })
        .collect()
}

impl Check for Lay42 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each connector that a cable or a plug goes into, the fast nets along its lines up to their first filter.
    /// A clock closer to a fast pair than the pair's source allows is a suggestion, every other fast net within
    /// `gap` is a candidate. The two lines of a pair are one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let fast_nets = cx.fast_nets();
        let by_name: BTreeMap<&str, &FastNet> = fast_nets
            .iter()
            .filter_map(|fast| Some((board.net_name(fast.net)?, fast)))
            .collect();
        if by_name.is_empty() {
            return Vec::new();
        }
        let near = cx.param(&META, "gap") * NM_PER_MM;
        let shortest = cx.param(&META, "length") * NM_PER_MM;
        let mut found: BTreeMap<(PartId, NetId), Vec<Beside>> = BTreeMap::new();
        let mut looked = false;
        for connector in connectors(cx) {
            if !external(cx, connector) {
                continue;
            }
            let own = lines_in(cx, connector);
            for line in lines_out(cx, connector) {
                looked = true;
                let mut all: Vec<Beside> =
                    beside(board, &by_name, line, near).into_values().collect();
                if is_ruled_pair(cx, line) {
                    all.extend(too_close(board, &by_name, line));
                }
                for one in all {
                    if own.contains(&one.fast) || one.length < shortest {
                        continue;
                    }
                    let first = fast_nets
                        .pair_of(one.fast)
                        .map_or(one.fast, |pair| pair.positive);
                    found.entry((connector, first)).or_default().push(one);
                }
            }
        }
        if looked && !has_heights(board) {
            cx.note(
                "LAY-42 looks at tracks on the same layer alone: the board file states no distance between the layers"
                    .to_owned(),
            );
        }
        if looked && !board.gaps.is_empty() {
            let zones: BTreeSet<&str> = board.gaps.iter().map(|(_, name)| *name).collect();
            let zones: Vec<&str> = zones.into_iter().collect();
            cx.note(format!(
                "LAY-42 takes the zones without a current fill as copper between the layers: {}",
                first_of(&zones, NAMES_MAX)
            ));
        }
        found
            .iter()
            .filter_map(|((connector, _), all)| finding(cx, *connector, all))
            .collect()
    }
}

/// Whether the stackup states the distance between all neighbouring copper layers
fn has_heights(board: &BoardCopper) -> bool {
    let mut pairs = board.layers.windows(2);
    pairs.all(|pair| board.height(pair[0].role, pair[1].role).is_some())
}

/// The finding for one fast net or pair beside the lines of one connector
fn finding(cx: &Ctx, connector: PartId, all: &[Beside]) -> Option<Finding> {
    let b = cx.board();
    let layout = b.layout.as_ref()?;
    let u = cx.units();
    let mm = |nm: f64| u.len((nm / NM_PER_MM * 100.0).round() as i64 * 10_000);
    let is_ruled = all.iter().any(|one| one.is_ruled);
    let kept: Vec<&Beside> = all.iter().filter(|one| one.is_ruled == is_ruled).collect();
    let worst = kept.iter().min_by(|x, y| x.gap.total_cmp(&y.gap))?;
    let fast: BTreeSet<NetId> = kept.iter().map(|one| one.fast).collect();
    let lines: BTreeSet<NetId> = kept.iter().map(|one| one.line).collect();
    let layer = |role: LayerRole| {
        let mut layers = layout.copper().into_iter();
        layers
            .find(|l| l.role == role)
            .map_or_else(String::new, |l| l.name.to_string())
    };
    let [line_on, fast_on] = worst.layers.map(layer);
    let on = if line_on == fast_on {
        format!("on {line_on}")
    } else {
        format!("on {fast_on}, over or under it on {line_on}")
    };
    let verb = if fast.len() == 1 { "runs" } else { "run" };
    let message = format!(
        "{} {verb} {} beside {} {on}, {} away at {}: the line leaves the board at {} with no filter after that",
        net_names(cx, &fast),
        mm(worst.length),
        net_names(cx, &lines),
        mm(worst.gap),
        u.xy(worst.at.x, worst.at.y),
        b.part(connector).designator,
    );
    let from_board = Provenance::Board {
        file: layout.file.clone(),
    };
    let mut out = cx
        .finding(&META)
        .nets(fast.iter().copied())
        .part(connector)
        .related_nets(lines.iter().copied())
        .message(message);
    if let Some(net) = cx.fast_nets().get(worst.fast) {
        out = out.fact("fast", net.reason(b), cx.fast_source(net));
    }
    out = out
        .fact("side by side", mm(worst.length), from_board.clone())
        .fact("distance", mm(worst.gap), from_board);
    out = if is_ruled {
        let rule = Provenance::Datasheet {
            doc: PAIR_SOURCE.to_owned(),
        };
        out.fact("distance from a clock", mm(PAIR_TO_CLOCK_NM), rule)
    } else {
        let limit = cx.param(&META, "gap") * NM_PER_MM;
        out.fact("gap", mm(limit), cx.param_source(&META, "gap"))
            .candidate()
    };
    let limit = cx.param(&META, "length") * NM_PER_MM;
    Some(
        out.fact("length", mm(limit), cx.param_source(&META, "length"))
            .fix(
                "route the fast net farther from the line, put a ground track with vias between them, or move one of \
                 them behind a plane",
            )
            .build(),
    )
}

inventory::submit!(Registered(&Lay42));

#[cfg(test)]
mod tests {
    use crate::testing::fingerprints;

    // A clock beside the 24 V input between its fuse and its bead, and one under a line of J5 with no plane between,
    // are candidates; a clock 0.8 mm from the USB pair is wrong. Right: a clock behind the bead of J3, one 2 mm from
    // the line of J4, and one under that line with two planes between.
    #[test]
    fn clocks_beside_the_lines_of_a_connector() {
        let found = fingerprints(&super::Lay42, "lay-42_clock_beside_cable");
        let wanted = [
            "LAY-42:net /CLK_IN|part J1",
            "LAY-42:net /CLK_UNDER|part J5",
            "LAY-42:net /CLK_USB|part J2",
        ];
        assert_eq!(found, wanted);
    }
}
