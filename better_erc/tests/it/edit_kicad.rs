//! The operations on a KiCad sheet file, on a copy.

use better_erc::Project;
use better_erc::edit::{Document, History, ItemId, KicadSheet, Operation, Refusal};
use better_erc::kicad::lock::lock_path;
use better_erc::model::Pt;
use better_erc::model::geometry::HAlign;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const SHEET: &str = "test_schematics/sources/i2c-2_multiple_pull_ups.kicad_sch";

/// R501, upright, its fields to the right of it
const R501: &str = "42f93148-02c1-4f66-8354-6ea0a1f80af6";
const R502: &str = "9b9a829e-e02d-42ce-a29f-62744f38b405";
/// Q503, turned by 90 degrees and mirrored
const Q503: &str = "739b1668-d67f-4347-80d3-1fd864342266";
/// A power symbol whose fields KiCad placed
const POWER: &str = "0569f1a0-701c-4291-8025-5746b95aed69";

/// The text of the test schematic
fn original() -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(SHEET);
    std::fs::read_to_string(file).unwrap()
}

/// A sheet file with this text, alone in a directory of the test
fn sheet(test: &str, text: &str) -> KicadSheet {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("edit-kicad-{test}"));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sheet.kicad_sch");
    std::fs::write(&file, text).unwrap();
    KicadSheet::new(&file, &file)
}

fn text(sheet: &KicadSheet) -> String {
    std::fs::read_to_string(sheet.file()).unwrap()
}

/// The names of the files beside the sheet, with it
fn files(sheet: &KicadSheet) -> Vec<PathBuf> {
    let dir = sheet.file().parent().unwrap();
    let entries = std::fs::read_dir(dir).unwrap();
    entries.map(|e| e.unwrap().path()).collect()
}

fn move_field(symbol: &str, field: &str, by: (i64, i64)) -> Operation {
    Operation::MoveField {
        symbol: ItemId(symbol.into()),
        field: field.into(),
        by: Pt::new(by.0, by.1),
    }
}

/// Where a field is drawn, its alignment and whether it reads upwards, read back by the importer
fn drawn(sheet: &KicadSheet, symbol: &str, field: &str) -> (Pt, HAlign, bool) {
    let project = Project::open(sheet.file()).unwrap();
    let geometry = project.imported.design.boards[0].geometry.as_ref().unwrap();
    let mut symbols = geometry.sheets[0].symbols.iter();
    let symbol = symbols.find(|s| s.uuid == symbol).unwrap();
    let field = symbol.fields.iter().find(|f| f.name == field).unwrap();
    (field.text.at, field.text.halign, field.text.vertical)
}

/// The lines that differ, as they were and as they are
fn changed<'t>(before: &'t str, after: &'t str) -> Vec<(&'t str, &'t str)> {
    assert_eq!(before.lines().count(), after.lines().count());
    let lines = before.lines().zip(after.lines());
    lines
        .filter(|(b, a)| b != a)
        .map(|(b, a)| (b.trim(), a.trim()))
        .collect()
}

#[test]
fn an_operation_that_is_not_supported_is_refused_with_its_name() {
    let mut sheet = KicadSheet::new("a.kicad_sch", "a.kicad_sch");
    let refused = sheet.apply(&Operation::Remove(Vec::new()));
    assert!(matches!(
        refused,
        Err(Refusal::Unsupported("deleting items"))
    ));
}

#[test]
fn a_moved_field_changes_no_other_line() {
    let before = original();
    let mut sheet = sheet("move", &before);
    let by = (2_250_000, -1_500_000);
    let inverse = sheet.apply(&move_field(R501, "Reference", by)).unwrap();
    let after = text(&sheet);
    assert_eq!(
        changed(&before, &after),
        [("(at 109.75 51 0)", "(at 112 49.5 0)")]
    );
    let by = (-2_250_000, 1_500_000);
    assert_eq!(inverse, move_field(R501, "Reference", by));
    assert_eq!(files(&sheet), [sheet.file()], "nothing is left beside it");
}

#[test]
fn a_move_by_nothing_changes_nothing() {
    let before = original();
    let mut sheet = sheet("nothing", &before);
    let there = move_field(POWER, "Value", (1_000_000, 0));
    let back = move_field(POWER, "Value", (-1_000_000, 0));
    sheet.apply(&move_field(POWER, "Value", (0, 0))).unwrap();
    sheet.apply(&Operation::Batch(vec![there, back])).unwrap();
    assert!(text(&sheet) == before);
}

/// KiCad would place the fields again, so the flag goes with the first move
#[test]
fn a_symbol_with_a_moved_field_is_no_longer_autoplaced() {
    let before = original();
    let mut sheet = sheet("autoplaced", &before);
    let by = (0, -1_280_000);
    let inverse = sheet.apply(&move_field(POWER, "Value", by)).unwrap();
    let flag = "\t\t(fields_autoplaced yes)\n";
    let at = before.find(POWER).unwrap();
    let flag_at = before[..at].rfind(flag).unwrap();
    let mut without = before.clone();
    without.replace_range(flag_at..flag_at + flag.len(), "");
    let after = text(&sheet);
    assert_eq!(
        changed(&without, &after),
        [("(at 181.61 81.28 0)", "(at 181.61 80 0)")]
    );
    sheet.apply(&inverse).unwrap();
    assert!(text(&sheet) == before, "the flag is back");
}

/// Q503 is turned and mirrored, and its fields are aligned right
#[test]
fn a_right_aligned_field_keeps_its_justification() {
    let before = original();
    let mut sheet = sheet("right", &before);
    let (at, halign, vertical) = drawn(&sheet, Q503, "Value");
    let by = (1_250_000, 2_000_000);
    let inverse = sheet.apply(&move_field(Q503, "Value", by)).unwrap();
    let after = text(&sheet);
    assert_eq!(
        changed(&before, &after),
        [("(at 188.75 45.25 90)", "(at 190 47.25 90)")]
    );
    let moved = Pt::new(at.x + by.0, at.y + by.1);
    assert_eq!(drawn(&sheet, Q503, "Value"), (moved, halign, vertical));
    sheet.apply(&inverse).unwrap();
    assert!(text(&sheet) == before);
}

#[test]
fn a_turned_field_keeps_its_angle() {
    let before = original().replace("(at 109.75 53 0)", "(at 109.75 53 90)");
    let mut sheet = sheet("turned", &before);
    let (at, halign, vertical) = drawn(&sheet, R501, "Value");
    assert!(vertical);
    let by = (-750_000, 1_000_000);
    sheet.apply(&move_field(R501, "Value", by)).unwrap();
    let after = text(&sheet);
    assert_eq!(
        changed(&before, &after),
        [("(at 109.75 53 90)", "(at 109 54 90)")]
    );
    let moved = Pt::new(at.x + by.0, at.y + by.1);
    assert_eq!(drawn(&sheet, R501, "Value"), (moved, halign, vertical));
}

/// The flag of the placed fields, the way a number is written and the line breaks come back too
#[test]
fn the_inverse_gives_the_first_file_byte_for_byte() {
    let before = original()
        .replace("(at 109.75 53 0)", "(at 109.750 53.0 90)")
        .replace('\n', "\r\n");
    assert!(before.contains("(at 109.750 53.0 90)"));
    let mut sheet = sheet("inverse", &before);
    let mut history = History::default();
    let by = (2_250_000, -1_500_000);
    let steps = [
        move_field(R501, "Reference", by),
        move_field(R501, "Value", by),
        Operation::Batch(vec![
            move_field(R501, "Value", (1_000_000, 2_000_000)),
            move_field(POWER, "Value", by),
            move_field(R501, "Value", (3_000_000, 4_000_000)),
        ]),
    ];
    let mut texts = vec![before];
    for step in &steps {
        history.apply(&mut sheet, "Move", step).unwrap();
        texts.push(text(&sheet));
    }
    for _ in 0..2 {
        for i in (0..steps.len()).rev() {
            history.undo(&mut sheet).unwrap();
            assert!(text(&sheet) == texts[i], "undo to {i}");
        }
        for (i, step) in texts.iter().enumerate().skip(1) {
            history.redo(&mut sheet).unwrap();
            assert!(text(&sheet) == *step, "redo to {i}");
        }
    }
}

#[test]
fn an_undo_keeps_what_another_program_wrote() {
    let before = original();
    let mut sheet = sheet("others", &before);
    let by = (2_250_000, -1_500_000);
    let inverse = sheet.apply(&move_field(R501, "Reference", by)).unwrap();
    // R501's own value among them
    let theirs = |text: &str| text.replace("\"10K\"", "\"22K\"");
    std::fs::write(sheet.file(), theirs(&text(&sheet))).unwrap();
    sheet.apply(&inverse).unwrap();
    assert_ne!(theirs(&before), before);
    assert!(text(&sheet) == theirs(&before));
}

#[test]
fn a_batch_moves_all_its_fields() {
    let before = original();
    let mut sheet = sheet("batch", &before);
    let batch = Operation::Batch(vec![
        move_field(R501, "Reference", (250_000, 0)),
        Operation::Batch(vec![move_field(R501, "Value", (250_000, 1_000_000))]),
        move_field(R502, "Reference", (0, -750_000)),
        // The moves of one field add up
        move_field(R501, "Value", (1_000_000, -500_000)),
    ]);
    let inverse = sheet.apply(&batch).unwrap();
    let after = text(&sheet);
    let mut lines = changed(&before, &after);
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            ("(at 109.75 51 0)", "(at 110 51 0)"),
            ("(at 109.75 53 0)", "(at 111 53.5 0)"),
            ("(at 173.25 91.75 0)", "(at 173.25 91 0)"),
        ]
    );
    sheet.apply(&inverse).unwrap();
    assert!(text(&sheet) == before);
}

#[test]
fn a_refused_batch_changes_nothing() {
    let before = original();
    let mut sheet = sheet("refused", &before);
    let good = move_field(R501, "Value", (1_000_000, 0));
    let mut refusal = |bad: Operation| {
        let batch = Operation::Batch(vec![good.clone(), bad]);
        let refused = sheet.apply(&batch).unwrap_err();
        assert!(text(&sheet) == before, "{refused}");
        assert_eq!(files(&sheet), [sheet.file()]);
        refused
    };
    let by = (1_000_000, 0);
    assert!(matches!(
        refusal(move_field(R502, "Nothing", by)),
        Refusal::NoField { symbol, field } if symbol.0 == R502 && field == "Nothing"
    ));
    assert!(matches!(
        refusal(move_field("nobody", "Value", by)),
        Refusal::NoItem(id) if id.0 == "nobody"
    ));
    let set = Operation::SetField {
        symbol: ItemId(R502.into()),
        field: "Value".into(),
        text: "1k".into(),
    };
    assert!(matches!(
        refusal(set),
        Refusal::Unsupported("writing a field")
    ));
}

/// A lock from another computer: whether KiCad runs on this one does not matter
const LOCK: &str = r#"{"username": "someone", "hostname": "not-this-computer.invalid"}"#;

#[test]
fn a_file_open_in_kicad_is_not_changed() {
    let before = original();
    let mut sheet = sheet("locked", &before);
    std::fs::write(lock_path(sheet.file()), LOCK).unwrap();
    let to = move_field(R501, "Value", (1_000_000, 0));
    let refused = sheet.apply(&to).unwrap_err();
    let Refusal::Locked { file, owner } = &refused else {
        panic!("{refused:?}");
    };
    assert_eq!(file, sheet.file());
    assert_eq!(owner.as_deref(), Some("someone@not-this-computer.invalid"));
    assert!(text(&sheet) == before);

    std::fs::remove_file(lock_path(sheet.file())).unwrap();
    sheet.apply(&to).unwrap();
}

/// KiCad locks the root schematic alone and writes the sheets below it too
#[test]
fn a_sheet_of_a_design_open_in_kicad_is_not_changed() {
    let before = original();
    let file = sheet("root", &before).file().to_owned();
    let root = file.with_file_name("root.kicad_sch");
    std::fs::write(&root, &before).unwrap();
    let mut sheet = KicadSheet::new(&file, &root);
    std::fs::write(lock_path(&root), LOCK).unwrap();
    let to = move_field(R501, "Value", (1_000_000, 0));
    let refused = sheet.apply(&to).unwrap_err();
    assert!(
        matches!(&refused, Refusal::Locked { file, .. } if *file == root),
        "{refused:?}"
    );
    assert!(text(&sheet) == before);

    std::fs::remove_file(lock_path(&root)).unwrap();
    sheet.apply(&to).unwrap();
    assert!(text(&sheet) != before);
}

#[test]
fn a_write_protected_file_is_not_replaced() {
    let before = original();
    let mut sheet = sheet("protected", &before);
    let first = std::fs::metadata(sheet.file()).unwrap().permissions();
    let mut protected = first.clone();
    protected.set_readonly(true);
    std::fs::set_permissions(sheet.file(), protected).unwrap();
    let to = move_field(R501, "Value", (1_000_000, 0));
    let refused = sheet.apply(&to).unwrap_err();
    assert!(
        matches!(&refused, Refusal::Io { error, .. } if error.kind() == ErrorKind::PermissionDenied),
        "{refused:?}"
    );
    assert!(text(&sheet) == before);
    assert_eq!(files(&sheet), [sheet.file()]);

    std::fs::set_permissions(sheet.file(), first).unwrap();
    sheet.apply(&to).unwrap();
}

/// KiCad 9 writes the word `private` before the name of a private field
#[test]
fn a_private_field_is_moved_by_its_name() {
    let private = |text: &str, name: &str| {
        let old = format!("(property \"{name}\" ");
        let at = text.find(R501).unwrap();
        let at = at + text[at..].find(&old).unwrap();
        let mut text = text.to_owned();
        text.replace_range(
            at..at + old.len(),
            &format!("(property private \"{name}\" "),
        );
        text
    };
    let before = private(&private(&original(), "Reference"), "Value");
    let mut sheet = sheet("private", &before);
    let (at, halign, vertical) = drawn(&sheet, R501, "Value");
    let by = (2_250_000, 0);
    let inverse = sheet.apply(&move_field(R501, "Value", by)).unwrap();
    assert_eq!(
        changed(&before, &text(&sheet)),
        [("(at 109.75 53 0)", "(at 112 53 0)")]
    );
    let moved = Pt::new(at.x + by.0, at.y + by.1);
    assert_eq!(drawn(&sheet, R501, "Value"), (moved, halign, vertical));
    sheet.apply(&inverse).unwrap();
    assert!(text(&sheet) == before);
}

#[test]
fn a_uuid_that_is_there_twice_is_refused() {
    let before = original().replace(R502, R501);
    let mut sheet = sheet("shared", &before);
    let refused = sheet.apply(&move_field(R501, "Value", (1_000_000, 0)));
    assert!(matches!(refused, Err(Refusal::SharedId(id)) if id.0 == R501));
    assert!(text(&sheet) == before);
}
