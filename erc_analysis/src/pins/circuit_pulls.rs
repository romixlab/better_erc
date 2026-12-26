//! The pulls that a part's circuit gives its pins (NET-36), each with the condition it is there on.

use crate::conduction::Conduction;
use crate::conduction::inner::{InnerEdge, Kind};
use crate::power::Power;
use erc_model::part_data::PullSide;
use erc_model::{Board, NetId, PinId};

/// A resistor inside a part from a pin to a rail or a ground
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

/// The pulls inside its part at `pin`; empty for a part without a circuit, whose pulls are in [`super::Pin::pull`]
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
            let is_own = edge.part == own.part && (edge.a == net || edge.b == net);
            if !is_own || inner.kind != Kind::Resistor {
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
            Some(CircuitPull {
                edge: *i,
                side,
                to,
                inner,
            })
        })
        .collect()
}
