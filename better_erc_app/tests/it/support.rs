//! The app on this repo's test schematics, the same on every machine and run.

use better_erc::OpenOptions;
use better_erc::kicad::settings::ChosenTheme;
use better_erc::workspace::WorkspaceOptions;
use better_erc_app::agent::AgentOptions;
use better_erc_app::session::{AnswerOptions, LibraryCommand, SessionOptions, SheetTheme};
use better_erc_app::views::NetsView;
use better_erc_app::{AppOptions, BetterErcApp, PuckOptions, shell_options};
use egui::{Context, FontFamily, FontId, Galley, Shape};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use ve_app::ve_shell::ResumeGuard;
use ve_app::{Layout, ShellOptions};
use ve_basics::BuildInfo;
use ve_basics::perf::{ManualClock, Recorder, RingRecorder, Settings};
use ve_theme::icons::ICON_FAMILY;

/// How long a test waits for the threads before it fails
const PATIENCE: Duration = Duration::from_secs(60);

/// A test schematic by its file name without the extension
pub fn schematic(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../test_schematics/sources")
        .join(name)
        .with_extension("kicad_sch")
}

/// A copy of a test schematic (`name`, or `dir/name` with everything in `dir`) with a project file of its own, or
/// for an empty text the one that comes with `dir`. `scratch` names the directory: one per test.
pub fn copy(name: &str, scratch: &str, project_file: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("copies")
        .join(scratch);
    // Left by an earlier run
    std::fs::remove_dir_all(&dir).ok();
    let from = schematic(name);
    let to = dir.join(from.file_name().unwrap());
    if name.contains('/') {
        copy_dir(from.parent().unwrap(), &dir);
    } else {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::copy(from, &to).unwrap();
    }
    if !project_file.is_empty() {
        std::fs::write(to.with_extension("berc.toml"), project_file).unwrap();
    }
    to
}

/// [`copy`] with this project file, and none at all for an empty text; the design and its project file
pub fn copy_with(name: &str, scratch: &str, project_file: &str) -> (PathBuf, PathBuf) {
    let path = copy(name, scratch, project_file);
    let file = path.with_extension("berc.toml");
    if project_file.is_empty() && file.exists() {
        std::fs::remove_file(&file).unwrap();
    }
    (path, file)
}

/// The project file of the design with sensors on a live bus: the state in which its bus check looks at them
pub const SENSORS_OFF: &str = "[states.3v3_sens_off]\noff = [\"+3V3_SENS\"]\n";

/// [`SENSORS_OFF`] with `more` of a project file
pub fn sensors_off_and(more: &str) -> String {
    format!("{SENSORS_OFF}\n{more}")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// The app's shell without the machine's part: a fixed build, the brand colours, a clock that stands still, and a
/// fresh layout of `layout`
pub fn fixed_shell(layout: fn() -> Layout) -> ShellOptions {
    let mut options = shell_options()
        .default_layout(layout)
        // A view's picture stays the same when the panels change
        .slot_panels(false, false);
    options.shell.build_info = BuildInfo {
        name: "better_erc_app",
        version: "1.2.3",
        git_sha: "abc1234",
        build_time: "8 Oct 2026 12:00",
        debug: false,
        commit_unix: None,
    };
    options.shell.desktop_theme = None;
    options.shell.resume.hyprland = false;
    options.shell.resume.pressure = None;
    options.shell.resume_guard = Some(
        ResumeGuard::new(options.shell.resume)
            .with_probe(Box::new(ve_os::resume::FakeProbe::new()))
            .with_prefetcher(ve_os::resume::Prefetcher::fake().0),
    );
    let recorder = RingRecorder::with_clock(Settings::default(), ManualClock::new()).unwrap();
    options
        .desktop(ve_theme::topbar::Desktop::Tiling)
        .recorder(Recorder::new(recorder))
}

/// The app's options for a test with `paths` open
pub fn options(paths: Vec<PathBuf>, layout: fn() -> Layout) -> AppOptions {
    AppOptions {
        shell: fixed_shell(layout),
        session: SessionOptions {
            workspace: WorkspaceOptions {
                watch: false,
                ..WorkspaceOptions::default()
            },
            open: OpenOptions::default(),
            sheet_theme: SheetTheme::Fixed(ChosenTheme::default()),
            answers: AnswerOptions::default(),
            // Neither the login shell nor the folders of this PC
            agent: AgentOptions {
                env: Some(HashMap::new()),
                installers: Vec::new(),
                ..AgentOptions::default()
            },
            // No test opens a document of this PC's library
            library: LibraryCommand {
                program: "no-library-in-tests".to_owned(),
                args: Vec::new(),
            },
            // The tests of the pages count the projects they open; `linked_tabs.rs` turns it on
            open_linked: false,
        },
        paths,
        // Neither the spacenavd nor the mapping of this PC
        puck: PuckOptions::none(),
        guard: None,
    }
}

/// The app with every load done
pub fn app(options: AppOptions) -> Harness<'static, BetterErcApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1300.0, 800.0))
        .wgpu()
        .build_eframe(|cc| BetterErcApp::new(cc, options));
    settle(&mut h);
    h
}

/// Waits for the loads, then draws until nothing changes
pub fn settle(h: &mut Harness<'static, BetterErcApp>) {
    settle_within(h, PATIENCE);
}

/// [`settle`], and how long the drawing may take to come to rest. A thread that still works, such as the write of an
/// edit, can start a load after the wait for the loads, and so can a frame that opens the boards of a design. Each of
/// its events asks for a frame, more of them than one `run` takes, so the waits start again.
fn settle_within(h: &mut Harness<'static, BetterErcApp>, patience: Duration) {
    let session = h.state().session().clone();
    let start = Instant::now();
    loop {
        assert!(session.workspace().wait_idle(PATIENCE), "a load hangs");
        // An answer can lead to the next question: a table's selection to the inspector's
        for _ in 0..3 {
            h.run_steps(2);
            assert!(session.wait_answers(PATIENCE), "a query hangs");
        }
        let why = match h.try_run() {
            Ok(_) if session.workspace().wait_idle(Duration::ZERO) => return,
            Ok(_) => "a load began".to_owned(),
            Err(why) => why.to_string(),
        };
        assert!(
            start.elapsed() < patience,
            "the drawing does not come to rest: {why}"
        );
    }
}

/// Types `text` in place of what the field has: the name is at first that of this machine's git
pub fn fill(h: &mut Harness<'static, BetterErcApp>, field: &str, text: &str) {
    // The tooltip of a button says its name again
    h.remove_cursor();
    h.get_by_label(field).focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.key_press(egui::Key::Backspace);
    h.run();
    if !text.is_empty() {
        h.get_by_label(field).type_text(text);
    }
    settle(h);
}

/// Draws until `is_done`, for what a thread does that [`settle`] does not wait for: the write of an edit
pub fn settle_until(
    h: &mut Harness<'static, BetterErcApp>,
    what: &str,
    is_done: impl Fn(&Harness<'static, BetterErcApp>) -> bool,
) {
    let start = Instant::now();
    while !is_done(h) {
        assert!(start.elapsed() < PATIENCE, "{what} does not happen");
        std::thread::sleep(Duration::from_millis(5));
        // Not `settle`: it waits for the drawing to rest, and `is_done` may hold before
        h.run_steps(2);
    }
    settle(h);
}

/// A layout without views
pub fn no_views() -> Layout {
    Layout::Tabs(Vec::new())
}

/// The Nets view alone
pub fn nets_view() -> Layout {
    Layout::tabs_of(vec![Box::<NetsView>::default()])
}

/// The texts on the screen, also those that no accessibility node has
pub fn painted(h: &Harness<'static, BetterErcApp>) -> Vec<Arc<Galley>> {
    fn add(shape: &Shape, to: &mut Vec<Arc<Galley>>) {
        match shape {
            Shape::Text(text) => to.push(text.galley.clone()),
            Shape::Vec(shapes) => shapes.iter().for_each(|s| add(s, to)),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    for clipped in &h.output().shapes {
        add(&clipped.shape, &mut texts);
    }
    texts
}

/// The place of a glyph's picture in the font texture: the same for two fonts when the glyph is from the same face
fn picture(ctx: &Context, glyph: char, family: FontFamily) -> ([u16; 2], [u16; 2]) {
    let font = FontId::new(20.0, family);
    let ink = egui::Color32::WHITE;
    let galley = ctx.fonts_mut(|f| f.layout_no_wrap(glyph.to_string(), font, ink));
    let uv = galley.rows[0].glyphs[0].uv_rect;
    (uv.min, uv.max)
}

/// The icons on the screen that a text font draws with another picture. Draws one frame: the glyphs looked up here
/// can grow the font texture, and a picture taken before its upload shows garbled text.
pub fn wrong_icons(h: &mut Harness<'static, BetterErcApp>) -> BTreeSet<String> {
    let mut wrong = BTreeSet::new();
    for text in painted(h) {
        for section in &text.job.sections {
            let family = &section.format.font_id.family;
            let part = &text.job.text[section.byte_range.start.0..section.byte_range.end.0];
            for glyph in part
                .chars()
                .filter(|c| ('\u{e000}'..='\u{f8ff}').contains(c))
            {
                let icon = picture(&h.ctx, glyph, FontFamily::Name(ICON_FAMILY.into()));
                if picture(&h.ctx, glyph, family.clone()) != icon {
                    wrong.insert(format!("U+{:X} in {part:?}", glyph as u32));
                }
            }
        }
    }
    h.step();
    wrong
}

/// Asks for a frame after each of the next `count`
fn ask_for_frames(h: &Harness<'static, BetterErcApp>, count: u64) {
    let last = h.ctx.cumulative_pass_nr().saturating_add(count);
    let ask = move |ui: &mut egui::Ui| {
        if ui.ctx().cumulative_pass_nr() < last {
            ui.ctx().request_repaint();
        }
    };
    h.ctx.on_end_pass("ask for frames", Arc::new(ask));
}

#[test]
fn settle_goes_on_while_frames_are_asked_for() {
    let mut h = app(options(Vec::new(), no_views));
    ask_for_frames(&h, 20);
    settle(&mut h);
    assert!(h.try_run().is_ok_and(|frames| frames == 1), "not at rest");
}

#[test]
#[should_panic(expected = "the drawing does not come to rest")]
fn settle_fails_when_the_drawing_never_rests() {
    let mut h = app(options(Vec::new(), no_views));
    ask_for_frames(&h, u64::MAX);
    settle_within(&mut h, Duration::ZERO);
}

/// The app in a window of `size` points on a screen with `scale` pixels to the point. Its frames are as short as on a
/// real screen: with the steps of [`app`] a press of the button that lasts a frame is a drag.
pub fn app_sized(
    options: AppOptions,
    size: egui::Vec2,
    scale: f32,
) -> Harness<'static, BetterErcApp> {
    let mut h = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_step_dt(1.0 / 60.0)
        .wgpu()
        .build_eframe(|cc| BetterErcApp::new(cc, options));
    settle(&mut h);
    h
}
