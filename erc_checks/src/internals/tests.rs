use super::*;

#[test]
fn spec_forms() {
    let s = Spec::parse("bluepill@B:J2").unwrap();
    assert_eq!(
        (s.name.as_str(), s.instance.as_deref(), s.header.as_deref()),
        ("bluepill", Some("B"), Some("J2"))
    );
    assert_eq!(s.to_string(), "bluepill@B:J2");
    assert_eq!(Spec::parse("pc-fan-4pin").unwrap().header, None);
    assert_eq!(Spec::parse("bad name"), None);
    assert_eq!(Spec::parse("x:"), None);
}

#[test]
fn builtins_parse() {
    for (name, text) in builtin::FILES {
        if let Err(e) = InternalsDef::parse(text) {
            panic!("{name}: {}: {}", e.key, e.message);
        }
    }
}

#[test]
fn every_file_is_built_in() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("internals");
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|f| f.strip_suffix(".toml").map(str::to_owned))
        .collect();
    files.sort();
    let listed: Vec<String> = builtin::FILES
        .iter()
        .map(|(n, _)| (*n).to_owned())
        .collect();
    assert_eq!(files, listed, "internals/*.toml and builtins!() differ");
}

#[test]
fn the_docs_page_lists_the_builtins() {
    let page = include_str!("../../../docs/part-internals.md");
    let block = page
        .split("<!-- builtins -->\n")
        .nth(1)
        .and_then(|rest| rest.split("<!-- /builtins -->").next())
        .expect("the builtins block");
    let mut want = String::from("| Name | What |\n|---|---|\n");
    for name in builtin::names() {
        let def = builtin::get(name).expect("listed");
        let kind = if def.headers.is_empty() {
            String::new()
        } else {
            let h: Vec<&str> = def.headers.keys().map(String::as_str).collect();
            format!(" (headers {})", h.join(", "))
        };
        want += &format!("| `{name}` | {}{kind} |\n", def.description);
    }
    assert_eq!(
        block, want,
        "docs/part-internals.md: the builtins block should read:\n{want}"
    );
}

#[test]
fn the_docs_examples_read() {
    let page = include_str!("../../../docs/part-internals.md");
    for block in page.split("```toml\n").skip(1) {
        let text = block.split("```").next().expect("a closed block");
        let p = crate::project_file::ProjectFile::parse("board.berc.toml", text).unwrap();
        assert_eq!(p.warnings, Vec::<String>::new());
    }
}

/// A two-header module: each header's pin 1 on its net `3V3`, pin 2 ground, pin 3 open collector
fn module() -> InternalsDef {
    InternalsDef::parse(
        r#"
description = "test module"
[headers]
H1 = { pins = ["1", "2", "3", "4"] }
H2 = { pins = ["5", "6", "7", "8"] }
[pins]
"1" = { role = "regulator_out", volts = 3.3, signal = "3V3", net = "3V3" }
"2" = { role = "ground", signal = "GND", net = "GND" }
"3" = { role = "open_collector", signal = "INT" }
"4" = "nc"
"5" = { role = "regulator_out", volts = 3.3, signal = "3V3", net = "3V3" }
"6" = { role = "ground", signal = "GND", net = "GND" }
"7" = { role = "input", signal = "EN", pull = "up" }
"8" = "nc"
"#,
    )
    .unwrap()
}

fn on(header: &str) -> PartSettings {
    PartSettings {
        internals: Some(header.to_owned()),
        ..PartSettings::default()
    }
}

#[test]
fn joins_stay_inside_one_instance() {
    let design = crate::testing::design("logic-7_fan_tach");
    let mut config = crate::Config::default();
    config.internals.insert("m".into(), module());
    config.parts.insert("J1".into(), on("m@X:H1"));
    config.parts.insert("J2".into(), on("m@X:H2"));
    config.parts.insert("J3".into(), on("m@Y:H1"));
    let (d, notes) = apply(&design, &config);
    assert_eq!(notes, Vec::<String>::new());
    let b = &d.boards[0];
    let pin = |r: &str, n: &str| {
        let part = b.part_by_designator(r).unwrap();
        b.pins_by_number(part, n).next().unwrap()
    };
    let joins: Vec<(String, Vec<erc_model::PinId>)> = b
        .internals
        .joins
        .iter()
        .map(|j| (j.name.clone(), j.pins.clone()))
        .collect();
    assert_eq!(
        joins,
        [
            ("m@X 3V3".to_owned(), vec![pin("J1", "1"), pin("J2", "1")]),
            ("m@X GND".to_owned(), vec![pin("J1", "2"), pin("J2", "2")]),
        ]
    );
    assert_eq!(
        b.pin(pin("J3", "3")).etype.get(),
        Some(&erc_model::EcadPinType::OpenCollector)
    );
    assert_eq!(
        b.internals.role(pin("J2", "3")).map(|r| r.pull),
        Some(Some(erc_model::Pull::Up))
    );
    // The project file's own pin role over the module's
    config.parts.get_mut("J1").unwrap().pins.insert(
        "3".into(),
        def::read_pin("p", &toml::Value::String("bidirectional".into())).unwrap(),
    );
    let (d, _) = apply(&design, &config);
    let b = &d.boards[0];
    assert_eq!(
        b.pin(pin("J1", "3")).etype.get(),
        Some(&erc_model::EcadPinType::Bidirectional)
    );
}

#[test]
fn stale_references_are_noted() {
    let design = crate::testing::design("logic-7_fan_tach");
    let mut config = crate::Config::default();
    config.internals.insert("m".into(), module());
    config.parts.insert("J1".into(), on("m:H1"));
    config.parts.insert("J3".into(), on("m:H1"));
    config.parts.insert(
        "J4".into(),
        PartSettings {
            value: Some("FAN4".into()),
            ..PartSettings::default()
        },
    );
    config.parts.insert("J99".into(), on("m:H1"));
    config.parts.insert("J2".into(), on("m:H9"));
    let (_, notes) = apply(&design, &config);
    assert_eq!(
        notes,
        [
            "project file parts.J4.value: J4 is now \"Conn_01x04\", not \"FAN4\": check that its pin roles still fit",
            "project file parts.J99: no board has a part J99",
            "project file parts.J2.internals: m has no header H9 (it has H1, H2), ignored",
            "project file parts.J3.internals: J1 is also m:H1; name the instances (m@A:H1, m@B:H1)",
        ]
    );
}

#[test]
fn nothing_named_leaves_the_design_alone() {
    let design = crate::testing::design("drv-14_fan_header");
    let (d, notes) = apply(&design, &crate::Config::default());
    assert!(matches!(d, std::borrow::Cow::Borrowed(_)));
    assert!(notes.is_empty());
}

#[test]
fn a_module_schematic_reduces_to_roles() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../test_schematics/sources/rail-18_module_schematic");
    let board = erc_kicad::project::read(
        &erc_model::DirFiles(dir),
        "modules/sensor-board.kicad_sch",
        &erc_model::ImportOptions::default(),
    )
    .unwrap()
    .design
    .boards
    .remove(0);
    let def = reduce::reduce(&board, "sensor").unwrap();
    assert_eq!(def.headers["J1"], ["J1.1", "J1.2", "J1.3", "J1.4"]);
    let role = |n: &str| {
        let r = &def.pins[n].role;
        (r.kind.name(), r.volts, r.pull)
    };
    assert_eq!(role("J1.1"), ("regulator_out", Some(3.3), None));
    assert_eq!(role("J1.2"), ("ground", None, None));
    assert_eq!(role("J1.3"), ("supply_in", Some(5.0), None));
    assert_eq!(
        role("J1.4"),
        ("open_collector", None, Some(erc_model::Pull::Up))
    );
}
