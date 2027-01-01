//! `NAME-12` Unannotated or duplicate reference designator

use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_model::{PartId, SheetId, UnitPlacement};
use std::collections::{BTreeMap, BTreeSet};

pub struct Name12;

static META: CheckMeta = CheckMeta {
    id: "NAME-12",
    category: "NAME",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph],
    overlaps: &[],
    params: &[],
};

/// The sheets that the copies of one placed symbol are on: the sheet is used several times, and the symbol has the same
/// designator on each. `None` for symbols that were placed one by one.
fn copies(cx: &Ctx, placed: &[&UnitPlacement]) -> Option<Vec<SheetId>> {
    let b = cx.board();
    let first = placed.first()?;
    let sheets: BTreeSet<SheetId> = placed.iter().map(|u| u.sheet).collect();
    let is_copy = |u: &&UnitPlacement| {
        !u.uuid.is_empty()
            && u.uuid == first.uuid
            && b.sheet(u.sheet).file == b.sheet(first.sheet).file
    };
    (sheets.len() == placed.len() && placed.iter().all(is_copy))
        .then(|| sheets.into_iter().collect())
}

/// The parts of a reused sheet whose copies have the same designators, one finding for the sheets that share them
fn shared_by_copies(cx: &Ctx, sheets: &[SheetId], parts: &BTreeSet<PartId>) -> Finding {
    let b = cx.board();
    let paths: Vec<String> = sheets.iter().map(|s| b.sheet_path(*s)).collect();
    let file = sheets.first().map_or("", |s| b.sheet(*s).file.as_str());
    cx.finding(&META)
        .parts(parts.iter().copied())
        .key(paths.join("\n"))
        .message(format!(
            "The sheets {} are copies of {file} with the same designators: {} each stand for {} parts",
            and_list(&paths),
            designators(cx, parts.iter().copied()),
            sheets.len()
        ))
        .fix(
            "annotate the copies, or give each sheet a Reference Suffix of its own; a netlist or BOM merges the parts \
             into one",
        )
        .build()
}

/// What is wrong with the designators of one copy of a reused sheet
#[derive(Default)]
struct OffSuffix {
    /// Parts without the suffix of their sheet
    bare: BTreeSet<PartId>,
    /// Parts with another number than in the first copy, and the parts there
    renumbered: BTreeSet<PartId>,
    first: BTreeSet<PartId>,
}

/// The designators that do not fit their reused sheet, where the project numbers its copies by suffix: each copy has the
/// numbers of the first, with its own suffix behind them. A symbol of several units is left out, as its units may be on
/// sheets with other suffixes.
fn off_suffix(cx: &Ctx) -> BTreeMap<SheetId, OffSuffix> {
    let b = cx.board();
    let mut out: BTreeMap<SheetId, OffSuffix> = BTreeMap::new();
    let annotation = b.settings.annotation.iter();
    let by_suffix = annotation
        .filter(|p| p.key == "reused_sheet_suffixes")
        .any(|p| p.value.get().is_some_and(|v| v == "true"));
    if !by_suffix {
        return out;
    }
    // The copies of each symbol, by its file and UUID, in the order of the sheets
    let mut symbols: BTreeMap<(&str, &str), BTreeMap<SheetId, PartId>> = BTreeMap::new();
    for p in cx.components() {
        let part = b.part(p);
        let several = part.symbol.is_some_and(|s| b.symbols[s.index()].units > 1);
        if let [unit] = part.units.as_slice()
            && !several
            && !unit.uuid.is_empty()
            && !part.designator.ends_with('?')
        {
            symbols
                .entry((&b.sheet(unit.sheet).file, &unit.uuid))
                .or_default()
                .insert(unit.sheet, p);
        }
    }
    let base = |sheet: SheetId, part: PartId| {
        let suffix = &b.sheet(sheet).ref_suffix;
        b.part(part).designator.strip_suffix(suffix.as_str())
    };
    for copies in symbols.values() {
        // A suffix made of a text variable is not known
        let is_known = |s: &SheetId| !b.sheet(*s).ref_suffix.contains("${");
        if copies.len() < 2 || !copies.keys().all(is_known) {
            continue;
        }
        let Some((&first_sheet, &first)) = copies.first_key_value() else {
            continue;
        };
        for (&sheet, &part) in copies {
            match (base(sheet, part), base(first_sheet, first)) {
                (None, _) => {
                    out.entry(sheet).or_default().bare.insert(part);
                }
                (Some(own), Some(other)) if own != other => {
                    let off = out.entry(sheet).or_default();
                    off.renumbered.insert(part);
                    off.first.insert(first);
                }
                _ => {}
            }
        }
    }
    out
}

fn suffix_finding(cx: &Ctx, sheet: SheetId, off: &OffSuffix) -> Finding {
    let b = cx.board();
    let suffix = &b.sheet(sheet).ref_suffix;
    let mut said = Vec::new();
    if !off.bare.is_empty() {
        let bare = designators(cx, off.bare.iter().copied());
        said.push(format!("{bare} without its suffix {suffix}"));
    }
    if !off.renumbered.is_empty() {
        said.push(format!(
            "{} with other numbers than the first copy has ({})",
            designators(cx, off.renumbered.iter().copied()),
            designators(cx, off.first.iter().copied())
        ));
    }
    let mut finding = cx.finding(&META);
    if let Some(project) = b.settings.annotation.iter().find_map(|p| p.value.resolve()) {
        finding = finding.fact("annotation", "by sheet suffix", project.source.clone());
    }
    finding
        .parts(off.bare.union(&off.renumbered).copied())
        .related_parts(off.first.iter().copied())
        .severity(Severity::Warning)
        .message(format!(
            "The project numbers reused sheets by suffix, and the sheet {} has {}",
            b.sheet_path(sheet),
            said.join(", and ")
        ))
        .fix("annotate the schematic again, so that the copies of a part differ only by the suffix")
        .build()
}

impl Check for Name12 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Designators ending in `?` (never annotated), and a designator placed twice for one unit: the importer
    /// joins symbols of one designator into one part, so two placements of the same unit are two parts sharing it. The
    /// copies of a reused sheet with the same designators are one finding. Where the project numbers reused sheets by
    /// suffix, the designators that do not follow that are a warning per sheet.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        let mut reused: BTreeMap<Vec<SheetId>, BTreeSet<PartId>> = BTreeMap::new();
        for p in cx.components() {
            let part = b.part(p);
            if part.designator.ends_with('?') {
                out.push(
                    cx.finding(&META)
                        .part(p)
                        .message(format!(
                            "{} ({}) is not annotated",
                            part.designator,
                            b.field(p, "Value", cx.variant).unwrap_or(&part.lib_id)
                        ))
                        .fix("annotate the schematic (keep existing numbers on later revisions)")
                        .build(),
                );
                continue;
            }
            let mut units: BTreeMap<u32, Vec<&UnitPlacement>> = BTreeMap::new();
            for u in &part.units {
                units.entry(u.unit).or_default().push(u);
            }
            for (unit, placed) in units {
                if placed.len() < 2 {
                    continue;
                }
                if let Some(sheets) = copies(cx, &placed) {
                    reused.entry(sheets).or_default().insert(p);
                    continue;
                }
                let sheets: Vec<String> = placed.iter().map(|u| b.sheet_path(u.sheet)).collect();
                let unit = if part.units.iter().any(|u| u.unit != unit) {
                    format!(" unit {unit}")
                } else {
                    String::new()
                };
                out.push(
                    cx.finding(&META)
                        .part(p)
                        .message(format!(
                            "{}{unit} is placed {} times (on {}): two parts share one designator",
                            part.designator,
                            sheets.len(),
                            sheets.join(", ")
                        ))
                        .fix("re-annotate the duplicates; a netlist or BOM merges them into one part")
                        .build(),
                );
            }
        }
        out.extend(
            reused
                .iter()
                .map(|(sheets, parts)| shared_by_copies(cx, sheets, parts)),
        );
        out.extend(
            off_suffix(cx)
                .iter()
                .map(|(sheet, off)| suffix_finding(cx, *sheet, off)),
        );
        out
    }
}

inventory::submit!(Registered(&Name12));

#[cfg(test)]
mod tests {
    #[test]
    fn unannotated_and_duplicates() {
        assert_eq!(
            crate::testing::fingerprints(&super::Name12, "name-12_designators"),
            ["NAME-12:part C5", "NAME-12:part R?"]
        );
    }

    /// The project numbers reused sheets by suffix. CH1 is right; CH2 has R5_B for R2_A, and C1 without its suffix.
    /// CH3 and CH4 have the same suffix, so each part of them is there twice.
    #[test]
    fn reused_sheets() {
        assert_eq!(
            crate::testing::fingerprints(&super::Name12, "name-12_reused_sheets"),
            [
                "NAME-12:part C1_C|part R1_C|part R2_C",
                "NAME-12:part C1|part R5_B",
            ]
        );
    }
}
