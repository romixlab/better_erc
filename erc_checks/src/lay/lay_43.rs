//! `LAY-43` Series or filter part at the wrong end of its line
//!
//! It also holds what `LAY-44` and `LAY-45` share with it: the pin that certainly drives a net ([`driver`]), the way
//! between two pins ([`way`]) and how fast the edges on a net are ([`rise`]).

use super::NM_PER_MM;
use crate::clk::clk_parts::is_clock_part;
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::board::path::Path;
use erc_analysis::buses::{InterfaceKind, MemberRole};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, named_pins};
use erc_model::class::ConnectorKind;
use erc_model::layout::{BoardData, PadId};
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Provenance, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lay43;

static META: CheckMeta = CheckMeta {
    id: "LAY-43",
    category: "LAY",
    severity: Severity::Warning,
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
    params: &[
        Param {
            name: "rise_time",
            default: 1.0,
            unit: "ns",
            doc: "how long an edge takes at a driver whose part data and net state nothing",
            choices: &[],
        },
        Param {
            name: "filter_distance",
            default: 10.0,
            unit: "mm",
            doc: "the longest track between a filter and the end of the line it belongs to",
            choices: &[],
        },
    ],
};

/// The largest resistor that matches a driver to its line, Ω: no line on a board has a higher impedance
pub(super) const MATCHING_OHMS_MAX: f64 = 120.0;

/// The part of the rise time that the track between a driver and its resistor may take
const RISE_SHARE: f64 = 1.0 / 6.0;

/// The one pin that certainly drives a net
pub(super) struct Driver {
    pub pin: PinId,
    /// Why it is known to drive, for a fact
    pub why: String,
    pub source: Provenance,
}

fn derived(rule: &str) -> Provenance {
    Provenance::Derived { rule: rule.into() }
}

/// Why a pin certainly drives its net: it is the output of a clock part, an output of an Ethernet PHY to the MAC by
/// the part data, or the push-pull output of a chip without firmware. A controller's pin goes either way.
fn drives(cx: &Ctx, pin: PinId) -> Option<Driver> {
    let b = cx.board();
    let part = b.pin(pin).part;
    let found = |why: &str, source: Provenance| {
        Some(Driver {
            pin,
            why: why.to_owned(),
            source,
        })
    };
    let is_output = matches!(
        b.pin(pin).etype.get(),
        Some(EcadPinType::Output | EcadPinType::TriState)
    );
    if is_output && is_clock_part(cx, part) {
        return found("an output of a clock part", derived("the pin types"));
    }
    if let Some(entry) = cx.part_data().get(part)
        && let Some(phy) = &entry.data.ethernet_phy
    {
        let is_named =
            |name: &String| named_pins(cx.view(), part, std::slice::from_ref(name)).contains(&pin);
        if phy.series_outputs.iter().any(is_named) {
            let source = Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            };
            return found("an output of the Ethernet PHY to the MAC", source);
        }
    }
    let class = cx.classes().get(part);
    if class.is_ic() && !class.is_programmable() && cx.pins().drive(pin) == Some(Drive::PushPull) {
        let drive = cx.pins().get(pin).and_then(|p| p.drive.as_ref());
        let source = drive.map_or_else(|| derived("the pin types"), |d| d.source.clone());
        return found("a push-pull output", source);
    }
    None
}

/// Which end of an interface drives a signal, where its kind settles it: the controller the clock and MOSI of an SPI
/// bus and the clock of a QSPI memory or an SD card, the MAC the transmit lines of an Ethernet PHY and the PHY the
/// receive lines. The reference clock of RMII may come from either.
fn driving_role(kind: InterfaceKind, signal: &str) -> Option<MemberRole> {
    let starts = |words: &[&str]| words.iter().any(|w| signal.starts_with(w));
    match kind {
        InterfaceKind::Spi | InterfaceKind::Qspi | InterfaceKind::Sd => {
            matches!(signal, "SCK" | "CLK" | "MOSI").then_some(MemberRole::Controller)
        }
        InterfaceKind::Rmii if starts(&["TXD", "TX_EN", "TX_CTL", "TX_ER"]) => {
            Some(MemberRole::Controller)
        }
        InterfaceKind::Rmii if starts(&["RXD", "RX_DV", "RX_CTL", "RX_ER", "CRS_DV"]) => {
            Some(MemberRole::Transceiver)
        }
        _ => None,
    }
}

/// The pin that drives a line by the interface it is of. Nothing where the interface leaves the board, as the
/// controller may be on the other one, and nothing for Ethernet lines without both a MAC and a PHY.
fn by_interface(cx: &Ctx, net: NetId) -> Option<Driver> {
    let b = cx.board();
    for interface in &cx.interfaces().interfaces {
        let Some(line) = interface.lines.iter().find(|l| l.net == net) else {
            continue;
        };
        let Some(role) = driving_role(interface.kind, &line.signal) else {
            continue;
        };
        let members = &interface.members;
        let leaves = members
            .iter()
            .any(|m| m.role == MemberRole::Connector && !holds_card(cx.classes().get(m.part)));
        let has = |role: MemberRole| members.iter().filter(|m| m.role == role).count() == 1;
        let is_whole = interface.kind != InterfaceKind::Rmii
            || (has(MemberRole::Controller) && has(MemberRole::Transceiver));
        let is_driving = |pin: &&PinId| {
            let part = b.pin(**pin).part;
            members.iter().any(|m| m.part == part && m.role == role)
        };
        let mut pins = line.pins.iter().filter(is_driving);
        if let (false, true, Some(pin), None) = (leaves, is_whole, pins.next(), pins.next()) {
            let end = if role == MemberRole::Controller {
                "controller"
            } else {
                "PHY"
            };
            return Some(Driver {
                pin: *pin,
                why: format!(
                    "the {end} drives {} of {}",
                    line.signal,
                    interface.name.as_deref().unwrap_or(interface.kind.name())
                ),
                source: derived("the interfaces of the board (NET-28)"),
            });
        }
    }
    None
}

/// Whether a connector is the socket of a memory card, which ends a line as the card's pin does
fn holds_card(class: PartClass) -> bool {
    class
        == PartClass::Connector {
            kind: Some(ConnectorKind::Card),
        }
}

/// The pin that certainly drives a net; `None` where nothing tells or several could
pub(super) fn driver(cx: &Ctx, net: NetId) -> Option<Driver> {
    let mut found = net_pins(cx.board(), net)
        .filter(|p| cx.fitted(cx.board().pin(*p).part))
        .filter_map(|p| drives(cx, p));
    match (found.next(), found.next()) {
        (Some(one), None) => Some(one),
        (None, _) => by_interface(cx, net),
        _ => None,
    }
}

/// The pins of fitted chips and card sockets on a net, those of `driver` left out
pub(super) fn receivers(cx: &Ctx, net: NetId, driver: Option<PartId>) -> Vec<PinId> {
    let b = cx.board();
    net_pins(b, net)
        .filter(|p| {
            let part = b.pin(*p).part;
            let class = cx.classes().get(part);
            Some(part) != driver && cx.fitted(part) && (class.is_ic() || holds_card(class))
        })
        .collect()
}

/// Whether a net is on a connector, other than the socket of a memory card: the line goes on beyond the board
pub(super) fn leaves_board(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    net_pins(b, net).any(|p| {
        let class = cx.classes().get(b.pin(p).part);
        class.is_connector() && !holds_card(class)
    })
}

/// The pads of a pin on the board
pub(super) fn pads(cx: &Ctx, board: &BoardCopper, pin: PinId) -> Vec<PadId> {
    let p = cx.board().pin(pin);
    let Some(net) = p.net else {
        return Vec::new();
    };
    let layout = board.layout();
    let is_own = |id: &PadId| {
        let pad = layout.pad(*id);
        pad.number == p.number && layout.footprint(pad.footprint).part == Some(p.part)
    };
    board.pads_of(net).iter().copied().filter(is_own).collect()
}

/// The shortest way in copper between two pins of a net. `None` where no copper joins them, and where the way leads
/// through a zone whose fill the board file does not have.
pub(super) fn way(cx: &Ctx, board: &BoardCopper, from: PinId, to: PinId) -> Option<Path> {
    let net = cx.board().pin(from).net?;
    let ends = pads(cx, board, to);
    pads(cx, board, from)
        .into_iter()
        .flat_map(|a| ends.iter().map(move |b| (a, *b)))
        .filter_map(|(a, b)| board.path(net, a, b))
        .min_by(|a, b| a.length.total_cmp(&b.length))
        .filter(|path| !path.by_outline)
}

/// How long the edges on a line take
pub(super) struct Rise {
    pub ps: f64,
    /// The project or the part data states it
    pub stated: bool,
    pub source: Provenance,
}

/// How long the edges on a line of these nets take: what the project states of one of them, else the part data of the
/// driver, else the setting `rise_time` of the check
pub(super) fn rise(
    cx: &Ctx,
    meta: &'static CheckMeta,
    nets: &[NetId],
    driver: Option<PartId>,
) -> Rise {
    const PS_PER_S: f64 = 1e12;
    const PS_PER_NS: f64 = 1e3;
    for net in nets {
        if let Some(seconds) = cx.project_net(*net).and_then(|n| n.rise_time) {
            let name = &cx.board().net(*net).name;
            return Rise {
                ps: seconds * PS_PER_S,
                stated: true,
                source: cx.config().source(&format!("nets.{name}.rise_time")),
            };
        }
    }
    let entry = driver.and_then(|part| cx.part_data().get(part));
    if let Some(entry) = entry
        && let Some(figure) = entry.data.figures.get("rise_time")
        && let Some(seconds) = figure.typ.or(figure.max).or(figure.min)
    {
        return Rise {
            ps: seconds * PS_PER_S,
            stated: true,
            source: Provenance::PartDb {
                file: entry.file.clone(),
                entry: entry.entry.clone(),
            },
        };
    }
    Rise {
        ps: cx.param(meta, "rise_time") * PS_PER_NS,
        stated: false,
        source: cx.param_source(meta, "rise_time"),
    }
}

/// A length for a message, to 0.1 mm
pub(super) fn shown(cx: &Ctx, nm: f64) -> String {
    const STEP_NM: i64 = 100_000;
    cx.units()
        .len((nm / STEP_NM as f64).round() as i64 * STEP_NM)
}

/// `1.5 ns`
pub(super) fn shown_time(ps: f64) -> String {
    if ps < 1e3 {
        format!("{} ps", ps.round())
    } else {
        format!("{} ns", (ps / 10.0).round() / 100.0)
    }
}

/// A series resistor nearer to a receiver than to the driver
struct Misplaced {
    part: PartId,
    nets: [NetId; 2],
    driver: Driver,
    receiver: PinId,
    /// From the driver to the resistor, nm
    near: f64,
    /// From the resistor to the nearest receiver, nm
    far: f64,
    /// The longest track between driver and resistor, nm
    limit: f64,
    rise: Rise,
}

/// The resistor of an edge as the one that matches the driver on `near`, when it stands at the other end
fn misplaced(cx: &Ctx, board: &BoardCopper, edge: &Edge, near: NetId) -> Option<Misplaced> {
    let b = cx.board();
    let far = edge.far(near);
    let Element::Resistor(Some(ohms)) = edge.element else {
        return None;
    };
    let is_matching = ohms > 0.0 && ohms <= MATCHING_OHMS_MAX;
    if !is_matching || [near, far].iter().any(|n| cx.power().is_power_net(*n)) {
        return None;
    }
    let driver = driver(cx, near).filter(|_| self::driver(cx, far).is_none())?;
    let part = b.pin(driver.pin).part;
    let to_resistor = way(cx, board, driver.pin, edge.pin_at(near))?;
    let (receiver, to_receiver) = receivers(cx, far, Some(part))
        .into_iter()
        .filter_map(|pin| Some((pin, way(cx, board, edge.pin_at(far), pin)?.length)))
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let rise = rise(cx, &META, &[near, far], Some(part));
    let delay = board.delay_or_typical(&to_resistor).ps;
    let allowed = rise.ps * RISE_SHARE;
    (delay > allowed && to_receiver < to_resistor.length).then(|| Misplaced {
        part: edge.part,
        nets: [near, far],
        driver,
        receiver,
        near: to_resistor.length,
        far: to_receiver,
        limit: to_resistor.length * allowed / delay,
        rise,
    })
}

/// The resistors of the fast nets at the wrong end, by the part that drives them and by whether its rise time is stated
fn resistors(cx: &Ctx, board: &BoardCopper) -> BTreeMap<(PartId, bool), Vec<Misplaced>> {
    let mut seen: BTreeSet<(PinId, PinId)> = BTreeSet::new();
    let mut out: BTreeMap<(PartId, bool), Vec<Misplaced>> = BTreeMap::new();
    for fast in cx.fast_nets().iter() {
        for edge in cx.conduction().edges_at(fast.net) {
            if !seen.insert(edge.pins) {
                continue;
            }
            let found = [edge.a, edge.b]
                .into_iter()
                .find_map(|near| misplaced(cx, board, edge, near));
            if let Some(found) = found {
                let part = cx.board().pin(found.driver.pin).part;
                let key = (part, found.rise.stated);
                out.entry(key).or_default().push(found);
            }
        }
    }
    out
}

fn resistor_finding(cx: &Ctx, found: &[Misplaced]) -> Option<Finding> {
    let b = cx.board();
    let layout = b.layout.as_ref()?;
    let worst = found.iter().max_by(|a, b| a.near.total_cmp(&b.near))?;
    let parts: BTreeSet<PartId> = found.iter().map(|f| f.part).collect();
    let many = parts.len() > 1;
    let worst_of = if many {
        format!(", {} the farthest", b.part(worst.part).designator)
    } else {
        String::new()
    };
    let f = cx
        .finding(&META)
        .parts(parts.iter().copied())
        .related_nets(found.iter().flat_map(|f| f.nets))
        .related_pins(found.iter().flat_map(|f| [f.driver.pin, f.receiver]))
        .message(format!(
            "{} {} at the receiving end of {}: {} of track from {}, which drives {}, and {} from {}{worst_of}",
            designators(cx, parts.iter().copied()),
            if many { "stand" } else { "stands" },
            if many { "their lines" } else { "its line" },
            shown(cx, worst.near),
            b.pin_name(worst.driver.pin),
            b.net(worst.nets[0]).name,
            shown(cx, worst.far),
            b.pin_name(worst.receiver),
        ))
        .fact("driver", &worst.driver.why, worst.driver.source.clone())
        .fact(
            "track",
            shown(cx, worst.near),
            Provenance::Board {
                file: layout.file.clone(),
            },
        )
        .fact(
            "rise time",
            shown_time(worst.rise.ps),
            worst.rise.source.clone(),
        )
        .fact(
            "limit",
            format!("{}, the way of 1/6 of the rise time", shown(cx, worst.limit)),
            derived("Johnson, How Close is Close Enough?"),
        )
        .fix(format!(
            "move {} beside {}",
            if many { "the resistors" } else { "the resistor" },
            if many {
                b.part(b.pin(worst.driver.pin).part).designator.clone()
            } else {
                b.pin_name(worst.driver.pin)
            }
        ));
    let f = if worst.rise.stated { f } else { f.candidate() };
    Some(f.build())
}

/// A filter away from the end of the line it belongs to
struct Astray {
    part: PartId,
    net: NetId,
    connector: PinId,
    chip: PinId,
    /// It may stand at the chip too: an RC filter at an input
    either_end: bool,
    /// Track to the connector and to the chip, nm
    ways: [f64; 2],
}

/// Whether an edge is a filter at the entry of a line: a ferrite or a choke, which belongs at the connector (`false`),
/// or a resistor with a capacitor to ground behind it, which may stand at the chip as well (`true`)
fn filter(cx: &Ctx, edge: &Edge, far: NetId) -> Option<bool> {
    match edge.element {
        Element::Ferrite | Element::Inductor => Some(false),
        Element::Resistor(Some(ohms)) if ohms > 0.0 => {
            let mut behind = cx.conduction().edges_at(far);
            behind
                .any(|e| {
                    matches!(e.element, Element::Capacitor(_)) && cx.power().is_ground(e.far(far))
                })
                .then_some(true)
        }
        _ => None,
    }
}

/// The filters on the lines of a connector that stand elsewhere on the board
fn astray(cx: &Ctx, board: &BoardCopper, connector: PartId) -> Vec<Astray> {
    let b = cx.board();
    let limit = cx.param(&META, "filter_distance") * NM_PER_MM;
    let mut out: Vec<Astray> = Vec::new();
    for pin in &b.part(connector).pins {
        let Some(net) = b.pin(*pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
            continue;
        };
        for edge in cx.conduction().edges_at(net) {
            let far = edge.far(net);
            if cx.power().is_power_net(far) || driver(cx, far).is_some() {
                // At an output a filter belongs at the chip that makes the noise
                continue;
            }
            let Some(either_end) = filter(cx, edge, far) else {
                continue;
            };
            let Some(to_connector) = way(cx, board, *pin, edge.pin_at(net)) else {
                continue;
            };
            let to_chip = receivers(cx, far, None)
                .into_iter()
                .filter_map(|chip| Some((chip, way(cx, board, edge.pin_at(far), chip)?.length)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((chip, to_chip)) = to_chip else {
                continue;
            };
            let to_connector = to_connector.length;
            let wrong = to_connector > limit
                && if either_end {
                    to_chip > limit
                } else {
                    to_connector > to_chip
                };
            if wrong && !out.iter().any(|f| f.part == edge.part) {
                out.push(Astray {
                    part: edge.part,
                    net,
                    connector: *pin,
                    chip,
                    either_end,
                    ways: [to_connector, to_chip],
                });
            }
        }
    }
    out.sort_by(|x, y| natural_cmp(&b.part(x.part).designator, &b.part(y.part).designator));
    out
}

fn filter_finding(cx: &Ctx, connector: PartId, found: &[Astray]) -> Option<Finding> {
    let b = cx.board();
    let layout = b.layout.as_ref()?;
    let said: Vec<String> = found
        .iter()
        .map(|f| {
            format!(
                "{} is {} from {} and {} from {}",
                b.part(f.part).designator,
                shown(cx, f.ways[0]),
                b.pin_name(f.connector),
                shown(cx, f.ways[1]),
                b.pin_name(f.chip)
            )
        })
        .collect();
    let at_either = found.iter().all(|f| f.either_end);
    Some(
        cx.finding(&META)
            .candidate()
            .parts(found.iter().map(|f| f.part))
            .related_parts([connector])
            .related_pins(found.iter().flat_map(|f| [f.connector, f.chip]))
            .related_nets(found.iter().map(|f| f.net))
            .message(format!(
                "filters on the lines of {} stand away from it, by the track: {}",
                b.part(connector).designator,
                and_list(&said)
            ))
            .fact(
                "positions",
                "along the tracks",
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .fact(
                "filter_distance",
                shown(cx, cx.param(&META, "filter_distance") * NM_PER_MM),
                cx.param_source(&META, "filter_distance"),
            )
            .fix(if at_either {
                "move the filter to the connector or to the input it protects"
            } else {
                "move the filter to the connector, behind the protection against electrostatic discharge"
            })
            .build(),
    )
}

impl Check for Lay43 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The small series resistors on fast nets with a pin that certainly drives them: one nearer to a receiver than to
    /// the driver, with more track to the driver than a sixth of the rise time covers, one finding for each driving
    /// part, and a candidate where the rise time is only the setting. Then, as candidates, the filters on the lines of
    /// each connector that are far from it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(board) = cx.copper() else {
            return Vec::new();
        };
        let mut out: Vec<Finding> = resistors(cx, board)
            .values()
            .filter_map(|found| resistor_finding(cx, found))
            .collect();
        for part in cx.components() {
            let class = cx.classes().get(part);
            // What stands at a coaxial connector matches the impedance: its place is for RF checks
            let is_coax = class
                == PartClass::Connector {
                    kind: Some(ConnectorKind::Coax),
                };
            if cx.fitted(part) && class.is_connector() && !holds_card(class) && !is_coax {
                let found = astray(cx, board, part);
                if !found.is_empty() {
                    out.extend(filter_finding(cx, part, &found));
                }
            }
        }
        out
    }
}

inventory::submit!(Registered(&Lay43));

#[cfg(test)]
mod tests {
    use crate::project_file::ProjectFile;
    use crate::testing::{fingerprints, fingerprints_with, report_with, with_project};

    const SCHEMATIC: &str = "lay-43_series_parts";

    // R1 beside the receiver of a clock. FB1 at the chip and R4 in the middle of its line, away from their connectors.
    // Right: R2 beside its oscillator, R3 beside the receiver of a short line, FB2 at its connector, and R5, an RC
    // filter at the input it is for.
    #[test]
    fn parts_at_the_wrong_end() {
        let found = fingerprints(&super::Lay43, SCHEMATIC);
        assert_eq!(
            found,
            ["LAY-43:part FB1", "LAY-43:part R1", "LAY-43:part R4"],
            "{found:?}"
        );
    }

    // The resistors of the transmit lines stand at the PHY, though the MAC drives them. Right: those of the receive
    // lines, which the PHY drives, and that of a transmit line at the MAC.
    #[test]
    fn the_interface_tells_the_driver() {
        let found = fingerprints(&super::Lay43, "lay-43_rmii_resistors");
        assert_eq!(found, ["LAY-43:part R1|part R2"], "{found:?}");
    }

    // No part data states the edge of X1 or of the MAC: what rests on the setting is a candidate
    #[test]
    fn an_assumed_edge_gives_a_candidate() {
        for schematic in [SCHEMATIC, "lay-43_rmii_resistors"] {
            let report = report_with(&super::Lay43, schematic, &with_project(schematic));
            assert!(report.findings.is_empty(), "{:?}", report.findings);
        }
        let mut opts = with_project(SCHEMATIC);
        let stated = "[nets]\n\"/CLK_FAR\" = { rise_time = \"1 ns\" }\n";
        let project = ProjectFile::parse("t.berc.toml", stated).unwrap();
        opts.config.overlay(&project.config);
        let report = report_with(&super::Lay43, SCHEMATIC, &opts);
        let found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(found, ["LAY-43:part R1"]);
    }

    // With a slow edge the place of a resistor does not matter; with a fast one the short line of R3 counts too
    #[test]
    fn the_rise_time_sets_the_limit() {
        let with = |ns: f64| {
            let mut opts = with_project(SCHEMATIC);
            opts.config.set("LAY-43.rise_time", ns).unwrap();
            let found = fingerprints_with(&super::Lay43, SCHEMATIC, &opts);
            let is_resistor = |f: &String| f.contains("part R") && !f.contains("part R4");
            found.into_iter().filter(is_resistor).collect::<Vec<_>>()
        };
        assert!(with(5.0).is_empty());
        assert_eq!(with(0.3), ["LAY-43:part R1", "LAY-43:part R3"]);
    }
}
