//! The context a check runs in: the design, the board, the variant, the project's overrides, and the analyses,
//! each built on first use and shared read-only by all checks running in parallel. And [`Availability`]: which
//! data a board has, worked out before a run.

use crate::clk::clk_parts;
use crate::eth::eth_8;
use crate::finding::FindingBuilder;
use crate::internals::PartSettings;
use crate::kicad_report::KicadReports;
use crate::libraries::{FootprintModels, Libraries};
use crate::link::settings::BoardSettings;
use crate::lvl::level_links::{self, Link};
use crate::meta::{COLOUR, CheckMeta, Need, PATHS, Severity, TEXT};
use crate::project_file::blocks::BlockDef;
use crate::project_file::derating::Derating;
use crate::project_file::intent::{ConnectorFacts, Intent};
use crate::project_file::nets::{NetFacts, ProjectNets};
use crate::project_file::part_files;
use crate::project_file::states::{self, StateDef};
use crate::states::{LinkedBoards, Switchboard};
use crate::text::{and_list, first_of};
use crate::units::Units;
use erc_analysis::board::copper::{Pour, Unfilled};
use erc_analysis::board::graph::BoardCopper;
use erc_analysis::buses::Inputs as InterfaceInputs;
use erc_analysis::conduction::Conduction;
use erc_analysis::drawing::Drawing;
use erc_analysis::fast::{FastNet, FastNets, Inputs as FastInputs, Why};
use erc_analysis::passive_role::{Circuit, PassiveRoles};
use erc_analysis::passive_tech::{PassiveTech, Sources};
use erc_analysis::pins::{PinUse, Pins};
use erc_analysis::power_states::PowerStates;
use erc_analysis::power_tree::PowerTree;
use erc_analysis::scene::Scene;
use erc_analysis::{Feeds, I2cBuses, Interfaces, PartClasses, Power, PowerOptions, Values};
use erc_model::geometry::{Colour, Theme};
use erc_model::layout::BoardData;
use erc_model::part_data::McuPins;
use erc_model::{Board, BoardId, Design, NetId, PartClass, PartId, Provenance, VariantId, View};
use erc_parts::PartsLock;
use erc_parts::db::BoardParts;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// What a project changes about the checks: the hook the project file (CFG-2) fills
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Config {
    /// The project file these come from, for the provenance of an overridden threshold
    pub file: Option<String>,
    /// Severity per check id, over the catalogue's
    pub severity: BTreeMap<String, Severity>,
    /// Thresholds per `CHECK-ID.param` (`I2C-9.min_pull_up`), over the check's defaults; a shared setting by its
    /// own name (`drawing.pin_lead`)
    pub params: BTreeMap<String, f64>,
    /// Check ids not to run
    pub disabled: BTreeSet<String>,
    /// The colour themes the sheets are looked at on
    #[serde(default)]
    pub themes: Vec<Theme>,
    /// What the project states about nets, by net name
    #[serde(default)]
    pub nets: BTreeMap<String, NetFacts>,
    /// The states of the product the project names (NET-29)
    #[serde(default)]
    pub states: BTreeMap<String, StateDef>,
    /// The blocks of the block diagram the project names (VIEW-62)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub blocks: BTreeMap<String, BlockDef>,
    /// Derating factors per part class and technology
    #[serde(default)]
    pub derating: Derating,
    /// The project's own part database files (`parts/*.toml`), text by file name; [`Config::read_paths`] fills it
    #[serde(default)]
    pub part_files: BTreeMap<String, String>,
    /// What the project states about its connectors, by reference (CFG-2)
    #[serde(default)]
    pub connectors: BTreeMap<String, ConnectorFacts>,
    /// What the design is for (CFG-2)
    #[serde(default)]
    pub intent: Intent,
    /// The files each path setting names (`drawing.notes`), relative to the project directory, as given
    #[serde(default)]
    pub paths: BTreeMap<String, Vec<String>>,
    /// The text settings by their key (`drawing.font`)
    #[serde(default)]
    pub texts: BTreeMap<String, String>,
    /// The text of each file of [`Config::paths`], by its path as given; [`Config::read_paths`] fills it
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// The units of positions and lengths in messages (CFG-10); `None`: not set here, millimetres unless a
    /// config laid over it sets them
    #[serde(default)]
    pub units: Option<Units>,
    /// Internals entries the project defines, by name (CFG-11)
    #[serde(default)]
    pub internals: BTreeMap<String, crate::internals::InternalsDef>,
    /// What the project states about parts, by reference: internals and pin roles (CFG-11)
    #[serde(default)]
    pub parts: BTreeMap<String, crate::internals::PartSettings>,
    /// What the pins of a part do, by part number pattern (CFG-13)
    #[serde(default)]
    pub functions: BTreeMap<String, crate::project_file::functions::PinFunctions>,
    /// Boards the project links to its parts, by entry name (NET-13)
    #[serde(default)]
    pub linked: BTreeMap<String, crate::link::LinkedDef>,
    /// Boards placed on a breakout's needles by position, by link name (NET-13)
    #[serde(default)]
    pub positions: BTreeMap<String, crate::needles::PositionDef>,
    /// The keys that another file than [`Config::file`] states, or under another name (CFG-14): in the settings of
    /// linked boards. A key stands for those below it too.
    #[serde(skip)]
    pub origins: BTreeMap<String, Stated>,
    /// The intent of each linked board, by its name, in the settings of the boards joined into one (CFG-15)
    #[serde(skip)]
    pub linked_intents: BTreeMap<String, crate::board_facts::LinkedIntent>,
    /// Where the board is bent, by the name of the bend (LAY-40)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bends: BTreeMap<String, crate::project_file::bends::BendDef>,
    /// The stiffeners glued to the board, by name (LAY-40)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stiffeners: BTreeMap<String, crate::project_file::bends::StiffenerDef>,
}

/// Where a project file states something
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stated {
    pub file: String,
    pub key: String,
}

impl Config {
    /// What the project states about a part: `[parts.J5]` for the host's, `[parts."adapter/J1"]` for one of the linked
    /// board `adapter` (NET-31)
    pub fn part_settings(
        &self,
        board: &Board,
        is_host: bool,
        designator: &str,
    ) -> Option<&crate::internals::PartSettings> {
        if is_host || self.parts.is_empty() {
            return self.parts.get(designator);
        }
        let name = erc_model::system::designator(&board.name, false, designator);
        self.parts.get(&name)
    }

    /// Where the value of `key` was stated
    pub fn source(&self, key: &str) -> Provenance {
        let mut at = key;
        while !self.origins.is_empty() {
            if let Some(from) = self.origins.get(at) {
                return Provenance::ProjectFile {
                    file: from.file.clone(),
                    key: format!("{}{}", from.key, &key[at.len()..]),
                };
            }
            let Some((above, _)) = at.rsplit_once('.') else {
                break;
            };
            at = above;
        }
        Provenance::ProjectFile {
            file: self.file.clone().unwrap_or_default(),
            key: key.to_owned(),
        }
    }

    /// Whether the project sets `key`: a section (`nets`, `connectors`, `intent`), an entry (`nets.+3V3`,
    /// `connectors.J1`), its fact (`nets.+3V3.voltage`, `intent.ambient`), or that fact of any entry
    /// (`nets.voltage`, `connectors.cable_length`)
    pub fn sets(&self, key: &str) -> bool {
        match key.split_once('.') {
            None => match key {
                "nets" => !self.nets.is_empty(),
                "links" => !self.positions.is_empty(),
                "bends" => !self.bends.is_empty(),
                "connectors" => !self.connectors.is_empty(),
                "intent" => self.intent != Intent::default(),
                _ => false,
            },
            Some(("nets", rest)) => entry_sets(&self.nets, rest, NetFacts::KEYS, NetFacts::sets),
            Some(("connectors", rest)) => entry_sets(
                &self.connectors,
                rest,
                ConnectorFacts::KEYS,
                ConnectorFacts::sets,
            ),
            Some(("intent", fact)) => self.intent.sets(fact),
            Some(("parts", rest)) => {
                entry_sets(&self.parts, rest, PartSettings::KEYS, PartSettings::sets)
            }
            Some(_) => {
                self.params.contains_key(key)
                    || self.paths.contains_key(key)
                    || self.texts.contains_key(key)
            }
        }
    }

    /// `other` over this: its settings, path settings and their files, part files, severities, disabled checks, themes
    /// and set derating factors win; nets, connectors and the intent merge fact by fact
    pub fn overlay(&mut self, other: &Config) {
        if other.file.is_some() {
            self.file.clone_from(&other.file);
        }
        self.severity
            .extend(other.severity.iter().map(|(k, v)| (k.clone(), *v)));
        self.params
            .extend(other.params.iter().map(|(k, v)| (k.clone(), *v)));
        self.disabled.extend(other.disabled.iter().cloned());
        self.themes.extend(other.themes.iter().cloned());
        for (name, facts) in &other.nets {
            self.nets.entry(name.clone()).or_default().overlay(facts);
        }
        for (reference, facts) in &other.connectors {
            self.connectors
                .entry(reference.clone())
                .or_default()
                .overlay(facts);
        }
        self.intent.overlay(&other.intent);
        self.part_files
            .extend(other.part_files.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.derating.overlay(&other.derating);
        self.paths
            .extend(other.paths.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.files
            .extend(other.files.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.texts
            .extend(other.texts.iter().map(|(k, v)| (k.clone(), v.clone())));
        if other.units.is_some() {
            self.units = other.units;
        }
        self.internals
            .extend(other.internals.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.parts
            .extend(other.parts.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.functions
            .extend(other.functions.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.linked
            .extend(other.linked.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.states
            .extend(other.states.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.blocks
            .extend(other.blocks.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.positions
            .extend(other.positions.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.bends
            .extend(other.bends.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.stiffeners
            .extend(other.stiffeners.iter().map(|(k, v)| (k.clone(), v.clone())));
    }

    /// Sets a threshold by its key: a setting of `CHECK-ID.param`, or a shared one by its own name. A key no
    /// registered check declares is refused.
    pub fn set(&mut self, key: &str, value: f64) -> Result<(), String> {
        let p = declared(key)?;
        if p.unit == PATHS {
            return Err(format!("{key} takes file paths, not {value}"));
        }
        if p.unit == TEXT {
            return Err(format!("{key} takes a text, not the number {value}"));
        }
        if p.unit == COLOUR {
            return Err(format!("{key} takes a colour, rgb(r, g, b), not {value}"));
        }
        let index = value as usize;
        if !p.choices.is_empty()
            && (value.fract() != 0.0 || value < 0.0 || index >= p.choices.len())
        {
            return Err(format!(
                "{key} takes {}, not {value}",
                p.choices.join(" or ")
            ));
        }
        self.params.insert(key.to_string(), value);
        Ok(())
    }

    /// Sets a setting from its text: a number, one of a word setting's words (`drawing.clearance.spacing=sparse`),
    /// file paths, a free text (`drawing.font=IBM Plex Sans`) or a colour (`drawing.note.colour.todo=rgb(0, 131, 143)`)
    pub fn set_text(&mut self, key: &str, value: &str) -> Result<(), String> {
        let p = declared(key)?;
        if p.unit == PATHS {
            let paths: Vec<String> = value
                .split(',')
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
                .collect();
            if paths.is_empty() {
                return Err(format!("{key} takes file paths, separated by commas"));
            }
            self.paths.insert(key.to_string(), paths);
            return Ok(());
        }
        if p.unit == TEXT {
            self.texts.insert(key.to_owned(), value.trim().to_owned());
            return Ok(());
        }
        if p.unit == COLOUR {
            let colour = Colour::parse(value)
                .ok_or_else(|| format!("{key} takes a colour, rgb(r, g, b), not {value}"))?;
            self.texts.insert(key.to_owned(), colour.to_string());
            return Ok(());
        }
        if let Some(i) = p.choices.iter().position(|c| *c == value) {
            return self.set(key, i as f64);
        }
        match value.parse() {
            Ok(v) => self.set(key, v),
            Err(_) if !p.choices.is_empty() => Err(format!(
                "{key} takes {}, not {value}",
                p.choices.join(" or ")
            )),
            Err(_) => Err(format!("{key} takes a number, not {value}")),
        }
    }

    /// A text setting's text, when it is set
    pub fn text(&self, key: &str) -> Option<&str> {
        self.texts.get(key).map(String::as_str)
    }

    /// A colour setting's colour, when it is set
    pub fn colour(&self, key: &str) -> Option<Colour> {
        self.text(key).and_then(Colour::parse)
    }

    /// Reads the files the path settings name, relative to `dir`, into [`Config::files`], and the part files of its
    /// `parts/` directory into [`Config::part_files`]
    ///
    /// # Errors
    ///
    /// A file that cannot be read, is not UTF-8 or is larger than 4 MiB; too many part files.
    pub fn read_paths(&mut self, dir: &Path) -> Result<(), String> {
        for (key, paths) in &self.paths {
            for path in paths {
                let text = part_files::read_text(key, &dir.join(path))?;
                self.files.insert(path.clone(), text);
            }
        }
        self.read_part_files(dir)
    }

    /// Reads the part files of the `parts/` directory in `dir` into [`Config::part_files`]
    ///
    /// # Errors
    ///
    /// A file that cannot be read, is not UTF-8 or is larger than 4 MiB; too many part files.
    pub fn read_part_files(&mut self, dir: &Path) -> Result<(), String> {
        self.part_files.extend(part_files::read(dir)?);
        Ok(())
    }
}

/// Whether `rest` of a key names an entry (`J1`, quoted or not), a fact of one (`J1.hot_plug`) or a fact any entry
/// states (`hot_plug`)
fn entry_sets<T>(
    entries: &BTreeMap<String, T>,
    rest: &str,
    facts: &[&str],
    sets: impl Fn(&T, &str) -> bool,
) -> bool {
    let entry = |name: &str| entries.get(name.trim_matches('"'));
    if facts.contains(&rest) && entries.values().any(|e| sets(e, rest)) {
        return true;
    }
    match rest.rsplit_once('.') {
        Some((name, fact)) if facts.contains(&fact) => entry(name).is_some_and(|e| sets(e, fact)),
        _ => entry(rest).is_some(),
    }
}

/// The setting a registered check declares under `key`
pub(crate) fn declared(key: &str) -> Result<crate::meta::Param, String> {
    crate::meta::registered()
        .into_iter()
        .find_map(|c| {
            let m = c.meta();
            m.params
                .iter()
                .find(|p| param_key(m, p.name) == key)
                .copied()
        })
        .ok_or_else(|| format!("no check has the setting {key}"))
}

/// Whether a board has the data a [`Need`] asks for
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "availability")]
pub enum Availability {
    Available,
    /// Known for `have` of `of` items: checks run on what there is, and the report says how much that was
    Partial {
        have: usize,
        of: usize,
        what: String,
    },
    /// Not there, and why (what would provide it)
    Missing {
        why: String,
    },
}

/// How many unfilled zones a reason names
const UNFILLED_NAMED_MAX: usize = 8;

impl Availability {
    /// What the context's board has of `need`, from the analyses the checks will use (built here when first
    /// asked, then shared)
    pub fn of(need: Need, cx: &Ctx) -> Availability {
        let design = cx.design;
        let board = cx.board();
        let components: Vec<PartId> = cx.components().collect();
        let missing = |why: &str| Availability::Missing { why: why.into() };
        // Why it is not there, what to do about it and the feature that reads it
        let lacks = |why: &str, id: &str| Availability::Missing {
            why: format!("{why}: {}{id}", need.give().unwrap_or_default()),
        };
        let count = |have: usize, of: usize, what: &str| {
            if of == 0 || have == of {
                Availability::Available
            } else if have == 0 {
                Availability::Missing {
                    why: format!("no part has {what}"),
                }
            } else {
                Availability::Partial {
                    have,
                    of,
                    what: what.into(),
                }
            }
        };
        match need {
            // Following a signal needs parts to follow it through
            Need::Graph | Need::Conduction => {
                if components.is_empty() {
                    missing("the design has no parts")
                } else if board.source.tool == "pnp" {
                    missing(
                        "a placement file has no nets: open the schematic, a netlist or the board itself",
                    )
                } else {
                    Availability::Available
                }
            }
            // Classes always resolve, by the designator prefix as an assumption at worst: partial, never missing
            Need::PartClasses => {
                let c = cx.classes().coverage(board);
                if c.known == c.components() {
                    Availability::Available
                } else {
                    Availability::Partial {
                        have: c.known,
                        of: c.components(),
                        what: format!(
                            "a class from the library symbol or its description ({} by designator prefix, assumed; {} unknown)",
                            c.assumed, c.unknown
                        ),
                    }
                }
            }
            Need::Values => count(
                components
                    .iter()
                    .filter(|p| erc_analysis::value::value_text(cx.view(), **p).is_some())
                    .count(),
                components.len(),
                "a value",
            ),
            Need::Layout => {
                if board.layout.is_some() {
                    Availability::Available
                } else if board.source.tool == "altium-pdf" {
                    missing(
                        "no layout: a schematic PDF carries none (its PCB prints are drawings only)",
                    )
                } else {
                    lacks("no layout", "")
                }
            }
            Need::Board(data) => match &board.layout {
                None => Availability::of(Need::Layout, cx),
                Some(layout) if layout.states.has(data) => Availability::Available,
                Some(layout) => lacks(
                    &format!("{} does not state {}", layout.file, data.what()),
                    "",
                ),
            },
            Need::CurrentFills => match (
                Availability::of(Need::Board(BoardData::Fills), cx),
                cx.copper(),
            ) {
                (Availability::Available, Some(copper)) => {
                    let why: Vec<String> = [
                        (Unfilled::Missing, "not filled"),
                        (
                            Unfilled::Stale,
                            "filled before the copper around them changed",
                        ),
                    ]
                    .into_iter()
                    .map(|(why, what)| (copper.unfilled(why), what))
                    .filter(|(names, _)| !names.is_empty())
                    .map(|(names, what)| {
                        format!(
                            "zones of {} are {what}",
                            first_of(&names, UNFILLED_NAMED_MAX)
                        )
                    })
                    .collect();
                    if why.is_empty() {
                        Availability::Available
                    } else {
                        lacks(&why.join("; "), "")
                    }
                }
                (not_stated, _) => not_stated,
            },
            Need::Drawing => {
                if Drawing::available(board) {
                    Availability::Available
                } else if board.source.tool == "altium-pdf" {
                    missing(
                        "no schematic drawing: a Smart PDF gives net labels and ports but no wires or no-connect flags",
                    )
                } else {
                    lacks("no schematic drawing (labels, no-connect flags)", "")
                }
            }
            Need::Geometry => {
                if board.geometry.is_some() {
                    Availability::Available
                } else {
                    lacks("no drawing geometry", " (NET-26)")
                }
            }
            Need::ColourTheme => {
                if cx.themes().is_empty() {
                    lacks("no colour theme", "")
                } else {
                    Availability::Available
                }
            }
            Need::EcadProject => {
                let files = &board.source.files;
                if files.iter().any(|f| f.ends_with(".kicad_pro")) {
                    Availability::Available
                } else {
                    lacks("no KiCad project file", "")
                }
            }
            Need::Variant => {
                let stated = matches!(board.source.tool.as_str(), "kicad" | "kicad-netlist")
                    || !board.variants.is_empty()
                    || board.parts.iter().any(|p| !p.flags.dnp.is_empty());
                if stated {
                    Availability::Available
                } else {
                    missing(
                        "the design states no DNP flags or variants: every part counts as fitted",
                    )
                }
            }
            Need::MultiBoard => {
                if design.links.is_empty() {
                    lacks("one board only", " (NET-13)")
                } else {
                    Availability::Available
                }
            }
            Need::Rails => {
                let p = cx.power();
                if p.rails.is_empty() && p.grounds.is_empty() {
                    lacks("no net reads as a rail or ground", " (NET-5)")
                } else {
                    Availability::Available
                }
            }
            Need::RailVoltages => {
                let (have, of) = cx.power().voltage_coverage();
                if of == 0 {
                    missing("no rails (NET-5)")
                } else if have == 0 {
                    lacks(
                        "no rail name carries a voltage (`+3V3`, `VDD_1V8`, `-5V`)",
                        " (CFG-2)",
                    )
                } else if have == of {
                    Availability::Available
                } else {
                    Availability::Partial {
                        have,
                        of,
                        what: "rails with a voltage".into(),
                    }
                }
            }
            Need::PinRoles
            | Need::PinThresholds
            | Need::PinFunctions
            | Need::PartDb
            | Need::BootPins
            | Need::AdcInputs => pin_and_part_data(need, cx, &components),
            Need::PowerStates => {
                if cx.power_states().sources.is_empty() {
                    missing(
                        "no connector or battery brings a rail in, so no rail is followed back to a source (NET-8)",
                    )
                } else {
                    Availability::Available
                }
            }
            Need::PassiveRoles => match cx.passive_roles().coverage() {
                (0, _) => missing("the circuit shows no role of any passive (NET-23)"),
                (have, of) => count(have, of, "a passive role"),
            },
            Need::PassiveTech => match cx.passive_tech().coverage() {
                (0, _) => lacks("nothing says what any passive is made of", " (NET-24)"),
                (have, of) => count(have, of, "a passive technology"),
            },
            Need::PartsLock => {
                if cx.parts.is_some() {
                    Availability::Available
                } else {
                    lacks("no parts snapshot beside the project", " (CFG-9)")
                }
            }
            Need::Libraries => {
                if board.source.tool != "kicad" {
                    missing("no KiCad design: its parts name no KiCad libraries")
                } else if cx.libraries.is_some() {
                    Availability::Available
                } else if crate::libraries::asked(cx.config) {
                    missing(
                        "the libraries of a linked board are not read: check that board by itself",
                    )
                } else {
                    lacks(
                        "the KiCad libraries and 3D model files are read only when asked",
                        "",
                    )
                }
            }
            Need::KicadReport => match cx.kicad_reports() {
                Some(found) if !found.reports.is_empty() => Availability::Available,
                Some(found) if !found.gaps.is_empty() => missing(&found.gaps.join("; ")),
                _ if board.source.tool != "kicad" => {
                    missing("no KiCad design: KiCad's own checks have nothing to run on")
                }
                Some(_) => lacks("no report of KiCad's ERC or DRC", ""),
                None => missing(
                    "the reports of KiCad's ERC and DRC were not read: those of a linked board are not, check that board by itself",
                ),
            },
            Need::Schematic => match &board.layout {
                Some(layout)
                    if board
                        .source
                        .files
                        .iter()
                        .all(|f| *f == layout.file || f.ends_with(".kicad_pro")) =>
                {
                    lacks("the board file comes without its schematic", "")
                }
                _ => Availability::Available,
            },
            // Derating factors have defaults in code: never missing
            Need::Project(key) if key == "derating" || key.starts_with("derating.") => {
                Availability::Available
            }
            Need::Project(key) if declared(key).is_ok_and(|p| p.unit == PATHS) => {
                match cx.path_files(key) {
                    Some(Ok(_)) => Availability::Available,
                    Some(Err(path)) => {
                        missing(&format!("`{key}` names {path}, which was not read"))
                    }
                    None => missing(&format!(
                        "`{key}` is not set: --set {key}=FILE or the better_erc project file (CFG-2)"
                    )),
                }
            }
            // A setting given with --set, without a project file
            Need::Project(key) if declared(key).is_ok() && cx.config.sets(key) => {
                Availability::Available
            }
            Need::Project(key) => match &cx.config.file {
                None => Availability::Missing {
                    why: format!("no better_erc project file (CFG-2): it would set `{key}`"),
                },
                Some(file) if !cx.config.sets(key) => Availability::Missing {
                    why: format!("{file} does not set `{key}`"),
                },
                Some(_) => Availability::Available,
            },
        }
    }
}

/// Whether the pin model, the vendor's MCU pin data or the part database knows anything of the board
fn pin_and_part_data(need: Need, cx: &Ctx, components: &[PartId]) -> Availability {
    let (known, why, id) = match need {
        Need::PinFunctions => (
            !cx.mcu_pins().pins.is_empty(),
            "no MCU the vendor pin data covers",
            "NET-12",
        ),
        Need::BootPins => {
            let entries = &cx.part_data().entries;
            let mut pins = entries.values().flat_map(|entry| &entry.data.pins);
            (
                !cx.mcu_pins().pins.is_empty()
                    || pins.any(|p| p.strap.as_ref().is_some_and(|s| s.wrong.is_some())),
                "no MCU the vendor pin data covers, and no part data that gives the wrong level of a strap",
                "NET-12",
            )
        }
        Need::AdcInputs => {
            let (board, pins) = (cx.board(), cx.pins());
            let of_an_adc = |part: &PartId| {
                let class = cx.classes().get(*part);
                class.is_ic() && !matches!(class, PartClass::Opamp | PartClass::Comparator)
            };
            let by_data = |part: &PartId| {
                let entry = cx.part_data().get(*part);
                entry.is_some_and(|e| e.data.pins.iter().any(|p| p.adc_reference.is_some()))
            };
            let mut ics = components.iter().filter(|part| of_an_adc(part));
            (
                !cx.mcu_pins().pins.is_empty()
                    || ics.any(|part| {
                        let mut own = board.part(*part).pins.iter();
                        by_data(part) || own.any(|pin| pins.what(*pin) == Some(PinUse::AnalogInput))
                    }),
                "no MCU the vendor pin data covers, and no pin named as the input of an ADC",
                "NET-12",
            )
        }
        Need::PartDb => (
            !cx.part_data().entries.is_empty(),
            "no part data for a part of this board",
            "CFG-5",
        ),
        _ => {
            let (board, pins) = (cx.board(), cx.pins());
            let mut all = components.iter().flat_map(|p| &board.part(*p).pins);
            (
                all.any(|pin| pins.what(*pin).is_some()),
                "no pin of a fitted part says what it is for",
                "NET-7",
            )
        }
    };
    if known {
        Availability::Available
    } else {
        let give = need.give().unwrap_or_default();
        Availability::Missing {
            why: format!("{why}: {give} ({id})"),
        }
    }
}

/// The prefixes of the settings several checks share, each a table of the project file (`[drawing]`, `[grounds]`, `[i2c]`,
/// `[libraries]`)
const SHARED: &[&str] = &["drawing.", "grounds.", "i2c.", "libraries."];

/// The prefix of a setting shared by several checks (`drawing.`), `None` for one check's own setting
pub fn shared_prefix(name: &str) -> Option<&'static str> {
    SHARED.iter().copied().find(|p| name.starts_with(p))
}

/// Whether a setting is shared by several checks rather than one check's own
fn shared(name: &str) -> bool {
    shared_prefix(name).is_some()
}

/// The key of a threshold in [`Config::params`]
pub(crate) fn param_key(meta: &CheckMeta, name: &str) -> String {
    if shared(name) {
        name.to_string()
    } else {
        format!("{}.{name}", meta.id)
    }
}

/// What a run looks at: the design, one of its boards, a variant; analyses are built lazily and shared
pub struct Ctx<'a> {
    pub design: &'a Design,
    pub board_id: BoardId,
    /// The variant checked; `None` for the base design
    pub variant: Option<VariantId>,
    config: &'a Config,
    parts: Option<&'a PartsLock>,
    libraries: Option<&'a dyn Libraries>,
    kicad_reports: Option<&'a KicadReports>,
    linked: LinkedBoards<'a>,
    boards: &'a [BoardSettings],
    footprint_models: OnceLock<Vec<FootprintModels>>,
    copper: OnceLock<Option<BoardCopper<'a>>>,
    /// The note on zones that count by their outline, said once
    unfilled_said: OnceLock<()>,
    classes: OnceLock<PartClasses>,
    values: OnceLock<Values>,
    power: OnceLock<Power>,
    feeds: OnceLock<Feeds>,
    part_data: OnceLock<BoardParts>,
    mcu_pins: OnceLock<McuPins>,
    pins: OnceLock<Pins>,
    power_tree: OnceLock<PowerTree>,
    conduction: OnceLock<Conduction>,
    power_states: OnceLock<PowerStates>,
    passive_roles: OnceLock<PassiveRoles>,
    passive_tech: OnceLock<PassiveTech>,
    i2c: OnceLock<I2cBuses>,
    interfaces: OnceLock<Interfaces>,
    fast_nets: OnceLock<FastNets>,
    level_links: OnceLock<Vec<Link>>,
    drawing: OnceLock<Drawing>,
    scenes: OnceLock<Vec<Scene<'a>>>,
    arranged: OnceLock<Vec<crate::draw::arrange::SheetPlan>>,
    host_connectors: OnceLock<BTreeSet<PartId>>,
    /// What checks noted about the run, apart from findings; checks run in parallel, so behind a lock
    check_notes: Mutex<Vec<String>>,
    /// The checks that run on this board, by id; empty outside a run
    running: OnceLock<BTreeSet<&'static str>>,
}

impl<'a> Ctx<'a> {
    pub fn new(
        design: &'a Design,
        board_id: BoardId,
        variant: Option<VariantId>,
        config: &'a Config,
    ) -> Ctx<'a> {
        Ctx {
            design,
            board_id,
            variant,
            config,
            parts: None,
            libraries: None,
            kicad_reports: None,
            linked: LinkedBoards::attached(design),
            boards: &[],
            footprint_models: OnceLock::new(),
            copper: OnceLock::new(),
            unfilled_said: OnceLock::new(),
            classes: OnceLock::new(),
            values: OnceLock::new(),
            power: OnceLock::new(),
            feeds: OnceLock::new(),
            part_data: OnceLock::new(),
            mcu_pins: OnceLock::new(),
            pins: OnceLock::new(),
            power_tree: OnceLock::new(),
            conduction: OnceLock::new(),
            power_states: OnceLock::new(),
            passive_roles: OnceLock::new(),
            passive_tech: OnceLock::new(),
            i2c: OnceLock::new(),
            interfaces: OnceLock::new(),
            fast_nets: OnceLock::new(),
            level_links: OnceLock::new(),
            drawing: OnceLock::new(),
            scenes: OnceLock::new(),
            arranged: OnceLock::new(),
            host_connectors: OnceLock::new(),
            check_notes: Mutex::new(Vec::new()),
            running: OnceLock::new(),
        }
    }

    /// The run's settings: the project file over the defaults
    pub fn config(&self) -> &'a Config {
        self.config
    }

    /// Notes the checks that run on this board, before the first of them does. A context is for one run.
    pub(crate) fn set_running(&self, ids: BTreeSet<&'static str>) {
        self.running.get_or_init(|| ids);
    }

    /// Whether the check `id` runs on this board too: selected, not turned off, and with all the data it needs. A
    /// check that leaves something to another one asks this first.
    pub fn runs(&self, id: &str) -> bool {
        self.running.get().is_some_and(|ids| ids.contains(id))
    }

    /// The units messages write positions and lengths in (CFG-10)
    pub fn units(&self) -> Units {
        self.config.units.unwrap_or_default()
    }

    /// The context with the project's parts snapshot (Need::PartsLock)
    pub fn with_parts(mut self, parts: Option<&'a PartsLock>) -> Ctx<'a> {
        self.parts = parts;
        self
    }

    /// The context with the libraries behind the board (Need::Libraries)
    pub fn with_libraries(mut self, libraries: Option<&'a dyn Libraries>) -> Ctx<'a> {
        self.libraries = libraries;
        self
    }

    /// The context with the reports of KiCad's own checks (Need::KicadReport)
    pub fn with_kicad_reports(mut self, reports: Option<&'a KicadReports>) -> Ctx<'a> {
        self.kicad_reports = reports;
        self
    }

    /// The reports of KiCad's own checks (Need::KicadReport)
    pub fn kicad_reports(&self) -> Option<&'a KicadReports> {
        self.kicad_reports
    }

    /// The context of the boards `linked` tells of, joined into the one of this context
    pub fn with_linked(mut self, linked: LinkedBoards<'a>) -> Ctx<'a> {
        self.linked = linked;
        self
    }

    /// The context with the settings of each board of the design, where they differ
    pub(crate) fn with_boards(mut self, boards: &'a [BoardSettings]) -> Ctx<'a> {
        self.boards = boards;
        self
    }

    /// The context with the part data already read
    pub(crate) fn with_part_data(mut self, data: BoardParts) -> Ctx<'a> {
        self.part_data = OnceLock::from(data);
        self
    }

    /// The boards of the product and which of them are detached (NET-29)
    pub fn linked(&self) -> &LinkedBoards<'a> {
        &self.linked
    }

    /// The libraries behind the board (Need::Libraries)
    pub fn libraries(&self) -> Option<&'a dyn Libraries> {
        self.libraries
    }

    /// The 3D models of each footprint of the board: in the layout's order, empty without the libraries or a layout.
    /// The engine reads them before it runs a check that needs the layout (Need::Layout) and either the libraries
    /// (Need::Libraries) or, where it can do without, their setting [`READ`](crate::libraries::READ)
    pub fn footprint_models(&self) -> &[FootprintModels] {
        self.footprint_models
            .get_or_init(|| match (self.libraries, &self.board().layout) {
                (Some(libraries), Some(layout)) => libraries.models(layout),
                _ => Vec::new(),
            })
    }

    /// The copper of the board, its zones ready to look at; `None` without a layout
    pub(crate) fn copper(&self) -> Option<&BoardCopper<'a>> {
        self.copper
            .get_or_init(|| self.board().layout.as_ref().map(BoardCopper::of))
            .as_ref()
    }

    /// The copper of the board's zones, empty without a layout. A zone whose fill is missing or older than the copper
    /// around it is given by its outline, and a note says so once.
    pub(crate) fn pours(&self) -> &[Pour<'a>] {
        let Some(copper) = self.copper() else {
            return &[];
        };
        self.unfilled_said.get_or_init(|| {
            for (why, what) in [
                (Unfilled::Missing, "have no fill in the board file"),
                (
                    Unfilled::Stale,
                    "have a fill older than the copper around them: it lies over other nets",
                ),
            ] {
                let names = copper.unfilled(why);
                if !names.is_empty() {
                    self.note(format!(
                        "zones of {} {what}. Checks go by their outlines; fill all zones and save the board to have \
                         the copper itself measured",
                        and_list(&names)
                    ));
                }
            }
        });
        &copper.pours
    }

    /// A context of another board of the design, with that board's settings and parts snapshot: what a check of the
    /// links between boards reads the far board through (CONN-13). The base design, no variant.
    pub(crate) fn on_board(&self, board_id: BoardId) -> Ctx<'a> {
        let (config, parts) = match self.boards.get(board_id.index()) {
            Some(own) => (&own.config, own.parts.as_deref()),
            None => (self.config, self.parts),
        };
        Ctx::new(self.design, board_id, None, config)
            .with_parts(parts)
            .with_boards(self.boards)
    }

    /// The parts snapshot beside the project (Need::PartsLock)
    pub fn parts(&self) -> Option<&'a PartsLock> {
        self.parts
    }

    pub fn board(&self) -> &'a Board {
        self.design.board(self.board_id)
    }

    /// The board as the variant checked mounts it (Need::Variant)
    pub fn view(&self) -> View<'a> {
        self.board().view(self.variant)
    }

    /// The boards that an exported file may be of: the variant checked, or the base design and every variant when none
    /// is asked for
    pub fn exported_views(&self) -> Vec<View<'a>> {
        let b = self.board();
        let mut views = vec![self.view()];
        if self.variant.is_none() {
            let all = (0..b.variants.len()).map(VariantId::from_index);
            views.extend(all.map(|v| b.view(Some(v))));
        }
        views
    }

    /// What the board has of `need`
    pub fn availability(&self, need: Need) -> Availability {
        Availability::of(need, self)
    }

    /// Part classes (Need::PartClasses)
    pub fn classes(&self) -> &PartClasses {
        self.classes.get_or_init(|| {
            let mut classes = PartClasses::with(self.board(), &[self.part_data()]);
            // Both ends of a link on this board: the boards of a system flattened into one (NET-13)
            for l in &self.design.links {
                if l.a.0 == self.board_id && l.b.0 == self.board_id {
                    for (_, part) in [l.a, l.b] {
                        classes.0[part.index()] = erc_model::Fact::new(
                            erc_model::PartClass::Mated,
                            Provenance::Derived {
                                rule: "a connector linked to another board's (NET-13)".into(),
                            },
                        );
                    }
                }
            }
            classes
        })
    }

    /// Every part's Value field read in its class's unit, in the variant checked (Need::Values)
    pub fn values(&self) -> &Values {
        self.values
            .get_or_init(|| Values::of(self.view(), self.classes()))
    }

    /// Rails, grounds, ground groups and switching nodes in the variant checked (Need::Rails,
    /// Need::RailVoltages)
    pub fn power(&self) -> &Power {
        self.power.get_or_init(|| {
            let project = ProjectNets {
                config: self.config,
            };
            Power::with(
                self.view(),
                self.classes(),
                self.values(),
                PowerOptions::default(),
                &[&project],
            )
        })
    }

    /// The source pins of each net and the parts that carry power between nets, in the variant checked
    /// (Need::Rails)
    pub fn feeds(&self) -> &Feeds {
        self.feeds
            .get_or_init(|| Feeds::of(self.view(), self.classes(), self.values(), self.power()))
    }

    /// The part database's entries for the parts of the board (CFG-5)
    pub fn part_data(&self) -> &BoardParts {
        self.part_data
            .get_or_init(|| BoardParts::of(self.view(), &self.config.part_files))
    }

    /// What the vendor's data says the pins of the board's MCUs can do (NET-12)
    pub fn mcu_pins(&self) -> &McuPins {
        self.mcu_pins
            .get_or_init(|| erc_parts::db::mcu_pins(self.view()))
    }

    /// What each pin of the fitted parts is for and what it stands (NET-7)
    pub fn pins(&self) -> &Pins {
        self.pins.get_or_init(|| {
            Pins::of(
                self.view(),
                self.classes(),
                self.power(),
                &self.part_data().entries,
                self.mcu_pins(),
            )
        })
    }

    /// Converters with their enables, rail voltages with their sources, and the parts each rail feeds (NET-5)
    pub fn power_tree(&self) -> &PowerTree {
        self.power_tree.get_or_init(|| {
            PowerTree::of(
                self.view(),
                self.classes(),
                self.values(),
                self.power(),
                self.feeds(),
                self.pins(),
                &self.part_data().entries,
            )
        })
    }

    /// Which nets conduct to which through which parts (NET-10)
    pub fn conduction(&self) -> &Conduction {
        self.conduction.get_or_init(|| {
            Conduction::with_circuits(
                self.view(),
                self.classes(),
                self.values(),
                self.power(),
                self.pins(),
                &self.part_data().entries,
            )
        })
    }

    /// Which rails can be off while others are on, and why (Need::PowerStates)
    pub fn power_states(&self) -> &PowerStates {
        self.power_states.get_or_init(|| {
            let mut states = PowerStates::of(
                self.view(),
                self.classes(),
                self.power(),
                self.feeds(),
                self.pins(),
                self.power_tree(),
                self.conduction(),
            );
            if !self.config.states.is_empty() {
                let given = {
                    let switches = self.switches_of(&states);
                    states::given(self.config, &switches, &self.linked.detached)
                };
                let graph = crate::conn::circuit_protect::graph(self);
                states.give(given, self.power_tree(), graph);
            }
            states
        })
    }

    /// The switches of the board by their keys (NET-29)
    pub fn switchboard(&self) -> Switchboard<'_> {
        self.switches_of(self.power_states())
    }

    fn switches_of<'s>(&'s self, states: &'s PowerStates) -> Switchboard<'s> {
        let graph = crate::conn::circuit_protect::graph(self);
        Switchboard::new(states, self.power_tree(), graph, &self.linked)
    }

    /// What each resistor, capacitor, inductor and ferrite bead is for (Need::PassiveRoles)
    pub fn passive_roles(&self) -> &PassiveRoles {
        self.passive_roles.get_or_init(|| {
            PassiveRoles::of(Circuit {
                view: self.view(),
                classes: self.classes(),
                values: self.values(),
                power: self.power(),
                feeds: self.feeds(),
                pins: self.pins(),
                tree: self.power_tree(),
                conduction: self.conduction(),
                data: &self.part_data().entries,
                mcu: self.mcu_pins(),
            })
        })
    }

    /// What each fitted resistor, capacitor, inductor and ferrite bead is made of, and its parameters with their
    /// sources (Need::PassiveTech)
    pub fn passive_tech(&self) -> &PassiveTech {
        self.passive_tech.get_or_init(|| {
            PassiveTech::of(Sources {
                view: self.view(),
                classes: self.classes(),
                values: self.values(),
                part_files: &self.config.part_files,
                lock: self.parts,
            })
        })
    }

    /// The I2C buses of the parts fitted in the variant checked (Need::Graph, Need::PartClasses)
    pub fn i2c(&self) -> &I2cBuses {
        self.i2c
            .get_or_init(|| I2cBuses::with_mcu(self.view(), self.classes(), self.mcu_pins()))
    }

    /// Every input with the high level each of its drivers gives it, where the driver's rail is known
    pub(crate) fn level_links(&self) -> &[Link] {
        self.level_links.get_or_init(|| level_links::links(self))
    }

    /// The interfaces besides I2C of the parts fitted in the variant checked (Need::Graph, Need::PartClasses)
    pub fn interfaces(&self) -> &Interfaces {
        self.interfaces.get_or_init(|| {
            Interfaces::of(InterfaceInputs {
                view: self.view(),
                classes: self.classes(),
                values: self.values(),
                power: self.power(),
                pins: self.pins(),
                mcu: self.mcu_pins(),
                conduction: self.conduction(),
            })
        })
    }

    /// The clocks, pairs and bus groups of the board, each with what told that it is fast (NET-37)
    pub fn fast_nets(&self) -> &FastNets {
        self.fast_nets.get_or_init(|| {
            let board = self.board();
            let is_clock = |p: &PartId| self.fitted(*p) && clk_parts::is_clock_part(self, *p);
            let clock_parts: Vec<PartId> = self.components().filter(is_clock).collect();
            let speed = |net| Some((net, self.project_net(net)?.speed?));
            let stated = (0..board.nets.len()).filter_map(|i| speed(NetId::from_index(i)));
            FastNets::of(FastInputs {
                view: self.view(),
                interfaces: self.interfaces(),
                power: self.power(),
                clock_parts: &clock_parts,
                ethernet: &eth_8::mdi_lines(self),
                stated: &stated.collect(),
            })
        })
    }

    /// Where the reason of a fast net is from, for the facts of a finding
    pub fn fast_source(&self, fast: &FastNet) -> Provenance {
        let rule = match &fast.why {
            Why::Line { .. } => "the interfaces of the board (NET-28)",
            Why::ClockPart(_) => "the outputs of the clock parts (NET-37)",
            Why::Ethernet(_) => "the part data of the Ethernet PHYs and transformers (NET-37)",
            Why::Stated(_) => {
                let name = &self.board().net(fast.net).name;
                return self.config.source(&format!("nets.{name}.speed"));
            }
        };
        Provenance::Derived { rule: rule.into() }
    }

    /// Labels with their scopes, sheet pins, no-connect flags (Need::Drawing)
    pub fn drawing(&self) -> &Drawing {
        self.drawing.get_or_init(|| Drawing::of(self.board()))
    }

    /// Each sheet as drawn, with its item boxes and wire ties (Need::Geometry)
    pub fn scenes(&self) -> &[Scene<'a>] {
        self.scenes.get_or_init(|| Scene::all(self.board()))
    }

    /// Every sheet arranged into blocks, buses and a placement (`TOOL-22`), once per run; what `DRAW-39` and
    /// `DRAW-58` report from
    pub fn arranged(&self) -> &[crate::draw::arrange::SheetPlan] {
        self.arranged
            .get_or_init(|| crate::draw::arrange::checked(self))
    }

    /// The real components of the board, fitted or not
    pub fn components(&self) -> impl Iterator<Item = PartId> + 'a {
        self.view().components()
    }

    /// Whether a part is fitted in the variant checked
    pub fn fitted(&self, part: PartId) -> bool {
        self.view().fitted(part)
    }

    /// The files a path setting names with their text, in the order given: `None` when it is unset, the first path
    /// not read when one is missing
    pub fn path_files(&self, key: &str) -> Option<Result<Vec<(&str, &str)>, &str>> {
        let paths = self.config.paths.get(key)?;
        Some(
            paths
                .iter()
                .map(|p| match self.config.files.get(p) {
                    Some(text) => Ok((p.as_str(), text.as_str())),
                    None => Err(p.as_str()),
                })
                .collect(),
        )
    }

    /// The colour themes given to the run (Need::ColourTheme)
    pub fn themes(&self) -> &[Theme] {
        &self.config.themes
    }

    /// A threshold: the project's value, else the check's default
    pub fn param(&self, meta: &CheckMeta, name: &str) -> f64 {
        let default = meta
            .param(name)
            .unwrap_or_else(|| panic!("{} declares no param {name}", meta.id))
            .default;
        self.config
            .params
            .get(&param_key(meta, name))
            .copied()
            .unwrap_or(default)
    }

    /// A colour setting: the project's colour, `None` when it is unset
    ///
    /// # Panics
    ///
    /// When the check declares no colour setting `name`.
    pub fn colour(&self, meta: &CheckMeta, name: &str) -> Option<Colour> {
        let p = meta
            .param(name)
            .unwrap_or_else(|| panic!("{} declares no param {name}", meta.id));
        assert!(p.unit == COLOUR, "{} param {name} is no colour", meta.id);
        self.config.colour(&param_key(meta, name))
    }

    /// A word setting: the word it is set to, or its default
    ///
    /// # Panics
    ///
    /// When the check declares no word setting `name`.
    pub fn choice(&self, meta: &CheckMeta, name: &str) -> &'static str {
        let p = meta
            .param(name)
            .unwrap_or_else(|| panic!("{} declares no param {name}", meta.id));
        assert!(
            !p.choices.is_empty(),
            "{} param {name} is a number",
            meta.id
        );
        // `Config::set` holds a word setting to an index of its words; a default off the list is the declaration's bug
        let i = self.param(meta, name) as usize;
        p.choices
            .get(i)
            .copied()
            .unwrap_or_else(|| panic!("{} param {name}: index {i} past its words", meta.id))
    }

    /// Where a threshold came from, for a finding's facts
    pub fn param_source(&self, meta: &CheckMeta, name: &str) -> Provenance {
        if self.config.params.contains_key(&param_key(meta, name)) {
            Provenance::ProjectFile {
                file: self.config.file.clone().unwrap_or_default(),
                key: if shared(name) {
                    name.to_string()
                } else {
                    format!("checks.{}.{name}", meta.id)
                },
            }
        } else {
            Provenance::Derived {
                rule: format!("{} default", meta.id),
            }
        }
    }

    /// The severity of a check's findings: the project's override, else the catalogue's
    pub fn severity(&self, meta: &CheckMeta) -> Severity {
        self.config
            .severity
            .get(meta.id)
            .copied()
            .unwrap_or(meta.severity)
    }

    /// The severity of one finding: the project's override, else `chosen` (a finding the check rates differently),
    /// else the catalogue's
    pub fn severity_or(&self, meta: &CheckMeta, chosen: Option<Severity>) -> Severity {
        self.config
            .severity
            .get(meta.id)
            .copied()
            .or(chosen)
            .unwrap_or(meta.severity)
    }

    /// The derating factors of the project, defaults where it sets none
    pub fn derating(&self) -> &Derating {
        &self.config.derating
    }

    /// What the project states about a net of this board, by its name
    pub fn project_net(&self, net: erc_model::NetId) -> Option<&NetFacts> {
        let name = &self.board().net(net).name;
        self.config.nets.get(erc_model::system::primary_name(name))
    }

    /// Starts a finding of the check `meta` on this board
    pub fn finding(&self, meta: &'static CheckMeta) -> FindingBuilder<'_, 'a> {
        FindingBuilder::new(self, meta)
    }

    /// The connectors to the host board that the project states and that no linked board stands for (CFG-15); none
    /// without `host_board = true`
    pub(crate) fn host_connectors(&self) -> &BTreeSet<PartId> {
        self.host_connectors
            .get_or_init(|| crate::board_facts::host_connectors(self))
    }

    /// Notes of the analyses built during the run (what they could not place), then what checks noted
    pub fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if let Some(i2c) = self.i2c.get() {
            notes.extend(i2c.notes.iter().cloned());
        }
        let checks = self
            .check_notes
            .lock()
            .expect("no check panics while noting");
        notes.extend(checks.iter().cloned());
        notes
    }

    /// Notes something about the run that is no finding, such as where a check took its settings from; the same
    /// note twice is kept once
    pub fn note(&self, message: String) {
        let mut notes = self
            .check_notes
            .lock()
            .expect("no check panics while noting");
        if !notes.contains(&message) {
            notes.push(message);
        }
    }
}
