//! `LAY-1` on a file of another tool: what of a placement file, and of the values in an exchange file, can be held
//! against the schematic

use super::lay_1::{META, NAMED_MAX};
use crate::text::{designators, first_of};
use crate::{Ctx, Finding, Severity};
use erc_analysis::board::body::file_source;
use erc_analysis::class::designator_prefix;
use erc_analysis::package::{Mount, Package};
use erc_model::layout::{Footprint, Layout, Side};
use erc_model::{
    PartClass, PartId, Provenance, Subject, Unit, Value, ValueWarning, View, natural_cmp,
};
use std::collections::{BTreeMap, BTreeSet};

/// How far two values may differ as fractions and be the same one written differently
const SAME_VALUE: f64 = 1e-6;

/// The quantity in the value column of a file, in the unit of its kind of part. `None` for a part number, and for a
/// text with words that the value does not explain (`0402 10k`).
fn listed_value(text: &str, unit: Unit) -> Option<f64> {
    let read = Value::read(text, Some(unit));
    let clear = !read
        .warnings
        .iter()
        .any(|w| matches!(w, ValueWarning::Trailing(_)))
        && read.ratings.iter().all(|r| r.unit != unit);
    let quantity = read.value.quantity()?;
    (clear && quantity.unit == unit).then_some(quantity.value)
}

/// The parts whose value is another quantity in the file than in the schematic, one finding for each pair of values.
/// Tools write a part number or a comment where KiCad has the value, so a text is never held against a text.
pub(super) fn other_quantities(
    cx: &Ctx,
    layout: &Layout,
    placed: &BTreeMap<PartId, &Footprint>,
) -> Vec<Finding> {
    let base = View::base(cx.board());
    let mut groups: BTreeMap<(&str, &str), Vec<PartId>> = BTreeMap::new();
    for (part, f) in placed {
        let Some(unit) = cx.classes().get(*part).value_unit() else {
            continue;
        };
        let schematic = base.value_text(*part).unwrap_or("").trim();
        let here = listed_value(schematic, unit);
        let Some((here, there)) = here.zip(listed_value(&f.value, unit)) else {
            continue;
        };
        if (here - there).abs() > here.abs().max(there.abs()) * SAME_VALUE {
            groups
                .entry((schematic, f.value.trim()))
                .or_default()
                .push(*part);
        }
    }
    groups
        .into_iter()
        .map(|((schematic, listed), parts)| {
            let stated = base.field_fact(parts[0], "Value");
            let source = stated.map_or_else(
                || Provenance::Assumed {
                    rule: "the part's value".to_owned(),
                },
                |f| f.source.clone(),
            );
            cx.finding(&META)
                .parts(parts.iter().copied())
                .severity(Severity::Warning)
                .message(format!(
                    "{}: {schematic} in the schematic, {listed} in {}",
                    designators(cx, parts),
                    layout.file
                ))
                .fact("Value", schematic, source)
                .fact("board value", listed, file_source(layout))
                .input("schematic", schematic)
                .input("board", listed)
                .fix("update the board from the schematic and export the file again")
                .build()
        })
        .collect()
}

/// The fitted parts that a machine places and a placement file does not list. A file of one side says nothing on the
/// other one: a note names the parts then.
fn not_listed(
    cx: &Ctx,
    layout: &Layout,
    placed: &BTreeMap<PartId, &Footprint>,
) -> Option<Finding> {
    let b = cx.board();
    let base = View::base(b);
    let is_placed = |p: &PartId| {
        let class = cx.classes().get(*p);
        let smd = Package::of(b, *p).and_then(|k| k.mount) == Some(Mount::Smd);
        smd && base.fitted(*p)
            && base.in_bom(*p)
            && base.flag(*p, "in_pos_files") != Some(false)
            && !class.is_mechanical()
            && !matches!(
                class,
                PartClass::NetTie | PartClass::TestPoint | PartClass::Jumper
            )
    };
    let parts: Vec<PartId> = cx
        .components()
        .filter(|p| !placed.contains_key(p) && is_placed(p))
        .collect();
    if parts.is_empty() {
        return None;
    }
    let names = designators(cx, parts.iter().copied());
    let sides: BTreeSet<Side> = placed.values().map(|f| f.side).collect();
    if sides.len() < Side::BOTH.len() {
        cx.note(format!(
            "LAY-1: {} lists one side of the board only, so {names} may stand on the other one",
            layout.file
        ));
        return None;
    }
    Some(
        cx.finding(&META)
            .severity(Severity::Warning)
            .parts(parts)
            .message(format!("in the schematic, not in {}: {names}", layout.file))
            .fact("rows", "missing", file_source(layout))
            .fix("update the board from the schematic and export the placement file again")
            .build(),
    )
}

/// The rows of a placement file for a part that the schematic does not have. A kind of part that the schematic has none
/// of, such as the fiducials and the tooling holes of a panel, is on the board on purpose.
fn strangers(
    cx: &Ctx,
    layout: &Layout,
    placed: &BTreeMap<PartId, &Footprint>,
) -> Option<Finding> {
    let b = cx.board();
    let kinds: BTreeSet<&str> = placed
        .keys()
        .filter(|p| !cx.classes().get(**p).is_mechanical())
        .map(|p| designator_prefix(&b.part(*p).designator))
        .collect();
    let mut names: Vec<&str> = layout
        .footprints
        .iter()
        .filter(|f| f.part.is_none())
        .map(|f| f.reference.as_str())
        .filter(|r| r.ends_with(|c: char| c.is_ascii_digit()))
        .filter(|r| kinds.contains(designator_prefix(r)))
        .collect();
    if names.is_empty() {
        return None;
    }
    names.sort_by(|a, b| natural_cmp(a, b));
    names.dedup();
    Some(
        cx.finding(&META)
            .severity(Severity::Warning)
            .subject(Subject::Board(cx.board_id))
            .key("not in the schematic")
            .message(format!(
                "in {}, not in the schematic: {}",
                layout.file,
                first_of(&names, NAMED_MAX)
            ))
            .fact("rows", "without a symbol", file_source(layout))
            .input("rows", names.join(", "))
            .fix("delete the parts when updating the board from the schematic, or add their symbols")
            .build(),
    )
}

/// A placement file against the schematic: which parts it lists, and their values. A file that `BOM-24` holds against the
/// schematic is left to it. One that shares less than half of its designators with the schematic is of another design.
pub(super) fn placement(
    cx: &Ctx,
    layout: &Layout,
    placed: &BTreeMap<PartId, &Footprint>,
) -> Vec<Finding> {
    let exports = cx.config().paths.get("BOM-24.files");
    if exports.is_some_and(|files| files.iter().any(|f| *f == layout.file)) {
        return Vec::new();
    }
    if placed.len() * 2 < layout.footprints.len() {
        cx.note(format!(
            "LAY-1: {} lists {} parts and the schematic has {} of them: not compared, as it seems to be of another \
             design",
            layout.file,
            layout.footprints.len(),
            placed.len()
        ));
        return Vec::new();
    }
    let mut out = other_quantities(cx, layout, placed);
    out.extend(not_listed(cx, layout, placed));
    out.extend(strangers(cx, layout, placed));
    out
}

#[cfg(test)]
mod tests {
    use super::listed_value;
    use crate::testing::{Row, netlist};
    use crate::{Report, RunOptions, run_with};
    use erc_import::Registry;
    use erc_model::{Design, Fact, Field, ImportOptions, MemFiles, Provenance, Source, Unit};

    const PINS: &[(&str, &str, &str)] = &[("1", "passive", "A"), ("2", "passive", "B")];

    /// R1 to R4, C1, a mounting hole and a through-hole connector
    const ROWS: &[Row] = &[
        ("R1", "Device:R", "10k", PINS),
        ("R2", "Device:R", "4.7k", PINS),
        ("R3", "Device:R", "100", PINS),
        ("R4", "Device:R", "100", PINS),
        ("C1", "Device:C", "100nF", PINS),
        ("J1", "Connector:Conn_01x02", "IO", PINS),
    ];

    /// The design with the rows of a placement file as its layout
    fn joined(rows: &str) -> Design {
        let mut design = netlist(ROWS);
        let mut board = design.boards.remove(0);
        for part in &mut board.parts {
            let footprint = match &part.designator[..1] {
                "J" => "Connector_PinHeader_2.54mm:PinHeader_1x02_P2.54mm_Vertical",
                _ => "Resistor_SMD:R_0603_1608Metric",
            };
            let source = Provenance::Netlist {
                file: "t.net".into(),
            };
            part.fields
                .push(Field::new("Footprint", Fact::new(footprint.to_owned(), source)));
        }
        let text = format!("Ref,Val,Package,PosX,PosY,Rot,Side\n{rows}");
        let files = MemFiles::default().with("pos.csv", text);
        let source = Source::new("pos.csv", &files);
        let read = Registry::default()
            .import(&source, &ImportOptions::default())
            .unwrap();
        board.layout = read.design.boards.into_iter().next().unwrap().layout;
        board.source.files = vec!["t.net".into(), "pos.csv".into()];
        board.finish();
        Design::single(board)
    }

    fn report(rows: &str) -> Report {
        run_with(
            &[&super::super::lay_1::Lay1],
            &joined(rows),
            &RunOptions::default(),
        )
        .unwrap()
    }

    fn messages(report: &Report) -> Vec<&str> {
        let mut out: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.message.as_str())
            .collect();
        out.sort_unstable();
        out
    }

    // R2 has another value, R3 is not listed, R9 is in no schematic. C1 has a part number for its value and FID1 is of a
    // kind that the schematic has none of (both right); J1 is not placed by a machine (right).
    #[test]
    fn a_placement_file_out_of_step() {
        let report = report(
            "R1,10 kOhm,R_0603,1,1,0,top\nR2,10k,R_0603,2,1,0,top\nR4,100R,R_0603,3,1,0,bottom\n\
             C1,CL10B104,C_0603,4,1,0,top\nR9,1k,R_0603,5,1,0,top\nFID1,,Fiducial,6,1,0,top\n",
        );
        assert_eq!(
            messages(&report),
            [
                "R2: 4.7k in the schematic, 10k in pos.csv",
                "in pos.csv, not in the schematic: R9",
                "in the schematic, not in pos.csv: R3",
            ]
        );
    }

    #[test]
    fn a_file_of_one_side_or_of_another_design() {
        let one_side = report("R1,10k,R_0603,1,1,0,top\nR2,4.7k,R_0603,2,1,0,top\n");
        assert!(messages(&one_side).is_empty());
        let said = |r: &Report, part: &str| r.notes.iter().any(|n| n.message.contains(part));
        assert!(said(&one_side, "one side of the board only"));
        let other = report(
            "R1,1k,R_0603,1,1,0,top\nR20,1k,R_0603,2,1,0,top\nR21,1k,R_0603,3,1,0,bottom\n",
        );
        assert!(messages(&other).is_empty());
        assert!(said(&other, "another design"));
    }

    #[test]
    fn values_that_can_be_compared() {
        let ohms = |text| listed_value(text, Unit::Ohm);
        assert_eq!(ohms("4k7"), Some(4700.0));
        assert_eq!(ohms("10k 1%"), Some(10e3));
        assert_eq!(ohms("RC0603FR-0710KL"), None);
        assert_eq!(ohms("0402 10k"), None);
        assert_eq!(ohms("10uF"), None);
    }
}
