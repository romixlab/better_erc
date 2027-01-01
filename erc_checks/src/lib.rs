//! The better_erc check engine.
//!
//! A check is one file under `src/<category>/` implementing [`Check`]: its [`CheckMeta`] (catalogue id,
//! severity, tier, scope, the data it [`Need`]s, the checks it overlaps, its thresholds) and a pure `run` over a
//! [`Ctx`], which holds the design and builds the analyses (part classes, I2C buses) on first use. Checks
//! register themselves in a static registry; [`run`] works out per board which needs are available, runs the
//! checks that can run in parallel, reports the others as [`NotRun`] with what would enable them, folds
//! overlapping findings, shows findings with one cause as one ([`cause`]) and returns a [`Report`] (JSON with a versioned schema, or text).
//!
//! The check catalogue (`docs/checks.md`) and its check pages are embedded at build time: [`explain`] and the
//! not-run hints work offline, [`list`] gives every catalogue check as implemented or planned, and a test holds
//! every registered check's id, severity and tier to its catalogue line.
//!
//! [`project`] (cargo feature `import`, on by default) is the entry for a caller with a path: it opens the design
//! through the importer registry, runs the checks, compares with a baseline and decides the exit code as data. The
//! report renders as JSON, text, SARIF 2.1 and Markdown ([`report`]).

pub mod board_facts;
#[cfg(feature = "import")]
mod board_file;
mod boot;
pub mod catalogue;
pub mod cause;
pub mod ctx;
pub mod electrical;
pub mod engine;
pub mod fields_sync;
pub mod finding;
pub mod internals;
#[cfg(feature = "import")]
pub mod kicad_libraries;
pub mod kicad_report;
pub mod libraries;
pub mod link;
pub mod meta;
#[cfg(feature = "import")]
pub mod model3d;
pub mod needles;
mod package_pins;
pub mod pin_functions;
#[cfg(feature = "import")]
mod pin_leads;
pub mod pin_names;
#[cfg(feature = "import")]
pub mod project;
pub mod project_file;
pub mod report;
pub mod short_id;
pub mod states;
pub mod units;

mod ana;
mod bat;
mod bkf;
mod bom;
mod clk;
mod component;
mod conn;
mod dbg;
mod dec;
mod draw;
mod drv;
mod err;
mod eth;
mod gnd;
mod hs;
mod i2c;
mod io;
mod lay;
mod leak;
#[path = "lib/mod.rs"]
mod library;
mod logic;
mod losses;
mod lvl;
mod mem;
mod mux;
mod name;
mod pas;
mod pin;
mod pin_data;
mod placeholder;
mod rail;
mod rate;
mod required;
mod rf;
mod seq;
mod ser;
mod short;
mod test;
#[cfg(test)]
mod testing;
mod text;
mod usb;
mod wire;

pub use board_facts::{Damage, Effect, Fact, FactRules, Follows, TonedDown};
pub use catalogue::{
    CheckInfo, CheckState, Explanation, ListedCheck, RunState, explain, list, list_for,
};
pub use conn::mated;
pub use ctx::{Availability, Config, Ctx};
pub use draw::{arrange, place};
pub use engine::{RunError, RunOptions, run, run_imported, run_with};
pub use finding::{
    BaselineState, Confidence, Finding, FindingFact, FindingRef, Location, NotRun, SubjectRef,
};
pub use meta::{
    Check, CheckMeta, Need, Param, Registered, STYLE, Scope, Severity, Tier, check, is_style,
    registered,
};
#[cfg(feature = "import")]
pub use project::{
    BoardSource, CheckError, CheckOptions, CheckRun, Exit, Format, ImportRequest, OpenOptions,
    Project, Stage, Unavailable, Verdict, check_path, read_baseline,
};
pub use report::{Delta, Render, Report, Status};
pub use units::Units;
