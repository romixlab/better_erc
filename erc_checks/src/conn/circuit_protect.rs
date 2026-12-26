//! What a chip's circuit says of a line that leaves the board: whether the chip stands between two nets and opens above
//! a voltage, and what it shows the line while the board has no supply.

use crate::Ctx;
use erc_analysis::conduction::inner::{InnerEdge, Kind};
use erc_analysis::power_states::{Conducts, Graph};
use erc_model::{NetId, PartId};

/// What a query about edges reads of a run
pub(crate) fn graph<'c>(cx: &'c Ctx) -> Graph<'c> {
    Graph {
        board: cx.board(),
        power: cx.power(),
        conduction: cx.conduction(),
    }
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
    let conduction = cx.conduction();
    let b = cx.board();
    let edges = conduction.inner.edges.iter();
    edges
        .filter_map(|(i, inner)| {
            let edge = conduction.edges.get(*i)?;
            let mut watched = inner.opens_above.iter().flat_map(|o| &o.pins);
            let is_protector = !inner.opens_above.is_empty();
            (is_protector && (edge.a == line || edge.b == line)).then(|| Protector {
                part: edge.part,
                far: edge.far(line),
                is_watching: watched.any(|pin| b.pin(*pin).net == Some(line)),
                inner,
            })
        })
        .collect()
}

/// Whether the circuit of `part` joins `net` to ground by a resistor while every supply is off, as Rd of a USB Type-C
/// port does for a dead battery; `None` for a part without a circuit
pub(crate) fn dead_battery_rd(cx: &Ctx, part: PartId, net: NetId) -> Option<Conducts> {
    let conduction = cx.conduction();
    if !conduction.inner.parts.contains(&part) {
        return None;
    }
    let off = cx.power_states().off()?;
    let edges = conduction.inner.edges.iter().filter(|(i, inner)| {
        let edge = &conduction.edges[**i];
        edge.part == part
            && inner.kind == Kind::Resistor
            && (edge.a == net || edge.b == net)
            && cx.power().is_ground(edge.far(net))
    });
    let mut answer = Conducts::No;
    for (i, _) in edges {
        match cx.power_states().conducts(graph(cx), *i, off) {
            Conducts::Yes => return Some(Conducts::Yes),
            Conducts::No => {}
            unsure @ Conducts::NotKnown(_) => answer = unsure,
        }
    }
    Some(answer)
}
