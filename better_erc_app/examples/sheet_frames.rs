//! Frame times of the Sheets page on a design: `cargo run --release -p better_erc_app --example sheet_frames [FILE]`.
//!
//! It drives the app without a window and times each kind of frame: one where nothing moves, a hover, a pan and a zoom.
//! `ui` is the frame of egui, `sheet` the CPU's part of drawing the sheet's layer, `frame` all of it with the GPU and the
//! copy of the picture back, which a window does not do: compare it with the `still` line.

use better_erc::OpenOptions;
use better_erc::kicad::settings::ChosenTheme;
use better_erc::workspace::WorkspaceOptions;
use better_erc_app::agent::AgentOptions;
use better_erc_app::session::{AnswerOptions, LibraryCommand, SessionOptions, SheetTheme};
use better_erc_app::views::SheetsView;
use better_erc_app::{AppOptions, BetterErcApp, PuckOptions, shell_options};
use egui::{Event, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use ve_app::Layout;

const PATIENCE: Duration = Duration::from_secs(60);
/// Frames of each kind
const FRAMES: usize = 60;
const LARGEST: &str = "../test_schematics/sources/test-4_forty_rails.kicad_sch";

type App = Harness<'static, BetterErcApp>;

fn main() {
    let file = std::env::args_os().nth(1).map(PathBuf::from);
    let file = file.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join(LARGEST));
    let mut h = app(file);
    let middle = Pos2::new(800.0, 500.0);
    h.event(Event::PointerMoved(middle));
    println!("{:8} {:>17} {:>17} {:>17}", "ms", "ui", "sheet", "frame");
    measure(&mut h, "still", |_, _| {});
    measure(&mut h, "hover", |h, i| {
        h.event(Event::PointerMoved(middle + vec2(i as f32 * 3.0, 0.0)));
    });
    measure(&mut h, "zoom", |h, i| {
        h.event(Event::PointerMoved(middle));
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, if i < FRAMES / 2 { 8.0 } else { -8.0 }),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Unknown,
        });
    });
    h.drag_at(middle);
    measure(&mut h, "pan", |h, i| {
        h.hover_at(middle + vec2(i as f32 * 2.0, i as f32));
    });
    h.drop_at(middle);
}

fn app(file: PathBuf) -> App {
    let options = AppOptions {
        shell: shell_options()
            .default_layout(|| Layout::tabs_of(vec![Box::<SheetsView>::default()])),
        session: SessionOptions {
            workspace: WorkspaceOptions {
                watch: false,
                ..WorkspaceOptions::default()
            },
            open: OpenOptions::default(),
            sheet_theme: SheetTheme::Fixed(ChosenTheme::default()),
            answers: AnswerOptions::default(),
            library: LibraryCommand::default(),
            agent: AgentOptions::default(),
            open_linked: false,
        },
        paths: vec![file],
        puck: PuckOptions::none(),
        guard: None,
    };
    let mut h = Harness::builder()
        .with_size(vec2(1600.0, 1000.0))
        .wgpu()
        .build_eframe(|cc| {
            let state = cc
                .wgpu_render_state
                .as_ref()
                .expect("a GPU or its emulation");
            let gpu = state.adapter.get_info();
            println!("{} ({:?}, {:?})", gpu.name, gpu.device_type, gpu.backend);
            BetterErcApp::new(cc, options)
        });
    let session = h.state().session().clone();
    assert!(session.workspace().wait_idle(PATIENCE), "the load hangs");
    for _ in 0..3 {
        h.run_steps(2);
        assert!(session.wait_answers(PATIENCE), "a query hangs");
    }
    h.get_by_label("Sheets").click();
    for _ in 0..3 {
        h.run_steps(2);
        assert!(session.wait_answers(PATIENCE), "a query hangs");
    }
    h.run_steps(2);
    h.render().expect("a GPU or its emulation");
    assert!(sheet(&h).count > 0, "no sheet is drawn");
    h
}

/// How often the sheet's layer was drawn, and the last time
fn sheet(h: &App) -> paint_canvas::Drawn {
    let layers = paint_canvas::drawn(&h.ctx);
    layers.get("sheet").copied().unwrap_or_default()
}

/// Times the frames after `act`, and prints the median and the longest of each part
fn measure(h: &mut App, name: &str, act: impl Fn(&mut App, usize)) {
    let mut parts = [const { Vec::new() }; 3];
    for i in 0..FRAMES {
        act(h, i);
        let before = sheet(h).count;
        let start = Instant::now();
        h.step();
        let ui = start.elapsed();
        h.render().expect("a GPU or its emulation");
        let after = sheet(h);
        let took = match after.count > before {
            true => after.last,
            false => Duration::ZERO,
        };
        for (part, time) in parts.iter_mut().zip([ui, took, start.elapsed()]) {
            part.push(time.as_secs_f64() * 1000.0);
        }
    }
    print!("{name:8}");
    for part in &mut parts {
        part.sort_by(f64::total_cmp);
        print!(" {:8.2} {:8.2}", part[FRAMES / 2], part[FRAMES - 1]);
    }
    println!();
}
