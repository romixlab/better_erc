//! Exports every test schematic in `test_schematics/sources` to a netlist and SVG pictures with kicad-cli,
//! skipping the ones whose cached netlist and pictures are current. The tests export only the netlists, on their
//! first `get_netlist_path`: the committed pictures change only here.
//!
//! Usage: `generate_netlists THEMES`, where `THEMES` is the directory holding the KiCad colour themes
//! `vhrd.json` and `vhrd_dark.json`.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!(
            "usage: generate_netlists THEMES (the directory of vhrd.json and vhrd_dark.json)"
        );
        return ExitCode::FAILURE;
    };
    let result = generate_netlists::Themes::read(&dir)
        .and_then(|themes| generate_netlists::generate_netlists(&themes));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("generate_netlists: {e}");
            ExitCode::FAILURE
        }
    }
}
