//! `berc circuit` and `berc textconv` on a circuit file

use super::berc;
use std::path::{Path, PathBuf};

const NETLIST: &str = include_str!("../../../circuit_spice/tests/data/loadswitch.lib");
const SHEET: &str = include_str!("../../../circuit_kicad/tests/data/loadswitch.kicad_sch");

/// A folder of the test's own under target/, empty
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("circuit")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = berc(args);
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn a_netlist_becomes_a_circuit_file_that_keeps_its_edits() {
    let dir = folder("netlist");
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    let (lib, file) = (path("loadswitch.lib"), path("loadswitch.circuit"));
    std::fs::write(&lib, NETLIST).unwrap();
    let (code, text, notes) = run(&["circuit", "show", &lib]);
    assert_eq!((code, notes.as_str()), (Some(0), ""));
    assert!(
        text.contains("[[part.circuit.fet]]\nname = \"M1\""),
        "{text}"
    );

    assert_eq!(run(&["circuit", "convert", &lib, &file]).0, Some(0));
    assert_eq!(
        run(&["circuit", "show", &file]),
        (Some(0), text.clone(), String::new())
    );
    assert_eq!(
        run(&["textconv", &file]),
        (Some(0), text.clone(), String::new())
    );

    std::fs::write(&lib, NETLIST.replace("RPULL=100k", "RPULL=47k")).unwrap();
    assert_eq!(run(&["circuit", "convert", &lib, &file]).0, Some(0));
    assert_eq!(
        run(&["circuit", "show", &file]).1,
        text.replace("100e3", "47e3")
    );
    assert_eq!(run(&["circuit", "show", &file, "--edit", "0"]).1, text);
    let (code, _, e) = run(&["circuit", "show", &file, "--edit", "7"]);
    assert!(code == Some(2) && e.contains("7"), "{e}");
}

#[test]
fn a_sheet_becomes_text_and_text_is_not_replaced_unasked() {
    let dir = folder("sheet");
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    let (sheet, toml) = (path("loadswitch.kicad_sch"), path("out.toml"));
    std::fs::write(&sheet, SHEET.replacen("(dnp no)", "(dnp yes)", 1)).unwrap();
    let (code, _, notes) = run(&["circuit", "convert", &sheet, &toml]);
    assert_eq!(code, Some(0));
    assert!(
        notes.contains("note: loadswitch.kicad_sch: symbol Q1"),
        "{notes}"
    );
    let (_, drawn, _) = run(&["circuit", "show", &sheet]);
    let (code, plain, _) = run(&["circuit", "show", &sheet, "--no-drawing"]);
    assert_eq!(code, Some(0));
    for word in ["circuit.wire]", "circuit.symbol]", "place = ", "sheet"] {
        assert!(drawn.contains(word), "{word} is not in {drawn}");
        assert!(!plain.contains(word), "{word} is in {plain}");
    }
    let (code, _, e) = run(&["circuit", "convert", &sheet, &toml]);
    assert!(code == Some(2) && e.contains("--force"), "{e}");
    assert_eq!(
        run(&["circuit", "convert", &sheet, &toml, "--force"]).0,
        Some(0)
    );
    let written = std::fs::read_to_string(&toml).unwrap();
    assert_eq!(run(&["circuit", "show", &toml]).1, written);
    let (code, _, e) = run(&["circuit", "convert", &sheet, &path("out.kicad_sch")]);
    assert!(code == Some(2) && e.contains(".circuit or a .toml"), "{e}");
}

#[cfg(unix)]
#[test]
fn an_include_through_a_link_out_of_the_folder_is_not_read() {
    let dir = folder("links");
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    std::fs::create_dir(dir.join("models")).unwrap();
    std::fs::write(
        dir.join("other.lib"),
        ".subckt Other a b\nR1 a b 1\n.ends\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(dir.join("other.lib"), dir.join("models/link.lib")).unwrap();
    std::fs::write(
        dir.join("models/top.lib"),
        ".include link.lib\n.subckt X a b\nR1 a b 1\n.ends\n",
    )
    .unwrap();
    let top = path("models/top.lib");
    let (code, text, notes) = run(&["circuit", "show", &top]);
    assert_eq!(code, Some(0));
    assert!(
        !text.contains("Other") && notes.contains("top.lib:1: link.lib is not read"),
        "{notes}{text}"
    );
    let (_, text, notes) = run(&["circuit", "show", &top, "--folder", &path("")]);
    assert!(text.contains("Other") && notes.is_empty(), "{notes}{text}");
}

#[test]
fn a_cut_circuit_file_says_what_is_lost() {
    let dir = folder("cut");
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    std::fs::write(dir.join("a.lib"), NETLIST).unwrap();
    let file = path("a.circuit");
    assert_eq!(
        run(&["circuit", "convert", &path("a.lib"), &file]).0,
        Some(0)
    );
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, &bytes[..bytes.len() - 100]).unwrap();
    let (code, _, e) = run(&["circuit", "show", &file]);
    assert!(matches!(code, Some(1 | 2)) && !e.is_empty(), "{code:?} {e}");
}

#[test]
fn a_part_prints_the_circuit_of_its_part_file() {
    let (code, text, _) = run(&["circuit", "part", "AOZ1375DI-01"]);
    assert_eq!(code, Some(0));
    assert!(text.contains("[[part.circuit.switch]]"), "{text}");
    let (code, names, _) = run(&["circuit", "part", "--list"]);
    assert_eq!(code, Some(0));
    assert!(names.lines().any(|l| l == "TXS0102"), "{names}");
    let (code, _, notes) = run(&["circuit", "part", "LP2985"]);
    assert_eq!(code, Some(2));
    assert!(notes.contains("[part.circuit] in "), "{notes}");
}

/// A design's directory with a part file of its own: an example switch with a circuit
fn with_part_file(name: &str) -> PathBuf {
    let dir = folder(name);
    std::fs::create_dir(dir.join("parts")).unwrap();
    let file = r#"[docs]
EX100 = "Example Semi EX100, Rev. 1"

[[part]]
name = "EX100"
match = ["EX100*"]

[[part.pin]]
names = ["IN", "OUT", "EN"]
doc = "EX100 p. 1"

[[part.circuit.switch]]
between = ["IN", "OUT"]
on = { high = ["EN"] }
off = "blocks"
doc = "EX100 p. 1"
"#;
    std::fs::write(dir.join("parts/example.toml"), file).unwrap();
    dir
}

#[test]
fn a_part_of_the_design_is_read_from_its_part_files() {
    let dir = with_part_file("own_part");
    let project = dir.to_string_lossy().into_owned();
    let listed = run(&["circuit", "part", "--list", "--project", &project]);
    assert_eq!((listed.0, listed.2.as_str()), (Some(0), ""));
    assert!(listed.1.lines().any(|l| l == "EX100"), "{}", listed.1);
    // The built-in ones are there too
    assert!(listed.1.lines().any(|l| l == "TXS0102"), "{}", listed.1);
    let (_, builtin, _) = run(&["circuit", "part", "--list"]);
    assert!(!builtin.contains("EX100"), "{builtin}");

    let (code, text, _) = run(&["circuit", "part", "EX100-T", "--project", &project]);
    assert_eq!(code, Some(0));
    assert!(text.contains("[[part.circuit.switch]]"), "{text}");
    // A file in the directory names the design as well
    let file = dir.join("board.kicad_pro");
    std::fs::write(&file, "{}").unwrap();
    let file = file.to_string_lossy();
    let by_file = run(&["circuit", "part", "EX100-T", "--project", &file]);
    assert_eq!(by_file, (Some(0), text, String::new()));

    let (code, _, notes) = run(&["circuit", "part", "EX100-T"]);
    assert_eq!(code, Some(2));
    assert!(notes.contains("EX100-T"), "{notes}");
}

#[test]
fn a_mistake_in_a_part_file_of_the_design_is_told() {
    let dir = with_part_file("mistake");
    std::fs::write(dir.join("parts/wrong.toml"), "[[part]]\nname = \"EX200\"\n").unwrap();
    let project = dir.to_string_lossy();
    let (code, names, notes) = run(&["circuit", "part", "--list", "--project", &project]);
    assert_eq!(code, Some(0));
    assert!(names.lines().any(|l| l == "EX100"), "{names}");
    assert!(
        notes.contains("wrong.toml") && notes.contains("EX200"),
        "{notes}"
    );
    let gone = dir.join("no_such_design");
    let gone = run(&[
        "circuit",
        "part",
        "--list",
        "--project",
        &gone.to_string_lossy(),
    ]);
    assert_eq!(gone.0, Some(2));
    assert!(gone.2.contains("no_such_design"), "{}", gone.2);
}

#[test]
fn the_shell_completes_the_parts_with_a_circuit() {
    let complete = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_berc"))
            .env("BERC_USAGE", "off")
            .env("COMPLETE", "fish")
            .args(["--", "berc", "circuit", "part"])
            .args(args)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let builtin = complete(&["TXS"]);
    assert!(builtin.contains("TXS0102\t"), "{builtin}");
    assert!(!builtin.contains("LP2985"), "it has no circuit: {builtin}");
    let dir = with_part_file("completion");
    let own = complete(&["--project", &dir.to_string_lossy(), "EX"]);
    assert!(own.contains("EX100\texample.toml"), "{own}");
}
