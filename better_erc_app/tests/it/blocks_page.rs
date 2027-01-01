//! The Blocks page at the functions level: sheets as frames and boxes, what stands out around a selection, the keys.

use crate::support::{app, options, painted, schematic, settle};
use better_erc::workspace::query::{Block, BlockDiagram, BlockOptions, HarnessKind, Level};
use better_erc::workspace::{ItemRef, Scope};
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use better_erc_app::session::Request;
use better_erc_app::views::{BlocksFilter, BlocksView};
use egui::{Event, Key, Pos2, Theme, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, SnapshotResults};
use erc_diagram::{BlockPicture, Mark, Meaning, Shown, UNFOLDED_BLOCKS_MAX, count_minor, sheets};
use std::collections::BTreeSet;
use ve_app::Layout;
use ve_diagram::Item;
use ve_theme::Tokens;

/// A controller with its supplies on one sheet, and the parts of its two buses on the other
const DESIGN: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
/// The second sheet
const SENSORS: &str = "Sensors";

type App = Harness<'static, BetterErcApp>;

fn view() -> Layout {
    Layout::tabs_of(vec![Box::<BlocksView>::default()])
}

/// The view alone at the functions level
fn functions() -> App {
    let mut h = app(options(vec![schematic(DESIGN)], view));
    show(&mut h, Shown::default());
    h
}

fn show(h: &mut App, shown: Shown) {
    let filter = BlocksFilter {
        level: Level::Functions,
        shown,
        ..BlocksFilter::default()
    };
    let session = h.state().session().clone();
    session.apply([Request::Filter(session.focus().scope, filter.into())]);
    settle(h);
}

fn filter(h: &App) -> BlocksFilter {
    let session = h.state().session();
    let filters = session.filters(&session.focus().scope);
    filters.blocks.unwrap_or_default()
}

fn selection(h: &App) -> BTreeSet<ItemRef> {
    (*h.state().session().focus().selection).clone()
}

fn diagrams(h: &App) -> Vec<BlockDiagram> {
    let session = h.state().session();
    let on = session.workspace().select(&session.focus().scope);
    on.blocks(&BlockOptions {
        level: Level::Functions,
        ..BlockOptions::default()
    })
}

/// [`diagrams`] in which the single signals, and only they, have little weight
fn with_minor_signals(h: &App) -> Vec<BlockDiagram> {
    let mut diagrams = diagrams(h);
    for harness in diagrams.iter_mut().flat_map(|d| &mut d.harnesses) {
        harness.is_minor = harness.kind == HarnessKind::Signals;
    }
    diagrams
}

fn picture(h: &App, diagrams: &[BlockDiagram], shown: &Shown) -> BlockPicture {
    BlockPicture::new(diagrams, shown, &Tokens::of(&h.ctx, Theme::Dark))
}

/// What the filter keeps when the sheet of the sensors is one box
fn sensors_folded(h: &App) -> Shown {
    let diagrams = diagrams(h);
    let sheets = sheets(&diagrams, &Shown::default());
    let sheet = sheets.iter().find(|s| s.sheet.name == SENSORS);
    let sheet = sheet.expect("the design has the sheet").sheet.item.clone();
    Shown {
        folds: [(sheet, true)].into(),
        ..Shown::default()
    }
}

/// The controller's block, or one of a sensor
fn block(diagrams: &[BlockDiagram], is_controller: bool) -> &Block {
    let mut blocks = diagrams.iter().flat_map(|d| &d.blocks);
    let found = blocks.find(|b| match is_controller {
        true => b.title.contains("MCU_IO12"),
        false => b.sheet.as_ref().is_some_and(|s| s.name == SENSORS),
    });
    found.expect("the design has the block")
}

fn is_there(h: &App, label: &str) -> bool {
    h.query_all_by_label(label).count() > 0
}

#[test]
fn a_sheet_is_a_frame_and_folds_to_a_box_with_its_count() {
    let mut h = functions();
    let all = diagrams(&h);
    let sensor = block(&all, false);
    let title = match sensor.alike.len() {
        0 | 1 => sensor.title.clone(),
        count => format!("{count} x {}", sensor.title),
    };
    assert!(is_there(&h, &title) && !is_there(&h, SENSORS));

    let shown = sensors_folded(&h);
    let folded = sheets(&all, &shown);
    let folded = folded.iter().find(|s| s.is_folded).expect("a folded sheet");
    show(&mut h, shown.clone());
    assert!(!is_there(&h, &title) && is_there(&h, SENSORS));
    let count = format!("{} blocks", folded.count());
    let texts = painted(&h);
    assert!(texts.iter().any(|t| t.text() == count), "no {count}");
}

#[test]
fn the_pictures_of_a_folded_sheet_and_of_a_selected_block() {
    let mut results = SnapshotResults::new();
    for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
        let mut h = functions();
        h.ctx.set_theme(theme);
        settle(&mut h);
        h.snapshot(format!("view_blocks_frames_{name}"));
        let shown = sensors_folded(&h);
        show(&mut h, shown);
        h.snapshot(format!("view_blocks_folded_{name}"));
        show(&mut h, Shown::default());
        h.get_by_label_contains("MCU_IO12").click();
        settle(&mut h);
        h.remove_cursor();
        settle(&mut h);
        h.snapshot(format!("view_blocks_selected_{name}"));
        results.extend(h.take_snapshot_results());
    }
}

#[test]
fn every_block_is_in_the_picture_once_or_in_a_folded_sheet() {
    let h = functions();
    let all = diagrams(&h);
    let closed = all.iter().flat_map(|d| &d.blocks).filter(|b| !b.is_open);
    let closed = closed.count();
    assert!(closed <= UNFOLDED_BLOCKS_MAX, "the design is a small one");
    let open = picture(&h, &all, &Shown::default());
    assert_eq!(open.diagram.nodes().len(), closed);
    assert!(open.diagram.problems().is_empty());

    let shown = sensors_folded(&h);
    let sheets = sheets(&all, &shown);
    let folded = sheets.iter().filter(|s| s.is_folded);
    let away: usize = folded.map(|s| s.blocks.len()).sum();
    let picture = picture(&h, &all, &shown);
    assert_eq!(picture.diagram.nodes().len(), closed - away + 1);
    assert!(picture.diagram.problems().is_empty());
}

#[test]
fn lines_of_a_kind_to_a_folded_sheet_are_one_with_all_their_nets() {
    let h = functions();
    let all = diagrams(&h);
    let shown = sensors_folded(&h);
    let picture = picture(&h, &all, &shown);
    let lines = picture.diagram.edges().iter().filter_map(|e| {
        let item = Item::Edge(e.id.clone());
        match picture.meaning(&item)? {
            Meaning::Harnesses(_, ids) => Some((ids.clone(), picture.items(&item).to_vec())),
            _ => None,
        }
    });
    // One bus to three blocks keeps its name
    let mut nodes = picture.diagram.nodes().iter();
    let sheet = nodes
        .find(|n| &*n.title == SENSORS)
        .expect("the folded sheet");
    let rows: Vec<&str> = sheet.rows.iter().map(|r| &*r.label).collect();
    assert!(rows.contains(&"A_I2C"), "{rows:?}");
    let (ids, items) = lines
        .max_by_key(|(ids, _)| ids.len())
        .expect("a line to the sheet");
    assert!(ids.len() > 1, "{ids:?}");
    let harnesses = ids.iter().filter_map(|id| all[0].harness(id));
    let nets: BTreeSet<ItemRef> = harnesses.flat_map(|h| h.items()).collect();
    assert_eq!(items, Vec::from_iter(nets));
}

#[test]
fn a_harness_of_little_weight_waits_for_a_selection() {
    let h = functions();
    let all = with_minor_signals(&h);
    let quiet = picture(&h, &all, &Shown::default());
    let minor = quiet.minor();
    assert!(!minor.is_empty(), "the design has a single signal");
    let drawn = Shown {
        minor_lines: true,
        ..Shown::default()
    };
    let loud = picture(&h, &all, &drawn);
    assert!(loud.minor().is_empty());
    let edges = |p: &BlockPicture| p.diagram.edges().len();
    assert_eq!(edges(&loud), edges(&quiet) + minor.len());

    // At a box it ends at, and with its own nets selected
    let node = Item::Node(minor[0].from.clone());
    let at_node = quiet.minor_at(&node);
    assert!(at_node.iter().any(|r| r.minor == 0 && r.is_from));
    let nets = minor[0].items.iter().cloned().collect();
    let mark = quiet.marked(None, &nets).expect("the line of these nets");
    assert_eq!(quiet.items_of(&mark), minor[0].items);
    let around = quiet.around(&mark, &nets);
    assert!(around.minor.iter().any(|r| r.minor == 0));
}

#[test]
fn the_rest_is_dimmed_around_a_selected_block() {
    let h = functions();
    let all = diagrams(&h);
    let picture = picture(&h, &all, &Shown::default());
    let sensor = block(&all, false);
    let selection: BTreeSet<ItemRef> = sensor.alike.iter().map(|m| m.item.clone()).collect();
    let mark = picture.marked(None, &selection).expect("its box");
    let Mark::Item(Item::Node(own)) = &mark else {
        panic!("a block is a box: {mark:?}");
    };
    let around = picture.around(&mark, &selection).diagram;
    let bright = around.edges().iter().filter(|e| !e.dimmed);
    let near: BTreeSet<_> = bright
        .flat_map(|e| [&e.id.from.node, &e.id.to.node])
        .collect();
    assert!(near.contains(own) && near.len() > 1);
    assert!(around.edges().iter().any(|e| e.dimmed));
    assert!(around.nodes().iter().any(|n| n.dimmed));
    let is_right = |n: &ve_diagram::Node| n.dimmed || near.contains(&n.id);
    let reached = picture.minor_at(&Item::Node(own.clone()));
    assert!(!reached.is_empty() || around.nodes().iter().all(is_right));
}

/// The arms of a bus have the same nets: the one that was clicked stays marked, also when the picture is made again
#[test]
fn a_clicked_harness_stays_marked() {
    let h = functions();
    let all = diagrams(&h);
    let quiet = picture(&h, &all, &Shown::default());
    let edges = quiet.diagram.edges().iter();
    let edges: Vec<Item> = edges.map(|e| Item::Edge(e.id.clone())).collect();
    let arm = edges.iter().rev().find(|arm| {
        let same = edges.iter().filter(|e| quiet.items(e) == quiet.items(arm));
        same.count() > 1
    });
    let arm = arm.expect("a bus with several arms");
    let nets = quiet.items(arm).iter().cloned().collect();
    let chosen = quiet.meaning(arm);
    assert_eq!(quiet.marked(chosen, &nets), Some(Mark::Item(arm.clone())));
    assert_ne!(quiet.marked(None, &nets), Some(Mark::Item(arm.clone())));

    let more = Shown {
        supply_lines: true,
        ..Shown::default()
    };
    let other = picture(&h, &all, &more);
    let mark = other.marked(chosen, &nets).expect("the same harness");
    assert_eq!(other.meaning_of(&mark), chosen);
}

#[test]
fn a_part_selected_elsewhere_marks_the_block_or_the_sheet_that_has_it() {
    let h = functions();
    let all = diagrams(&h);
    let sensor = block(&all, false);
    let project = all[0].project.clone();
    let selection = BTreeSet::from([sensor.alike[0].item.clone()]);
    let meaning = |shown: &Shown| {
        let picture = picture(&h, &all, shown);
        let mark = picture.marked(None, &selection).expect("a box has it");
        picture.meaning_of(&mark).cloned()
    };
    let open = Meaning::Block(project.clone(), sensor.id.clone());
    assert_eq!(meaning(&Shown::default()), Some(open));
    let sheet = sensor.sheet.as_ref().expect("a part is on a sheet");
    let folded = Meaning::Sheet(project, sheet.item.clone());
    assert_eq!(meaning(&sensors_folded(&h)), Some(folded));
}

#[test]
fn the_keys_open_close_and_go_on() {
    let mut h = functions();
    let shown = sensors_folded(&h);
    show(&mut h, shown.clone());
    let sheet = shown.folds.keys().next().expect("a sheet").clone();
    h.get_by_label(SENSORS).click();
    settle(&mut h);
    assert_eq!(selection(&h), BTreeSet::from([sheet.clone()]));
    let press = |h: &mut App, key| {
        h.key_press(key);
        settle(h);
    };
    press(&mut h, Key::Enter);
    assert_eq!(filter(&h).shown.folds.get(&sheet), Some(&false));
    assert!(!is_there(&h, SENSORS));
    press(&mut h, Key::Escape);
    assert_eq!(filter(&h).shown.folds.get(&sheet), Some(&true));
    assert!(is_there(&h, SENSORS));

    // The bus runs from the controller at one side to the sheet at the other
    let mut others = 0;
    for key in [Key::ArrowLeft, Key::ArrowRight] {
        press(&mut h, key);
        others += usize::from(selection(&h) != BTreeSet::from([sheet.clone()]));
    }
    assert!(others > 0, "the arrows stay at the sheet");
}

#[test]
fn escape_with_nothing_to_close_clears_the_selection() {
    let mut h = functions();
    let all = diagrams(&h);
    let controller = block(&all, true);
    h.get_by_label(&controller.title).click();
    settle(&mut h);
    assert!(!selection(&h).is_empty());
    // The first closes the sheet the block is on, the next has nothing left
    for _ in 0..2 {
        h.key_press(Key::Escape);
        settle(&mut h);
    }
    assert!(selection(&h).is_empty());
}

fn wheel(h: &mut App, at: Pos2, by: f32) {
    h.event(Event::PointerMoved(at));
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    settle(h);
}

/// A box has a label only while it is in sight
#[test]
fn the_view_goes_to_a_block_selected_elsewhere_and_f_shows_all() {
    let mut h = functions();
    let all = diagrams(&h);
    let controller = block(&all, true);
    let far = h.get_by_label(&controller.title).rect();
    let canvas = h.get_by_label_contains("Block diagram").rect();
    // Closer at the corner across from the block, until that is out of sight
    let corner = |near: f32, min: f32, max: f32| if near < (min + max) / 2.0 { max } else { min };
    let at = Pos2::new(
        corner(far.center().x, canvas.min.x + 4.0, canvas.max.x - 4.0),
        corner(far.center().y, canvas.min.y + 4.0, canvas.max.y - 4.0),
    );
    for _ in 0..20 {
        if is_there(&h, &controller.title) {
            wheel(&mut h, at, 200.0);
        }
    }
    assert!(!is_there(&h, &controller.title), "it is still in sight");
    let main = controller.main.as_ref().expect("a part").item.clone();
    let session = h.state().session().clone();
    session.apply([Request::Select(vec![main])]);
    settle(&mut h);
    assert!(is_there(&h, &controller.title));

    h.key_press(Key::F);
    settle(&mut h);
    let blocks = all.iter().flat_map(|d| &d.blocks);
    for block in blocks.filter(|b| b.alike.len() < 2) {
        assert!(is_there(&h, &block.title), "{} is not there", block.title);
    }
}

fn double_click(h: &mut App, label: &str) {
    // A step of the harness is longer than the time between two clicks
    h.ctx
        .options_mut(|o| o.input_options.max_double_click_delay = 2.0);
    let at = h.get_by_label(label).rect().center();
    h.hover_at(at);
    h.step();
    for _ in 0..2 {
        h.drag_at(at);
        h.drop_at(at);
        h.step();
    }
    settle(h);
}

#[test]
fn a_double_click_shows_the_sheet_of_a_box() {
    let mut h = functions();
    let shown = sensors_folded(&h);
    let sheet = shown.folds.keys().next().expect("a sheet").clone();
    show(&mut h, shown);
    let sheet_shown = |h: &App| {
        let session = h.state().session();
        let filters = session.filters(&session.focus().scope);
        filters.sheets.map(|s| s.0)
    };
    double_click(&mut h, SENSORS);
    assert_eq!(sheet_shown(&h), Some(sheet));

    let mut h = functions();
    let all = diagrams(&h);
    let controller = block(&all, true);
    double_click(&mut h, &controller.title);
    let its = controller.sheet.as_ref().map(|s| s.item.clone());
    assert_eq!(sheet_shown(&h), its);
    let main = controller.main.as_ref().map(|m| m.item.clone());
    assert_eq!(selection(&h), main.into_iter().collect());
}

#[test]
fn the_panel_folds_every_sheet_and_shows_them_again() {
    let mut options = options(vec![schematic(DESIGN)], view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.state().session().apply([Request::ShowPage(Page::Blocks)]);
    show(&mut h, Shown::default());
    let folded = |h: &App| {
        let all = diagrams(h);
        let sheets = sheets(&all, &filter(h).shown);
        let folded = sheets.iter().filter(|s| s.is_folded).count();
        (folded, sheets.len())
    };
    assert_eq!(folded(&h), (0, 2));
    h.get_by_label("Fold all").click();
    settle(&mut h);
    assert_eq!(folded(&h), (2, 2));
    h.get_by_label("Show all").click();
    settle(&mut h);
    assert_eq!(folded(&h), (0, 2));
}

#[test]
fn an_open_block_with_many_parts_folds_no_sheet() {
    let h = functions();
    let mut all = diagrams(&h);
    let controller = block(&all, true).id.clone();
    let diagram = &mut all[0];
    let at = diagram.blocks.iter().position(|b| b.id == controller);
    let open = &mut diagram.blocks[at.unwrap()];
    open.is_open = true;
    let part = Block {
        parent: Some(controller),
        is_open: false,
        ..open.clone()
    };
    let parts = std::iter::repeat_n(part, UNFOLDED_BLOCKS_MAX + 1);
    diagram.blocks.extend(parts);
    let sheets = sheets(&all, &Shown::default());
    assert_eq!(sheets.len(), 2);
    assert!(sheets.iter().all(|s| !s.is_folded));
}

#[test]
fn a_frame_shows_only_the_lines_that_leave_it() {
    let h = functions();
    let all = with_minor_signals(&h);
    let quiet = picture(&h, &all, &Shown::default());
    // The controller enables a supply on its own sheet
    let at_node = quiet.minor_at(&Item::Node(quiet.minor()[0].from.clone()));
    assert!(!at_node.is_empty());
    let frames: Vec<Item> = quiet
        .diagram
        .frames()
        .iter()
        .map(|f| Item::Frame(f.id.clone()))
        .collect();
    assert_eq!(frames.len(), 2);
    for frame in frames {
        assert_eq!(quiet.minor_at(&frame), []);
        let selection = quiet.items(&frame).iter().cloned().collect();
        assert_eq!(quiet.around(&Mark::Item(frame), &selection).minor, []);
    }
}

#[test]
fn lines_to_a_folded_sheet_count_a_pair_once_and_name_one_net() {
    let h = functions();
    let mut all = diagrams(&h);
    let buses = all[0].harnesses.iter_mut();
    for line in buses
        .filter(|h| h.kind == HarnessKind::I2c)
        .flat_map(|h| &mut h.lines)
    {
        line.pair = Some("D".to_owned());
    }
    let shown = Shown {
        supply_lines: true,
        ..sensors_folded(&h)
    };
    let picture = picture(&h, &all, &shown);
    let nodes = picture.diagram.nodes().iter();
    let rows: Vec<(&str, &str)> = nodes
        .flat_map(|n| &n.rows)
        .map(|r| (&*r.label, &*r.value))
        .collect();
    assert!(rows.contains(&("A_I2C", "1")), "{rows:?}");
    // From its regulator to the three parts of the sheet
    assert!(rows.contains(&("+3V3_SENS", "")), "{rows:?}");
}

#[test]
fn the_minor_lines_are_counted_as_they_are_drawn() {
    let h = functions();
    let all = with_minor_signals(&h);
    let shown = Shown::default();
    let quiet = picture(&h, &all, &shown);
    assert_eq!(count_minor(&all, &shown), quiet.minor().len());
    assert_ne!(count_minor(&all, &shown), 0);
    let folds = sheets(&all, &shown);
    let folded = Shown {
        folds: folds.iter().map(|s| (s.sheet.item.clone(), true)).collect(),
        ..Shown::default()
    };
    assert_eq!(count_minor(&all, &folded), 0, "both ends are in one box");
}

#[test]
fn a_cleared_filter_keeps_the_level_and_the_folds() {
    let mut h = functions();
    let folded = sensors_folded(&h);
    let shown = Shown {
        hidden: [HarnessKind::I2c].into(),
        ..folded.clone()
    };
    show(&mut h, shown);
    h.get_by_label("Clear the page's filter: no I2C").click();
    settle(&mut h);
    let filter = filter(&h);
    assert_eq!(filter.level, Level::Functions);
    assert_eq!(filter.shown, folded);
}

#[test]
fn a_design_without_blocks_has_nothing_to_save_or_close() {
    const NO_ICS: &str = "wire-16_bus_members/wire-16_bus_members";
    let designs = vec![schematic(DESIGN), schematic(NO_ICS)];
    let mut h = app(options(designs, view));
    let session = h.state().session().clone();
    let projects = session.workspace().projects();
    let named = |part: &str| {
        let mut names = projects.iter().map(|p| p.name.clone());
        names
            .find(|n| n.as_str().contains(part))
            .expect("it is open")
    };
    let (full, empty) = (named("i2c-11"), named("wire-16"));
    session.apply([Request::Scope(Scope::System(full))]);
    settle(&mut h);
    show(&mut h, Shown::default());
    let controller = diagrams(&h);
    let controller = block(&controller, true).title.clone();
    h.get_by_label(&controller).click();
    settle(&mut h);
    let is_on = |h: &App, label: &str| !h.get_by_label(label).accesskit_node().is_disabled();
    assert!(is_on(&h, "Save SVG…"));
    assert!(is_on(&h, "Close block"));
    session.apply([Request::Scope(Scope::System(empty))]);
    settle(&mut h);
    show(&mut h, Shown::default());
    assert!(!is_on(&h, "Save SVG…"));
    assert!(!is_on(&h, "Close block"));
}
