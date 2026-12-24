//! `berc diff`: two designs, or two revisions of one, compared.

use super::{complete, error, open_options, progress};
use better_erc::diff::revision::{Revision, RevisionError};
use better_erc::diff::revision_report::{RevisionReport, Sections};
use better_erc::diff::{self, DiffError};
use better_erc::model::placecmp::{Origin, PlaceOptions};
use clap::{ValueEnum, ValueHint};
use clap_complete::engine::ArgValueCompleter;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Exit codes and examples of `berc diff`, under its --help
pub const DIFF_AFTER_HELP: &str = "Exit codes: 0 the same, 1 different, 2 usage or import error, or a linked board \
that could not be compared.\n\nExamples:\n  berc diff hw/board HEAD              what is not committed yet\n  \
berc diff hw/board v1.0 v1.1         two revisions of a design\n  \
berc diff hw/board v1.0 --format md  a revision report for a release or a pull request\n  \
berc diff old/board new/board --bom  the BOM lines of two designs\n  \
berc diff --findings old.json new.json  two reports of `berc check --format json`, nothing is checked again\n  \
berc diff --pnp board.kicad_pcb pos.csv";

/// What `berc diff` takes
#[derive(clap::Args)]
pub struct DiffArgs {
    /// The design: a file or a directory; with another design as the second argument the older of the two
    #[arg(value_name = "DESIGN", value_hint = ValueHint::AnyPath)]
    design: PathBuf,
    /// The git revision to compare the design with (a commit, a branch or a tag), or another design, the newer one.
    /// An existing file or directory is taken as a design: name a branch called like one `refs/heads/NAME`
    #[arg(value_name = "REVISION|DESIGN", add = ArgValueCompleter::new(complete::designs_and_revisions))]
    other: OsString,
    /// A second, newer git revision: compares the two and not the files on disk
    #[arg(value_name = "REVISION", add = ArgValueCompleter::new(complete::revisions))]
    newer: Option<String>,
    /// Compare what the checks find: both sides are checked by this berc, each with its own project file. Two JSON
    /// reports of `berc check` compare as they are
    #[arg(long)]
    findings: bool,
    /// Compare the nets: each net as the pins it connects; renamed, removed and added nets and net class changes
    #[arg(long)]
    nets: bool,
    /// Compare the parts: new and gone ones with their pins, and changed fields
    #[arg(long)]
    parts: bool,
    /// Compare the BOM lines: how many fitted parts are on each
    #[arg(long)]
    bom: bool,
    /// Compare the placements only: each footprint's position, rotation, side, value and package by reference
    #[arg(long, conflicts_with_all = ["findings", "nets", "parts", "bom", "newer"])]
    pnp: bool,
    /// With --pnp: the origin the PnP file was exported from, for a board compared with one
    #[arg(long, value_enum, default_value_t = OriginArg::Page, requires = "pnp")]
    origin: OriginArg,
    /// With --pnp: leave the board's do-not-populate footprints out, as `kicad-cli pcb export pos --exclude-dnp` does
    #[arg(long, requires = "pnp")]
    exclude_dnp: bool,
    /// With --pnp: leave the board's footprints marked exclude_from_bom out, for a fab output without them
    #[arg(long, requires = "pnp")]
    exclude_from_bom: bool,
    /// With --pnp: largest difference in x or y that counts as the same position, in mm
    #[arg(long, value_name = "MM", default_value_t = 0.0, requires = "pnp")]
    tolerance: f64,
    /// With --pnp: largest difference in rotation that counts as the same, in degrees
    #[arg(long, value_name = "DEG", default_value_t = 0.0, requires = "pnp")]
    rotation_tolerance: f64,
    #[arg(long, value_enum, default_value_t = DiffFormat::Text)]
    format: DiffFormat,
}

#[derive(Clone, Copy, ValueEnum)]
enum OriginArg {
    /// The page's top left corner (KiCad's default)
    Page,
    /// The board's drill and place file origin (KiCad's --use-drill-file-origin)
    Aux,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum DiffFormat {
    /// Each change on a line, the counts last
    Text,
    Json,
    /// A revision report in Markdown, the counts first; not for --pnp
    Md,
}

/// The two sides
enum Sides {
    /// Two designs on disk
    Designs(PathBuf, PathBuf),
    /// Two reports of `berc check --format json`
    Reports(PathBuf, PathBuf),
    /// A design in two states, the older first
    Revisions(PathBuf, Revision, Revision),
}

impl DiffArgs {
    /// The sections asked for, all when none is
    fn sections(&self) -> Sections {
        let asked = Sections {
            findings: self.findings,
            nets: self.nets,
            parts: self.parts,
            bom: self.bom,
        };
        match asked.findings || asked.nets || asked.parts || asked.bom {
            true => asked,
            false => Sections::ALL,
        }
    }

    fn sides(&self) -> Result<Sides, String> {
        let design = self.design.clone();
        let other = PathBuf::from(&self.other);
        let revision = || {
            let name = self.other.to_str().map(str::to_owned);
            let name = name.ok_or_else(|| format!("{}: not a git revision", other.display()));
            name.map(Revision::Git)
        };
        if let Some(newer) = &self.newer {
            let newer = Revision::Git(newer.clone());
            return Ok(Sides::Revisions(design, revision()?, newer));
        }
        let is_report = |path: &Path| path.extension() == Some(OsStr::new("json"));
        match (is_report(&design), is_report(&other)) {
            (true, true) => Ok(Sides::Reports(design, other)),
            (true, false) | (false, true) => Err(
                "a saved report compares with another saved report only: give two .json files"
                    .into(),
            ),
            _ if other.exists() => Ok(Sides::Designs(design, other)),
            _ => {
                let now = Revision::Path(design.clone());
                Ok(Sides::Revisions(design, revision()?, now))
            }
        }
    }
}

/// `berc diff`
pub fn diff(args: &DiffArgs) -> ExitCode {
    if args.pnp {
        return pnp(args);
    }
    let sections = args.sections();
    let sides = match args.sides() {
        Ok(sides) => sides,
        Err(why) => return refused(&why),
    };
    let only_nets = Sections {
        findings: false,
        nets: true,
        parts: false,
        bom: false,
    };
    let compared = match sides {
        Sides::Designs(a, b) if sections == only_nets && args.format != DiffFormat::Md => {
            return nets(args, &a, &b);
        }
        Sides::Designs(a, b) => {
            let (old, new) = (Revision::Path(a), Revision::Path(b.clone()));
            revisions(&b, &old, &new, sections)
        }
        Sides::Revisions(design, old, new) => revisions(&design, &old, &new, sections),
        Sides::Reports(a, b) => {
            if sections != Sections::ALL && sections != Sections::FINDINGS {
                return refused(
                    "a saved report has findings only: compare the designs for the rest",
                );
            }
            reports(&a, &b)
        }
    };
    let report = match compared {
        Ok(report) => report,
        Err(why) => return refused(&why),
    };
    let text = match args.format {
        DiffFormat::Text => report.to_text_color(),
        DiffFormat::Json => report.to_json() + "\n",
        DiffFormat::Md => report.to_markdown(),
    };
    show(args.format, &text);
    if !report.is_complete() {
        return ExitCode::from(DiffError::EXIT_CODE);
    }
    ExitCode::from(u8::from(!report.is_empty()))
}

fn revisions(
    design: &Path,
    old: &Revision,
    new: &Revision,
    sections: Sections,
) -> Result<RevisionReport, String> {
    let spinner = progress::Delayed::start();
    spinner.set(match sections.findings {
        true => "reading and checking both sides".into(),
        false => "reading both sides".into(),
    });
    let open = open_options(&better_erc::Config::default());
    let report = RevisionReport::compare(design, (old, new), sections, &open);
    spinner.finish();
    report.map_err(|why| match &why {
        // The second argument may have been meant as a path
        RevisionError::NoSuchRevision(_) if matches!(new, Revision::Path(_)) => {
            format!("{why}, and no file or directory `{old}`")
        }
        _ => why.to_string(),
    })
}

fn reports(a: &Path, b: &Path) -> Result<RevisionReport, String> {
    let read = |path: &Path| better_erc::read_baseline(path).map_err(|e| e.to_string());
    let (old, new) = (read(a)?, read(b)?);
    let (a, b) = (a.display().to_string(), b.display().to_string());
    Ok(RevisionReport::of_reports((&a, &old), (&b, &new)))
}

/// The nets of two designs that need not be revisions of each other: a schematic and a Smart PDF of the same board
fn nets(args: &DiffArgs, a: &Path, b: &Path) -> ExitCode {
    let spinner = progress::Delayed::start();
    spinner.set("reading the designs".into());
    let d = diff::nets(a, b);
    spinner.finish();
    match d {
        Ok(d) => {
            let text = match args.format {
                DiffFormat::Json => d.to_json() + "\n",
                DiffFormat::Text | DiffFormat::Md => d.to_text_color(),
            };
            show(args.format, &text);
            ExitCode::from(u8::from(!d.is_empty()))
        }
        Err(e) => refused(&e.to_string()),
    }
}

fn pnp(args: &DiffArgs) -> ExitCode {
    if args.format == DiffFormat::Md {
        return refused("--pnp has no Markdown: use --format text or json");
    }
    let opts = PlaceOptions {
        position_tolerance: (args.tolerance * 1e6).round() as i64,
        rotation_tolerance: args.rotation_tolerance,
        origin: match args.origin {
            OriginArg::Page => Origin::Page,
            OriginArg::Aux => Origin::Aux,
        },
        exclude_dnp: args.exclude_dnp,
        exclude_from_bom: args.exclude_from_bom,
    };
    let spinner = progress::Delayed::start();
    spinner.set("reading the designs".into());
    let d = diff::pnp(&args.design, Path::new(&args.other), &opts);
    spinner.finish();
    match d {
        Ok(d) => {
            let text = match args.format {
                DiffFormat::Json => d.to_json() + "\n",
                DiffFormat::Text | DiffFormat::Md => d.to_text_color(),
            };
            show(args.format, &text);
            ExitCode::from(u8::from(!d.is_empty()))
        }
        Err(e) => refused(&e.to_string()),
    }
}

fn refused(why: &str) -> ExitCode {
    error(why);
    ExitCode::from(DiffError::EXIT_CODE)
}

/// A comparison on stdout. A closed pipe (a pager that quit) is not an error worth a message.
fn show(format: DiffFormat, text: &str) {
    let _ = match format {
        DiffFormat::Text => anstream::stdout().lock().write_all(text.as_bytes()),
        DiffFormat::Json | DiffFormat::Md => std::io::stdout().lock().write_all(text.as_bytes()),
    };
}
