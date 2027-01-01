//! `LAY-42` Clock beside a line that leaves the board

use super::NM_PER_MM;
use super::lay_28::{HIGH_SPEED, usb_rate};
use crate::conn::conn_1::external;
use crate::conn::protect::net_names;
use crate::conn::{connectors, contacts};
use crate::meta::*;
use crate::text::{and_list, first_of};
use crate::{Ctx, Finding};
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::conduction::Element;
use erc_analysis::fast::{FastNet, Link, Role};
use erc_analysis::graph::net_pins;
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

/// What a distance between two nets is held to
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rule {
    /// The setting `gap`: no source gives a limit
    Gap,
    /// The source of a fast pair, where nothing tells whether the pair runs fast enough for it
    PairOfUnknownRate,
    /// The source of a fast pair
    Pair,
}

impl Rule {
    /// What tells the findings on one fast net apart
    fn key(self) -> &'static str {
        match self {
            Rule::Gap => "",
            Rule::PairOfUnknownRate => "pair of unknown rate",
            Rule::Pair => "pair",
        }
    }
}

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
}

/// A stretch side by side: the name of the other net, the length and the gap in nm, the place, the two layers
type Stretch<'l> = (&'l str, f64, f64, Pt, [LayerRole; 2]);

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

/// What a line keeps from a clock by a source: a line of a pair whose link the source is for. A USB 2.0 pair counts at
/// 480 Mbit/s alone.
fn pair_rule(cx: &Ctx, line: NetId) -> Option<Rule> {
    let pair = cx.fast_nets().pair_of(line)?;
    match pair.link {
        Link::Usb2 => {
            let b = cx.board();
            let nets = BTreeSet::from([pair.positive, pair.negative]);
            let parts = |net: NetId| -> BTreeSet<PartId> {
                net_pins(b, net).map(|pin| b.pin(pin).part).collect()
            };
            let on_both = &parts(pair.positive) & &parts(pair.negative);
            let chips: Vec<PartId> = on_both
                .into_iter()
                .filter(|part| cx.classes().get(*part).is_ic() && cx.fitted(*part))
                .collect();
            match usb_rate(cx, &nets, &chips) {
                Some(rate) => (rate >= HIGH_SPEED).then_some(Rule::Pair),
                None => Some(Rule::PairOfUnknownRate),
            }
        }
        Link::Usb3 | Link::Pcie | Link::Sata | Link::Hdmi | Link::Sgmii | Link::Mipi => {
            Some(Rule::Pair)
        }
        _ => None,
    }
}

/// The stretches along one line, those of one fast net added up
fn added_up<'l>(
    by_name: &BTreeMap<&str, &FastNet>,
    line: NetId,
    stretches: impl Iterator<Item = Stretch<'l>>,
) -> BTreeMap<NetId, Beside> {
    let mut out: BTreeMap<NetId, Beside> = BTreeMap::new();
    for (name, length, gap, at, layers) in stretches {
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
        });
        entry.length += length;
        if gap < entry.gap {
            (entry.gap, entry.at, entry.layers) = (gap, at, layers);
        }
    }
    out
}

/// The stretches of other nets along a line on its own layers
fn on_layer<'l>(
    board: &BoardCopper<'l>,
    line: NetId,
    near: f64,
) -> impl Iterator<Item = Stretch<'l>> {
    let along = board.along(line, near).into_iter();
    along.map(|a| (a.net, a.length, a.gap, a.at, [a.layer, a.layer]))
}

/// The fast nets beside a line for at least `shortest` nm, each with the rule it breaks: a clock within the distance
/// of the line's pair, else any within `near`
fn beside(
    cx: &Ctx,
    board: &BoardCopper,
    by_name: &BTreeMap<&str, &FastNet>,
    line: NetId,
    [near, shortest]: [f64; 2],
) -> Vec<(Rule, Beside)> {
    let is_long = |one: &Beside| one.length >= shortest;
    let is_clock = |net: NetId| {
        let fast = cx.fast_nets().get(net);
        fast.is_some_and(|fast| fast.role == Role::Clock)
    };
    let mut out: Vec<(Rule, Beside)> = Vec::new();
    if let Some(rule) = pair_rule(cx, line) {
        let close = added_up(by_name, line, on_layer(board, line, PAIR_TO_CLOCK_NM));
        let clocks = close.into_values().filter(|one| is_clock(one.fast));
        out.extend(clocks.filter(is_long).map(|one| (rule, one)));
    }
    let ruled: BTreeSet<NetId> = out.iter().map(|(_, one)| one.fast).collect();
    let over = board
        .stacked(line, near)
        .into_iter()
        .map(|s| (s.net, s.length, s.gap, s.at, s.layers));
    let all = added_up(by_name, line, on_layer(board, line, near).chain(over));
    let others = all
        .into_values()
        .filter(|one| is_long(one) && !ruled.contains(&one.fast));
    out.extend(others.map(|one| (Rule::Gap, one)));
    out
}

impl Check for Lay42 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// For each connector that a cable or a plug goes into, the fast nets along its lines up to their first filter.
    /// A clock closer to a fast pair than the pair's source allows is a suggestion, or a candidate where the rate of
    /// the pair is not known. Every other fast net within `gap` is a candidate. The two lines of a pair are one
    /// finding, and so is a line that goes to several connectors.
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
        // By line: the connectors it leaves the board at
        let mut lines: BTreeMap<NetId, BTreeSet<PartId>> = BTreeMap::new();
        let mut own: BTreeMap<PartId, BTreeSet<NetId>> = BTreeMap::new();
        for connector in connectors(cx) {
            if !external(cx, connector) {
                continue;
            }
            own.insert(connector, lines_in(cx, connector));
            for line in lines_out(cx, connector) {
                lines.entry(line).or_default().insert(connector);
            }
        }
        let looked = !lines.is_empty();
        let mut found: BTreeMap<(BTreeSet<PartId>, NetId, Rule), Vec<Beside>> = BTreeMap::new();
        for (line, connectors) in &lines {
            for (rule, one) in beside(cx, board, &by_name, *line, [near, shortest]) {
                let strange: BTreeSet<PartId> = connectors
                    .iter()
                    .copied()
                    .filter(|connector| !own[connector].contains(&one.fast))
                    .collect();
                if strange.is_empty() {
                    continue;
                }
                let first = fast_nets
                    .pair_of(one.fast)
                    .map_or(one.fast, |pair| pair.positive);
                found.entry((strange, first, rule)).or_default().push(one);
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
            .filter_map(|((connectors, _, rule), all)| finding(cx, connectors, *rule, all))
            .collect()
    }
}

/// Whether the stackup states the distance between all neighbouring copper layers
fn has_heights(board: &BoardCopper) -> bool {
    let mut pairs = board.layers.windows(2);
    pairs.all(|pair| board.height(pair[0].role, pair[1].role).is_some())
}

/// The finding for one fast net or pair beside the lines of one connector, or beside a line of several
fn finding(cx: &Ctx, connectors: &BTreeSet<PartId>, rule: Rule, all: &[Beside]) -> Option<Finding> {
    let b = cx.board();
    let layout = b.layout.as_ref()?;
    let u = cx.units();
    let mm = |nm: f64| u.len((nm / NM_PER_MM * 100.0).round() as i64 * 10_000);
    let worst = all.iter().min_by(|x, y| x.gap.total_cmp(&y.gap))?;
    let fast: BTreeSet<NetId> = all.iter().map(|one| one.fast).collect();
    let lines: BTreeSet<NetId> = all.iter().map(|one| one.line).collect();
    let names: Vec<&str> = connectors
        .iter()
        .map(|part| b.part(*part).designator.as_str())
        .collect();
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
        "{} {verb} {} beside {} {on}, {} away at {}: the line leaves the board at {} \
         with no bead, inductor or resistor in series after that",
        net_names(cx, &fast),
        mm(worst.length),
        net_names(cx, &lines),
        mm(worst.gap),
        u.xy(worst.at.x, worst.at.y),
        and_list(&names),
    );
    let from_board = Provenance::Board {
        file: layout.file.clone(),
    };
    let mut out = cx
        .finding(&META)
        .nets(fast.iter().copied())
        .parts(connectors.iter().copied())
        .key(rule.key())
        .related_nets(lines.iter().copied())
        .message(message);
    if let Some(net) = cx.fast_nets().get(worst.fast) {
        out = out.fact("fast", net.reason(b), cx.fast_source(net));
    }
    out = out
        .fact("side by side", mm(worst.length), from_board.clone())
        .fact("distance", mm(worst.gap), from_board);
    out = if rule == Rule::Gap {
        let limit = cx.param(&META, "gap") * NM_PER_MM;
        out.fact("gap", mm(limit), cx.param_source(&META, "gap"))
    } else {
        let source = Provenance::Datasheet {
            doc: PAIR_SOURCE.to_owned(),
        };
        out.fact("distance from a clock", mm(PAIR_TO_CLOCK_NM), source)
    };
    if rule == Rule::PairOfUnknownRate {
        out = out.fact(
            "rate",
            "not known, and the distance is the one for high speed",
            Provenance::Derived {
                rule: "no speed in the project file, no usb_rate in the part data, no name for full speed".into(),
            },
        );
    }
    if rule != Rule::Pair {
        out = out.candidate();
    }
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
    use crate::RunOptions;
    use crate::project_file::ProjectFile;
    use crate::testing::{fingerprints, report_with, with_project};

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

    const LINES: &str = "lay-42_lines_and_pairs";

    /// The findings and the candidates
    fn found(opts: &RunOptions) -> [Vec<String>; 2] {
        let report = report_with(&super::Lay42, LINES, opts);
        [&report.findings, &report.candidates].map(|all| {
            let names = all.iter().map(|f| f.fingerprint_names().to_owned());
            let mut names: Vec<String> = names.collect();
            names.sort();
            names
        })
    }

    // VIN goes to J1 and J2: CLK_IN beside it is one finding. CLK_USB runs 1 mm from the pair of J3 and 0.2 mm beside
    // its VBUS: two findings. CLK_STEP is 1 mm from the pair for 7 mm on one layer and 7 mm on another.
    #[test]
    fn every_line_beside_a_clock() {
        let [wrong, listed] = found(&with_project(LINES));
        let wanted = [
            "LAY-42:net /CLK_STEP|part J3",
            "LAY-42:net /CLK_USB|part J3",
        ];
        assert_eq!(wrong, wanted);
        let wanted = [
            "LAY-42:net /CLK_IN|part J1|part J2",
            "LAY-42:net /CLK_USB|part J3",
        ];
        assert_eq!(listed, wanted);
    }

    // The distance of the source is for 480 Mbit/s: candidates where the rate is not known, nothing at 12 Mbit/s
    #[test]
    fn a_usb_pair_by_its_rate() {
        let [wrong, listed] = found(&RunOptions::default());
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(listed.len(), 4, "{listed:?}");
        let mut opts = RunOptions::default();
        let slow = "[nets.\"/USB_DP\"]\nspeed = \"12 Mbit/s\"\n";
        let slow = ProjectFile::parse("berc.toml", slow).unwrap();
        opts.config.overlay(&slow.config);
        let [wrong, listed] = found(&opts);
        assert!(wrong.is_empty(), "{wrong:?}");
        let wanted = [
            "LAY-42:net /CLK_IN|part J1|part J2",
            "LAY-42:net /CLK_USB|part J3",
        ];
        assert_eq!(listed, wanted);
    }
}
