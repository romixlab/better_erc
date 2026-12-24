//! The states and switches as a terminal shows them.

use super::{StatesReport, SwitchEntry};
use crate::lookup::text::{BOLD, Cell, DIM, WARN, paint, plain, table};
use std::fmt::Write as _;

impl StatesReport {
    /// The report as text, coloured when `colour`; `with_parts` names the parts that lose their supply, not only how
    /// many they are
    pub fn render(&self, colour: bool, with_parts: bool) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "{}", paint(colour, BOLD, "States the checks run in"));
        let rows: Vec<Vec<Cell>> = self
            .states
            .iter()
            .map(|state| {
                let description = state.description.clone().unwrap_or_default();
                vec![
                    plain(state.name.clone()),
                    plain(state.in_words()),
                    Cell(description, DIM),
                ]
            })
            .collect();
        table(&mut out, "  ", &rows, colour);
        for state in &self.states {
            for problem in &state.problems {
                let line = format!("{}: {problem}", state.name);
                let _ = writeln!(out, "  {}", paint(colour, WARN, &line));
            }
        }
        let _ = writeln!(out, "\n{}", paint(colour, BOLD, "Switches"));
        if self.switches.is_empty() {
            let _ = writeln!(out, "  none: no linked board, source or switched supply");
        }
        let rows: Vec<Vec<Cell>> = self
            .switches
            .iter()
            .map(|switch| {
                let label = match switch.label == switch.key.name {
                    true => String::new(),
                    false => switch.label.clone(),
                };
                vec![
                    plain(switch.key.to_string()),
                    plain(label),
                    plain(switch.takes_down(with_parts)),
                ]
            })
            .collect();
        table(&mut out, "  ", &rows, colour);
        for missing in &self.missing {
            let _ = writeln!(out, "\n{}", paint(colour, WARN, missing));
        }
        out
    }
}

impl SwitchEntry {
    /// What the switch takes down, in words
    pub fn takes_down(&self, with_parts: bool) -> String {
        let mut words = Vec::new();
        if self.boards.len() > 1 {
            words.push(format!("with it {}", self.boards[1..].join(", ")));
        }
        if !self.rails.is_empty() {
            words.push(format!("takes down {}", self.rails.join(", ")));
        }
        if !self.unsure.is_empty() {
            words.push(format!("perhaps {}", self.unsure.join(", ")));
        }
        match self.parts.len() {
            0 => {}
            _ if with_parts => words.push(format!("parts {}", self.parts.join(", "))),
            1 => words.push("1 part (--all names it)".to_owned()),
            n => words.push(format!("{n} parts (--all names them)")),
        }
        match words.is_empty() {
            true => "takes nothing down by itself".to_owned(),
            false => words.join("; "),
        }
    }
}
