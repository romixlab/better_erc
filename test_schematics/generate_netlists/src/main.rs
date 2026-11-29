//! Exports every test schematic in `test_schematics/sources` to a netlist and SVG pictures with kicad-cli,
//! skipping the ones whose cached netlist and pictures are current. The tests export only the netlists, on their
//! first `get_netlist_path`: the committed pictures change only here. The pictures are drawn in the KiCad colour
//! themes of `test_schematics/themes`.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../themes");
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
