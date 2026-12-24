//! The operations on a KiCad sheet file, on a copy.

use better_erc::Project;
use better_erc::edit::{Document, FieldSpot, History, ItemId, KicadSheet, Operation, Refusal};
use better_erc::kicad::lock::lock_path;
use better_erc::model::Pt;
use better_erc::model::geometry::HAlign;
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
    KicadSheet::new(file)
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

fn spot(x: i64, y: i64, halign: HAlign) -> FieldSpot {
    FieldSpot {
        at: Pt::new(x, y),
        halign,
    }
}

fn move_field(symbol: &str, field: &str, to: FieldSpot) -> Operation {
    Operation::MoveField {
        symbol: ItemId(symbol.into()),
        field: field.into(),
        to,
    }
}

/// Where a field is drawn, read back by the importer
fn drawn(sheet: &KicadSheet, symbol: &str, field: &str) -> FieldSpot {
    let project = Project::open(sheet.file()).unwrap();
    let geometry = project.imported.design.boards[0].geometry.as_ref().unwrap();
    let mut symbols = geometry.sheets[0].symbols.iter();
    let symbol = symbols.find(|s| s.uuid == symbol).unwrap();
    let field = symbol.fields.iter().find(|f| f.name == field).unwrap();
    assert!(!field.text.vertical);
    FieldSpot {
        at: field.text.at,
        halign: field.text.halign,
    }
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
    let mut sheet = KicadSheet::new("a.kicad_sch");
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
    let to = spot(112_000_000, 49_500_000, HAlign::Right);
    let inverse = sheet.apply(&move_field(R501, "Reference", to)).unwrap();
    assert_eq!(
        changed(&before, &text(&sheet)),
        [
            ("(at 109.75 51 0)", "(at 112 49.5 0)"),
            ("(justify left)", "(justify right)"),
        ]
    );
    assert_eq!(drawn(&sheet, R501, "Reference"), to);
    let from = spot(109_750_000, 51_000_000, HAlign::Left);
    assert_eq!(inverse, move_field(R501, "Reference", from));
    assert_eq!(files(&sheet), [sheet.file()], "nothing is left beside it");
}

/// KiCad would place the fields again, so the flag goes with the first move
#[test]
fn a_symbol_with_a_moved_field_is_no_longer_autoplaced() {
    let before = original();
    let mut sheet = sheet("autoplaced", &before);
    let to = spot(181_610_000, 80_000_000, HAlign::Center);
    let inverse = sheet.apply(&move_field(POWER, "Value", to)).unwrap();
    let flag = "\t\t(fields_autoplaced yes)\n";
    let at = before.find(POWER).unwrap();
    let flag_at = before[..at].rfind(flag).unwrap();
    let mut without = before.clone();
    without.replace_range(flag_at..flag_at + flag.len(), "");
    assert_eq!(
        changed(&without, &text(&sheet)),
        [("(at 181.61 81.28 0)", "(at 181.61 80 0)")]
    );
    sheet.apply(&inverse).unwrap();
    assert!(text(&sheet) == before, "the flag is back");
}

#[test]
fn a_field_of_a_turned_and_mirrored_symbol_goes_where_it_was_told() {
    let before = original();
    let mut sheet = sheet("turned", &before);
    let was = drawn(&sheet, Q503, "Value");
    for halign in [HAlign::Left, HAlign::Center, HAlign::Right] {
        let to = spot(190_000_000, 47_250_000, halign);
        let inverse = sheet.apply(&move_field(Q503, "Value", to)).unwrap();
        assert_eq!(inverse, move_field(Q503, "Value", was));
        assert_eq!(drawn(&sheet, Q503, "Value"), to);
        sheet.apply(&inverse).unwrap();
        assert!(text(&sheet) == before, "{halign:?}");
    }
}

/// What a place does not say (a vertical justification, a turned text, the line breaks) comes back too
#[test]
fn the_inverse_gives_the_first_file_byte_for_byte() {
    let before = original()
        .replace("(justify left)", "(justify left bottom)")
        .replace("(at 109.75 53 0)", "(at 109.750 53.0 90)")
        .replace('\n', "\r\n");
    assert!(before.contains("(at 109.750 53.0 90)"));
    let mut sheet = sheet("inverse", &before);
    let mut history = History::default();
    let to = spot(112_000_000, 49_500_000, HAlign::Center);
    let steps = [
        move_field(R501, "Reference", to),
        move_field(R501, "Value", to),
        Operation::Batch(vec![
            move_field(R501, "Value", spot(1_000_000, 2_000_000, HAlign::Left)),
            move_field(POWER, "Value", to),
            move_field(R501, "Value", spot(3_000_000, 4_000_000, HAlign::Right)),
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
        for i in 1..=steps.len() {
            history.redo(&mut sheet).unwrap();
            assert!(text(&sheet) == texts[i], "redo to {i}");
        }
    }
}

#[test]
fn an_undo_keeps_what_another_program_wrote() {
    let before = original();
    let mut sheet = sheet("others", &before);
    let to = spot(112_000_000, 49_500_000, HAlign::Right);
    let inverse = sheet.apply(&move_field(R501, "Reference", to)).unwrap();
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
    let to = [
        spot(112_000_000, 49_500_000, HAlign::Right),
        spot(112_000_000, 51_500_000, HAlign::Right),
        spot(175_000_000, 91_000_000, HAlign::Left),
    ];
    let batch = Operation::Batch(vec![
        move_field(R501, "Reference", to[0]),
        Operation::Batch(vec![move_field(R501, "Value", to[1])]),
        move_field(R502, "Reference", to[2]),
    ]);
    let inverse = sheet.apply(&batch).unwrap();
    assert_eq!(drawn(&sheet, R501, "Reference"), to[0]);
    assert_eq!(drawn(&sheet, R501, "Value"), to[1]);
    assert_eq!(drawn(&sheet, R502, "Reference"), to[2]);
    sheet.apply(&inverse).unwrap();
    assert!(text(&sheet) == before);
}

#[test]
fn a_refused_batch_changes_nothing() {
    let before = original();
    let mut sheet = sheet("refused", &before);
    let good = move_field(R501, "Value", spot(0, 0, HAlign::Left));
    let mut refusal = |bad: Operation| {
        let batch = Operation::Batch(vec![good.clone(), bad]);
        let refused = sheet.apply(&batch).unwrap_err();
        assert!(text(&sheet) == before, "{refused}");
        assert_eq!(files(&sheet), [sheet.file()]);
        refused
    };
    let to = spot(0, 0, HAlign::Left);
    assert!(matches!(
        refusal(move_field(R502, "Nothing", to)),
        Refusal::NoField { symbol, field } if symbol.0 == R502 && field == "Nothing"
    ));
    assert!(matches!(
        refusal(move_field("nobody", "Value", to)),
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

#[test]
fn a_file_open_in_kicad_is_not_changed() {
    let before = original();
    let mut sheet = sheet("locked", &before);
    // From another computer: whether KiCad runs on this one does not matter
    let lock = r#"{"username": "someone", "hostname": "not-this-computer.invalid"}"#;
    std::fs::write(lock_path(sheet.file()), lock).unwrap();
    let to = move_field(R501, "Value", spot(0, 0, HAlign::Left));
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

#[test]
fn a_uuid_that_is_there_twice_is_refused() {
    let before = original().replace(R502, R501);
    let mut sheet = sheet("shared", &before);
    let refused = sheet.apply(&move_field(R501, "Value", spot(0, 0, HAlign::Left)));
    assert!(matches!(refused, Err(Refusal::SharedId(id)) if id.0 == R501));
    assert!(text(&sheet) == before);
}
