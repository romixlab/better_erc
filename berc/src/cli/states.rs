//! `berc states`: the switches of a product and its states, listed and written to the project file.

use super::lookup::{fail, show};
use super::{ListFormat, complete, progress};
use better_erc::checks::project_file::nets::NetVoltage;
use better_erc::model::{Unit, Value};
use better_erc::states::{StateChange, States};
use better_erc::workspace::states::SwitchKey;
use clap::ValueHint;
use clap_complete::engine::ArgValueCandidates;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Exit codes and examples, under the --help
pub const AFTER_HELP: &str = "A state is the set of switches that are not in their usual position: a linked board \
detached, a source absent, a supply off. The checks run in the states listed here, and in no other combination. Every \
project has Off (every source absent) and All on.\n\nExit codes: 0 shown or written, 2 usage or read error, or a \
switch the design does not have.\n\nExamples:\n  berc states hw/board\n  \
berc states set sleep supply:+3V3_SENS --description 'firmware stops the sensors'\n  \
berc states set on-battery source:J1 --volts VBAT=3.0..4.2 --project hw/board\n  \
berc states set bare board:display\n  berc states remove sleep\n  \
berc states --format json | jq '.switches[].key'";

/// What `berc states` takes
#[derive(clap::Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct StatesArgs {
    #[command(subcommand)]
    command: Option<StatesCommand>,
    /// The design: a directory with one design in it, or a design file
    #[arg(value_hint = ValueHint::AnyPath, default_value = ".")]
    project: PathBuf,
    /// The variant whose fitted parts count
    #[arg(long, value_name = "V", add = ArgValueCandidates::new(complete::variants))]
    variant: Option<String>,
    /// Name the parts that lose their supply with a switch too, not only how many they are; JSON always does
    #[arg(long)]
    all: bool,
    /// How to show them
    #[arg(long, value_enum, default_value_t = ListFormat::Text)]
    format: ListFormat,
}

#[derive(clap::Subcommand)]
enum StatesCommand {
    /// Add a state to the project file, or change it; the checks run in it from then on
    ///
    /// The switches given replace those of the state. A description or voltages that are not given stay as they are.
    Set(SetArgs),
    /// Remove a state from the project file
    Remove(RemoveArgs),
}

#[derive(clap::Args)]
struct SetArgs {
    /// The state's name
    #[arg(add = ArgValueCandidates::new(complete::named_states))]
    name: String,
    /// The switches changed in it: board:NAME detached, source:DESIGNATOR absent, supply:RAIL off
    #[arg(value_name = "SWITCH", add = ArgValueCandidates::new(complete::switches))]
    switches: Vec<SwitchKey>,
    /// A rail with another voltage in it, one value or a range (`+3V3=1.8`, `VBAT=3.0..4.2`), repeatable
    #[arg(long, value_name = "NET=V", value_parser = parse_volts)]
    volts: Vec<(String, NetVoltage)>,
    /// What the state is, for people
    #[arg(long, value_name = "TEXT")]
    description: Option<String>,
    /// The design: a directory with one design in it, or a design file
    #[arg(long, value_name = "PATH", value_hint = ValueHint::AnyPath, default_value = ".")]
    project: PathBuf,
}

#[derive(clap::Args)]
struct RemoveArgs {
    /// The state's name
    #[arg(add = ArgValueCandidates::new(complete::named_states))]
    name: String,
    /// The design: a directory with one design in it, or a design file
    #[arg(long, value_name = "PATH", value_hint = ValueHint::AnyPath, default_value = ".")]
    project: PathBuf,
}

fn parse_volts(text: &str) -> Result<(String, NetVoltage), String> {
    let form = || format!("`{text}` is not NET=VOLTS or NET=MIN..MAX");
    let (net, volts) = text.split_once('=').ok_or_else(form)?;
    let read = |text: &str| {
        let value = Value::parse_as(text.trim(), Unit::Volt).0.quantity();
        let value = value.filter(|q| q.unit == Unit::Volt);
        value.map(|q| q.value).ok_or_else(form)
    };
    let voltage = match volts.split_once("..") {
        None => NetVoltage::fixed(read(volts)?),
        Some((min, max)) => NetVoltage {
            nominal: None,
            min: read(min)?,
            max: read(max)?,
        },
    };
    match net.is_empty() {
        true => Err(form()),
        false => Ok((net.to_owned(), voltage)),
    }
}

/// `berc states`
pub fn states(args: StatesArgs) -> ExitCode {
    match args.command {
        None => list(&args),
        Some(StatesCommand::Set(set)) => write(set),
        Some(StatesCommand::Remove(args)) => {
            let removed = open(&args.project, None).and_then(|states| {
                let path = states.remove(&args.name);
                path.map_err(|e| e.to_string())
            });
            match removed {
                Ok(path) => show(None, |_| {
                    format!("removed state {} from {}\n", args.name, path.display())
                }),
                Err(e) => fail(&e),
            }
        }
    }
}

fn open(project: &Path, variant: Option<&str>) -> Result<States, String> {
    let spinner = progress::Delayed::start();
    spinner.set("reading the design".into());
    let states = States::open(project, variant);
    spinner.finish();
    states.map_err(|e| e.to_string())
}

fn list(args: &StatesArgs) -> ExitCode {
    let report = match open(&args.project, args.variant.as_deref()) {
        Ok(states) => states.report(),
        Err(e) => return fail(&e),
    };
    let json =
        (matches!(args.format, ListFormat::Json)).then(|| serde_json::to_string_pretty(&report));
    show(json, |colour| report.render(colour, args.all))
}

fn write(args: SetArgs) -> ExitCode {
    let change = StateChange {
        switches: (!args.switches.is_empty()).then(|| args.switches.into_iter().collect()),
        voltages: (!args.volts.is_empty()).then(|| args.volts.into_iter().collect()),
        description: args.description,
    };
    let written = open(&args.project, None).and_then(|states| {
        let written = states.set(&args.name, change);
        written.map_err(|e| e.to_string())
    });
    match written {
        Ok((path, state)) => show(None, |_| {
            let words = state.in_words();
            format!("state {} in {}: {words}\n", state.name, path.display())
        }),
        Err(e) => fail(&e),
    }
}
