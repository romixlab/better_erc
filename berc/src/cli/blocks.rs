//! `berc blocks`: the block diagram of a design as text and JSON.

use super::lookup::{fail, show};
use super::{ListFormat, complete, progress};
use better_erc::blocks::Blocks;
use better_erc::workspace::query::{BlockOptions, Level};
use clap::{ValueEnum, ValueHint};
use clap_complete::engine::ArgValueCandidates;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;

/// Exit codes and examples, under the --help
pub const AFTER_HELP: &str = "A harness is the nets that travel together between two blocks: an interface, a bus by \
name, or the other signals. Each block is shown with its line, its supplies (makes, takes) and the blocks it is \
connected to. The project file (berc.toml) can name blocks of its \
own in [blocks].\n\nExit codes: 0 shown, 2 usage or read error, or a block the diagram does not have.\n\n\
Examples:\n  berc blocks hw/board\n  berc blocks hw/board --level functions\n  \
berc blocks hw/board --open MCU --open Power\n  berc blocks hw/board --harnesses\n  \
berc blocks --format json | jq '.harnesses[] | {name, a, b}'";

/// What `berc blocks` takes
#[derive(clap::Args)]
pub struct BlocksArgs {
    /// The design: a directory with one design in it, or a design file
    #[arg(value_hint = ValueHint::AnyPath, default_value = ".")]
    project: PathBuf,
    /// What a block stands for
    #[arg(long, value_enum, default_value_t = LevelArg::Sheets)]
    level: LevelArg,
    /// Open this block into what it holds, by its title or its id in the JSON; repeatable, an outer block first
    #[arg(long, value_name = "BLOCK", add = ArgValueCandidates::new(complete::sheet_blocks))]
    open: Vec<String>,
    /// The variant whose fitted parts count
    #[arg(long, value_name = "V", add = ArgValueCandidates::new(complete::variants))]
    variant: Option<String>,
    /// Show supplies as lines between blocks too, not only with each block; JSON always has them
    #[arg(long)]
    supplies: bool,
    /// List every harness with its nets below the blocks; JSON always has them
    #[arg(long)]
    harnesses: bool,
    /// How to show it
    #[arg(long, value_enum, default_value_t = ListFormat::Text)]
    format: ListFormat,
}

#[derive(Clone, Copy, ValueEnum)]
enum LevelArg {
    /// A sheet as drawn
    Sheets,
    /// An IC or connector with the parts that serve it
    Functions,
    /// A part
    Parts,
}

/// `berc blocks`
pub fn blocks(args: &BlocksArgs) -> ExitCode {
    let spinner = progress::Delayed::start();
    spinner.set("reading the design".into());
    let blocks = Blocks::open(&args.project, args.variant.as_deref());
    spinner.finish();
    let blocks = match blocks {
        Ok(blocks) => blocks,
        Err(e) => return fail(&e.to_string()),
    };
    let options = BlockOptions {
        level: match args.level {
            LevelArg::Sheets => Level::Sheets,
            LevelArg::Functions => Level::Functions,
            LevelArg::Parts => Level::Parts,
        },
        open: BTreeSet::new(),
    };
    let report = match blocks.opened(options, &args.open) {
        Ok(options) => blocks.report(&options),
        Err(e) => return fail(&e.to_string()),
    };
    let json =
        (matches!(args.format, ListFormat::Json)).then(|| serde_json::to_string_pretty(&report));
    show(json, |colour| {
        let mut text = report.render(colour, args.supplies);
        if args.harnesses {
            text.push('\n');
            text.push_str(&report.render_harnesses(colour, args.supplies));
        }
        text
    })
}
