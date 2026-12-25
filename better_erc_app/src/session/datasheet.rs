//! Opens the datasheet of a part from the mx3 library, by its order codes.

use super::Session;
use crate::task;
use std::io;
use std::process::{Command, Output, Stdio};
use ve_dash::Message;
use ve_theme::Tone;

/// The program that opens a document of the library; the link with the order codes comes after its arguments
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl Default for LibraryCommand {
    fn default() -> LibraryCommand {
        LibraryCommand {
            program: "mx3".to_owned(),
            args: ["lib", "open", "--uri"].map(str::to_owned).to_vec(),
        }
    }
}

/// The link KiCad's Show Datasheet gives the library
fn link(codes: &[String]) -> String {
    format!("mx3:{}", codes.join(" "))
}

/// Why the library opened nothing; `None` when it did
fn refusal(result: &io::Result<Output>, program: &str) -> Option<String> {
    match result {
        Ok(output) if output.status.success() => None,
        Ok(output) => {
            let said = String::from_utf8_lossy(&output.stderr);
            let last = said.lines().rev().find(|line| !line.trim().is_empty());
            Some(last.map_or_else(
                || format!("{program} ended with {}", output.status),
                str::to_owned,
            ))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Some(format!("{program} is not on this PC"))
        }
        Err(e) => Some(format!("{program} did not start: {e}")),
    }
}

impl Session {
    pub(super) fn open_datasheet(&self, codes: &[String]) {
        let command = self.0.library.clone();
        let link = link(codes);
        let name = codes.join(", ");
        let speaker = self.speaker();
        let started = task::spawn("berc-datasheet", move || {
            let mut run = Command::new(&command.program);
            run.args(&command.args).arg(link).stdin(Stdio::null());
            if let Some(why) = refusal(&run.output(), &command.program) {
                speaker.say(Message::new(
                    Tone::Warn,
                    format!("The datasheet of {name} did not open: {why}"),
                ));
            }
        });
        if let Err(e) = started {
            let text = format!("The datasheet did not open: {e}");
            self.say(Message::new(Tone::Crit, text));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_has_every_order_code() {
        let codes = ["TPS2116DRLR", "TPS2116DRLT"].map(str::to_owned);
        assert_eq!(link(&codes), "mx3:TPS2116DRLR TPS2116DRLT");
    }

    #[test]
    fn a_program_that_is_not_there_is_named() {
        let missing = Err(io::Error::from(io::ErrorKind::NotFound));
        assert_eq!(
            refusal(&missing, "mx3").as_deref(),
            Some("mx3 is not on this PC")
        );
    }
}
