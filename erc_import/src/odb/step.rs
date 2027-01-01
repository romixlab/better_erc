//! Which step of a job is the board. A job has the board as one step and often a panel as another, which only says how
//! often and where the board repeats; older jobs keep copies of the board beside it.

use super::job::{Job, JobError};
use super::matrix::{Kind, Matrix};
use super::text::{Fields, Structured};
use crate::notes::Notes;
use erc_model::NoteKind;

/// The most repeats of a panel that are told one by one
const REPEATS_TOLD_MAX: usize = 20;

/// A step with what decides whether it is the board
struct Step<'m> {
    name: &'m str,
    repeats: Vec<String>,
    has_parts: bool,
    has_nets: bool,
}

/// How often a step stands in a panel: `` `pcb` 3 × 2 times ``
fn repeat(fields: &Fields) -> Option<String> {
    let count = |name| {
        let stated = fields.get(name).and_then(|n| n.parse::<u32>().ok());
        stated.unwrap_or(1)
    };
    let name = fields.get("NAME")?.to_lowercase();
    Some(format!("`{name}` {} × {} times", count("NX"), count("NY")))
}

/// The name of the step that is the board: one that repeats no other, with parts before one without, and the first of
/// equals. The notes tell what the others are. `None` for a matrix without a step.
pub(super) fn board(
    job: &Job,
    matrix: &Matrix,
    file: &str,
    notes: &mut Notes,
) -> Result<Option<String>, JobError> {
    let mut steps = Vec::new();
    for name in &matrix.steps {
        let header = job.text(&["steps", name, "stephdr"])?.unwrap_or_default();
        let header = Structured::parse(&header);
        let mut layers = matrix.rows.iter().filter(|r| r.kind == Kind::Component);
        steps.push(Step {
            name,
            repeats: header.arrays("STEP-REPEAT").filter_map(repeat).collect(),
            has_parts: layers
                .any(|r| job.has(&["steps", name, "layers", &r.name, "components"])),
            has_nets: job.has(&["steps", name, "eda", "data"]),
        });
    }
    let rank = |s: &Step| (s.repeats.is_empty(), s.has_parts, s.has_nets);
    let best = steps.iter().map(rank).max();
    let Some(chosen) = steps.iter().find(|s| Some(rank(s)) == best) else {
        return Ok(None);
    };
    for step in steps.iter().filter(|s| s.name != chosen.name) {
        let at = format!("step {}", step.name.to_lowercase());
        let told = match step.repeats.as_slice() {
            [] => format!("not read, the board is `{}`", chosen.name.to_lowercase()),
            repeats => {
                let count = repeats.len().min(REPEATS_TOLD_MAX);
                let more = match repeats.len() > count {
                    true => format!(" and {} more", repeats.len() - count),
                    false => String::new(),
                };
                let listed = repeats[..count].join(", ");
                format!("a panel with {listed}{more}; the board is read once")
            }
        };
        notes.add(file, &at, NoteKind::Ignored, told);
    }
    Ok(Some(chosen.name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::MemFiles;

    fn matrix(steps: &[&str]) -> Matrix {
        let steps = steps.iter().map(|s| format!("STEP {{\nNAME={s}\n}}\n"));
        let layers = "LAYER {\nROW=1\nCONTEXT=BOARD\nTYPE=COMPONENT\nNAME=COMP_+_TOP\n}\nLAYER {\nROW=2\nCONTEXT=BOARD\nTYPE=SIGNAL\nNAME=TOP\n}\n";
        Matrix::parse(&(steps.collect::<String>() + layers)).unwrap()
    }

    #[test]
    fn a_panel_is_not_the_board() {
        let panel =
            "UNITS=MM\nSTEP-REPEAT {\nNAME=PCB\nX=1\nY=1\nDX=50\nDY=40\nNX=3\nNY=2\nANGLE=0\nFLIP=NO\nMIRROR=NO\n}\n";
        let files = MemFiles::default()
            .with("steps/panel/stephdr", panel)
            .with("steps/orig/eda/data", "")
            .with("steps/pcb/layers/comp_+_top/components", "x")
            .with("steps/pcb/eda/data", "x");
        let job = Job::new(&files, "");
        let mut notes = Notes::default();
        let matrix = matrix(&["PANEL", "ORIG", "PCB"]);
        let step = board(&job, &matrix, "job.zip", &mut notes).unwrap();
        assert_eq!(step.as_deref(), Some("PCB"));
        let told: Vec<String> = notes
            .into_vec()
            .into_iter()
            .map(|n| format!("{}: {}", n.at, n.message))
            .collect();
        assert_eq!(
            told,
            [
                "step orig: not read, the board is `pcb`",
                "step panel: a panel with `pcb` 3 × 2 times; the board is read once"
            ]
        );
    }

    #[test]
    fn a_job_without_a_step() {
        let files = MemFiles::default();
        let job = Job::new(&files, "");
        let mut notes = Notes::default();
        let step = board(&job, &matrix(&[]), "job.zip", &mut notes).unwrap();
        assert_eq!(step, None);
    }
}
