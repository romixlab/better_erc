//! The circuits whose tolerances `BOM-16` and `BOM-19` judge, and the tolerance a part states. The circuits come from
//! the roles of the resistors ([`networks`]).

use super::mpns;
use crate::Ctx;
use crate::pas::pasres_net::{Network, networks};
use crate::text::and_list;
use erc_analysis::passive_role::PassiveRole;
use erc_model::passive::PassiveParam;
use erc_model::{PartId, Provenance, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub(super) use crate::pas::pasres_net::Purpose as Role;

/// The most parts a message lists by name
const LISTED_MAX: usize = 8;

/// Resistors that set one accuracy together
pub(super) struct Circuit {
    pub role: Role,
    /// The IC that uses what they set
    pub reader: PartId,
    pub resistors: Vec<PartId>,
    /// What says that the reader is one, when that is assumed
    pub assumed: Option<Provenance>,
}

impl From<Network> for Circuit {
    fn from(n: Network) -> Circuit {
        Circuit {
            role: n.role,
            reader: n.reader,
            resistors: n.resistors,
            assumed: n.assumed,
        }
    }
}

/// The circuits of the board whose tolerances are judged: all but the resistors at setting pins, and with them the
/// shunts by which a regulator limits its current
pub(super) fn circuits(cx: &Ctx) -> Vec<Circuit> {
    let mut out: Vec<Circuit> = networks(cx).into_iter().map(Circuit::from).collect();
    out.retain(|c| c.role != Role::Setting);
    let measured: BTreeSet<PartId> = out.iter().flat_map(|c| c.resistors.clone()).collect();
    out.extend(limit_shunts(cx).filter(|c| !c.resistors.iter().any(|r| measured.contains(r))));
    out
}

/// The current-sense resistors that a regulator's own sense pins read, those of one regulator together
fn limit_shunts(cx: &Ctx) -> impl Iterator<Item = Circuit> {
    let b = cx.board();
    let mut by_regulator: BTreeMap<PartId, Vec<PartId>> = BTreeMap::new();
    for (shunt, fact) in cx.passive_roles().with_role(PassiveRole::Shunt) {
        let readers = fact.value.serves.iter().map(|pin| b.pin(*pin).part);
        let regulator = readers
            .filter(|part| cx.classes().get(*part).is_regulator())
            .min();
        if let Some(regulator) = regulator {
            by_regulator.entry(regulator).or_default().push(shunt);
        }
    }
    by_regulator.into_iter().map(|(reader, resistors)| Circuit {
        role: Role::Shunt,
        reader,
        resistors,
        assumed: None,
    })
}

/// What a part states of its tolerance
pub(super) enum Tolerance {
    /// In percent, and where it is written
    Percent(f64, Provenance),
    /// By a part number whose tolerance no data gives
    InPartNumber,
    Nothing,
}

/// The widest tolerance among what NET-24 knows of each order code of a part: the snapshot, the part files or the code
/// itself, else the `Tolerance` field or the value (`10k 1%`)
pub(super) fn tolerance(cx: &Ctx, part: PartId) -> Tolerance {
    let widest = cx.passive_tech().get(part).and_then(|tech| {
        let nominal = tech.number(tech.kind.main_value());
        tech.each(PassiveParam::Tolerance)
            .into_iter()
            .flatten()
            .filter_map(|s| Some((s.value().band()?.percent(nominal)?, &s.fact.source)))
            .max_by(|a, b| a.0.total_cmp(&b.0))
    });
    match widest {
        Some((t, source)) => Tolerance::Percent(t, source.clone()),
        None if mpns(cx.view(), part).is_empty() => Tolerance::Nothing,
        None => Tolerance::InPartNumber,
    }
}

/// `R1 and R2`, or the first [`LISTED_MAX`] and `38 more`: parts as `name` writes them, in natural order
pub(super) fn listed(
    cx: &Ctx,
    parts: impl IntoIterator<Item = PartId>,
    name: impl Fn(PartId) -> String,
) -> String {
    let b = cx.board();
    let mut parts: Vec<PartId> = parts.into_iter().collect();
    parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
    let mut names: Vec<String> = parts.iter().take(LISTED_MAX).map(|p| name(*p)).collect();
    if parts.len() > LISTED_MAX {
        names.push(format!("{} more", parts.len() - LISTED_MAX));
    }
    and_list(&names)
}
