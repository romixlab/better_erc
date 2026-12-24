//! `berc states`: the listing, and states added, changed and removed

use super::berc;
use std::path::{Path, PathBuf};

fn design(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("berc-states-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = "../test_schematics/sources/seq-10_product_states.kicad_sch";
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(source);
    std::fs::copy(source, dir.join("board.kicad_sch")).unwrap();
    dir
}

fn shown(args: &[&str]) -> String {
    let out = berc(args);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{args:?}: {stderr}");
    String::from_utf8(out.stdout).unwrap()
}

fn refused(args: &[&str]) -> String {
    let out = berc(args);
    assert_eq!(out.status.code(), Some(2), "{args:?}");
    assert!(out.stdout.is_empty());
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn the_switches_and_states_are_listed() {
    let dir = design("list");
    let dir = dir.to_str().unwrap();
    let text = shown(&["states", dir]);
    for part in [
        "Off",
        "All on",
        "source:J1",
        "source:BT1",
        "supply:+3V3_SENS",
        "takes down +5V_USB",
    ] {
        assert!(text.contains(part), "{part} in {text}");
    }
    assert!(!text.contains('\x1b'), "colour codes on a pipe");
    let json: serde_json::Value =
        serde_json::from_str(&shown(&["states", dir, "--format", "json"])).unwrap();
    assert_eq!(json["schema"], 1);
    let keys: Vec<_> = json["switches"].as_array().unwrap().iter().collect();
    assert_eq!(keys[2]["key"], "supply:+3V3_SENS");
    assert_eq!(json["states"][1]["name"], "All on");
}

#[test]
fn the_parts_of_a_board_are_counted_and_named_on_request() {
    let linked = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../test_schematics/sources/i2c-1_pull_ups_on_linked_board"
    );
    let text = shown(&["states", linked]);
    assert!(text.contains("parts (--all names them)"), "{text}");
    assert!(!text.contains("sensor/R1"), "{text}");
    let text = shown(&["states", linked, "--all"]);
    assert!(!text.contains("--all"), "{text}");
    assert!(text.contains("sensor/R1"), "{text}");
}

#[test]
fn a_state_is_added_changed_and_removed() {
    let dir = design("write");
    let file = dir.join("board.berc.toml");
    let dir = dir.to_str().unwrap();
    let set = [
        "states",
        "set",
        "sleep",
        "supply:+3V3_SENS",
        "--project",
        dir,
    ];
    let more = ["--volts", "+VBAT=3.0..4.2", "--description", "sensors off"];
    let text = shown(&[&set[..], &more[..]].concat());
    assert!(text.contains("+3V3_SENS off, +VBAT 3 V to 4.2 V"), "{text}");
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("[states.sleep"), "{written}");
    let listed = shown(&["states", dir]);
    assert!(listed.contains("sensors off"), "{listed}");
    // The checks run in it now
    let found = shown(&[
        "check", dir, "--only", "SEQ-10", "--state", "sleep", "--format", "json",
    ]);
    assert!(!found.contains("supply:+3V3_SENS"), "{found}");

    shown(&["states", "set", "sleep", "source:J1", "--project", dir]);
    let listed = shown(&["states", dir]);
    assert!(listed.contains("J1 absent"), "{listed}");
    assert!(listed.contains("sensors off"), "{listed}");
    shown(&["states", "remove", "sleep", "--project", dir]);
    assert!(!shown(&["states", dir]).contains("sleep"));
}

#[test]
fn what_the_design_does_not_have_is_refused() {
    let dir = design("refused");
    let path = dir.to_str().unwrap();
    let set = |more: &[&str]| refused(&[&["states", "set"], more, &["--project", path]].concat());
    assert!(set(&["sleep", "source:J99"]).contains("J99"));
    assert!(set(&["Off", "source:J1"]).contains("every project has the state Off"));
    assert!(set(&["sleep"]).contains("give a switch or a voltage"));
    assert!(set(&["sleep", "J1"]).contains("J1"));
    assert!(set(&["sleep", "--volts", "+3V3"]).contains("NET=VOLTS"));
    let gone = refused(&["states", "remove", "sleep", "--project", path]);
    assert!(gone.contains("sleep"), "{gone}");
    assert!(!dir.join("board.berc.toml").exists());
}
