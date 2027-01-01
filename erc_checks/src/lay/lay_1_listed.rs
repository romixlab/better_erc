//! `LAY-1` on a file of another tool: what of a placement file, and of the values in an exchange file, can be held
//! against the schematic

use super::lay_1::{META, NAMED_MAX};
use crate::text::{designators, first_of};
use crate::{Ctx, Finding, Severity};
use erc_analysis::board::body::file_source;
use erc_analysis::class::designator_prefix;
use erc_analysis::fab_list::{self, ListKind};
use erc_analysis::package::{Mount, Package};
use erc_model::layout::{Footprint, Layout, Side};
use erc_model::{
    PartClass, PartId, Provenance, Subject, Unit, Value, ValueWarning, View, natural_cmp,
};
use std::collections::{BTreeMap, BTreeSet};

/// How far two values may differ as fractions and be the same one written differently
const SAME_VALUE: f64 = 1e-6;

/// How many digits the code on a resistor has (`103` is 10 kΩ)
const CODE_DIGITS: std::ops::RangeInclusive<usize> = 3..=4;

/// Whether a number without a multiplier and a unit may be meant in another way than in the base unit: `104` on a
/// capacitor is 100 nF, `0.1` is 0.1 µF, and `103` on a resistor may be 103 Ω or 10 kΩ
fn is_ambiguous(text: &str, unit: Unit, value: f64) -> bool {
    let first = text.split_whitespace().next().unwrap_or("");
    let is_bare = first.parse::<f64>() == Ok(value)
        && Value::read(text, None).value.quantity().is_none();
    let is_code =
        CODE_DIGITS.contains(&first.len()) && first.bytes().all(|b| b.is_ascii_digit());
    is_bare && (unit != Unit::Ohm || is_code)
}

/// The quantity in the value column of a file, in the unit of its kind of part. `None` for a part number, for a text
/// with words that the value does not explain (`0402 10k`), and for a bare number that may be a code.
fn listed_value(text: &str, unit: Unit) -> Option<f64> {
    let read = Value::read(text, Some(unit));
    let clear = !read
        .warnings
        .iter()
        .any(|w| matches!(w, ValueWarning::Trailing(_)))
        && read.ratings.iter().all(|r| r.unit != unit);
    let quantity = read.value.quantity()?;
    (clear && quantity.unit == unit && !is_ambiguous(text, unit, quantity.value))
        .then_some(quantity.value)
}

/// The parts whose value is another quantity in the file than in the schematic, one finding for each pair of values.
/// Tools write a part number or a comment where KiCad has the value, so a text is never held against a text. The file
/// may be of any variant, so a value that one of them has is right.
pub(super) fn other_quantities(
    cx: &Ctx,
    layout: &Layout,
    placed: &BTreeMap<PartId, &Footprint>,
) -> Vec<Finding> {
    let views = cx.exported_views();
    let mut groups: BTreeMap<(&str, &str), Vec<PartId>> = BTreeMap::new();
    for (part, f) in placed {
        let Some(unit) = cx.classes().get(*part).value_unit() else {
            continue;
        };
        let Some(there) = listed_value(&f.value, unit) else {
            continue;
        };
        let differs = |schematic: &str| {
            listed_value(schematic, unit)
                .is_some_and(|here| (here - there).abs() > here.abs().max(there.abs()) * SAME_VALUE)
        };
        let text = |view: &View<'_>| view.value_text(*part).is_some_and(differs);
        let schematic = cx.view().value_text(*part).unwrap_or("").trim();
        if views.iter().all(text) {
            groups
                .entry((schematic, f.value.trim()))
                .or_default()
                .push(*part);
        }
    }
    groups
        .into_iter()
        .map(|((schematic, listed), parts)| {
            let stated = cx.view().field_fact(parts[0], "Value");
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

/// The parts that a machine places in every variant the file may be of, and that a placement file does not list. A file of
/// one side says nothing on the other one: a note names the parts then.
fn not_listed(cx: &Ctx, layout: &Layout, placed: &BTreeMap<PartId, &Footprint>) -> Option<Finding> {
    let b = cx.board();
    let views = cx.exported_views();
    let is_placed = |p: &PartId| {
        let class = cx.classes().get(*p);
        let is_listed =
            |v: &View<'_>| v.in_bom(*p) && v.flag(*p, "in_pos_files") != Some(false);
        let smd = Package::of(b, *p).and_then(|k| k.mount) == Some(Mount::Smd);
        smd && views.iter().all(is_listed)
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
fn strangers(cx: &Ctx, layout: &Layout, placed: &BTreeMap<PartId, &Footprint>) -> Option<Finding> {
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
            .fix(
                "delete the parts when updating the board from the schematic, or add their symbols",
            )
            .build(),
    )
}

/// Whether `BOM-24` holds the parts of this file against the schematic: one of its placement files lists them all. The
/// layout has the name of its file only, and two exports in two directories may share it.
fn is_read_by_bom_24(cx: &Ctx, layout: &Layout) -> bool {
    let Some(Ok(files)) = cx.path_files("BOM-24.files") else {
        return false;
    };
    let lists = files
        .into_iter()
        .filter_map(|(_, text)| fab_list::read(text));
    lists.filter(|l| l.kind == ListKind::Placement).any(|l| {
        let rows = l.rows.iter().flat_map(|r| &r.designators);
        let listed: BTreeSet<&str> = rows.map(String::as_str).collect();
        let mut own = layout.footprints.iter();
        own.all(|f| listed.contains(f.reference.as_str()))
    })
}

/// A placement file against the schematic: which parts it lists, and their values. Which parts a file lists is left to
/// `BOM-24` where that reads it. A file of which less than half of the rows are parts of the schematic is of another
/// design; the file of a panel has several rows for each part.
pub(super) fn placement(
    cx: &Ctx,
    layout: &Layout,
    placed: &BTreeMap<PartId, &Footprint>,
) -> Vec<Finding> {
    let rows = layout.footprints.iter();
    let known = rows.filter(|f| f.part.is_some()).count();
    if known * 2 < layout.footprints.len() {
        cx.note(format!(
            "LAY-1: {} has {} rows, and {known} of them are parts of the schematic: not compared, as it seems to be of \
             another design",
            layout.file,
            layout.footprints.len()
        ));
        return Vec::new();
    }
    let mut out = other_quantities(cx, layout, placed);
    if !is_read_by_bom_24(cx, layout) {
        out.extend(not_listed(cx, layout, placed));
        out.extend(strangers(cx, layout, placed));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::listed_value;
    use crate::testing::{Row, netlist};
    use crate::{Report, RunOptions, run_with};
    use erc_import::Registry;
    use erc_model::{
        Design, Fact, Facts, Field, ImportOptions, MemFiles, PartFlags, PartVariant, Provenance,
        Source, Unit, Variant, VariantId,
    };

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
            part.fields.push(Field::new(
                "Footprint",
                Fact::new(footprint.to_owned(), source),
            ));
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

    /// The report on this design with the placement files of `BOM-24`, by path and text
    fn report_of(design: &Design, variant: Option<&str>, exports: &[(&str, &str)]) -> Report {
        let mut options = RunOptions {
            variant: variant.map(str::to_owned),
            ..RunOptions::default()
        };
        for (path, text) in exports {
            let paths = options.config.paths.entry("BOM-24.files".to_owned());
            paths.or_default().push((*path).to_owned());
            let text = format!("Ref,Val,Package,PosX,PosY,Rot,Side\n{text}");
            options.config.files.insert((*path).to_owned(), text);
        }
        run_with(&[&super::super::lay_1::Lay1], design, &options).unwrap()
    }

    fn messages(report: &Report) -> Vec<&str> {
        let mut out: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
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
        let other =
            report("R1,1k,R_0603,1,1,0,top\nR20,1k,R_0603,2,1,0,top\nR21,1k,R_0603,3,1,0,bottom\n");
        assert!(messages(&other).is_empty());
        assert!(said(&other, "another design"));
    }

    /// Every part but R3, on both sides
    const WITHOUT_R3: &str = "R1,10k,R_0603,1,1,0,top\nR2,4.7k,R_0603,2,1,0,top\n\
                              R4,100R,R_0603,3,1,0,bottom\nC1,100nF,C_0603,4,1,0,top\n";

    // Variant Lite: R3 is not fitted and R1 is 22k. Its file is right for it, and may be meant when no variant is named.
    #[test]
    fn a_file_of_a_variant() {
        let source = || Provenance::Manual { who: "t".into() };
        let of_lite = WITHOUT_R3.replace("R1,10k", "R1,22k");
        let mut design = joined(&of_lite);
        let board = &mut design.boards[0];
        board.variants.push(Variant {
            name: "Lite".to_owned(),
            description: None,
        });
        for part in &mut board.parts {
            let mut flags = PartFlags::default();
            let mut fields = Vec::new();
            match part.designator.as_str() {
                "R3" => flags.dnp = Facts::one(Fact::new(true, source())),
                "R1" => {
                    fields.push(Field::new("Value", Fact::new("22k".to_owned(), source())));
                }
                _ => continue,
            }
            part.variants.push(PartVariant {
                variant: VariantId::from_index(0),
                flags,
                fields,
                symbol: None,
                pin_map: Default::default(),
            });
        }
        for variant in [Some("Lite"), None] {
            let report = report_of(&design, variant, &[]);
            assert!(messages(&report).is_empty(), "{:?}", messages(&report));
        }
        // Without the variant both are faults
        assert_eq!(
            messages(&report(&of_lite)),
            [
                "R1: 10k in the schematic, 22k in pos.csv",
                "in the schematic, not in pos.csv: R3",
            ]
        );
    }

    // The file in another directory is that of BOM-24, which reports R3; another file of the same name is not (R3 here)
    #[test]
    fn a_file_that_bom_24_reads() {
        let design = joined(WITHOUT_R3);
        let same = report_of(&design, None, &[("fab/pos.csv", WITHOUT_R3)]);
        assert!(messages(&same).is_empty(), "{:?}", messages(&same));
        let old = "R1,10k,R_0603,1,1,0,top\n";
        let other = report_of(&design, None, &[("old/pos.csv", old)]);
        assert_eq!(messages(&other), ["in the schematic, not in pos.csv: R3"]);
        // BOM-24 does not look at the values of a placement file
        let wrong = WITHOUT_R3.replace("R2,4.7k", "R2,10k");
        let values = report_of(&joined(&wrong), None, &[("fab/pos.csv", &wrong)]);
        assert_eq!(
            messages(&values),
            ["R2: 4.7k in the schematic, 10k in pos.csv"]
        );
    }

    // Four boards in one file: each part has four rows, and R3 is still missing
    #[test]
    fn a_file_of_a_panel() {
        let panel = report(&WITHOUT_R3.repeat(4));
        assert!(
            messages(&panel).contains(&"in the schematic, not in pos.csv: R3"),
            "{:?}",
            messages(&panel)
        );
        assert!(
            panel
                .notes
                .iter()
                .all(|n| !n.message.contains("another design"))
        );
    }

    #[test]
    fn values_that_can_be_compared() {
        let ohms = |text| listed_value(text, Unit::Ohm);
        assert_eq!(ohms("4k7"), Some(4700.0));
        assert_eq!(ohms("10k 1%"), Some(10e3));
        assert_eq!(ohms("RC0603FR-0710KL"), None);
        assert_eq!(ohms("0402 10k"), None);
        assert_eq!(ohms("10uF"), None);
        // A bare number: clear on a resistor unless it may be a code, never on a capacitor
        assert_eq!(ohms("47"), Some(47.0));
        assert_eq!(ohms("4.7"), Some(4.7));
        assert_eq!(ohms("103"), None);
        assert_eq!(ohms("1002 1%"), None);
        assert_eq!(ohms("100 Ohm"), Some(100.0));
        assert_eq!(ohms("100R"), Some(100.0));
        let farads = |text| listed_value(text, Unit::Farad);
        assert_eq!(farads("104"), None);
        assert_eq!(farads("0.1"), None);
        assert_eq!(farads("100nF"), Some(100e-9));
    }
}
