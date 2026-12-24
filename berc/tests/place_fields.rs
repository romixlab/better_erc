//! `berc place-fields` as the command line runs it: its exit code and what it says when it cannot write

use std::path::Path;
use std::process::{Command, Output};

/// `berc place-fields NAME --write` in `dir`
fn write(dir: &Path, name: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_berc"))
        .env("BERC_USAGE", "off")
        // No KiCad configuration of the host: its default font would change what is measured
        .env("KICAD_CONFIG_HOME", "/nonexistent")
        .env_remove("COMPLETE")
        .current_dir(dir)
        .args(["place-fields", name, "--write"])
        .output()
        .unwrap()
}

/// `berc place-fields --write` on a schematic that KiCad has open: exit code 2, the file and who has it on stderr
#[test]
fn place_fields_refuses_a_schematic_open_in_kicad() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("place_fields_locked");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let name = "draw-9_text_overlap.kicad_sch";
    let file = dir.join(name);
    std::fs::copy(sources.join(name), &file).unwrap();
    let before = std::fs::read(&file).unwrap();
    let lock = dir.join(format!("~{name}.lck"));
    // From another computer: whether KiCad runs on this one does not matter
    let held = r#"{"username": "someone", "hostname": "not-this-computer.invalid"}"#;
    std::fs::write(&lock, held).unwrap();
    let out = write(&dir, name);
    assert_eq!(
        out.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        String::from_utf8_lossy(&out.stderr).contains(&format!(
            "{name} is open in KiCad by someone@not-this-computer.invalid: close it there first"
        )),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::fs::read(&file).unwrap() == before);

    std::fs::remove_file(&lock).unwrap();
    let out = write(&dir, name);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(std::fs::read(&file).unwrap() != before);
}
