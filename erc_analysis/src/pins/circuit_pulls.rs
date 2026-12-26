//! The pulls that a part's circuit gives its pins (NET-36), each with the condition it is there on.

use crate::conduction::inner::{InnerEdge, Kind};
use crate::conduction::{Conduction, Edge};
use crate::power::Power;
use crate::power_states::{Conducts, Graph, PowerState, PowerStates};
use erc_model::part_data::PullSide;
use erc_model::{Board, NetId, PinId};

/// A resistor inside a part from a pin to a rail or a ground, with what is in series with it: a switch that turns it
/// on, or a diode
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircuitPull<'c> {
    /// Its place in [`Conduction::edges`]
    pub edge: usize,
    pub side: PullSide,
    /// The rail or ground at its other end
    pub to: NetId,
    /// Its resistance and when it is there
    pub inner: &'c InnerEdge,
}

/// The pulls inside its part at `pin`, those behind an inner node too; empty for a part without a circuit, whose pulls
/// are in [`super::Pin::pull`]. A pull to a supply that is made inside the part and has no pin is not among them.
pub fn circuit_pulls<'c>(
    board: &Board,
    power: &Power,
    conduction: &'c Conduction,
    pin: PinId,
) -> Vec<CircuitPull<'c>> {
    let own = board.pin(pin);
    let Some(net) = own
        .net
        .filter(|_| conduction.inner.parts.contains(&own.part))
    else {
        return Vec::new();
    };
    let edges = conduction.inner.edges.iter();
    edges
        .filter_map(|(i, inner)| {
            let edge = conduction.edges.get(*i)?;
            if edge.part != own.part || (edge.a != net && edge.b != net) {
                return None;
            }
            let to = edge.far(net);
            let side = if power.is_ground(to) {
                PullSide::Down
            } else if power.is_power_net(to) {
                PullSide::Up
            } else {
                return None;
            };
            let is_pull = match inner.kind {
                Kind::Resistor => true,
                // Between two supplies it passes power, and pulls nothing
                Kind::Contact => has_resistor(inner) && !power.is_power_net(net),
                Kind::Diode => has_resistor(inner) && flows_to(edge, net, side),
                // A clamp conducts only above its voltage, and through a gate no current flows
                _ => false,
            };
            is_pull.then_some(CircuitPull {
                edge: *i,
                side,
                to,
                inner,
            })
        })
        .collect()
}

/// Whether the circuit pulls `pin` to `side` in `state`: yes when any of its pulls there is on, no when all of them are
/// surely off. `None` when the circuit shows no pull to that side, which [`super::Pin::pull`] may still state.
pub fn pulled_to(
    graph: Graph,
    states: &PowerStates,
    state: &PowerState,
    pin: PinId,
    side: PullSide,
) -> Option<Conducts> {
    let pulls = circuit_pulls(graph.board, graph.power, graph.conduction, pin);
    let mut answer = None;
    for pull in pulls.iter().filter(|pull| pull.side == side) {
        match states.conducts(graph, pull.edge, state) {
            Conducts::Yes => return Some(Conducts::Yes),
            Conducts::No => {
                answer.get_or_insert(Conducts::No);
            }
            unsure @ Conducts::NotKnown(_) => answer = Some(unsure),
        }
    }
    answer
}

/// Whether one of the elements on a way is a resistor: the name of an element has the word of its kind
fn has_resistor(inner: &InnerEdge) -> bool {
    let mut elements = inner.elements.iter();
    elements.any(|e| e.name.split(' ').any(|word| word == "resistor"))
}

/// Whether the diode on a way lets the current of a pull to `side` through, which flows out of the pin to a ground and
/// into it from a rail
fn flows_to(edge: &Edge, net: NetId, side: PullSide) -> bool {
    match side {
        PullSide::Down => edge.a == net,
        PullSide::Up => edge.b == net,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power_states::ALL_ON;
    use crate::power_states::tests::{Bench, Row};

    const P: &str = "passive";

    /// U1 with `circuit` between its pins A, VCC, D and GND and the inner node MID: A on the net `a`, D on `d`, VCC
    /// on +5V
    fn bench(circuit: &str, a: &str, d: &str) -> Bench {
        let usb: Row = (
            "J1",
            "Connector:USB_C_Receptacle_PowerOnly_6P",
            "USB",
            "USB Type-C receptacle",
            &[("VBUS", P, "+5V"), ("GND", P, "GND")],
        );
        let pins = [
            ("A", P, a),
            ("VCC", "power_in", "+5V"),
            ("D", "input", d),
            ("GND", "power_in", "GND"),
        ];
        let own: Row = ("U1", "Test:OWN1", "OWN1", "IC", &pins);
        let file = format!(
            "[docs]\nD = \"Test part, Rev. A\"\n[[part]]\nname = \"OWN1\"\nmatch = [\"OWN1*\"]\n[[part.pin]]\n\
             names = [\"A\", \"VCC\", \"D\", \"GND\"]\ndoc = \"D p. 1\"\n[part.circuit]\n\
             pins = [\"A\", \"VCC\", \"D\", \"GND\"]\nnodes = [\"MID\"]\n{circuit}"
        );
        Bench::with_parts(&[usb, own], &[("own.toml", &file)])
    }

    /// The pulls at the pin A by side, net at the other end and elements
    fn at_a(b: &Bench) -> Vec<(PullSide, String, String)> {
        let part = b.board.part_by_designator("U1").unwrap();
        let pin = b.board.part(part).pins[0];
        let pulls = circuit_pulls(&b.board, &b.power, &b.conduction, pin);
        let shown = |p: &CircuitPull| (p.side, b.board.net(p.to).name.clone(), p.inner.names());
        pulls.iter().map(shown).collect()
    }

    /// Whether A is pulled to `side` with everything on
    fn pulled(b: &Bench, side: PullSide) -> Option<Conducts> {
        let part = b.board.part_by_designator("U1").unwrap();
        let pin = b.board.part(part).pins[0];
        let graph = Graph {
            board: &b.board,
            power: &b.power,
            conduction: &b.conduction,
        };
        let state = b.states.states.iter().find(|s| s.name == ALL_ON).unwrap();
        pulled_to(graph, &b.states, state, pin, side)
    }

    /// A pull-up of 10 kΩ behind a switch that D turns on
    const SWITCHED: &str = "[[part.circuit.switch]]\nbetween = [\"VCC\", \"MID\"]\non = { high = [\"D\"] }\n\
                            off = \"blocks\"\ndoc = \"D p. 2\"\n[[part.circuit.resistor]]\nbetween = [\"MID\", \"A\"]\n\
                            ohms = { typ = 10e3, doc = \"D p. 2\" }\ndoc = \"D p. 2\"\n";

    #[test]
    fn a_pull_behind_an_inner_node_is_there_while_its_switch_is_on() {
        let on = bench(SWITCHED, "/A", "+5V");
        let pulls = at_a(&on);
        let [(side, to, names)] = &pulls[..] else {
            panic!("one pull: {pulls:?}");
        };
        assert_eq!((*side, to.as_str()), (PullSide::Up, "+5V"));
        assert!(
            names.contains("switch") && names.contains("resistor"),
            "{names}"
        );
        assert_eq!(pulled(&on, PullSide::Up), Some(Conducts::Yes));
        assert_eq!(pulled(&on, PullSide::Down), None, "the circuit shows none");
        let off = bench(SWITCHED, "/A", "GND");
        assert_eq!(pulled(&off, PullSide::Up), Some(Conducts::No));
        let open = bench(SWITCHED, "/A", "/D");
        let unsure = pulled(&open, PullSide::Up);
        assert!(
            matches!(unsure, Some(Conducts::NotKnown(_))),
            "nothing sets D: {unsure:?}"
        );
    }

    #[test]
    fn a_switch_with_a_resistor_between_two_supplies_is_no_pull() {
        assert_eq!(at_a(&bench(SWITCHED, "+3V3", "+5V")), []);
    }

    #[test]
    fn a_diode_in_series_lets_a_pull_through_one_way() {
        let circuit = |from: &str, to: &str| {
            format!(
                "[[part.circuit.diode]]\nfrom = \"{from}\"\nto = \"{to}\"\ndoc = \"D p. 2\"\n\
                 [[part.circuit.resistor]]\nbetween = [\"MID\", \"A\"]\ndoc = \"D p. 2\"\n"
            )
        };
        let sides = |circuit: &str| -> Vec<PullSide> {
            let pulls = at_a(&bench(circuit, "/A", "/D"));
            pulls.into_iter().map(|(side, ..)| side).collect()
        };
        assert_eq!(sides(&circuit("VCC", "MID")), [PullSide::Up]);
        assert_eq!(
            sides(&circuit("MID", "VCC")),
            [],
            "it only lets A down to VCC"
        );
        assert_eq!(sides(&circuit("MID", "GND")), [PullSide::Down]);
        assert_eq!(sides(&circuit("GND", "MID")), []);
    }

    #[test]
    fn a_switch_without_a_resistor_is_no_pull() {
        let circuit = "[[part.circuit.switch]]\nbetween = [\"A\", \"GND\"]\non = { high = [\"D\"] }\noff = \"blocks\"\n\
                       doc = \"D p. 2\"\n";
        assert_eq!(at_a(&bench(circuit, "/A", "+5V")), []);
    }
}
