//! The ways inside a chip that let a current from one net into another, by its circuit: what the back-feed checks ask of
//! a part whose inside is known.

use crate::Ctx;
use crate::conn::circuit_protect::graph;
use erc_analysis::conduction::inner::{InnerEdge, Kind};
use erc_analysis::power_states::{Conducts, PowerState};
use erc_model::{NetId, PartId};

/// A way through a part
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InnerWay<'c> {
    pub part: PartId,
    pub inner: &'c InnerEdge,
    /// Never [`Conducts::No`]
    pub conducts: Conducts,
}

/// The ways of circuits by which a current goes from `from` to `to` in `state`; those that nobody knows of are there too,
/// for a finding that is an estimate
pub(crate) fn inner_ways<'c>(
    cx: &'c Ctx,
    (from, to): (NetId, NetId),
    state: &PowerState,
) -> Vec<InnerWay<'c>> {
    let conduction = cx.conduction();
    let edges = conduction.inner.edges.iter();
    edges
        .filter_map(|(i, inner)| {
            let edge = conduction.edges.get(*i)?;
            let is_along = (edge.a, edge.b) == (from, to);
            let is_against = (edge.b, edge.a) == (from, to);
            let fits = match inner.kind {
                Kind::Contact | Kind::Resistor => is_along || is_against,
                Kind::Diode => is_along,
                Kind::Clamp => false,
            };
            let conducts = fits.then(|| cx.power_states().conducts(graph(cx), *i, state))?;
            (conducts != Conducts::No).then_some(InnerWay {
                part: edge.part,
                inner,
                conducts,
            })
        })
        .collect()
}
