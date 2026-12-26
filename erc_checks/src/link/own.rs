//! Which findings a linked board has on its own (CFG-14).
//!
//! Each linked board is checked by itself too, with its own project file and parts snapshot. A finding that lies
//! inside the board and that this check has as well is the board's own: it says nothing of the host or of the joint.
//! Subjects alone would not tell: a floating input can lie wholly inside the board and still be there only because
//! the host leaves its connector open.

use super::settings::{alone, def_of};
use super::{LinkedDef, names};
use crate::ctx::Ctx;
use crate::engine::{self, RunOptions};
use crate::finding::Finding;
use crate::meta::Check;
use erc_model::{Board, BoardId, Design};
use rayon::prelude::*;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// What a finding is known by besides its fingerprint. Of one run, never in a report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Identity {
    /// The board and fingerprint that a waiver or baseline written before CFG-14 has for it, where they differ
    pub(crate) earlier: Option<(String, String)>,
    /// The linked board it is on, from a check of that board alone: its fingerprint does not name the board
    pub(crate) is_unqualified: bool,
    /// The fingerprint it has on the linked board by itself, when it lies wholly inside that board
    pub(crate) by_itself: Option<String>,
}

/// The findings of the linked boards, each checked by itself
pub(crate) struct Alone<'d> {
    design: &'d Design,
    opts: &'d RunOptions,
    /// By the entry of the host's project file, then by fingerprint
    boards: BTreeMap<&'d str, BTreeMap<String, Vec<Finding>>>,
}

impl<'d> Alone<'d> {
    /// Runs `checks` on each linked board of `design` by itself, once for all its instances
    pub fn run(
        checks: &[&'static dyn Check],
        design: &'d Design,
        opts: &'d RunOptions,
    ) -> Alone<'d> {
        let ids = (0..design.boards.len()).map(BoardId::from_index);
        let defs: BTreeMap<&str, &LinkedDef> = ids
            .filter_map(|id| def_of(&opts.config, design, id))
            .collect();
        let defs: Vec<(&str, &LinkedDef)> = defs.into_iter().collect();
        let found = defs.par_iter().filter_map(|(name, def)| {
            let board = def.board.as_deref()?;
            Some((*name, check(checks, board, def, opts)))
        });
        let found: Vec<_> = found.collect();
        Alone {
            design,
            opts,
            boards: found.into_iter().collect(),
        }
    }

    /// Marks the findings a linked board has by itself as its own, as grave as they are there. Those of checks that
    /// the board's own project turns off go.
    pub fn mark(&self, findings: &mut Vec<Finding>) {
        findings.retain_mut(|f| {
            let Some(by_itself) = &f.identity.by_itself else {
                return true;
            };
            let boards = &self.design.boards;
            let Some(id) = boards.iter().position(|b| b.name == f.board) else {
                return true;
            };
            let board = BoardId::from_index(id);
            let Some((name, def)) = def_of(&self.opts.config, self.design, board) else {
                return true;
            };
            let same = self.boards.get(name).and_then(|own| own.get(by_itself));
            let of_linked = &def.project.config;
            // A severity that a project file sets says nothing of the circuit
            let is_set = [&self.opts.config, of_linked]
                .iter()
                .any(|c| c.severity.contains_key(&f.check));
            let known = same.into_iter().flatten().find(|own| {
                own.states == f.states
                    && own.confidence == f.confidence
                    && (is_set || own.severity <= f.severity)
            });
            let Some(known) = known else {
                return true;
            };
            f.linked_own = true;
            f.severity = known.severity;
            f.toned_down.clone_from(&known.toned_down);
            f.input_hash.clone_from(&known.input_hash);
            !of_linked.disabled.contains(&f.check)
        });
    }
}

/// The findings of one linked board by itself, by fingerprint
fn check(
    checks: &[&'static dyn Check],
    board: &Board,
    def: &LinkedDef,
    opts: &RunOptions,
) -> BTreeMap<String, Vec<Finding>> {
    let design = Design {
        boards: vec![board.clone()],
        links: Vec::new(),
    };
    let config = alone(&opts.config, def);
    let variant = opts.variant.as_deref();
    let (design, _) = engine::applied(&design, &config, variant);
    let variant = variant.and_then(|v| design.boards[0].variant_by_name(v));
    let cx =
        Ctx::new(&design, BoardId(0), variant, &config).with_parts(def.project.parts.as_deref());
    let mut found: BTreeMap<String, Vec<Finding>> = BTreeMap::new();
    for f in engine::findings_of(&cx, checks) {
        found.entry(f.fingerprint.clone()).or_default().push(f);
    }
    found
}

/// Gives a finding of a check that ran on the linked `board` alone its identity there
pub(crate) fn identify(f: &mut Finding, design: &Design, board: BoardId, opts: &RunOptions) {
    if let Some((_, def)) = def_of(&opts.config, design, board) {
        f.identity.is_unqualified = true;
        f.identity.by_itself = names::by_itself(f, design, board, def);
    }
}
