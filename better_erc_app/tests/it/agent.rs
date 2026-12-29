//! The Agent page with fake agents: small scripts that say how they were started. No test starts a real one, asks the
//! login shell or searches the folders of this PC.
#![cfg(unix)]

use crate::history::click_with;
use crate::support::{app, copy, options, painted, settle, settle_until};
use better_erc_app::BetterErcApp;
use better_erc_app::agent::AgentOptions;
use better_erc_app::session::Request;
use better_erc_app::views::AgentView;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, ViewportCommand, ViewportEvent, ViewportId};
use egui_kittest::{Harness, kittest::NodeT, kittest::Queryable};
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use ve_app::Layout;

pub type App = Harness<'static, BetterErcApp>;

const DESIGN: &str = "i2c-10_non_equal_pull_ups";

/// Says its arguments and folder, then does what it is told
const AGENT: &str = r#"#!/bin/sh
echo "args: $*."
echo "in: $(basename "$PWD")."
while read -r line; do
  case $line in
    bye) echo "so long"; exit 3 ;;
    *) echo "heard $line." ;;
  esac
done
"#;

fn agent_view() -> Layout {
    Layout::tabs_of(vec![Box::<AgentView>::default()])
}

/// The app with one design and the programs `names`, each a file with `text`. `scratch` names the folders of the test.
fn with_programs(scratch: &str, names: &[&str], text: &str) -> App {
    with_bridge(scratch, names, text, None)
}

/// The same, with the program that leads an agent to the app
pub fn with_bridge(scratch: &str, names: &[&str], text: &str, bridge: Option<PathBuf>) -> App {
    let design = copy(DESIGN, scratch, "");
    let programs = design.with_file_name("programs");
    std::fs::create_dir_all(&programs).unwrap();
    for name in names {
        add_program(&programs, name, text);
    }
    let shell = programs.join("fake-shell").display().to_string();
    let path = format!("{}:/usr/bin:/bin", programs.display());
    let env = HashMap::from([("PATH".to_owned(), path), ("SHELL".to_owned(), shell)]);
    let mut options = options(vec![design], agent_view);
    options.session.agent = AgentOptions {
        env: Some(env),
        installers: Vec::new(),
        bridge,
        ..AgentOptions::default()
    };
    let mut h = app(options);
    settle_until(&mut h, "the search for the programs", |h| {
        h.query_by_label("Search again").is_some()
    });
    h
}

fn add_program(folder: &Path, name: &str, text: &str) {
    let file = folder.join(name);
    std::fs::write(&file, text).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The text in the terminal; empty without one
pub fn screen(h: &App) -> String {
    let screen = h.query_by_label("Terminal");
    screen
        .and_then(|node| node.accesskit_node().value())
        .unwrap_or_default()
}

pub fn wait_for(h: &mut App, text: &str) {
    settle_until(h, text, |h| screen(h).contains(text));
}

pub fn click(h: &mut App, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    settle(h);
}

pub fn type_line(h: &mut App, line: &str) {
    h.event(Event::Text(line.to_owned()));
    h.key_press(Key::Enter);
    h.run_steps(2);
}

pub fn design_folder(h: &App) -> PathBuf {
    let projects = h.state().session().workspace().projects();
    projects[0].path.parent().unwrap().to_owned()
}

#[test]
fn an_agent_starts_in_the_folder_of_the_design_and_hears_the_keyboard() {
    let mut h = with_programs("agent-start", &["claude"], AGENT);
    let folder = design_folder(&h);
    h.get_by_label(&format!("In {}", folder.display()));
    assert!(
        h.query_by_label("Terminal").is_none(),
        "nothing starts by itself"
    );
    click(&mut h, "Start Claude");
    wait_for(&mut h, "in: agent-start.");
    assert!(screen(&h).contains("args: --session-id "));
    h.get_by_label("works");
    type_line(&mut h, "hello");
    wait_for(&mut h, "heard hello.");
}

#[test]
fn an_ended_agent_keeps_its_text_and_resumes_its_conversation() {
    let mut h = with_programs("agent-resume", &["claude"], AGENT);
    click(&mut h, "Start Claude");
    wait_for(&mut h, "in: ");
    // The id is one word; the terminal may wrap the line in it
    let id = |h: &App, option: &str| {
        let text = screen(h).replace('\n', "");
        let (_, rest) = text.split_once(option).unwrap();
        rest.trim_start().split('.').next().unwrap().to_owned()
    };
    let first = id(&h, "--session-id");
    type_line(&mut h, "bye");
    settle_until(&mut h, "the end", |h| {
        h.query_by_label("ended with exit code 3").is_some()
    });
    assert!(screen(&h).contains("so long"));

    click(&mut h, "Resume");
    wait_for(&mut h, "--resume");
    wait_for(&mut h, "in: ");
    assert_eq!(id(&h, "--resume"), first);
    type_line(&mut h, "bye");
    settle_until(&mut h, "the second end", |h| {
        h.query_by_label("Start again").is_some()
    });
    click(&mut h, "Start again");
    wait_for(&mut h, "--session-id");
    wait_for(&mut h, "in: ");
    assert_ne!(id(&h, "--session-id"), first, "a new conversation");
}

#[test]
fn a_shell_has_nothing_to_resume() {
    let mut h = with_programs("agent-shell", &["fake-shell"], AGENT);
    click(&mut h, "Start Shell");
    wait_for(&mut h, "args: .");
    click(&mut h, "End");
    settle_until(&mut h, "the end", |h| {
        h.query_by_label("Start again").is_some()
    });
    h.get_by_label("was ended by signal 1");
    assert!(h.get_by_label("Resume").accesskit_node().is_disabled());
    click(&mut h, "Another program");
    settle_until(&mut h, "the start page", |h| {
        h.query_by_label("Start Shell").is_some()
    });
}

#[test]
fn a_program_that_is_not_found_is_listed_with_the_folders_searched() {
    let mut h = with_programs("agent-missing", &["claude"], AGENT);
    let codex = h.get_by_label("Start Codex");
    assert!(codex.accesskit_node().is_disabled());
    let programs = design_folder(&h).join("programs");
    let why = format!(
        "codex is in none of the folders searched: {}, /usr/bin, /bin",
        programs.display()
    );
    h.get_by_label_contains(&why);
    // Found once it is installed
    add_program(&programs, "codex", AGENT);
    click(&mut h, "Search again");
    settle_until(&mut h, "the new search", |h| {
        let codex = h.query_by_label("Start Codex");
        codex.is_some_and(|codex| !codex.accesskit_node().is_disabled())
    });
    click(&mut h, "Start Codex");
    wait_for(&mut h, "args: .");
}

#[test]
fn a_typed_command_runs_without_a_shell() {
    let mut h = with_programs("agent-command", &["tool"], AGENT);
    assert!(
        h.get_by_label("Start command")
            .accesskit_node()
            .is_disabled()
    );
    h.get_by_label("Command line").focus();
    h.run();
    h.event(Event::Text("tool 'a b' $HOME".to_owned()));
    h.run();
    click(&mut h, "Start command");
    wait_for(&mut h, "args: a b $HOME.");
    // Nothing of it goes into the saved layout
    let mut storage = Storage::default();
    eframe::App::save(h.state_mut(), &mut storage);
    assert!(!storage.0.is_empty());
    for (key, value) in &storage.0 {
        assert!(!value.contains("a b"), "{key} has the command line");
        assert!(!value.contains("args:"), "{key} has the text");
    }
}

#[derive(Default)]
struct Storage(HashMap<String, String>);

impl eframe::Storage for Storage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

#[test]
fn a_project_with_a_program_at_work_asks_before_it_closes() {
    let mut h = with_programs("agent-close-project", &["claude"], AGENT);
    let session = h.state().session().clone();
    let project = session.workspace().projects()[0].name.clone();
    let close = better_erc_app::session::Request::Close(project.clone());
    click(&mut h, "Start Claude");
    wait_for(&mut h, "in: ");
    session.apply([close.clone()]);
    settle(&mut h);
    h.get_by_label(&format!("Claude works in {project}."));
    click(&mut h, "Keep open");
    assert_eq!(session.workspace().projects().len(), 1);
    type_line(&mut h, "still there");
    wait_for(&mut h, "heard still there.");

    session.apply([close]);
    settle(&mut h);
    click(&mut h, "End and close");
    assert!(session.workspace().projects().is_empty());
}

/// Presses the window's close button; whether the window stays
fn is_held(h: &mut App) -> bool {
    let window = h.input_mut().viewports.entry(ViewportId::ROOT).or_default();
    window.events.push(ViewportEvent::Close);
    h.step();
    let commands = &h.output().viewport_output[&ViewportId::ROOT].commands;
    commands.contains(&ViewportCommand::CancelClose)
}

#[test]
fn the_window_asks_once_while_a_program_works() {
    let mut h = with_programs("agent-close-window", &["claude"], AGENT);
    assert!(!is_held(&mut h), "nothing works");
    click(&mut h, "Start Claude");
    wait_for(&mut h, "in: ");
    assert!(is_held(&mut h));
    settle(&mut h);
    click(&mut h, "Keep open");
    assert!(is_held(&mut h), "it asks again after it was kept open");
    settle(&mut h);
    click(&mut h, "End and close");
    assert!(!is_held(&mut h));
}

/// The program ignores the hang-up, so the thread of its pseudoterminal has to kill it
#[cfg(target_os = "linux")]
#[test]
fn no_program_outlives_the_app() {
    let stubborn = "#!/bin/sh\ntrap '' HUP\necho \"pid $$.\"\nwhile :; do sleep 0.05; done\n";
    let mut h = with_programs("agent-quit", &["claude"], stubborn);
    click(&mut h, "Start Claude");
    wait_for(&mut h, "pid ");
    let text = screen(&h);
    let (_, pid) = text.split_once("pid ").unwrap();
    let process = Path::new("/proc").join(pid.split('.').next().unwrap());
    assert!(process.exists());
    drop(h);
    assert!(!process.exists(), "it still runs");
}

/// Says each byte it gets, from a terminal that passes every key on
const BYTES: &str = r#"#!/bin/sh
stty raw -echo
printf 'ready.'
while :; do printf '%s.' "$(dd bs=1 count=1 2>/dev/null | od -An -tx1 | tr -d ' \n')"; done
"#;

/// Ctrl as Linux and Windows report it
const CTRL: Modifiers = Modifiers::CTRL.plus(Modifiers::COMMAND);

/// Presses K with `modifiers`; whether the command palette opens, which lists the app's actions
fn opens_the_palette(h: &mut App, modifiers: Modifiers) -> bool {
    let is_open = |h: &App| painted(h).iter().any(|text| text.text() == "Open folder…");
    assert!(!is_open(h));
    h.key_press_modifiers(modifiers, Key::K);
    settle(h);
    is_open(h)
}

#[test]
fn the_terminal_keeps_the_keys_of_the_history_and_the_mouse_still_goes_back() {
    let mut h = with_programs("agent-history", &["claude"], AGENT);
    let session = h.state().session().clone();
    let parts = session.workspace().select(&session.focus().scope).parts();
    let part = parts[0].part.item.clone();
    session.apply([Request::Select(vec![part])]);
    settle(&mut h);
    click(&mut h, "Start Claude");
    wait_for(&mut h, "in: agent-history.");
    h.key_press_modifiers(Modifiers::ALT, Key::ArrowLeft);
    settle(&mut h);
    assert_eq!(session.focus().selection.len(), 1);
    click_with(&mut h, PointerButton::Extra1);
    assert!(session.focus().selection.is_empty());
}

#[test]
fn the_terminal_gets_its_keys_before_the_app() {
    let mut h = with_programs("agent-keys", &["claude"], BYTES);
    click(&mut h, "Start Claude");
    wait_for(&mut h, "ready.");
    let none = Modifiers::NONE;
    let mut expected = "ready.".to_owned();
    for (modifiers, key, bytes) in [
        (CTRL, Key::W, "17."),
        (CTRL, Key::Tab, "09."),
        (none, Key::F1, "1b.4f.50."),
        (none, Key::F5, "1b.5b.31.35.7e."),
        (none, Key::F6, "1b.5b.31.37.7e."),
        (none, Key::F10, "1b.5b.32.31.7e."),
        (none, Key::F12, "1b.5b.32.34.7e."),
        // Actions of the app: open files, the page panel, the command palette
        (CTRL, Key::O, "0f."),
        (CTRL, Key::B, "02."),
        (CTRL, Key::K, "0b."),
    ] {
        h.key_press_modifiers(modifiers, key);
        expected.push_str(bytes);
        settle_until(&mut h, &format!("{key:?} in the program"), |h| {
            screen(h).replace('\n', "").contains(&expected)
        });
    }
    let with_shift = CTRL.plus(Modifiers::SHIFT);
    assert!(
        opens_the_palette(&mut h, with_shift),
        "Ctrl+Shift+K is lost"
    );
}

#[test]
fn the_keys_are_the_apps_again_after_the_program_ended() {
    let mut h = with_programs("agent-keys-end", &["claude"], AGENT);
    click(&mut h, "Start Claude");
    wait_for(&mut h, "in: ");
    type_line(&mut h, "bye");
    settle_until(&mut h, "the end", |h| {
        h.query_by_label("ended with exit code 3").is_some()
    });
    assert!(opens_the_palette(&mut h, CTRL), "Ctrl+K is lost");
}
