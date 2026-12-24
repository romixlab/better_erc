//! `BOM-20` MPN on the board but not in the parts snapshot

use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::{PartId, natural_cmp};
use erc_parts::lock::PartKey;
use erc_parts::mpn::mpn_entries;
use std::collections::BTreeMap;

pub struct Bom20;

static META: CheckMeta = CheckMeta {
    id: "BOM-20",
    category: "BOM",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartsLock],
    overlaps: &[],
    params: &[],
};

impl Check for Bom20 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Every MPN field of the fitted parts in the variant checked, with the maker beside it, against the
    /// snapshot's parts: one finding for the MPNs (and makers) the snapshot lacks on the same parts. The checks that
    /// read part facts judge such an MPN on nothing, so it would slip through unreviewed.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(lock) = cx.parts() else {
            return Vec::new();
        };
        let b = cx.board();
        let view = cx.view();
        let mut missing: BTreeMap<PartKey, Vec<PartId>> = BTreeMap::new();
        for p in view.fitted_components() {
            for e in mpn_entries(view, p) {
                let key = e.key();
                if lock.part_of(&key).is_none() {
                    let parts = missing.entry(key).or_default();
                    if !parts.contains(&p) {
                        parts.push(p);
                    }
                }
            }
        }
        // One set of parts carries all its missing MPNs: one finding, not one per second source
        let mut by_parts: BTreeMap<Vec<PartId>, Vec<String>> = BTreeMap::new();
        for (key, parts) in missing {
            by_parts.entry(parts).or_default().push(key.describe());
        }
        by_parts
            .into_iter()
            .map(|(mut parts, mpns)| {
                let (noun, are, their) = match mpns.len() {
                    1 => ("MPN", "is", "its"),
                    _ => ("MPNs", "are", "their"),
                };
                parts.sort_by(|a, c| natural_cmp(&b.part(*a).designator, &b.part(*c).designator));
                let names: Vec<&str> = parts
                    .iter()
                    .map(|p| b.part(*p).designator.as_str())
                    .collect();
                cx.finding(&META)
                    .parts(parts.iter().copied())
                    .message(format!(
                        "{noun} {} on {} {are} not in the parts snapshot: {their} facts and footprint reviews are not \
                         checked",
                        and_list(&mpns),
                        names.join(", ")
                    ))
                    .fix("run `berc parts refresh` and commit parts.lock.toml")
                    .build()
            })
            .collect()
    }
}

inventory::submit!(Registered(&Bom20));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{report_with, with_lock};

    // The snapshot lists no part. R1 has three order codes, R2 and R3 the same two, R4 one of those two.
    #[test]
    fn one_finding_per_set_of_parts() {
        let sch = "bom-20_second_sources";
        let report = report_with(&Bom20, sch, &with_lock(sch));
        let mut messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        messages.sort_unstable();
        let unchecked = "facts and footprint reviews are not checked";
        assert_eq!(
            messages,
            [
                format!(
                    "MPN ERJ-2RKF1001X on R2, R3 is not in the parts snapshot: its {unchecked}"
                ),
                format!(
                    "MPN RC0402FR-071KL on R2, R3, R4 is not in the parts snapshot: its {unchecked}"
                ),
                format!(
                    "MPNs CRCW040210K0FKED, ERJ-2RKF1002X and RC0402FR-0710KL on R1 are not in the parts snapshot: \
                     their {unchecked}"
                ),
            ]
        );
    }
}
