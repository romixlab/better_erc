//! A demo: a KiCad sheet, the controls that change it, and what the checker is asked about it. It lies in
//! `website/demos/<name>/` as `<name>.kicad_sch` with its `demo.toml`.

use crate::sheet::SheetEdit;
use crate::{Error, read};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The most settings a demo may have: each one is a run of the checker
pub const SETTINGS_MAX: usize = 2000;

/// The most options of one control: a setting is written with one character for each control
const OPTIONS_MAX: usize = 36;

/// `demo.toml` of a demo
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demo {
    /// The folder's name, which is the page's address too
    #[serde(skip)]
    pub name: String,
    #[serde(skip)]
    pub dir: PathBuf,
    /// What the page is called where it is linked
    pub title: String,
    /// One sentence for the cards and the search engines
    pub summary: String,
    /// The checks the page is about, the main one first. Their findings are held against what `finds` states.
    pub checks: Vec<String>,
    /// Shows the findings of all checks but those about the drawing, not of [`Demo::checks`] alone
    #[serde(default)]
    pub whole_report: bool,
    /// The address when it is not `try/<name>/`; such a demo has no page of its own
    #[serde(default)]
    pub address: Option<String>,
    /// The project file of the sheet
    #[serde(default)]
    pub project: toml::Table,
    #[serde(rename = "control")]
    pub controls: Vec<Control>,
    /// What combinations of options give that the options alone do not say
    #[serde(default, rename = "expect")]
    pub expects: Vec<Expect>,
}

/// A control of the page: a slider, a row of buttons or a switch
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    /// The option the page opens with
    pub start: String,
    /// An option that is right
    pub good: String,
    #[serde(rename = "option")]
    pub options: Vec<Choice>,
}

/// How a control looks
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Range,
    Choice,
    Switch,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Range => "range",
            Kind::Choice => "choice",
            Kind::Switch => "switch",
        }
    }
}

/// One option of a control, with what it changes
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub sheet: SheetEdit,
    /// Laid over the project file
    #[serde(default)]
    pub project: toml::Table,
    /// The states of the product the findings are asked for, as `berc check --state` takes them
    #[serde(default)]
    pub state: Vec<String>,
    /// Exactly those of [`Demo::checks`] that report with this option while every other control is at its good one
    #[serde(default)]
    pub finds: BTreeSet<String>,
}

/// What a combination gives
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expect {
    /// Options by control; a control that is not named is at its good option
    pub at: BTreeMap<String, String>,
    pub finds: BTreeSet<String>,
}

/// The option of each control, in the order of the controls
pub type Setting = Vec<usize>;

impl Demo {
    /// Reads the demo in a folder
    ///
    /// # Errors
    /// The `demo.toml` does not read, or names what it does not have.
    pub fn load(dir: &Path) -> Result<Demo, Error> {
        let path = dir.join("demo.toml");
        let mut demo: Demo =
            toml::from_str(&read(&path)?).map_err(|e| Error::demo(path.display(), e))?;
        demo.dir = dir.to_owned();
        demo.name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| Error::demo(dir.display(), "no name"))?
            .to_owned();
        demo.validate()?;
        Ok(demo)
    }

    /// The demos of `website/demos`, by name
    ///
    /// # Errors
    /// The folder cannot be listed, or a demo does not read.
    pub fn all(website: &Path) -> Result<Vec<Demo>, Error> {
        let dir = website.join("demos");
        let entries = std::fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))?;
        let mut dirs = Vec::new();
        for entry in entries {
            let path = entry.map_err(|e| Error::io(&dir, e))?.path();
            if path.join("demo.toml").is_file() {
                dirs.push(path);
            }
        }
        dirs.sort();
        dirs.iter().map(|d| Demo::load(d)).collect()
    }

    fn validate(&self) -> Result<(), Error> {
        let wrong = |why: String| Err(Error::demo(&self.name, why));
        for check in &self.checks {
            if erc_checks::meta::check(check).is_none() {
                return wrong(format!("no check {check}"));
            }
        }
        for c in &self.controls {
            if c.options.len() > OPTIONS_MAX {
                return wrong(format!("{}: more than {OPTIONS_MAX} options", c.id));
            }
            c.option(&self.name, &c.start)?;
            c.option(&self.name, &c.good)?;
        }
        let count: usize = self.controls.iter().map(|c| c.options.len()).product();
        if self.checks.is_empty() || count == 0 || count > SETTINGS_MAX {
            return wrong(format!(
                "{} checks and {count} settings, of 1 to {SETTINGS_MAX}",
                self.checks.len()
            ));
        }
        Ok(())
    }

    /// Where its page is, from the root of the site
    pub fn address(&self) -> String {
        self.address
            .clone()
            .unwrap_or_else(|| format!("try/{}/", self.name))
    }

    /// Every combination of options
    pub fn settings(&self) -> Vec<Setting> {
        let mut all: Vec<Setting> = vec![Vec::new()];
        for c in &self.controls {
            all = all
                .iter()
                .flat_map(|s| {
                    (0..c.options.len()).map(move |i| {
                        let mut s = s.clone();
                        s.push(i);
                        s
                    })
                })
                .collect();
        }
        all
    }

    /// The setting with these options, and every other control at its good one
    ///
    /// # Errors
    /// A control or an option that the demo does not have.
    pub fn setting(&self, at: &BTreeMap<String, String>) -> Result<Setting, Error> {
        if let Some(id) = at
            .keys()
            .find(|id| !self.controls.iter().any(|c| c.id == **id))
        {
            return Err(Error::demo(&self.name, format!("no control {id}")));
        }
        self.controls
            .iter()
            .map(|c| c.option(&self.name, at.get(&c.id).unwrap_or(&c.good)))
            .collect()
    }
}

impl Control {
    fn option(&self, demo: &str, id: &str) -> Result<usize, Error> {
        self.options
            .iter()
            .position(|o| o.id == id)
            .ok_or_else(|| Error::demo(demo, format!("{}: no option {id}", self.id)))
    }
}
