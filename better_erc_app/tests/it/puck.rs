//! The 3D mouse in the app, driven through a fake spacenavd on a socket of the test's own: its puck moves and zooms a
//! sheet and a diagram, a held button opens the pie menu, and the Settings window says why no device is there.
//!
//! Time is the harness's own. The client reads the socket on its own thread, so before a frame the test waits until the
//! event it sent has come out of the client.

#![cfg(unix)]

use crate::support::{options, schematic, settle, settle_until};
use better_erc_app::views::{PowerView, SheetsView};
use better_erc_app::{AppOptions, BetterErcApp, PuckOptions};
use egui::{Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use paint_canvas::Sight;
use paint_list::kurbo::Point;
use std::path::Path;
use std::time::Duration;
use tempfile::TempDir;
use ve_app::Layout;
use ve_spacemouse::{Config, Event, FakeSpacenavd, Mapping};

/// How long the test waits for the client's thread before it fails
const PATIENCE: Duration = Duration::from_secs(10);

/// A frame, seconds
const FRAME: f32 = 0.05;

/// A sheet with many parts, and a design with a converter
const SHEET: &str = "i2c-2_multiple_pull_ups";
const POWER: &str = "bkf-4_live_output";

fn sheets() -> Layout {
    Layout::tabs_of(vec![Box::<SheetsView>::default()])
}

fn power() -> Layout {
    Layout::tabs_of(vec![Box::<PowerView>::default()])
}

fn with_socket(design: &str, layout: fn() -> Layout, socket: &Path) -> AppOptions {
    AppOptions {
        puck: PuckOptions {
            socket: Some(socket.to_owned()),
            config: Config::none(),
        },
        ..options(vec![schematic(design)], layout)
    }
}

fn start(options: AppOptions) -> Harness<'static, BetterErcApp> {
    let mut h = Harness::builder()
        .with_size(vec2(1300.0, 800.0))
        .with_step_dt(FRAME)
        .wgpu()
        .build_eframe(|cc| BetterErcApp::new(cc, options));
    settle(&mut h);
    h
}

/// The app beside a fake spacenavd. The app is dropped first, then the fake, then the folder with its socket.
struct Desk {
    h: Harness<'static, BetterErcApp>,
    fake: FakeSpacenavd,
    _dir: TempDir,
}

impl Desk {
    fn new(design: &str, layout: fn() -> Layout) -> Desk {
        let dir = tempfile::tempdir().expect("a folder");
        let socket = dir.path().join("spnav.sock");
        let fake = FakeSpacenavd::start(&socket).expect("a socket");
        let h = start(with_socket(design, layout, &socket));
        assert!(
            fake.wait_for_clients(1, PATIENCE),
            "the app never connected"
        );
        Desk { h, fake, _dir: dir }
    }

    /// Sends an event, and draws the frame that sees it
    fn send(&mut self, event: Event) {
        self.fake.send(event);
        let device = self.h.state_mut().puck_mut().device_mut();
        assert!(device.wait_for(&event, PATIENCE), "never came: {event:?}");
        self.h.step();
    }

    /// Holds the puck for one frame, lets go, and draws what it did
    fn push(&mut self, axes: [i32; 6]) {
        self.send(Event::motion(axes));
        self.send(Event::motion([0; 6]));
        settle(&mut self.h);
    }

    fn hover(&mut self, at: Pos2) {
        self.h.hover_at(at);
        self.h.step();
    }

    fn sight(&self) -> Sight {
        paint_canvas::last_sight(&self.h.ctx).expect("a sheet was drawn")
    }

    /// Where the box of a node with this label is
    fn node(&self, label: &str) -> Rect {
        self.h.get_by_label(label).rect()
    }
}

fn full() -> i32 {
    Mapping::default().full_scale as i32
}

/// The screen points of a full push in a frame
fn full_push() -> f32 {
    Mapping::default().speed.pan * FRAME
}

/// How much larger a full pull makes the drawing in a frame
fn full_pull() -> f32 {
    (Mapping::default().speed.zoom * FRAME).exp()
}

/// Whether the drawing grew or shrank as much as a full pull or push of a frame does
fn is_pull(grown: f32) -> bool {
    let pull = full_pull();
    [pull, 1.0 / pull]
        .iter()
        .any(|want| (grown - want).abs() < 0.02)
}

fn is_near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

#[test]
fn the_puck_moves_a_sheet_and_zooms_it_at_the_pointer() {
    let mut desk = Desk::new(SHEET, sheets);
    let middle = desk.sight().rect().center();
    let at = middle + vec2(80.0, 40.0);
    desk.hover(at);

    let before = desk.sight();
    let place: Point = before.to_world(middle);
    desk.push([full(), 0, 0, 0, 0, 0]);
    let by = desk.sight().to_screen(place) - before.to_screen(place);
    assert!(is_near(by.x, full_push()) && is_near(by.y, 0.0), "{by:?}");

    // The pointer stays on what it is on
    let before = desk.sight();
    let (under, other) = (before.to_world(at), before.to_world(middle));
    for axes in [[0, 0, full(), 0, 0, 0], [0, 0, -full(), 0, 0, 0]] {
        let from = desk.sight();
        desk.push(axes);
        let to = desk.sight();
        assert!((to.to_screen(under) - at).length() < 0.5);
        let sizes = [from, to].map(|s| (s.to_screen(other) - s.to_screen(under)).length());
        let grown = sizes[1] / sizes[0];
        assert!(
            is_pull(grown),
            "{grown}, want {} or its inverse",
            full_pull()
        );
    }
}

#[test]
fn a_twist_leaves_a_sheet_alone() {
    let mut desk = Desk::new(SHEET, sheets);
    let middle = desk.sight().rect().center();
    desk.hover(middle);
    let before = desk.sight().to_world(middle);
    desk.push([0, 0, 0, 0, full(), 0]);
    assert!(desk.sight().to_world(middle).distance(before) < 1.0);
}

#[test]
fn the_puck_moves_and_zooms_a_diagram_without_the_pointer_on_it() {
    let mut desk = Desk::new(POWER, power);
    let before = desk.node("U1 buck");
    desk.push([full(), 0, 0, 0, 0, 0]);
    let after = desk.node("U1 buck");
    let by = after.center() - before.center();
    assert!(is_near(by.x, full_push()) && is_near(by.y, 0.0), "{by:?}");

    desk.push([0, 0, full(), 0, 0, 0]);
    let grown = desk.node("U1 buck").width() / after.width();
    assert!(
        is_pull(grown),
        "{grown}, want {} or its inverse",
        full_pull()
    );
}

#[test]
fn the_ring_of_the_right_button_fits_the_sheet_again() {
    let mut desk = Desk::new(SHEET, sheets);
    let middle = desk.sight().rect().center();
    let place = desk.sight().to_world(middle);
    desk.hover(middle);
    desk.push([full(), 0, 0, 0, 0, 0]);
    assert!((desk.sight().to_screen(place) - middle).length() > 1.0);

    let right = Mapping::default().buttons.right;
    desk.send(Event::button(right, true));
    // Longer than a tap
    for _ in 0..8 {
        desk.h.step();
    }
    // Fit is the slice at the top
    for up in [60.0, 120.0, 300.0] {
        desk.hover(middle - vec2(0.0, up));
    }
    desk.send(Event::button(right, false));
    settle(&mut desk.h);
    let off = desk.sight().to_screen(place) - middle;
    assert!(off.length() < 0.5, "{off:?}");
}

/// Opens the page of the 3D mouse in the Settings window
fn open_settings(h: &mut Harness<'static, BetterErcApp>) {
    h.get_by_label("Settings…").click();
    settle(h);
    let mut pages = h.get_all_by_label("3D mouse");
    pages.next().expect("the page of the settings").click();
    drop(pages);
    settle(h);
}

#[test]
fn without_spacenavd_the_settings_say_why() {
    let dir = tempfile::tempdir().expect("a folder");
    let mut h = start(with_socket(SHEET, sheets, &dir.path().join("none.sock")));
    // The client's first try is on its own thread
    settle_until(&mut h, "the end of the first try", |h| {
        h.state().puck().status().contains("not connected")
    });
    open_settings(&mut h);
    h.get_by_label_contains("not connected");
    h.get_by_label("Calibrate…");
}

#[test]
fn an_app_without_a_socket_shows_the_page_too() {
    let mut h = start(options(vec![schematic(SHEET)], sheets));
    open_settings(&mut h);
    h.get_by_label_contains("no SpaceMouse in this build");
}
