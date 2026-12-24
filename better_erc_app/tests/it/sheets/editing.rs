//! The tools that change a sheet, up to its file.

use super::{App, PARTS, canvas, drawn, item, page, place};
use crate::support::{app, copy, options, settle, settle_until};
use better_erc::analysis::scene::ItemKind;
use better_erc_app::views::SheetsView;
use egui::{Key, Modifiers, Vec2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::{Path, PathBuf};
use ve_app::Layout;

/// The reference of a resistor
const FIELD: (ItemKind, &str) = (ItemKind::Field, "R501");
const ONLY_FIELDS: &str = "A .kicad_sch file only takes moved fields so far";
const DRAG: Vec2 = vec2(40.0, 0.0);
const REDO: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);

/// The page on a copy of a test schematic, and the copy
fn on_copy(scratch: &str) -> (App, PathBuf) {
    let file = copy(PARTS, scratch, "");
    (page(file.clone()), file)
}

/// The same with editing turned on and the move tool in use
fn moving(scratch: &str) -> (App, PathBuf) {
    let (mut h, file) = on_copy(scratch);
    switch_editing(&mut h);
    click(&mut h, "Move");
    (h, file)
}

fn click(h: &mut App, label: &str) {
    h.get_by_label(label).click();
    settle(h);
    // The tooltip of a button says its name again
    h.remove_cursor();
    settle(h);
}

/// Flips the setting as a person does, in the Settings window
fn switch_editing(h: &mut App) {
    click(h, "Settings…");
    h.get_all_by_label("Sheet editing")
        .next()
        .expect("the page of the settings")
        .click();
    settle(h);
    click(h, "Write into .kicad_sch files");
    // The button closes the window too
    click(h, "Settings…");
}

fn is_off(h: &App, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

/// Drags something to the right with the first button, and stops with the frames of the drop
fn drag_only(h: &mut App, what: (ItemKind, &str)) {
    let from = place(h, PARTS, what);
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(from + DRAG);
    h.step();
    h.drop_at(from + DRAG);
    h.step();
}

/// Drags something to the right, and draws until nothing changes
fn drag(h: &mut App, what: (ItemKind, &str)) {
    drag_only(h, what);
    settle(h);
}

/// Drags the field and waits until the file has it
fn drag_and_write(h: &mut App) {
    let before = left(h);
    drag(h, FIELD);
    settle_until(h, "the write", |h| left(h) != before);
}

/// Waits until the field is at `at`. Undo and Redo do not tell: both are off while a step is written.
fn wait_until_at(h: &mut App, at: i64) {
    settle_until(h, "the step", |h| left(h) == at);
}

/// Puts the pointer on the sheet, beside its parts
fn hover_sheet(h: &mut App) {
    h.hover_at(canvas(h, PARTS).right_bottom() - vec2(5.0, 5.0));
    h.step();
}

/// Presses keys with the pointer on the sheet, beside its parts
fn press(h: &mut App, modifiers: Modifiers, key: Key) {
    hover_sheet(h);
    h.key_press_modifiers(modifiers, key);
    h.step();
}

fn read(file: &Path) -> Vec<u8> {
    std::fs::read(file).unwrap()
}

/// Where the field starts, nanometres
fn left(h: &App) -> i64 {
    item(h, PARTS, FIELD).min.x
}

fn is_said(h: &App, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

#[test]
fn editing_is_off_until_the_setting_is_turned_on() {
    let (mut h, file) = on_copy("sheet-off");
    let first = read(&file);
    for tool in ["Move", "Wire", "Label", "Undo", "Redo"] {
        assert!(is_off(&h, tool), "{tool} is on");
    }
    assert!(!is_off(&h, "Select"));
    h.get_by_label("Move").hover();
    h.run();
    assert!(is_said(&h, "Editing is off. Settings, Sheet editing"));
    drag(&mut h, FIELD);
    assert_eq!(read(&file), first, "a drag moves the sheet on screen only");

    switch_editing(&mut h);
    assert!(!is_off(&h, "Move"));
    assert!(is_off(&h, "Undo"), "nothing was done");

    switch_editing(&mut h);
    assert!(is_off(&h, "Move"));
}

#[test]
fn a_tool_whose_change_the_file_does_not_take_is_off_and_says_so() {
    let (mut h, _file) = moving("sheet-tools");
    for tool in ["Wire", "Label"] {
        assert!(is_off(&h, tool), "{tool} is on");
        assert!(!is_said(&h, ONLY_FIELDS));
        h.get_by_label(tool).hover();
        h.run();
        assert!(is_said(&h, ONLY_FIELDS), "{tool} does not say why");
        h.remove_cursor();
        settle(&mut h);
    }
}

#[test]
fn the_drag_of_a_part_is_refused_at_its_start() {
    let (mut h, file) = moving("sheet-part");
    let first = read(&file);
    let from = place(&h, PARTS, (ItemKind::Body, "R501"));
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(from + DRAG);
    h.step();
    h.step();
    let why = format!("Move R501: {ONLY_FIELDS}");
    assert!(is_said(&h, &why), "nothing is said before the drop");

    h.drop_at(from + DRAG);
    settle(&mut h);
    assert_eq!(read(&file), first);
    assert!(is_off(&h, "Undo"));
}

#[test]
fn a_dragged_field_is_written_and_undo_gives_the_first_file() {
    let (mut h, file) = moving("sheet-undo");
    let (first, before) = (read(&file), left(&h));
    drag_and_write(&mut h);
    let moved = read(&file);
    assert_ne!(moved, first);
    let after = left(&h);
    assert!(after > before, "{before} to {after}");

    press(&mut h, Modifiers::COMMAND, Key::Z);
    wait_until_at(&mut h, before);
    assert_eq!(read(&file), first, "the file is not the first one");
    assert!(is_off(&h, "Undo"));

    press(&mut h, REDO, Key::Z);
    wait_until_at(&mut h, after);
    assert_eq!(read(&file), moved);
    assert!(is_off(&h, "Redo"));
}

#[test]
fn the_buttons_undo_and_redo_too() {
    let (mut h, file) = moving("sheet-buttons");
    let (first, before) = (read(&file), left(&h));
    drag_and_write(&mut h);
    let (moved, after) = (read(&file), left(&h));
    assert_ne!(moved, first);
    click(&mut h, "Undo");
    wait_until_at(&mut h, before);
    assert_eq!(read(&file), first);
    click(&mut h, "Redo");
    wait_until_at(&mut h, after);
    assert_eq!(read(&file), moved);
}

#[test]
fn what_the_file_refuses_is_said_and_changes_nothing() {
    let (mut h, file) = moving("sheet-locked");
    let (first, before) = (read(&file), left(&h));
    let name = file.file_name().unwrap().to_str().unwrap();
    let lock = file.with_file_name(format!("~{name}.lck"));
    // A lock of another computer counts as held
    let owner = r#"{"username":"jane","hostname":"another-computer.invalid"}"#;
    std::fs::write(lock, owner).unwrap();
    drag(&mut h, FIELD);
    settle_until(&mut h, "the refusal", |h| is_said(h, "is open in KiCad"));
    assert_eq!(read(&file), first);
    assert_eq!(left(&h), before);
    assert!(is_off(&h, "Undo"));
}

/// Writes the file as another program would
fn change(file: &Path) -> Vec<u8> {
    let text = String::from_utf8(read(file)).unwrap();
    let other = text.replacen("\"10K\"", "\"22K\"", 1);
    assert_ne!(other, text);
    std::fs::write(file, &other).unwrap();
    other.into_bytes()
}

#[test]
fn an_undo_after_a_change_by_another_program_leaves_that_change() {
    let (mut h, file) = moving("sheet-other");
    drag_and_write(&mut h);
    let other = change(&file);
    assert!(!is_off(&h, "Undo"), "nothing told the app of the change");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    settle_until(&mut h, "the message", |h| {
        is_said(h, "changed by another program")
    });
    assert_eq!(read(&file), other);
    assert!(is_off(&h, "Undo") && is_off(&h, "Redo"));
}

#[test]
fn a_change_by_another_program_clears_the_undo_list_when_it_is_read() {
    let (mut h, file) = moving("sheet-reload");
    drag_and_write(&mut h);
    let other = change(&file);
    // The tests run without the watcher of the files
    let session = h.state().session().clone();
    session
        .workspace()
        .files_changed(std::slice::from_ref(&file));
    settle_until(&mut h, "the message", |h| {
        is_said(h, "changed by another program")
    });
    assert!(is_off(&h, "Undo"));
    assert!(!is_off(&h, "Move"), "the sheet on screen is the file again");
    assert_eq!(read(&file), other);
}

#[test]
fn a_change_is_refused_while_the_file_is_not_the_one_on_screen() {
    let (mut h, file) = moving("sheet-stale");
    let other = change(&file);
    drag(&mut h, FIELD);
    settle_until(&mut h, "the refusal", |h| is_said(h, "not done"));
    assert_eq!(read(&file), other);

    // The refusal had the file read again
    settle_until(&mut h, "the new sheet", |h| !is_off(h, "Move"));
    drag_and_write(&mut h);
    assert_ne!(read(&file), other);
}

#[test]
fn a_dragged_field_is_drawn_at_its_new_place_before_the_drop() {
    let (mut h, file) = moving("sheet-ghost");
    let first = read(&file);
    let from = place(&h, PARTS, FIELD);
    h.hover_at(from);
    h.step();
    assert_eq!(drawn(&mut h, "preview"), 0, "nothing is dragged");
    h.drag_at(from);
    h.step();
    h.hover_at(from + DRAG);
    h.step();
    h.step();
    assert!(drawn(&mut h, "preview") > 0);
    assert_eq!(read(&file), first, "nothing is dropped");
}

#[test]
fn nothing_can_be_changed_until_the_sheet_shows_the_file_as_written() {
    let (mut h, file) = moving("sheet-twice");
    let first = read(&file);
    // The design cannot be read again with it, so the sheet on screen stays the old one
    std::fs::write(file.with_extension("berc.toml"), "not = [toml").unwrap();
    drag_only(&mut h, FIELD);
    for control in ["Move", "Undo", "Redo"] {
        assert!(is_off(&h, control), "{control} is on after the drop");
    }
    settle_until(&mut h, "the write", |_| read(&file) != first);
    let moved = read(&file);
    h.get_by_label("Move").hover();
    settle_until(&mut h, "the reason", |h| {
        is_said(h, "The design cannot be read again")
    });

    drag(&mut h, FIELD);
    // A step that was started all the same ends before the project closes
    close(&h);
    assert_eq!(read(&file), moved, "the field moved twice");
}

/// Closes the project
fn close(h: &App) {
    let session = h.state().session();
    let project = session.workspace().projects()[0].name.clone();
    session.close(&project);
}

#[test]
fn a_change_is_whole_in_the_file_when_the_project_or_the_app_closes() {
    let (mut h, file) = moving("sheet-waited");
    let first = read(&file);
    drag_and_write(&mut h);
    let moved = read(&file);
    assert_ne!(moved, first);

    let (mut h, file) = moving("sheet-closed-project");
    drag_only(&mut h, FIELD);
    close(&h);
    assert_eq!(read(&file), moved, "closing the project lost the change");

    let (mut h, file) = moving("sheet-closed-app");
    drag_only(&mut h, FIELD);
    drop(h);
    assert_eq!(read(&file), moved, "closing the app lost the change");
}

fn two_views() -> Layout {
    let view = || Layout::Widget(Box::<SheetsView>::default());
    Layout::Vertical(vec![(1.0, view()), (1.0, view())])
}

/// Clicks a control of one of two views
fn click_in(h: &mut App, view: usize, label: &str) {
    let mut controls = h.get_all_by_label(label);
    controls.nth(view).expect("a control in each view").click();
    settle(h);
    h.remove_cursor();
    settle(h);
}

#[test]
fn two_views_of_a_sheet_have_one_undo_list() {
    let file = copy(PARTS, "sheet-views", "");
    let mut h = app(options(vec![file.clone()], two_views));
    switch_editing(&mut h);
    let (first, before) = (read(&file), left(&h));
    // The pointer is in the view that was drawn last, whichever that is
    click_in(&mut h, 0, "Move");
    click_in(&mut h, 1, "Move");
    drag_and_write(&mut h);
    let after = left(&h);

    click_in(&mut h, 0, "Undo");
    wait_until_at(&mut h, before);
    assert_eq!(read(&file), first);
    click_in(&mut h, 1, "Redo");
    wait_until_at(&mut h, after);
    click_in(&mut h, 1, "Undo");
    wait_until_at(&mut h, before);
    assert!(!is_said(&h, "changed by another program"));
}
