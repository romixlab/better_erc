//! The pictures of the app in the book: the demo boards in `examples/` on each page, light and dark. They are the
//! book's own files in `docs/assets/app`, so a picture that no longer shows what the app draws fails its test.
//! `just book-pictures` draws them again.

use crate::support::{fill, no_views, options, settle};
use better_erc::diff::revision::Revision;
use better_erc::workspace::ItemRef;
use better_erc::workspace::states::SwitchKey;
use better_erc_app::BetterErcApp;
use better_erc_app::pages::Page;
use better_erc_app::session::{Request, StateChange};
use egui::{Event, Modifiers, MouseWheelUnit, Pos2, Rect, Theme, TouchPhase, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults, try_image_snapshot_options};
use erc_cases::demo::{self, Step};
use std::path::{Path, PathBuf};

type App = Harness<'static, BetterErcApp>;

/// Pixels to the point: sharp on a screen of high resolution
const SCALE: f32 = 2.0;
const WINDOW: Vec2 = vec2(1200.0, 720.0);

/// The heights of the bar with the menus and of the bar with the state
const TOP: f32 = 40.0;
const BOTTOM: f32 = 28.0;
/// The widths of the icons with the names of the pages, of the icons with the panel of a page, and of the inspector
const NAMES: f32 = 264.0;
const PANEL: f32 = 316.0;
const INSPECTOR: f32 = 264.0;

/// What of the window a picture shows
#[derive(Clone, Copy)]
enum Shows {
    Window,
    /// The icons, the panel, the page, and the inspector
    Panels,
    /// The icons, the panel, and the page
    List,
    /// The page alone
    Page,
    /// A page that has no panel, alone
    Bare,
}

impl Shows {
    fn part(self, window: Vec2) -> Rect {
        let all = Rect::from_min_max(pos2(0.0, TOP), (window - vec2(0.0, BOTTOM)).to_pos2());
        let (left, right) = (all.left() + PANEL, all.right() - INSPECTOR);
        match self {
            Shows::Window => Rect::from_min_size(Pos2::ZERO, window),
            Shows::Panels => all,
            Shows::List => all.with_max_x(right),
            Shows::Page => all.with_min_x(left).with_max_x(right),
            Shows::Bare => all.with_min_x(NAMES).with_max_x(right),
        }
    }
}

/// Where the book has them
fn pictures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/assets/app")
}

/// The sensor node at `step`, in a folder of its own for each picture
fn node(name: &str, step: Step) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("book")
        .join(name);
    std::fs::remove_dir_all(&dir).ok();
    demo::copy(step, &dir).unwrap();
    dir.join("sensor_node/sensor_node.kicad_pro")
}

/// The whole app as a person has it, with its panels, on a page
fn open(name: &str, step: Step, page: Page, size: Vec2) -> App {
    let mut options = options(vec![node(name, step)], no_views);
    options.shell = options.shell.slot_panels(true, true);
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(SCALE)
        .wgpu()
        .build_eframe(|cc| BetterErcApp::new(cc, options));
    settle(&mut h);
    ask(&mut h, Request::ShowPage(page));
    h
}

fn ask(h: &mut App, request: Request) {
    h.state().session().apply([request]);
    settle(h);
}

/// Clicks what has the label: the line of a finding comes before the open finding, which has the same text
fn click(h: &mut App, label: &str) {
    let first = h.get_all_by_label_contains(label).next();
    first.expect("nothing has the label").click();
    settle(h);
}

/// Selects items by what follows the name of the project: `display/net:/SCL`
fn select(h: &mut App, items: &[&str]) {
    let items = items.iter().map(|i| item(i)).collect();
    ask(h, Request::Select(items));
}

fn item(name: &str) -> ItemRef {
    format!("sensor_node:{name}").parse().unwrap()
}

/// Turns the wheel at a place of a drawing
fn zoom(h: &mut App, at: Pos2, by: f32) {
    h.event(Event::PointerMoved(at));
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    settle(h);
}

/// Compares what the picture `shows` of the window with the book's picture `name`, in both themes
fn compare(h: &mut App, name: &str, shows: Shows) {
    let options = SnapshotOptions::new().output_path(pictures());
    let part = shows.part(h.ctx.content_rect().size());
    let at = |v: f32| (v * SCALE).round() as u32;
    let mut results = SnapshotResults::new();
    // The dots on a sheet move with the time, which would be another one after each run
    let themes = [
        (Theme::Light, "light", 1000.0),
        (Theme::Dark, "dark", 2000.0),
    ];
    for (theme, suffix, time) in themes {
        h.ctx.set_theme(theme);
        h.remove_cursor();
        settle(h);
        h.input_mut().time = Some(time);
        h.step();
        h.input_mut().time = None;
        let mut picture = h.render().unwrap();
        let (x, y) = (at(part.left()), at(part.top()));
        let (width, height) = (at(part.width()), at(part.height()));
        let picture = image::imageops::crop(&mut picture, x, y, width, height).to_image();
        results.add(try_image_snapshot_options(
            &picture,
            format!("{name}-{suffix}"),
            &options,
        ));
    }
}

/// A picture of a page with these items selected
fn page(name: &str, page: Page, selected: &[&str], (size, shows): (Vec2, Shows)) {
    let mut h = open(name, Step::Linked, page, size);
    select(&mut h, selected);
    compare(&mut h, name, shows);
}

#[test]
fn findings() {
    let mut h = open("findings", Step::Drawn, Page::Findings, WINDOW);
    click(&mut h, "+3V3 is named for 3.3 V");
    compare(&mut h, "findings", Shows::Window);
}

#[test]
fn waive() {
    let size = vec2(1200.0, 900.0);
    let mut h = open("findings-waive", Step::Stated, Page::Findings, size);
    click(&mut h, "hand +3V3 out to the connectors");
    click(&mut h, "Waive…");
    fill(
        &mut h,
        "Reason of the waiver",
        "Both connectors are inside the closed housing",
    );
    fill(&mut h, "Who accepts the finding", "Jane Doe");
    compare(&mut h, "findings-waive", Shows::Page);
}

#[test]
fn blocks() {
    page(
        "blocks",
        Page::Blocks,
        &[],
        (vec2(1500.0, 620.0), Shows::List),
    );
}

#[test]
fn parts() {
    page(
        "parts",
        Page::Parts,
        &["sensor_node/U2"],
        (WINDOW, Shows::Panels),
    );
}

#[test]
fn nets() {
    page(
        "nets",
        Page::Nets,
        &["sensor_node/net:+3V3"],
        (WINDOW, Shows::Panels),
    );
}

#[test]
fn power() {
    // One board alone, so that the boxes can be read at the width of the book
    let mut h = open("power", Step::Stated, Page::Power, vec2(1900.0, 420.0));
    compare(&mut h, "power", Shows::Page);
}

#[test]
fn states() {
    let mut h = open("states", Step::Linked, Page::States, vec2(1200.0, 900.0));
    let project = h.state().session().workspace().projects()[0].name.clone();
    let display = SwitchKey::board("display");
    ask(
        &mut h,
        Request::State(project, StateChange::Toggle(display)),
    );
    compare(&mut h, "states", Shows::Bare);
}

#[test]
fn boards() {
    page(
        "boards",
        Page::Boards,
        &[],
        (vec2(1300.0, 560.0), Shows::List),
    );
}

#[test]
fn buses() {
    page(
        "buses",
        Page::Buses,
        &[],
        (vec2(1400.0, 720.0), Shows::List),
    );
}

#[test]
fn sheets() {
    page(
        "sheets",
        Page::Sheets,
        &["sensor_node/net:+3V3"],
        (vec2(1400.0, 720.0), Shows::Panels),
    );
}

#[test]
fn sheet_with_power() {
    let mut h = open(
        "sheets-power",
        Step::Linked,
        Page::Sheets,
        vec2(1400.0, 720.0),
    );
    click(&mut h, "USB and power");
    zoom(&mut h, pos2(860.0, 350.0), 110.0);
    compare(&mut h, "sheets-power", Shows::Page);
}

#[test]
fn trace() {
    page(
        "trace",
        Page::Trace,
        &["sensor_node/net:/Microcontroller/BL_PWM"],
        (vec2(1700.0, 560.0), Shows::Page),
    );
}

#[test]
fn mcu() {
    page("mcu", Page::Mcu, &[], (vec2(1400.0, 720.0), Shows::Page));
}

#[test]
fn calc() {
    page("calc", Page::Calc, &[], (vec2(1200.0, 900.0), Shows::Bare));
}

#[test]
fn compared() {
    let mut h = open("compare", Step::Fixed, Page::Compare, vec2(1200.0, 560.0));
    let project = h.state().session().workspace().projects()[0].name.clone();
    let old = Revision::Path(demo::examples().join("sensor_node/sensor_node.kicad_pro"));
    ask(&mut h, Request::CompareWith(project, Some(old)));
    compare(&mut h, "compare", Shows::List);
}

#[test]
fn review() {
    page("review", Page::Review, &[], (WINDOW, Shows::List));
}
