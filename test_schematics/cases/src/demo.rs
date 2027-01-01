//! The demo boards in `examples/`, at each step of the book: what its first part and the pages of the app show.

use std::io;
use std::path::{Path, PathBuf};

/// The directory of the demo boards
pub fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// How far the reader of the book is. Each step has the steps before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// The boards as they are in the repository
    Drawn,
    /// The feedback divider of the converter is corrected
    Fixed,
    /// The project file states a current
    Stated,
    /// The supply on the connectors is waived
    Waived,
    /// The display board is linked, and it may be unplugged
    Linked,
    /// The two devices with one address have an address each, and the backlight at start-up is waived
    Finished,
}

/// The names of the steps, as the book's pages have them
const STEPS: [(&str, Step); 6] = [
    ("drawn", Step::Drawn),
    ("fixed", Step::Fixed),
    ("stated", Step::Stated),
    ("waived", Step::Waived),
    ("linked", Step::Linked),
    ("finished", Step::Finished),
];

const STATED: &str = r#"[nets."+5V_FUSED"]
current = "500 mA"
"#;

const WAIVED: &str = r#"
[[waiver]]
fingerprint = "PIN-3:net +3V3|pin J2.1|pin J3.1"
who = "Jane Doe"
date = 2027-01-01
reason = "Both connectors are inside the closed housing"
"#;

const LINKED: &str = r#"
[internals.display]
schematic = "../display_board/display_board.kicad_sch"

[parts.J3]
internals = "display:J1"

[states.no_display]
description = "The display board is unplugged"
detached = ["display"]
"#;

impl Step {
    /// The step with this name: `drawn`, `fixed`, `stated`, `waived`, `linked`, `finished`
    pub fn named(name: &str) -> Option<Step> {
        STEPS.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
    }

    /// The project file of the sensor node at this step, empty where it has none yet
    pub fn project_file(self) -> String {
        [
            (Step::Stated, STATED),
            (Step::Waived, WAIVED),
            (Step::Linked, LINKED),
        ]
        .iter()
        .filter(|(from, _)| self >= *from)
        .map(|(_, text)| *text)
        .collect()
    }
}

/// Copies the demo boards at `step` into `to`, as `to/sensor_node` and `to/display_board`
pub fn copy(step: Step, to: &Path) -> io::Result<()> {
    for board in ["sensor_node", "display_board"] {
        std::fs::create_dir_all(to.join(board))?;
        for entry in std::fs::read_dir(examples().join(board))? {
            let entry = entry?;
            std::fs::copy(entry.path(), to.join(board).join(entry.file_name()))?;
        }
    }
    std::fs::copy(examples().join("Demo.kicad_sym"), to.join("Demo.kicad_sym"))?;
    if step >= Step::Fixed {
        let power = to.join("sensor_node/power.kicad_sch");
        edit(
            &power,
            &[
                ("\"120k\"", "\"150k\""),
                ("RC0402FR-07120KL", "RC0402FR-07150KL"),
            ],
        )?;
    }
    if step >= Step::Finished {
        // The supply symbol at pin A1 of the current monitor becomes a ground symbol
        let display = to.join("display_board/display_board.kicad_sch");
        let text = std::fs::read_to_string(&display)?;
        let (before, symbol) = text
            .split_once(ADDRESS_SYMBOL)
            .ok_or_else(|| changed(&display))?;
        let symbol = symbol.replacen("\"Value\" \"+3V3\"", "\"Value\" \"GND\"", 1);
        let ground = ADDRESS_SYMBOL.replace("+3V3", "GND");
        std::fs::write(&display, format!("{before}{ground}{symbol}"))?;
    }
    let file = step.project_file();
    if !file.is_empty() {
        std::fs::write(to.join("sensor_node/sensor_node.berc.toml"), file)?;
    }
    Ok(())
}

/// The start of the symbol that sets address bit 1 of the current monitor
const ADDRESS_SYMBOL: &str = "(symbol (lib_id \"Demo:+3V3\") (at 129.54 119.38 0)";

fn edit(path: &Path, replace: &[(&str, &str)]) -> io::Result<()> {
    let mut text = std::fs::read_to_string(path)?;
    for (from, to) in replace {
        if text.matches(from).count() != 1 {
            return Err(changed(path));
        }
        text = text.replace(from, to);
    }
    std::fs::write(path, text)
}

fn changed(path: &Path) -> io::Error {
    io::Error::other(format!(
        "{}: not the demo board that the book's steps edit",
        path.display()
    ))
}
