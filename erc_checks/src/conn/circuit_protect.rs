//! What a chip's circuit says of a line that leaves the board: whether the chip stands between two nets and opens above
//! a voltage, what it lets through all the same, and what it shows the line while the board has no supply.

use crate::Ctx;
use crate::component::SAME_REL;
use erc_analysis::conduction::inner::{InnerEdge, Kind, OpensAbove, Stopped, When};
use erc_analysis::conduction::{Edge, Element};
use erc_analysis::power_states::{Conducts, Graph, Unsure};
use erc_analysis::value::format_si;
use erc_model::part_data::Figure;
use erc_model::{NetId, PartId, PinId, Provenance, Unit};

/// Rd of a USB Type-C sink
const RD_OHMS: f64 = 5100.0;

/// How far a pull-down may be from [`RD_OHMS`] for a source to see a sink (USB Type-C table 4-28)
const RD_TOLERANCE: f64 = 0.2;

/// How far a resistor may be from a row of a table of resistors that choose a voltage, as a fraction
const ROW_TOLERANCE: f64 = 0.02;

/// What a query about edges reads of a run
pub(crate) fn graph<'c>(cx: &'c Ctx) -> Graph<'c> {
    Graph {
        board: cx.board(),
        power: cx.power(),
        conduction: cx.conduction(),
    }
}

/// The ways inside chips that end at `net`, by their circuits
pub(crate) fn inner_at<'c>(cx: &'c Ctx, net: NetId) -> Vec<(&'c Edge, &'c InnerEdge)> {
    let conduction = cx.conduction();
    let inner = &conduction.inner;
    // Most nets have no such chip
    if !conduction
        .edges_at(net)
        .any(|edge| inner.parts.contains(&edge.part))
    {
        return Vec::new();
    }
    let all = inner.edges.iter();
    all.filter_map(|(i, inner)| Some((conduction.edges.get(*i)?, inner)))
        .filter(|(edge, _)| edge.a == net || edge.b == net)
        .collect()
}

/// The elements of a chip on `net` that its circuit has and nothing follows: what they do there is not known
pub(crate) fn stopped_at<'c>(
    cx: &'c Ctx,
    part: PartId,
    net: NetId,
) -> impl Iterator<Item = &'c Stopped> {
    let b = cx.board();
    let stopped = cx.conduction().inner.stopped.iter();
    stopped.filter(move |s| s.part == part && s.pins.iter().any(|pin| b.pin(*pin).net == Some(net)))
}

/// A switch between a line and another net that opens by itself above a voltage
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Protector<'c> {
    pub part: PartId,
    /// The net at its other end
    pub far: NetId,
    /// It watches the voltage of the line: the line is the side that it protects from, and not the one behind it
    pub is_watching: bool,
    /// Above what it opens ([`InnerEdge::opens_above`]), and where that is written
    pub inner: &'c InnerEdge,
}

/// The protectors at `line` by their circuits, on whichever side of them it is
pub(crate) fn protectors<'c>(cx: &'c Ctx, line: NetId) -> Vec<Protector<'c>> {
    let b = cx.board();
    inner_at(cx, line)
        .into_iter()
        .filter(|(_, inner)| !inner.opens_above.is_empty())
        .map(|(edge, inner)| {
            let mut watched = inner.opens_above.iter().flat_map(|o| &o.pins);
            Protector {
                part: edge.part,
                far: edge.far(line),
                is_watching: watched.any(|pin| b.pin(*pin).net == Some(line)),
                inner,
            }
        })
        .collect()
}

/// The voltages around which a protector opens; an end that its datasheet does not state is `None`
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Threshold {
    /// It surely stays closed below this
    pub lowest: Option<f64>,
    /// It is surely open above this
    pub highest: Option<f64>,
    pub doc: String,
}

impl Protector<'_> {
    /// Whether the circuit names what it watches and the line is not that: the protector faces the other way
    pub fn faces_away(&self) -> bool {
        !self.is_watching && self.inner.opens_above.iter().all(|o| !o.pins.is_empty())
    }

    /// The voltages it opens at; `None` where nothing states one
    pub fn threshold(&self, cx: &Ctx) -> Option<Threshold> {
        let all = &self.inner.opens_above;
        let figures: Vec<&Figure> = all.iter().filter_map(|o| volts_of(cx, o)).collect();
        let first = figures.first()?;
        // The first limit that the voltage passes opens the way, and one that is not known may be the lowest
        let lowest = (figures.len() == all.len())
            .then(|| lowest_of(figures.iter().map(|f| f.min.or(f.typ))))
            .flatten();
        let highest = figures.iter().filter_map(|f| f.max.or(f.typ));
        let highest = highest.reduce(f64::min);
        Some(Threshold {
            lowest,
            highest,
            doc: first.doc.clone(),
        })
    }

    /// Whether `volts` on the line get to the other side over the switch. A diode beside the switch is an edge of its
    /// own.
    pub fn lets_past(&self, cx: &Ctx, volts: f64) -> LetsPast {
        // A pass gate gives the other side no more than a supply
        if !self.inner.passes_up_to.is_empty() {
            return LetsPast::No;
        }
        let Some(threshold) = self.threshold(cx) else {
            return LetsPast::NotKnown("not stated".to_owned());
        };
        let reaches = |limit: &f64| *limit >= volts * (1.0 - SAME_REL);
        let highest = threshold.highest;
        // Without an upper limit the lower one still says up to where it surely stays closed
        let closed = highest.or(threshold.lowest.filter(reaches));
        match closed {
            Some(closed) if !reaches(&closed) => LetsPast::No,
            Some(_) if self.inner.has_other_limit => {
                LetsPast::NotKnown("not known: it has another limit".to_owned())
            }
            Some(closed) => LetsPast::UpTo(closed, threshold.doc),
            None => LetsPast::NotKnown(match threshold.lowest {
                Some(lowest) => format!("{} or more", volts_shown(lowest, &threshold.doc)),
                None => "not stated".to_owned(),
            }),
        }
    }
}

/// Whether a voltage gets past the switch of a protector
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LetsPast {
    /// The switch opens below it, or passes no more than a supply
    No,
    /// The switch may stay closed up to this voltage, which is no less; with its page
    UpTo(f64, String),
    /// What is known of the voltage that the switch opens at
    NotKnown(String),
}

/// The lowest of some voltages, `None` when one is missing
fn lowest_of(mut volts: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    volts.try_fold(f64::INFINITY, |lowest, v| Some(lowest.min(v?)))
}

/// The voltage of a limit: the one it states, or the row of its table that the resistor at its pin chooses
fn volts_of<'o>(cx: &Ctx, opens: &'o OpensAbove) -> Option<&'o Figure> {
    if let Some(volts) = &opens.volts {
        return Some(volts);
    }
    let net = cx.board().pin(opens.set_by?).net?;
    let power = cx.power();
    let ohms = if power.is_ground(net) {
        0.0
    } else {
        let mut to_ground = cx
            .conduction()
            .edges_at(net)
            .filter(|edge| power.is_ground(edge.far(net)))
            .filter_map(|edge| match edge.element {
                Element::Resistor(ohms) => Some(ohms),
                _ => None,
            });
        // Two resistors, or one whose value does not read, choose no row that is known
        match (to_ground.next(), to_ground.next()) {
            (Some(Some(ohms)), None) => ohms,
            _ => return None,
        }
    };
    let mut rows = opens.table.iter();
    rows.find(|(row, _)| (row - ohms).abs() <= row * ROW_TOLERANCE)
        .map(|(_, volts)| volts)
}

/// Rd that a part shows a port on its own while the board has no supply
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DeadBatteryRd {
    /// Whether it is there
    pub conducts: Conducts,
    pub ohms: Option<f64>,
    pub source: Provenance,
}

impl DeadBatteryRd {
    fn not_known(rule: String, source: Provenance) -> DeadBatteryRd {
        DeadBatteryRd {
            conducts: Conducts::NotKnown(Unsure::Rule(rule)),
            ohms: None,
            source,
        }
    }
}

/// The Rd that the part of `pin` joins to it while every supply is off, for a dead battery: by the circuit of the part,
/// else by what its entry says of the pin. `None` where neither has one.
pub(crate) fn dead_battery_rd(cx: &Ctx, pin: PinId) -> Option<DeadBatteryRd> {
    let own = cx.board().pin(pin);
    let net = own.net?;
    if cx.conduction().inner.parts.contains(&own.part) {
        return rd_inside(cx, own.part, net);
    }
    let entry = cx.part_data().get(own.part)?;
    let mut pins = entry.data.pins.iter();
    let data = pins.find(|d| d.dead_battery_rd == Some(true) && d.names.contains(&own.name))?;
    Some(DeadBatteryRd {
        conducts: Conducts::Yes,
        ohms: None,
        source: Provenance::Datasheet {
            doc: data.doc.clone(),
        },
    })
}

/// Whether `when` fails in every state of the board, since pins that it wants joined are not
fn is_apart(cx: &Ctx, when: &When) -> bool {
    let states = cx.power_states();
    match when {
        // The joints of the board are the same in each state
        When::Joined(_) => states
            .resting()
            .is_some_and(|state| states.holds(graph(cx), when, state) == Conducts::No),
        When::All(terms) => terms.iter().any(|term| is_apart(cx, term)),
        When::Any(terms) => terms.iter().all(|term| is_apart(cx, term)),
        _ => false,
    }
}

/// [`dead_battery_rd`] of a part with a circuit
fn rd_inside(cx: &Ctx, part: PartId, net: NetId) -> Option<DeadBatteryRd> {
    let conduction = cx.conduction();
    let is_ground = |net: NetId| cx.power().is_ground(net);
    let mut unsure = None;
    for (i, inner) in &conduction.inner.edges {
        let edge = &conduction.edges[*i];
        let is_down = edge.part == part
            && inner.kind == Kind::Resistor
            && (edge.a == net || edge.b == net)
            && is_ground(edge.far(net));
        if !is_down {
            continue;
        }
        let ohms = inner.ohms.as_ref().and_then(nominal);
        if ohms.is_some_and(|ohms| (ohms - RD_OHMS).abs() > RD_OHMS * RD_TOLERANCE) {
            continue;
        }
        let conducts = match cx.power_states().off() {
            Some(off) => cx.power_states().conducts(graph(cx), *i, off),
            // With a linked board taken off there is no such state
            None if is_apart(cx, &inner.when) => Conducts::No,
            None => Conducts::NotKnown(Unsure::Rule(
                "no state of the board has every supply off".to_owned(),
            )),
        };
        match conducts {
            Conducts::Yes if ohms.is_some() => {
                return Some(DeadBatteryRd {
                    conducts,
                    ohms,
                    source: inner.source(),
                });
            }
            Conducts::Yes => {
                let rule = format!("nothing states the resistance of the {}", inner.names());
                unsure = Some(DeadBatteryRd::not_known(rule, inner.source()));
            }
            Conducts::No => {}
            Conducts::NotKnown(_) => {
                unsure = Some(DeadBatteryRd {
                    conducts,
                    ohms,
                    source: inner.source(),
                });
            }
        }
    }
    // An element that is not followed may be the Rd
    unsure.or_else(|| {
        let b = cx.board();
        let to_ground = |pin: &PinId| b.pin(*pin).net.is_some_and(is_ground);
        let mut stopped = stopped_at(cx, part, net);
        let stopped = stopped.find(|s| s.pins.iter().any(to_ground))?;
        let rule = format!("the {}: {}", stopped.element.name, stopped.why);
        let source = Provenance::Datasheet {
            doc: stopped.element.doc.clone(),
        };
        Some(DeadBatteryRd::not_known(rule, source))
    })
}

/// The one value that stands for a figure: the typical one, else the middle of its limits
fn nominal(figure: &Figure) -> Option<f64> {
    let middle = || Some((figure.min? + figure.max?) / 2.0);
    figure.typ.or_else(middle).or(figure.max).or(figure.min)
}

/// `22 V (DS1 p. 5)`: a voltage with its page
pub(crate) fn volts_shown(volts: f64, doc: &str) -> String {
    format!("{} ({doc})", format_si(volts, Unit::Volt))
}
