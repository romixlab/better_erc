//! The berc commands that the book and the agent skills show: each is one the command line takes, and the output that
//! the book shows for the demo boards is what berc prints.

use erc_cases::demo::{self, Step};
use std::path::{Path, PathBuf};
use std::process::Command;

fn markdown(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            markdown(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}

/// The words of a command line up to a pipe, a redirection, a comment or the next command
fn words(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    for c in line.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None => match c {
                '\'' | '"' => quote = Some(c),
                '|' | '>' | ';' | '&' => break,
                '#' if word.is_empty() => break,
                ' ' => words.extend((!word.is_empty()).then(|| std::mem::take(&mut word))),
                _ => word.push(c),
            },
        }
    }
    words.extend((!word.is_empty()).then_some(word));
    words
}

/// The berc command lines in the shell blocks of a page: each line of `sh`, those after a `$` in `console`. A usage
/// line with `[OPTIONS]` is none.
fn commands(text: &str) -> Vec<String> {
    let mut prompt = None;
    let mut fenced = false;
    let mut out = Vec::new();
    for line in text.replace("\\\n", " ").lines() {
        let line = line.trim();
        if let Some(language) = line.strip_prefix("```") {
            prompt = match language {
                "sh" if !fenced => Some(""),
                "console" if !fenced => Some("$ "),
                _ => None,
            };
            fenced = !fenced;
        } else if let Some(line) = prompt.and_then(|p| line.strip_prefix(p)) {
            out.push(line.to_owned());
        }
    }
    out.retain(|l| l.starts_with("berc ") && !l.contains(['[', '<']));
    out
}

#[test]
fn every_command_shown_is_one_berc_takes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut pages = vec![root.join("README.md")];
    markdown(&root.join("docs"), &mut pages);
    markdown(&root.join(".agents/skills"), &mut pages);
    let mut seen = 0;
    let mut wrong = Vec::new();
    for page in pages {
        let text = std::fs::read_to_string(&page).expect("a page");
        for line in commands(&text) {
            seen += 1;
            if let Err(e) = berc::cli::command().try_get_matches_from(words(&line))
                && e.use_stderr()
            {
                let why = e.to_string();
                let why = why.lines().next().unwrap_or_default();
                wrong.push(format!("{}: {line}\n    {why}", page.display()));
            }
        }
    }
    assert!(seen > 100, "only {seen} commands found");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Starts a block whose output berc wrote: `<!-- berc:run STEP | COMMAND | PICK... -->`, see `docs/development.md`
const RUN: &str = "<!-- berc:run ";
const RUN_END: &str = "<!-- berc:run-end -->";
/// What the time of a run reads as in the book
const TIME: &str = "300 ms";
/// What the version of berc reads as in the book, as in the pictures of the app: a release changes no page
const VERSION: &str = "1.2.3";

/// What a block of the book shows of a command's output
#[derive(Default)]
struct Pick<'a> {
    /// Starts at the first line that contains this
    from: Option<&'a str>,
    /// Ends before the first line after it that contains this
    to: Option<&'a str>,
    /// Shows at most this many characters of a line
    width: Option<usize>,
}

impl<'a> Pick<'a> {
    fn parse(words: impl Iterator<Item = &'a str>) -> Pick<'a> {
        let mut pick = Pick::default();
        for word in words {
            let (key, value) = word
                .trim()
                .split_once(' ')
                .expect("`from`, `to` or `width`");
            match key {
                "from" => pick.from = Some(value),
                "to" => pick.to = Some(value),
                "width" => pick.width = Some(value.parse().expect("a number of characters")),
                _ => panic!("{key}: not `from`, `to` or `width`"),
            }
        }
        pick
    }

    /// The lines it shows, with `...` where it leaves some out
    fn of(&self, output: &str) -> String {
        let lines: Vec<&str> = output.trim_end().lines().collect();
        let find = |text: &str, after: usize| {
            let at = lines.iter().skip(after).position(|l| l.contains(text));
            after + at.unwrap_or_else(|| panic!("no line has {text:?} in:\n{output}"))
        };
        let from = self.from.map_or(0, |t| find(t, 0));
        let to = self.to.map_or(lines.len(), |t| find(t, from + 1));
        let mut shown: Vec<String> = Vec::new();
        shown.extend((from > 0).then(|| "...".to_owned()));
        shown.extend(lines[from..to].iter().map(|l| self.cut(l)));
        while shown.last().is_some_and(String::is_empty) {
            shown.pop();
        }
        shown.extend((to < lines.len()).then(|| "...".to_owned()));
        shown.join("\n")
    }

    fn cut(&self, line: &str) -> String {
        match self.width {
            Some(width) if line.chars().count() > width => {
                let kept: String = line.chars().take(width).collect();
                format!("{} …", kept.trim_end())
            }
            _ => line.trim_end().to_owned(),
        }
    }
}

/// The output with the version of berc replaced
fn without_version(output: &str) -> String {
    let named = |version: &str| format!("better_erc {version}");
    output.replace(&named(env!("CARGO_PKG_VERSION")), &named(VERSION))
}

/// The output with the time of the run replaced
fn without_time(output: &str) -> String {
    let line = |l: &str| match l.rsplit_once(" · ") {
        Some((start, time)) if time.ends_with(" ms") && l.contains(" checks: ") => {
            format!("{start} · {TIME}")
        }
        _ => l.to_owned(),
    };
    output.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// What `command` prints in a copy of the demo boards at `step`, as on a PC without KiCad and without settings
fn run(step: Step, command: &str) -> String {
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("book")
        .join(std::process::id().to_string());
    std::fs::remove_dir_all(&scratch).ok();
    let home = scratch.join("home");
    std::fs::create_dir_all(&home).expect("a scratch home");
    let boards = scratch.join("examples");
    demo::copy(step, &boards).expect("the demo boards");
    // What `berc diff` compares with
    let drawn = scratch.join("drawn");
    demo::copy(Step::Drawn, &drawn).expect("the demo boards as drawn");
    std::fs::rename(drawn.join("sensor_node"), boards.join("before")).expect("moved");
    let mut words = words(command);
    assert_eq!(words.remove(0), "berc", "{command}");
    let output = Command::new(env!("CARGO_BIN_EXE_berc"))
        .args(&words)
        .current_dir(&boards)
        .env("BERC_USAGE", "off")
        .env("KICAD_CONFIG_HOME", "/nonexistent")
        .env_remove("NO_COLOR")
        .env_remove("COMPLETE")
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .output()
        .expect("berc runs");
    std::fs::remove_dir_all(&scratch).ok();
    // A terminal shows both
    let text = [output.stdout, output.stderr].concat();
    let text = String::from_utf8(text).expect("text");
    // A terminal does not get this note, and the reader has one
    let text = text.strip_suffix(berc::cli::GUIDANCE).unwrap_or(&text);
    without_version(&without_time(text))
}

/// The page with the output of each of its blocks written again
fn with_outputs(page: &str) -> String {
    let mut out = String::new();
    let mut rest = page;
    while let Some(at) = rest.find(RUN) {
        let (before, block) = rest.split_at(at);
        let (head, body) = block.split_once(" -->").expect("the end of the marker");
        let (_, after) = body.split_once(RUN_END).expect("a berc:run-end");
        let mut parts = head[RUN.len()..].split('|').map(str::trim);
        let step = parts.next().expect("a step");
        let step = Step::named(step).unwrap_or_else(|| panic!("{step}: no step of the demo"));
        let command = parts.next().expect("a command");
        let shown = Pick::parse(parts).of(&run(step, command));
        out.push_str(before);
        out.push_str(&format!(
            "{head} -->\n\n```console\n$ {command}\n{shown}\n```\n\n{RUN_END}"
        ));
        rest = after;
    }
    out + rest
}

/// `BLESS=1` writes the outputs into the pages
#[test]
fn the_outputs_shown_are_what_berc_prints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut pages = Vec::new();
    markdown(&root.join("docs"), &mut pages);
    let bless = std::env::var_os("BLESS").is_some();
    let mut stale = Vec::new();
    for page in pages {
        let text = std::fs::read_to_string(&page).expect("a page");
        let fresh = with_outputs(&text);
        if fresh == text {
            continue;
        }
        if bless {
            std::fs::write(&page, fresh).expect("the page is written");
        } else {
            stale.push(page.display().to_string());
        }
    }
    assert!(
        stale.is_empty(),
        "berc prints something else than these pages show; `just book-outputs` writes them again:\n{}",
        stale.join("\n")
    );
}
