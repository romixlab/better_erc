//! What the checker says of every setting of a demo.

use crate::demo::{Choice, Demo, Setting};
use crate::sheet::Sheet;
use crate::{Error, read};
use erc_checks::ctx::Config;
use erc_checks::project_file::ProjectFile;
use erc_checks::{Confidence, Finding, RunOptions, run_imported};
use erc_model::{ImportOptions, MemFiles};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The checks about the drawing style of a sheet, which no demo shows
const DRAWING: &str = "DRAW";

const NO_PANIC: &str = "no thread panics with the lock";

/// A finding as the pages show it
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Said {
    pub check: String,
    pub severity: &'static str,
    /// The message, with `(estimate)` after it as `berc check` prints it
    pub message: String,
    pub fix: String,
    pub subjects: Vec<String>,
}

impl Said {
    fn of(f: &Finding) -> Said {
        let estimate = match f.confidence {
            Confidence::Estimate => " (estimate)",
            _ => "",
        };
        Said {
            check: f.check.clone(),
            severity: f.severity.name(),
            message: format!("{}{estimate}", f.message),
            fix: f.fix.clone().unwrap_or_default(),
            subjects: f.subjects.iter().map(|s| s.name.clone()).collect(),
        }
    }
}

/// A demo with the findings of its settings: each setting is run once, when it is asked for first
pub struct Recording {
    pub demo: Demo,
    text: String,
    /// The checks that run
    only: Vec<String>,
    runs: Mutex<BTreeMap<Setting, Vec<Said>>>,
}

/// Lays `over` on `under`; a table is joined with the one under it, anything else replaces
fn overlay(under: &mut toml::Table, over: &toml::Table) {
    for (key, value) in over {
        match (under.get_mut(key), value) {
            (Some(toml::Value::Table(u)), toml::Value::Table(o)) => overlay(u, o),
            _ => {
                under.insert(key.clone(), value.clone());
            }
        }
    }
}

impl Demo {
    fn chosen(&self, setting: &Setting) -> Vec<&Choice> {
        self.controls
            .iter()
            .zip(setting)
            .map(|(c, i)| &c.options[*i])
            .collect()
    }

    /// The file name of its sheet
    pub fn sheet_file(&self) -> String {
        format!("{}.kicad_sch", self.name)
    }

    /// The sheet and the project file of a setting, as `berc check` reads them
    ///
    /// # Errors
    /// The sheet does not read, or an option edits what it does not have.
    pub fn files(&self, setting: &Setting) -> Result<(String, String), Error> {
        let text = read(&self.dir.join(self.sheet_file()))?;
        let sheet = Sheet::read(&self.sheet_file(), &text)?;
        self.files_of(&sheet, setting)
    }

    fn files_of(&self, sheet: &Sheet, setting: &Setting) -> Result<(String, String), Error> {
        let chosen = self.chosen(setting);
        let edits: Vec<_> = chosen.iter().map(|c| &c.sheet).collect();
        let mut project = self.project.clone();
        for c in &chosen {
            overlay(&mut project, &c.project);
        }
        Ok((sheet.edited(&edits)?, project.to_string()))
    }

    /// The recording of the demo, with nothing run yet
    ///
    /// # Errors
    /// The sheet of the demo is missing.
    pub fn open(self) -> Result<Recording, Error> {
        let text = read(&self.dir.join(self.sheet_file()))?;
        let only = if self.whole_report {
            let has_checks = |c: &String| {
                let mut all = erc_checks::meta::registered().into_iter();
                all.any(|r| r.meta().category == c)
            };
            let all = erc_checks::catalogue::catalogue().categories.iter();
            all.map(|c| c.id.clone())
                .filter(|c| c != DRAWING && has_checks(c))
                .collect()
        } else {
            self.checks.clone()
        };
        Ok(Recording {
            demo: self,
            text,
            only,
            runs: Mutex::default(),
        })
    }

    fn run(&self, sheet: &Sheet, setting: &Setting, only: &[String]) -> Result<Vec<Said>, Error> {
        let wrong =
            |e: &dyn std::fmt::Display| Error::demo(&self.name, format!("{setting:?}: {e}"));
        let (text, project) = self.files_of(sheet, setting)?;
        let file = self.sheet_file();
        let files = MemFiles::default().with(file.as_str(), text);
        let imported = erc_kicad::project::read(&files, &file, &ImportOptions::default())
            .map_err(|e| wrong(&e))?;
        let project = ProjectFile::parse(&format!("{}.berc.toml", self.name), &project)
            .map_err(|e| wrong(&e))?;
        let mut config = Config::default();
        config.overlay(&project.config);
        let opts = RunOptions {
            only: only.to_vec(),
            state: self
                .chosen(setting)
                .iter()
                .flat_map(|c| c.state.clone())
                .collect(),
            config,
            ..RunOptions::default()
        };
        let report = run_imported(&imported, &opts).map_err(|e| wrong(&e))?;
        Ok(report.findings.iter().map(Said::of).collect())
    }
}

fn threads() -> usize {
    std::env::var("CARGO_BUILD_JOBS")
        .ok()
        .and_then(|n| n.parse().ok())
        .or_else(|| std::thread::available_parallelism().ok().map(usize::from))
        .unwrap_or(1)
        .max(1)
}

impl Recording {
    /// Runs the checker on those of `settings` that it has not run on, on as many threads as `CARGO_BUILD_JOBS` allows,
    /// else on every core
    fn run(&self, settings: &[Setting]) -> Result<(), Error> {
        let missing: Vec<&Setting> = {
            let runs = self.runs.lock().expect(NO_PANIC);
            settings.iter().filter(|s| !runs.contains_key(*s)).collect()
        };
        if missing.is_empty() {
            return Ok(());
        }
        let sheet = Sheet::read(&self.demo.sheet_file(), &self.text)?;
        let next = AtomicUsize::new(0);
        let failed = Mutex::new(None);
        std::thread::scope(|scope| {
            for _ in 0..threads().min(missing.len()) {
                scope.spawn(|| {
                    while let Some(s) = missing.get(next.fetch_add(1, Ordering::Relaxed)) {
                        match self.demo.run(&sheet, s, &self.only) {
                            Ok(said) => {
                                let mut runs = self.runs.lock().expect(NO_PANIC);
                                runs.insert((*s).clone(), said);
                            }
                            Err(e) => {
                                let e = Error::demo(&self.demo.name, e);
                                *failed.lock().expect(NO_PANIC) = Some(e);
                                return;
                            }
                        }
                    }
                });
            }
        });
        failed.into_inner().expect(NO_PANIC).map_or(Ok(()), Err)
    }

    /// How many settings have run
    pub fn len(&self) -> usize {
        self.runs.lock().expect(NO_PANIC).len()
    }

    /// Whether nothing has run yet
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The findings with these options, and every other control at its good one
    ///
    /// # Errors
    /// A control or an option that the demo does not have, or the checker cannot run.
    pub fn at(&self, at: &BTreeMap<String, String>) -> Result<Vec<Said>, Error> {
        let setting = self.demo.setting(at)?;
        self.run(std::slice::from_ref(&setting))?;
        Ok(self.runs.lock().expect(NO_PANIC)[&setting].clone())
    }

    /// Where the checker disagrees with what `demo.toml` states: one line for each
    ///
    /// # Errors
    /// The `demo.toml` names an option that it does not have, or the checker cannot run.
    pub fn disagreements(&self) -> Result<Vec<String>, Error> {
        let options = self.demo.controls.iter().flat_map(|c| {
            let at = |id: &String| BTreeMap::from([(c.id.clone(), id.clone())]);
            c.options.iter().map(move |o| (at(&o.id), &o.finds))
        });
        let expects = self.demo.expects.iter().map(|e| (e.at.clone(), &e.finds));
        let stated: Vec<_> = options.chain(expects).collect();
        let settings = stated.iter().map(|(at, _)| self.demo.setting(at));
        self.run(&settings.collect::<Result<Vec<_>, _>>()?)?;

        let mut wrong = Vec::new();
        let mut seen = BTreeSet::new();
        for (at, want) in &stated {
            let said = self.at(at)?.into_iter().map(|s| s.check);
            let got: BTreeSet<String> = said.filter(|c| self.demo.checks.contains(c)).collect();
            if got != **want {
                wrong.push(format!(
                    "{} at {at:?}: demo.toml states {want:?}, better_erc reports {got:?}",
                    self.demo.name
                ));
            }
            seen.extend(got);
        }
        // The good setting is what a page calls right
        let good = self.at(&BTreeMap::new())?;
        for s in good.iter().filter(|s| s.severity == "error") {
            wrong.push(format!(
                "{} with every control at its good option: {} {}",
                self.demo.name, s.check, s.message
            ));
        }
        for check in self.demo.checks.iter().filter(|c| !seen.contains(*c)) {
            wrong.push(format!(
                "{}: no setting that demo.toml states gives {check}",
                self.demo.name
            ));
        }
        Ok(wrong)
    }

    /// The recording as the script `demo.js` of the page: the findings once, and for each setting the numbers of its
    /// own; those that every setting has are listed apart
    ///
    /// # Errors
    /// The checker cannot run on a setting.
    pub fn script(&self) -> Result<String, Error> {
        self.run(&self.demo.settings())?;
        let recorded = self.runs.lock().expect(NO_PANIC);
        let all: BTreeSet<&Said> = recorded.values().flatten().collect();
        let number: BTreeMap<&Said, usize> = all.iter().enumerate().map(|(i, s)| (*s, i)).collect();
        let always: Vec<usize> = number
            .iter()
            .filter(|(s, _)| recorded.values().all(|r| r.contains(s)))
            .map(|(_, i)| *i)
            .collect();
        let digit = |i: &usize| char::from_digit(*i as u32, 36).expect("at most 36 options");
        let runs: BTreeMap<String, Vec<usize>> = recorded
            .iter()
            .map(|(setting, said)| {
                let own = said.iter().map(|s| number[s]);
                let own = own.filter(|i| !always.contains(i)).collect();
                (setting.iter().map(digit).collect(), own)
            })
            .collect();
        let controls: Vec<_> = self
            .demo
            .controls
            .iter()
            .map(|c| {
                let options: Vec<_> = c
                    .options
                    .iter()
                    .map(|o| json!({"id": o.id, "label": o.label}))
                    .collect();
                json!({
                    "id": c.id, "label": c.label, "kind": c.kind.name(),
                    "start": c.start, "good": c.good, "options": options,
                })
            })
            .collect();
        let findings: Vec<_> = all
            .iter()
            .map(|s| json!([s.check, s.severity, s.message, s.fix, s.subjects]))
            .collect();
        let data = json!({
            "name": self.demo.name, "checks": self.demo.checks, "controls": controls,
            "findings": findings, "always": always, "runs": runs,
        });
        Ok(format!(
            "/* Recorded by erc_site: better_erc {} on every setting of this page */\n(window.DEMOS??={{}})[{}]={data};\n",
            crate::VERSION,
            json!(self.demo.name)
        ))
    }
}
