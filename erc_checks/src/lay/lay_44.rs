//! `LAY-44` Long fast line without termination

use super::lay_43::{driver, leaves_board, receivers, rise, shown, shown_time, way};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::access::is_zero_ohm;
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::fast::{FastNet, Link, Role};
use erc_model::layout::BoardData;
use erc_model::{NetId, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay44;

static META: CheckMeta = CheckMeta {
    id: "LAY-44",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Values,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Nets),
        Need::Board(BoardData::Copper),
    ],
    overlaps: &[],
    params: &[Param {
        name: "rise_time",
        default: 1.0,
        unit: "ns",
        doc: "how long an edge takes at a driver whose part data and net state nothing; a line that only this makes \
              too long is a candidate",
        choices: &[],
    }],
};

/// The largest resistor that can terminate a line, Ω: one half of a divider between two supplies
const TERMINATION_OHMS_MAX: f64 = 330.0;

/// How many chips a net may have for the ways between all of them to be looked at
const CHIPS_MAX: usize = 16;

/// Why a line is too long
enum Limit {
    /// The edge is over before its echo is back
    Edge {
        ps: f64,
        stated: bool,
        source: Provenance,
    },
    /// The interface's layout guide asks for a termination or a shorter track
    Interface(&'static str),
}

/// A line longer than its limit
struct Long {
    net: NetId,
    /// The ends of its longest way
    ends: [PinId; 2],
    /// The parts at its ends, which tell a bus from other lines
    chips: BTreeSet<PartId>,
    /// nm
    length: f64,
    limit: f64,
    why: Limit,
    /// 0 Ω resistors on it, where a termination fits
    links: Vec<PartId>,
}

/// Whether something on a net can end it: a small resistor to anywhere, a ferrite or a coil in series. One whose value
/// does not read may be one.
fn is_terminated(cx: &Ctx, net: NetId) -> bool {
    cx.conduction().edges_at(net).any(|e| match e.element {
        Element::Resistor(Some(ohms)) => ohms > 0.0 && ohms <= TERMINATION_OHMS_MAX,
        Element::Resistor(None) | Element::Ferrite | Element::Inductor => true,
        _ => false,
    })
}

/// A way a signal takes, over a 0 Ω resistor too
struct Run {
    ends: [PinId; 2],
    /// nm
    length: f64,
    ps: f64,
}

impl Run {
    fn of(cx: &Ctx, board: &BoardCopper, ends: [PinId; 2]) -> Option<Run> {
        let path = way(cx, board, ends[0], ends[1])?;
        Some(Run {
            ends,
            length: path.length,
            ps: board.delay_or_typical(&path).ps,
        })
    }

    fn then(self, next: Run) -> Run {
        Run {
            ends: [self.ends[0], next.ends[1]],
            length: self.length + next.length,
            ps: self.ps + next.ps,
        }
    }
}

/// The ways from a pin of a net over each of its 0 Ω resistors to the chips behind it
fn over(cx: &Ctx, board: &BoardCopper, net: NetId, from: PinId, links: &[&Edge]) -> Vec<Run> {
    let part = cx.board().pin(from).part;
    let mut out = Vec::new();
    for link in links {
        let far = link.far(net);
        let ends = receivers(cx, far, Some(part));
        out.extend(ends.into_iter().filter_map(|to| {
            let first = Run::of(cx, board, [from, link.pin_at(net)])?;
            Some(first.then(Run::of(cx, board, [link.pin_at(far), to])?))
        }));
    }
    out
}

/// The longest way of a signal, over its 0 Ω resistors too: from the pin that drives it, or between any two of its
/// chips where none is known to drive. `None` where no copper joins them.
fn longest(
    cx: &Ctx,
    board: &BoardCopper,
    net: NetId,
    from: Option<PinId>,
    chips: &[PinId],
    links: &[&Edge],
) -> Option<Run> {
    let runs: Vec<Run> = match from {
        Some(pin) => {
            let here = chips.iter().filter_map(|to| Run::of(cx, board, [pin, *to]));
            here.chain(over(cx, board, net, pin, links)).collect()
        }
        None if chips.len() <= CHIPS_MAX => {
            let pairs = chips
                .iter()
                .enumerate()
                .flat_map(|(i, a)| chips[i + 1..].iter().map(move |b| [*a, *b]));
            let here = pairs.filter_map(|ends| Run::of(cx, board, ends));
            let beyond = chips.iter().flat_map(|a| over(cx, board, net, *a, links));
            here.chain(beyond).collect()
        }
        None => Vec::new(),
    };
    runs.into_iter()
        .max_by(|a, b| a.length.total_cmp(&b.length))
}

/// A single-ended fast net without a termination whose longest way is above its limit
fn judged(cx: &Ctx, board: &BoardCopper, fast: &FastNet) -> Option<Long> {
    let b = cx.board();
    let net = fast.net;
    // A DDR bus is terminated inside the chips, and a line to another board may be terminated there
    if fast.role == Role::Pair
        || fast.link == Link::Ddr
        || cx.fast_nets().pair_of(net).is_some()
        || leaves_board(cx, net)
        || is_terminated(cx, net)
    {
        return None;
    }
    // A 0 Ω resistor makes one line of two nets: what ends the second one ends the first
    let links: Vec<&Edge> = cx
        .conduction()
        .edges_at(net)
        .filter(|e| is_zero_ohm(cx.view(), cx.classes(), cx.values(), e.part))
        .filter(|e| !cx.power().is_power_net(e.far(net)))
        .collect();
    let goes_on = |e: &&Edge| is_terminated(cx, e.far(net)) || leaves_board(cx, e.far(net));
    if links.iter().any(goes_on) {
        return None;
    }
    let driver = driver(cx, net).map(|d| d.pin);
    // Driven from behind a resistor, the line is judged from there
    let driven = |e: &&Edge| {
        let far = e.far(net);
        cx.fast_nets().get(far).is_some() && self::driver(cx, far).is_some()
    };
    if driver.is_none() && links.iter().any(driven) {
        return None;
    }
    let part = driver.map(|pin| b.pin(pin).part);
    let chips = receivers(cx, net, part);
    let run = longest(cx, board, net, driver, &chips, &links)?;
    let nets: Vec<NetId> = [net]
        .into_iter()
        .chain(links.iter().map(|e| e.far(net)))
        .collect();
    let rise = rise(cx, &META, &nets, part);
    // There and back
    let echo = 2.0 * run.ps;
    let by_edge = (rise.stated || driver.is_some()) && echo > rise.ps;
    let by_edge = by_edge.then(|| {
        let why = Limit::Edge {
            ps: rise.ps,
            stated: rise.stated,
            source: rise.source.clone(),
        };
        (run.length * rise.ps / echo, why)
    });
    let of_interface = fast.link.limits().length;
    let of_interface = of_interface
        .filter(|l| run.length > l.value)
        .map(|l| (l.value, Limit::Interface(l.source)));
    // A stated edge tells more than the interface, and that more than an assumed edge
    let (limit, why) = match (by_edge, of_interface) {
        (Some((_, Limit::Edge { stated: false, .. })), Some(interface)) => interface,
        (Some(edge), _) => edge,
        (None, interface) => interface?,
    };
    Some(Long {
        net,
        ends: run.ends,
        chips: [b.pin(run.ends[0]).part, b.pin(run.ends[1]).part]
            .into_iter()
            .collect(),
        length: run.length,
        limit,
        why,
        links: links.iter().map(|e| e.part).collect(),
    })
}

/// The finding on the long lines between the same chips
fn finding(cx: &Ctx, lines: &[Long]) -> Option<Finding> {
    let b = cx.board();
    let layout = b.layout.as_ref()?;
    let worst = lines
        .iter()
        .max_by(|a, b| (a.length / a.limit).total_cmp(&(b.length / b.limit)))?;
    let names: Vec<&str> = lines.iter().map(|l| b.net(l.net).name.as_str()).collect();
    let many = names.len() > 1;
    let fast = cx.fast_nets().get(worst.net)?;
    let links: BTreeSet<PartId> = lines.iter().flat_map(|l| l.links.iter().copied()).collect();
    let mut f = cx
        .finding(&META)
        .nets(lines.iter().map(|l| l.net))
        .related_pins(worst.ends)
        .related_parts(links.iter().copied())
        .message(format!(
            "{} {} no termination, and the track of {} from {} to {} is {} long, more than {}",
            and_list(&names),
            if many { "have" } else { "has" },
            b.net(worst.net).name,
            b.pin_name(worst.ends[0]),
            b.pin_name(worst.ends[1]),
            shown(cx, worst.length),
            shown(cx, worst.limit),
        ))
        .fact("fast", fast.reason(b), cx.fast_source(fast))
        .fact(
            "track",
            shown(cx, worst.length),
            Provenance::Board {
                file: layout.file.clone(),
            },
        );
    let limit = shown(cx, worst.limit);
    f = match &worst.why {
        Limit::Edge { ps, stated, source } => {
            let f = f.fact("rise time", shown_time(*ps), source.clone()).fact(
                "limit",
                format!("{limit}, there and back in the rise time"),
                Provenance::Derived {
                    rule: "the delay of the track".into(),
                },
            );
            if *stated { f } else { f.candidate() }
        }
        Limit::Interface(source) => f.fact(
            "limit",
            limit,
            Provenance::Datasheet {
                doc: (*source).to_owned(),
            },
        ),
    };
    let fix = if links.is_empty() {
        "put a series resistor at the driver, choose a slower drive setting, or shorten the track"
            .to_owned()
    } else {
        format!(
            "give {} the value of a series termination if it stands at the driver, choose a slower drive setting, or \
             shorten the track",
            designators(cx, links)
        )
    };
    Some(f.fix(fix).build())
}

impl Check for Lay44 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The single-ended fast nets that stay on the board and have no resistor, ferrite or coil that can end them, where
    /// the longest way, over a 0 Ω resistor too, is above a limit: the echo comes back after the edge, for a net with a known driver or a stated
    /// edge, or the track is longer than the layout guide of the interface allows. Lines between the same chips are one
    /// finding. Where the rise time is only the setting, it is a candidate.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let mut found: BTreeMap<(BTreeSet<PartId>, bool), Vec<Long>> = BTreeMap::new();
        for line in cx.fast_nets().iter().filter_map(|f| judged(cx, board, f)) {
            let assumed = matches!(line.why, Limit::Edge { stated: false, .. });
            found
                .entry((line.chips.clone(), assumed))
                .or_default()
                .push(line);
        }
        found
            .values()
            .filter_map(|lines| finding(cx, lines))
            .collect()
    }
}

inventory::submit!(Registered(&Lay44));

#[cfg(test)]
mod tests {
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SCHEMATIC: &str = "lay-44_long_lines";

    // /CLK_LONG with the rise time of the part data, /CLK_GUESSED with that of the setting, /CLK_LINK over a 0 Ω
    // resistor, /CLK_STATED, which the project gives an edge of 0.5 ns, and /SIG_A, whose two chips stand on both sides
    // of a 0 Ω resistor with no known driver. Right: a short line, one with a series
    // resistor, one with a resistor to ground at its end, and one whose edge the project states as 5 ns.
    #[test]
    fn lines_longer_than_the_edge_allows() {
        let found = fingerprints(&super::Lay44, SCHEMATIC);
        assert_eq!(
            found,
            [
                "LAY-44:net /CLK_GUESSED",
                "LAY-44:net /CLK_LINK",
                "LAY-44:net /CLK_LONG",
                "LAY-44:net /CLK_STATED",
                "LAY-44:net /SIG_A"
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_slow_edge_needs_no_termination() {
        let mut opts = with_project(SCHEMATIC);
        opts.config.set("LAY-44.rise_time", 5.0).unwrap();
        let found = fingerprints_with(&super::Lay44, SCHEMATIC, &opts);
        // What the part data and the project state stays
        assert_eq!(
            found,
            [
                "LAY-44:net /CLK_LONG",
                "LAY-44:net /CLK_STATED",
                "LAY-44:net /SIG_A"
            ],
            "{found:?}"
        );
    }
}
