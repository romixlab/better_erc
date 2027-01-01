//! The reports that belong to a design: the files the setting `WIRE-19.reports` names, else those with the names
//! `kicad-cli` gives them beside the design, else, when `WIRE-19.run` asks, what `kicad-cli` says now

use super::{KicadReports, RuleReport, parse};
use crate::ctx::Config;
use crate::project_file::part_files::read_text;
use crate::wire::{KICAD_REPORTS, KICAD_RUN};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// How much later than the report a design file must be saved to count as newer: a checkout writes both at once
const SAVED_TOGETHER_MAX: Duration = Duration::from_secs(60);

/// How long one of KiCad's checkers may take
const RUN_TIME_MAX: Duration = Duration::from_secs(600);

/// How often a running checker is looked at
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// KiCad's command line tool
#[cfg(target_os = "macos")]
const KICAD_CLI: &str = "/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli";
#[cfg(not(target_os = "macos"))]
const KICAD_CLI: &str = "kicad-cli";

/// The option of `pcb drc` that fills the zones before it looks, which older versions lack
const REFILL: &str = "--refill-zones";

/// What a report made by `kicad-cli` in this run is called
const MADE_NOW: &str = "kicad-cli";

/// A design whose reports are wanted
#[derive(Clone, Copy, Debug)]
pub struct Place<'a> {
    /// The project directory
    pub dir: &'a Path,
    /// The design's main file in it; its reports share its name
    pub main: &'a str,
    /// The design files read, relative to `dir`, to see which were saved after a report; empty: no report is held
    /// against them
    pub files: &'a [String],
}

/// Whether the settings ask for a run of `kicad-cli`
pub(crate) fn asked(config: &Config) -> bool {
    let key = format!("WIRE-19.{}", KICAD_RUN.name);
    // A word setting holds the index of its word
    config.params.get(&key).is_some_and(|v| *v > 0.5)
}

/// The reports of the design at `place`. `kicad-cli` is started only when the settings ask for it; the files that
/// `WIRE-19.reports` names have been read by [`Config::read_paths`].
pub fn of_design(place: Place, config: &Config) -> KicadReports {
    if asked(config) {
        return run(place, OsStr::new(KICAD_CLI));
    }
    let mut out = KicadReports::default();
    let key = format!("WIRE-19.{}", KICAD_REPORTS.name);
    if let Some(paths) = config.paths.get(&key) {
        for path in paths {
            // One that could not be read has failed the run before
            if let Some(text) = config.files.get(path) {
                out.take(place, path, text);
            }
        }
        return out;
    }
    let Some(stem) = stem(place.main) else {
        return out;
    };
    for end in ["erc", "drc"] {
        let file = format!("{stem}-{end}.json");
        let path = place.dir.join(&file);
        if !path.is_file() {
            continue;
        }
        match read_text("KiCad report", &path) {
            Ok(text) => out.take(place, &file, &text),
            Err(why) => out.gaps.push(why),
        }
    }
    out
}

/// A KiCad file's name without its ending
fn stem(main: &str) -> Option<&str> {
    [".kicad_pro", ".kicad_sch", ".kicad_pcb"]
        .iter()
        .find_map(|end| main.strip_suffix(end))
}

fn name_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

impl KicadReports {
    /// Adds the report in `text`, or why it is not one of this design's
    fn take(&mut self, place: Place, file: &str, text: &str) {
        match parse(file, text) {
            Ok(report) if !is_of(&report, place.main) => self.gaps.push(format!(
                "{file} is a report on {}, not on this design",
                report.source.as_deref().unwrap_or_default()
            )),
            Ok(mut report) => {
                report.newer = saved_after(place, file);
                self.reports.push(report);
            }
            Err(why) => self.gaps.push(why),
        }
    }
}

/// Whether a report is about the design `main`: by the file it names, when it names one
fn is_of(report: &RuleReport, main: &str) -> bool {
    let named = report.source.as_deref().filter(|s| !s.is_empty());
    named.is_none_or(|source| stem(name_of(source)) == stem(name_of(main)))
}

/// The design files saved after the report `file`; none where the file system does not say
fn saved_after(place: Place, file: &str) -> Vec<String> {
    let saved = |name: &str| -> Option<SystemTime> {
        std::fs::metadata(place.dir.join(name))
            .ok()?
            .modified()
            .ok()
    };
    let Some(made) = saved(file) else {
        return Vec::new();
    };
    place
        .files
        .iter()
        .filter(|name| {
            saved(name)
                .and_then(|at| at.duration_since(made).ok())
                .is_some_and(|later| later > SAVED_TOGETHER_MAX)
        })
        .cloned()
        .collect()
}

/// A directory of this run's own, removed with what is in it at the end
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> std::io::Result<Scratch> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("berc-kicad-{}-{n}", std::process::id()));
        // Refuses a directory or link somebody else put there
        std::fs::create_dir(&dir)?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // What is left is in the system's temporary directory, which the system clears
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Runs the ERC on the schematic and the DRC on the board of the design at `place`, whichever are there. Zones
/// are filled anew for the check where the version can, so that fills left out of the file are no open nets; the board
/// file stays as it is.
fn run(place: Place, program: &OsStr) -> KicadReports {
    let mut out = KicadReports::default();
    let Some(stem) = stem(place.main) else {
        out.gaps.push(format!(
            "{} is no KiCad design to run its checks on",
            place.main
        ));
        return out;
    };
    let scratch = match Scratch::new() {
        Ok(scratch) => scratch,
        Err(e) => {
            out.gaps
                .push(format!("no temporary directory for KiCad's reports: {e}"));
            return out;
        }
    };
    let sheet = format!("{stem}.kicad_sch");
    let board = format!("{stem}.kicad_pcb");
    let is_there = |file: &str| place.dir.join(file).is_file();
    let mut commands: Vec<(Vec<&str>, &str)> = Vec::new();
    if is_there(&sheet) {
        commands.push((vec!["sch", "erc"], &sheet));
    }
    if is_there(&board) {
        let mut args = vec!["pcb", "drc"];
        if is_there(&sheet) {
            args.push("--schematic-parity");
        }
        if offers(program, REFILL) {
            args.push(REFILL);
        }
        commands.push((args, &board));
    }
    for (args, file) in commands {
        let report = scratch.0.join(format!("{}.json", args[1]));
        let mut command = Command::new(program);
        command
            .args(&args)
            .args(["--format", "json", "--severity-all", "--output"])
            .arg(&report)
            .arg(Path::new(".").join(file))
            .current_dir(place.dir);
        let text = finish(&mut command).and_then(|()| read_text("KiCad report", &report));
        match text.and_then(|text| parse(MADE_NOW, &text)) {
            Ok(report) => out.reports.push(report),
            Err(why) => out.gaps.push(format!(
                "`kicad-cli {} {}` on {file}: {why}",
                args[0], args[1]
            )),
        }
    }
    out
}

/// Whether the `pcb drc` of this version knows `option`
fn offers(program: &OsStr, option: &str) -> bool {
    Command::new(program)
        .args(["pcb", "drc", "--help"])
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains(option))
}

/// Runs a command to its end, with nothing to read and its output dropped
///
/// # Errors
///
/// It does not start, fails, or takes longer than [`RUN_TIME_MAX`]; it is then stopped.
fn finish(command: &mut Command) -> Result<(), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("it does not start: {e}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("it failed ({status})")),
            Ok(None) if started.elapsed() < RUN_TIME_MAX => std::thread::sleep(POLL_INTERVAL),
            still => {
                // Gone already, or stopped here: either way there is nothing more to do about it
                child.kill().ok();
                child.wait().ok();
                return Err(match still {
                    Err(e) => format!("its end was not seen: {e}"),
                    Ok(_) => format!("it took longer than {} s", RUN_TIME_MAX.as_secs()),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kicad_report::Checker;

    const ERC: &str = r#"{"$schema": "https://schemas.kicad.org/erc.v1.json", "sheets": []}"#;

    fn drc(source: &str) -> String {
        format!(
            r#"{{"$schema": "https://schemas.kicad.org/drc.v1.json", "source": "{source}", "violations": []}}"#
        )
    }

    /// A scratch directory with these files
    fn dir(files: &[(&str, &str)]) -> Scratch {
        let scratch = Scratch::new().unwrap();
        for (name, text) in files {
            std::fs::write(scratch.0.join(name), text).unwrap();
        }
        scratch
    }

    fn place<'a>(dir: &'a Scratch, files: &'a [String]) -> Place<'a> {
        Place {
            dir: &dir.0,
            main: "a.kicad_pro",
            files,
        }
    }

    #[test]
    fn reports_beside_the_design() {
        let d = dir(&[
            ("a-erc.json", ERC),
            ("a-drc.json", &drc("a.kicad_pcb")),
            ("b-erc.json", ERC),
        ]);
        let found = of_design(place(&d, &[]), &Config::default());
        let checkers: Vec<Checker> = found.reports.iter().map(|r| r.checker).collect();
        assert_eq!(checkers, [Checker::Erc, Checker::Drc]);
        assert!(found.gaps.is_empty(), "{:?}", found.gaps);
    }

    #[test]
    fn a_report_on_another_board_is_not_used() {
        let d = dir(&[("a-drc.json", &drc("old.kicad_pcb")), ("a-erc.json", "{")]);
        let found = of_design(place(&d, &[]), &Config::default());
        assert!(found.reports.is_empty());
        assert_eq!(found.gaps.len(), 2, "{:?}", found.gaps);
        assert!(found.gaps[1].contains("old.kicad_pcb"), "{:?}", found.gaps);
    }

    /// The test sets the times itself: one sheet saved an hour after the report, one within the same checkout
    #[test]
    fn files_saved_after_the_report() {
        let d = dir(&[
            ("a-erc.json", ERC),
            ("a.kicad_sch", ""),
            ("b.kicad_sch", ""),
        ]);
        let made = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for (name, later) in [("a-erc.json", 0), ("a.kicad_sch", 3600), ("b.kicad_sch", 5)] {
            let file = std::fs::File::options()
                .write(true)
                .open(d.0.join(name))
                .unwrap();
            file.set_modified(made + Duration::from_secs(later))
                .unwrap();
        }
        let files = ["a.kicad_sch".to_owned(), "b.kicad_sch".to_owned()];
        let found = of_design(place(&d, &files), &Config::default());
        assert_eq!(found.reports[0].newer, ["a.kicad_sch"]);
    }

    #[test]
    fn a_missing_kicad_is_said() {
        let d = dir(&[("a.kicad_sch", ""), ("a-erc.json", ERC)]);
        let found = run(place(&d, &[]), OsStr::new("berc-test-no-such-program"));
        assert!(found.reports.is_empty());
        assert_eq!(found.gaps.len(), 1);
        assert!(found.gaps[0].contains("does not start"), "{:?}", found.gaps);
    }

    /// The real kicad-cli on a test schematic, copied so that it writes nothing beside the sources
    #[test]
    fn what_kicad_says_now() {
        if Command::new(KICAD_CLI).arg("version").output().is_err() {
            println!("skipped: kicad-cli missing");
            return;
        }
        let case = Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../test_schematics/sources/wire-17_silenced_rules/wire-17_silenced_rules.kicad_sch",
        );
        let sheet = std::fs::read_to_string(case).unwrap();
        let d = dir(&[("a.kicad_sch", &sheet)]);
        let found = run(place(&d, &[]), OsStr::new(KICAD_CLI));
        assert!(found.gaps.is_empty(), "{:?}", found.gaps);
        let rules: Vec<&str> = found.reports[0]
            .violations
            .iter()
            .map(|v| v.rule.as_str())
            .collect();
        assert!(rules.contains(&"power_pin_not_driven"), "{rules:?}");
    }
}
