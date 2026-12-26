//! The voltage that comes through a way of a part's circuit (NET-34): a closed contact passes it, a pass gate up to its
//! limit, a protector up to the voltage it opens above, and a diode gives an upper bound only.

use super::{Conducts, Graph, Level, PowerState, PowerStates, Unsure};
use crate::conduction::inner::{Inner, InnerEdge, Kind, OpensAbove};
use crate::conduction::{Conduction, Edge, Element};
use crate::power_tree::Span;
use erc_model::part_data::Figure;
use erc_model::{NetId, PinId};
use std::collections::BTreeMap;

/// How far the resistor that chooses a voltage may be from the value of its row, as a fraction
const ROW_TOLERANCE: f64 = 0.05;

/// What arrives at the far end of an edge
#[derive(Clone, Debug, PartialEq)]
pub enum Carried {
    /// This voltage, without the drop of the current
    Volts(f64),
    /// No more than this
    AtMost(f64),
    /// The edge does not conduct from this end in the state
    Nothing,
    NotKnown(Unsure),
}

/// Whether a way is still closed at a voltage
enum Opens {
    No,
    /// Below every voltage it may be set to; which one it is set to is not known
    Hardly,
    Yes,
    NotKnown(String),
}

impl PowerStates {
    /// What an edge of a circuit ([`crate::conduction::Conduction::inner`]) passes on of `volts` at its net `from`;
    /// `None` for an edge that no circuit gave. A source of its own at the far end does not count: a protector that
    /// watches both ends sees `volts` at each.
    pub fn carried(
        &self,
        graph: Graph,
        edge: usize,
        state: &PowerState,
        (from, volts): (NetId, f64),
    ) -> Option<Carried> {
        let inner = graph.conduction.inner.edges.get(&edge)?;
        let own = graph.conduction.edges.get(edge)?;
        match self.conducts(graph, edge, state) {
            Conducts::No => return Some(Carried::Nothing),
            Conducts::NotKnown(why) => return Some(Carried::NotKnown(why)),
            Conducts::Yes => {}
        }
        Some(match inner.kind {
            Kind::Diode if own.a != from => Carried::Nothing,
            Kind::Clamp => Carried::NotKnown(Unsure::Rule(
                "it conducts only above its voltage".to_owned(),
            )),
            // A gate drives its output from its own supply
            Kind::Buffer { .. } => Carried::Nothing,
            Kind::Diode | Kind::Contact | Kind::Resistor => {
                self.limited(graph, (own, inner), state, volts)
            }
        })
    }

    /// What a way that conducts leaves of a voltage: nothing where it opens, no more than its limits
    fn limited(
        &self,
        graph: Graph,
        (own, inner): (&Edge, &InnerEdge),
        state: &PowerState,
        volts: f64,
    ) -> Carried {
        let mut is_bound =
            inner.kind == Kind::Diode || inner.has_other_limit || !inner.passes_up_to.is_empty();
        let mut why = None;
        for limit in &inner.opens_above {
            match self.opens(graph, (own, limit), state, volts) {
                // One that opens for certain opens the whole way, whatever is not known of another
                Opens::Yes => return Carried::Nothing,
                Opens::NotKnown(rule) => why = why.or(Some(rule)),
                Opens::Hardly => is_bound = true,
                Opens::No => {}
            }
        }
        if let Some(rule) = why {
            return Carried::NotKnown(Unsure::Rule(rule));
        }
        if !is_bound {
            return Carried::Volts(volts);
        }
        // A limit whose supply is off or has no known voltage takes nothing away from the bound
        let limits = inner.passes_up_to.iter().filter_map(|pin| {
            let net = graph.board.pin(*pin).net?;
            Some(self.volts_on(net, state)?.max)
        });
        Carried::AtMost(limits.fold(volts, f64::min))
    }

    /// The voltage of a net that is on in a state: the one given for the state, else the one with everything on where
    /// that still holds
    fn volts_on(&self, net: NetId, state: &PowerState) -> Option<Span> {
        let usual = || {
            let usual = self.rails.get(&net).copied();
            usual.filter(|_| state.has_usual_voltage(net))
        };
        state
            .is_on(net)
            .then(|| state.voltage(net).or_else(usual))
            .flatten()
    }

    /// Whether a way with `volts` on it opens: when one of the pins it watches is above the voltage
    fn opens(
        &self,
        graph: Graph,
        (own, limit): (&Edge, &OpensAbove),
        state: &PowerState,
        volts: f64,
    ) -> Opens {
        let Threshold {
            low,
            high,
            is_chosen,
        } = match threshold(graph, limit) {
            Some(threshold) => threshold,
            None => {
                return Opens::NotKnown("no figure says above which voltage it opens".to_owned());
            }
        };
        if limit.pins.is_empty() {
            return Opens::NotKnown("the symbol has none of the pins it watches".to_owned());
        }
        let mut out = if is_chosen { Opens::No } else { Opens::Hardly };
        for pin in &limit.pins {
            let name = || super::pin_label(graph.board, *pin);
            let at = match graph.board.pin(*pin).net {
                Some(net) if net == own.a || net == own.b => Some((volts, volts)),
                Some(net) if state.is_off(net) => Some((0.0, 0.0)),
                Some(net) => self.volts_on(net, state).map(|span| (span.min, span.max)),
                None => None,
            };
            let Some((least, most)) = at else {
                out = Opens::NotKnown(format!("the voltage at {}, which opens it", name()));
                continue;
            };
            if is_chosen && high.is_some_and(|high| least > high) {
                return Opens::Yes;
            }
            if low.is_none_or(|low| most >= low) {
                out = Opens::NotKnown(format!("whether it is open with {most} V at {}", name()));
            }
        }
        out
    }
}

/// Above which voltage a way opens
struct Threshold {
    /// Below it the way stays closed; without a lowest figure it is never sure to be
    low: Option<f64>,
    /// Above it the way is open; without a highest figure it is never sure to be
    high: Option<f64>,
    /// Not so where a resistor chooses one of several, and which one is not known: the ends are those of them all
    is_chosen: bool,
}

/// The voltage a way opens above; `None` without a figure
fn threshold(graph: Graph, limit: &OpensAbove) -> Option<Threshold> {
    let of = |figure: &Figure| Threshold {
        low: figure.min,
        high: figure.max,
        is_chosen: true,
    };
    if limit.table.is_empty() {
        return limit.volts.as_ref().map(of);
    }
    let ohms = limit.set_by.and_then(|pin| to_ground(graph, pin));
    let row = ohms.and_then(|ohms| {
        let mut rows = limit.table.iter();
        rows.find(|(row, _)| (ohms - row).abs() <= ROW_TOLERANCE * row)
    });
    if let Some((_, figure)) = row {
        return Some(of(figure));
    }
    let all: Vec<Threshold> = limit.table.iter().map(|(_, figure)| of(figure)).collect();
    // A row without an end leaves the end of them all open
    let ends = |end: fn(&Threshold) -> Option<f64>| all.iter().map(end).collect::<Option<Vec<_>>>();
    Some(Threshold {
        low: ends(|t| t.low).and_then(|all| all.into_iter().reduce(f64::min)),
        high: ends(|t| t.high).and_then(|all| all.into_iter().reduce(f64::max)),
        is_chosen: false,
    })
}

/// The one resistor from a pin to ground, ohms
fn to_ground(graph: Graph, pin: PinId) -> Option<f64> {
    let net = graph.board.pin(pin).net?;
    let mut found = graph.conduction.edges_at(net).filter_map(|edge| {
        let is_down = graph.power.is_ground(edge.far(net));
        match edge.element {
            Element::Resistor(ohms) if is_down => Some(ohms),
            _ => None,
        }
    });
    let first = found.next()?;
    first.filter(|_| found.next().is_none())
}

/// The ways of circuits between each two nets, found once for all rails
pub(super) struct Between<'g> {
    conduction: &'g Conduction,
    ways: BTreeMap<(NetId, NetId), Vec<usize>>,
}

impl<'g> Between<'g> {
    pub fn new(conduction: &'g Conduction) -> Between<'g> {
        let mut ways: BTreeMap<(NetId, NetId), Vec<usize>> = BTreeMap::new();
        let Inner { edges, .. } = &conduction.inner;
        for i in edges.keys() {
            let edge = &conduction.edges[*i];
            ways.entry(pair(edge.a, edge.b)).or_default().push(*i);
        }
        Between { conduction, ways }
    }

    pub fn is_empty(&self) -> bool {
        self.ways.is_empty()
    }

    /// The ways between two nets where nothing but circuits joins them: beside a link they decide nothing
    fn alone(&self, a: NetId, b: NetId) -> &[usize] {
        let Some(ways) = self.ways.get(&pair(a, b)) else {
            return &[];
        };
        let inner = &self.conduction.inner;
        let is_link = |edge: &Edge| {
            edge.far(a) == b
                && !inner.parts.contains(&edge.part)
                && !matches!(edge.element, Element::Capacitor(_) | Element::Coupled)
        };
        if self.conduction.edges_at(a).any(is_link) {
            return &[];
        }
        ways
    }
}

fn pair(a: NetId, b: NetId) -> (NetId, NetId) {
    if a < b { (a, b) } else { (b, a) }
}

impl PowerStates {
    /// What a protector between two nets leaves of a voltage of the span: nothing where every way that conducts in the
    /// state is surely open at it, not known where one may be. `None` where none opens.
    pub(super) fn opened(
        &self,
        (graph, between): (Graph, &Between),
        (from, to): (NetId, NetId),
        state: &PowerState,
        span: Span,
    ) -> Option<Level> {
        let mut most = Level::Off;
        let mut is_by_voltage = false;
        for way in between.alone(from, to) {
            let inner = &graph.conduction.inner.edges[way];
            let is_against = inner.kind == Kind::Diode && graph.conduction.edges[*way].a != from;
            if is_against || self.conducts(graph, *way, state) == Conducts::No {
                continue;
            }
            let at = |volts| self.carried(graph, *way, state, (from, volts));
            let stays =
                |c: &Option<Carried>| matches!(c, Some(Carried::Volts(_) | Carried::AtMost(_)));
            let (low, high) = (at(span.min), at(span.max));
            let level = match &low {
                Some(Carried::Nothing) => Level::Off,
                low if stays(low) && stays(&high) => Level::On,
                _ => Level::Unknown,
            };
            is_by_voltage |= level < Level::On && !inner.opens_above.is_empty();
            most = most.max(level);
        }
        (is_by_voltage && most < Level::On).then_some(most)
    }

    /// What arrives at `to` of a rail's voltage in a state; `None` where every way between the two is open. All of it
    /// may arrive where no circuit is between them, or what one does is not known. An upper bound says nothing of the
    /// least voltage, which is then 0 V.
    pub(super) fn arrives(
        &self,
        (graph, between): (Graph, &Between),
        (from, to): (NetId, NetId),
        state: &PowerState,
        span: Span,
    ) -> Option<Span> {
        let ways = between.alone(from, to);
        if ways.is_empty() {
            return Some(span);
        }
        let mut highest: Option<f64> = None;
        let mut is_whole = false;
        for way in ways {
            let carried = |volts| self.carried(graph, *way, state, (from, volts));
            let most = match (carried(span.min), carried(span.max)) {
                (None | Some(Carried::Nothing), _) | (_, None) => continue,
                (Some(Carried::Volts(_)), Some(Carried::Volts(most))) => {
                    is_whole = true;
                    most
                }
                (_, Some(Carried::AtMost(most))) => most,
                // It may open within the span, and passes what is below
                _ => span.max,
            };
            highest = Some(highest.map_or(most, |other| other.max(most)));
        }
        let highest = highest?;
        Some(Span {
            min: if is_whole {
                span.min
            } else {
                span.min.min(0.0)
            },
            nominal: span.nominal.min(highest),
            max: highest,
        })
    }
}
