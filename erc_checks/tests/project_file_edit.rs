//! Edits of a project file: what they write, what they leave as it is, and when they are refused.

use erc_checks::link::LinkedKind;
use erc_checks::project_file::blocks::{BlockDef, BlockKind, SeenPart};
use erc_checks::project_file::edit::{Edit, EditError, Link, Seen, apply};
use erc_checks::project_file::nets::NetVoltage;
use erc_checks::project_file::stated_facts::{Leakage, Mounting, PowerSource, Stage, StatedFacts};
use erc_checks::project_file::states::StateDef;
use erc_checks::project_file::waiver::Waiver;
use erc_checks::project_file::{ProjectFile, load, write};
use erc_model::Time;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const FILE: &str = "board.berc.toml";

/// Comments in every place, odd spacing, nets apart from each other
const TEXT: &str = "\
# The sensor board

# measured on the bench
[nets.\"+3V3\"]
voltage   = 3.3 # at 25 °C
current = \"1.5 A\"

[derating]
resistor_p = 2.5

# the old accumulator
[nets.VBAT]
voltage = { min = 3.0, max = 4.2 }

# J. looks at these

# only on the first build
[[waiver]]
fingerprint = \"RAIL-1:net /EN|part U3\"
who = \"Jane Doe\"
date = 2026-11-25
reason = \"fitted with its supply\"
# the end
";

fn edited(text: &str, edit: Edit) -> String {
    let out = apply(FILE, text, std::slice::from_ref(&edit)).unwrap();
    assert_eq!(
        apply(FILE, &out, &[edit])
            .ok()
            .filter(|again| *again != out),
        None,
        "the same edit again changes nothing or is refused"
    );
    out
}

fn volts(net: &str, voltage: Option<NetVoltage>) -> Edit {
    Edit::NetVoltage {
        net: net.to_owned(),
        voltage,
    }
}

fn waiver(fingerprint: &str) -> Waiver {
    Waiver {
        fingerprint: fingerprint.to_owned(),
        board: None,
        input_hash: Some("in1:0123".to_owned()),
        who: "Jane \"JD\" Doe".to_owned(),
        date: Time::parse("2026-12-01").unwrap(),
        reason: "mates with a pull-up".to_owned(),
        expires: Time::parse("2027-06-01"),
    }
}

#[test]
fn a_changed_value_keeps_everything_around_it() {
    let out = edited(TEXT, volts("+3V3", Some(NetVoltage::fixed(3.0))));
    assert_eq!(out, TEXT.replace("= 3.3 #", "= 3.0 #"));
}

#[test]
fn a_value_that_is_there_already_leaves_the_text_as_it_is() {
    let range = NetVoltage {
        nominal: None,
        min: 3.0,
        max: 4.2,
    };
    assert_eq!(edited(TEXT, volts("VBAT", Some(range))), TEXT);
}

#[test]
fn a_new_net_goes_below_the_last_comment() {
    let range = NetVoltage {
        nominal: Some(5.0),
        min: 4.5,
        max: 5.5,
    };
    let out = edited(TEXT, volts("+5V", Some(range)));
    let new = "\n[nets.\"+5V\"]\nvoltage = { min = 4.5, max = 5.5, nominal = 5.0 }\n";
    assert_eq!(out, format!("{TEXT}{new}"));
}

#[test]
fn a_cleared_voltage_leaves_the_other_facts_of_the_net() {
    let out = edited(TEXT, volts("+3V3", None));
    assert_eq!(out, TEXT.replace("voltage   = 3.3 # at 25 °C\n", ""));
    let out = edited(TEXT, volts("VBAT", None));
    let table = "# the old accumulator\n[nets.VBAT]\nvoltage = { min = 3.0, max = 4.2 }\n\n";
    assert_eq!(out, TEXT.replace(table, ""));
}

#[test]
fn clearing_what_is_not_there_is_refused() {
    for net in ["+1V8", "GND"] {
        let e = apply(FILE, TEXT, &[volts(net, None)]).unwrap_err();
        assert!(matches!(e, EditError::NotThere { .. }), "{e}");
    }
}

#[test]
fn a_waiver_is_added_and_taken_back() {
    let w = waiver("I2C-1:net /SDA|part R5");
    let out = edited_once(TEXT, Edit::AddWaiver(w.clone()));
    assert!(out.starts_with(TEXT), "{out}");
    let file = ProjectFile::parse(FILE, &out).unwrap();
    assert_eq!(file.waivers[1], w);
    let back = Edit::RemoveWaiver {
        fingerprint: w.fingerprint,
        board: None,
    };
    // The comment at the end stays
    assert_eq!(edited(&out, back), TEXT);
}

fn edited_once(text: &str, edit: Edit) -> String {
    apply(FILE, text, &[edit]).unwrap()
}

#[test]
fn a_removed_table_leaves_the_comments_that_are_not_about_it() {
    let edit = Edit::RemoveWaiver {
        fingerprint: "RAIL-1:net /EN|part U3".to_owned(),
        board: None,
    };
    let out = edited(TEXT, edit);
    assert!(out.contains("# J. looks at these\n"), "{out}");
    assert!(!out.contains("# only on the first build"), "{out}");
    assert!(out.ends_with("# the end\n"), "{out}");
}

#[test]
fn a_file_of_comments_keeps_them_on_top() {
    let out = edited("# mine\n", volts("VCC", Some(NetVoltage::fixed(5.0))));
    assert_eq!(out, "# mine\n\n[nets.VCC]\nvoltage = 5.0\n");
    let out = edited("", volts("VCC", Some(NetVoltage::fixed(5.0))));
    assert_eq!(out, "[nets.VCC]\nvoltage = 5.0\n");
}

#[test]
fn inline_tables_and_dotted_keys_are_edited_in_their_form() {
    let text = "nets = { VCC = { voltage = 5 } }\nwaiver = []\n";
    let out = edited(text, volts("VDD", Some(NetVoltage::fixed(3.3))));
    let nets = ProjectFile::parse(FILE, &out).unwrap().config.nets;
    assert_eq!(nets["VDD"].voltage, Some(NetVoltage::fixed(3.3)));
    assert_eq!(nets["VCC"].voltage, Some(NetVoltage::fixed(5.0)));
    let out = edited_once(&out, Edit::AddWaiver(waiver("NAME-1:net A")));
    assert_eq!(ProjectFile::parse(FILE, &out).unwrap().waivers.len(), 1);
    let out = edited(
        "nets.VCC.voltage = 5\n",
        volts("VCC", Some(NetVoltage::fixed(4.0))),
    );
    assert_eq!(out, "nets.VCC.voltage = 4.0\n");
}

#[test]
fn line_ends_of_windows_stay() {
    let text = "[nets.VCC]\r\nvoltage = 5.0\r\n";
    let out = edited(text, volts("VDD", Some(NetVoltage::fixed(3.3))));
    assert_eq!(out, format!("{text}\r\n[nets.VDD]\r\nvoltage = 3.3\r\n"));
}

#[test]
fn a_state_is_added_changed_and_removed() {
    let state = |off: &[&str], volts: &[(&str, f64)]| StateDef {
        description: Some("stopped".to_owned()),
        off: off.iter().map(|n| (*n).to_owned()).collect(),
        voltages: volts
            .iter()
            .map(|(n, v)| ((*n).to_owned(), NetVoltage::fixed(*v)))
            .collect(),
        ..StateDef::default()
    };
    let set = |state| Edit::State {
        name: "sleep".to_owned(),
        state,
    };
    let first = state(&["+3V3_SENS"], &[("+3V3", 1.8)]);
    let out = edited(TEXT, set(Some(first.clone())));
    let new = "\n[states.sleep]\ndescription = \"stopped\"\noff = [\"+3V3_SENS\"]\nvoltages = { \"+3V3\" = 1.8 }\n";
    assert_eq!(out, format!("{TEXT}{new}"));
    let read = |text: &str| ProjectFile::parse(FILE, text).unwrap().config.states;
    assert_eq!(read(&out)["sleep"], first);
    let second = StateDef {
        description: None,
        detached: BTreeSet::from(["display".to_owned()]),
        absent: BTreeSet::from(["BT1".to_owned()]),
        ..state(&["+5V", "VBUS"], &[])
    };
    let out = edited(&out, set(Some(second.clone())));
    assert_eq!(read(&out)["sleep"], second);
    assert_eq!(edited(&out, set(None)), TEXT);
    let both = state(&["+5V"], &[("+5V", 5.0)]);
    let e = apply(FILE, TEXT, &[set(Some(both))]).unwrap_err();
    assert!(matches!(e, EditError::Invalid(_)), "{e}");
}

#[test]
fn a_design_is_linked_to_connectors() {
    let link = |path: &str| {
        Edit::Link(Link {
            name: "sensor".to_owned(),
            kind: LinkedKind::Project,
            path: path.to_owned(),
            connectors: BTreeMap::from([
                ("J1".to_owned(), Some("J2".to_owned())),
                ("J4".to_owned(), None),
            ]),
        })
    };
    let out = edited(TEXT, link("../sensor/sensor.kicad_pro"));
    let config = ProjectFile::parse(FILE, &out).unwrap().config;
    assert_eq!(config.linked["sensor"].path, "../sensor/sensor.kicad_pro");
    assert_eq!(config.parts["J1"].internals.as_deref(), Some("sensor:J2"));
    assert_eq!(config.parts["J4"].internals.as_deref(), Some("sensor"));
    let e = apply(FILE, TEXT, &[link("/abs/sensor.kicad_pro")]).unwrap_err();
    assert!(matches!(e, EditError::Invalid(_)), "{e}");
}

fn scratch(test: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("project_file_edit-{test}"));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_file_is_made_and_then_written_only_as_it_was_read() {
    let dir = scratch("write");
    let edit = [volts("VCC", Some(NetVoltage::fixed(5.0)))];
    let path = write(&dir, "board.kicad_pro", &Seen::Absent, &edit).unwrap();
    assert_eq!(path, dir.join(FILE));
    // Made for a design without a project file, which it has now
    let e = write(&dir, "board.kicad_pro", &Seen::Absent, &edit).unwrap_err();
    assert!(matches!(e, EditError::Changed { .. }), "{e}");
    let seen = load(&dir, FILE).unwrap().seen;
    std::fs::write(&path, "# mine\n").unwrap();
    let e = write(&dir, "board.kicad_pro", &seen, &edit).unwrap_err();
    assert!(matches!(e, EditError::Changed { .. }), "{e}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\n");
    let seen = load(&dir, FILE).unwrap().seen;
    write(&dir, "board.kicad_pro", &seen, &edit).unwrap();
    // Nothing is left beside it
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
}

#[test]
fn a_voltage_reads_back_what_it_writes() {
    for text in ["3.3 V", "-5 V", "3 to 4.2 V", "3.7 V (3 to 4.2 V)"] {
        let v: NetVoltage = text.parse().unwrap();
        assert_eq!(v.to_string(), text);
    }
    assert_eq!("3.3".parse(), Ok(NetVoltage::fixed(3.3)));
    for text in ["", "3.3 mV", "4 to 3", "5 (3 to 4)", "NaN", "3 to"] {
        assert!(text.parse::<NetVoltage>().is_err(), "{text}");
    }
}

/// A block is written, changed in place and taken back; what stands around it stays
#[test]
fn a_block_is_written_and_taken_back() {
    let edit = |block: Option<BlockDef>| Edit::Block {
        name: "Motor driver".to_owned(),
        block,
    };
    let seen = |value: &str| SeenPart {
        value: Some(value.to_owned()),
        footprint: None,
    };
    let mut block = BlockDef {
        kind: Some(BlockKind::Supply),
        text: Some("two pumps".to_owned()),
        sheets: ["/Pumps/".to_owned()].into(),
        parts: BTreeMap::from([("U7".to_owned(), seen("A")), ("U8".to_owned(), seen("B"))]),
        hide: false,
    };
    let there = |text: &str| ProjectFile::parse(FILE, text).unwrap().config.blocks;
    let first = edited(TEXT, edit(Some(block.clone())));
    assert!(first.starts_with(TEXT), "{first}");
    assert_eq!(there(&first)["Motor driver"], block);
    block.parts.remove("U7");
    block.sheets.clear();
    block.hide = true;
    let second = edited(&first, edit(Some(block.clone())));
    assert_eq!(there(&second)["Motor driver"], block);
    let last = edited(&second, edit(None));
    assert!(there(&last).is_empty());
    assert!(!last.contains("Motor driver"), "{last}");
}

/// The comments of an entry and its place stay with it under the new name
#[test]
fn a_block_gets_another_name() {
    let before = "\
# what drives the pumps
[blocks.Motor]
text = \"two pumps\" # and a valve

# the bridge
[blocks.Motor.parts.U7]
value = \"DRV8833\"

[nets.VBAT]
voltage = 3.7

[blocks.Power]
sheets = [\"/Power/\"]
";
    let rename = |from: &str, to: &str| Edit::RenameBlock {
        from: from.to_owned(),
        to: to.to_owned(),
    };
    let after = edited(before, rename("Motor", "Pump driver"));
    let expected = before
        .replace("[blocks.Motor]", "[blocks.\"Pump driver\"]")
        .replace(
            "[blocks.Motor.parts.U7]",
            "[blocks.\"Pump driver\".parts.U7]",
        );
    assert_eq!(after, expected);
    let e = apply(FILE, before, &[rename("Motor", "Power")]).unwrap_err();
    assert!(matches!(e, EditError::Taken { .. }), "{e}");
    let e = apply(FILE, before, &[rename("Fan", "Fans")]).unwrap_err();
    assert!(matches!(e, EditError::NotThere { .. }), "{e}");
    let e = apply(FILE, before, &[rename("Motor", " ")]).unwrap_err();
    assert!(matches!(e, EditError::Invalid(_)), "{e}");
}

/// A changed block keeps the comments on what does not change, in every form a person may write it in
#[test]
fn a_changed_block_keeps_its_comments() {
    let before = "\
[blocks]
# short
Clock = { kind = \"other\", parts = { Y1 = { value = \"8 MHz\" } } }

[blocks.Motor]
kind = \"other\" # no kind fits
sheets = [\"/A/\", \"/B/\"]

# the bridge
[blocks.Motor.parts.U7]
value = \"DRV8833\"
";
    let blocks = |text: &str| ProjectFile::parse(FILE, text).unwrap().config.blocks;
    let change = |name: &str, by: fn(&mut BlockDef)| {
        let mut block = blocks(before)[name].clone();
        by(&mut block);
        let edit = Edit::Block {
            name: name.to_owned(),
            block: Some(block.clone()),
        };
        let after = edited(before, edit);
        assert_eq!(blocks(&after)[name], block, "{after}");
        after
    };
    let after = change("Motor", |b| {
        b.text = Some("two pumps".to_owned());
        b.sheets.remove("/A/");
        b.parts.insert("sensor/U1".to_owned(), SeenPart::default());
    });
    for kept in ["# no kind fits", "# the bridge", "# short"] {
        assert!(after.contains(kept), "{after}");
    }
    let after = change("Clock", |b| {
        b.hide = true;
        b.parts.insert("C1".to_owned(), SeenPart::default());
    });
    assert!(after.contains("# short\nClock = {"), "{after}");
}

/// A sheet of a linked board is one too
#[test]
fn a_block_holds_sheets_of_a_linked_board() {
    let edit = Edit::Block {
        name: "sensor/Power".to_owned(),
        block: Some(BlockDef {
            sheets: ["/Power/".to_owned(), "sensor/Power/".to_owned()].into(),
            ..BlockDef::default()
        }),
    };
    let out = edited(TEXT, edit);
    let config = ProjectFile::parse(FILE, &out).unwrap().config;
    assert_eq!(config.blocks["sensor/Power"].sheets.len(), 2);
}

/// What is added to an inline table takes no comment from the end of the file along
#[test]
fn the_comment_at_the_end_stays_when_an_inline_entry_grows() {
    let before = "blocks = { Clock = { kind = \"other\" } }\n# the end\n";
    let block = BlockDef {
        kind: Some(BlockKind::Other),
        parts: BTreeMap::from([("Y1".to_owned(), SeenPart::default())]),
        ..BlockDef::default()
    };
    let edit = Edit::Block {
        name: "Clock".to_owned(),
        block: Some(block.clone()),
    };
    let after = edited(before, edit);
    assert!(after.ends_with("\n# the end\n"), "{after}");
    let config = ProjectFile::parse(FILE, &after).unwrap().config;
    assert_eq!(config.blocks["Clock"], block);
}

fn no_block(name: &str) -> Edit {
    Edit::Block {
        name: name.to_owned(),
        block: None,
    }
}

/// A part added below the last comment of the file has it above its table
#[test]
fn a_removed_block_leaves_the_comments_above_its_parts() {
    let before = "\
[blocks.X]
text = \"x\"

# of the first
# notes one

# about U8
[blocks.X.parts.U8]

# notes two

[blocks.X.parts.U9]

[nets.VBAT]
voltage = 3.7
";
    let after = edited(before, no_block("X"));
    let one = after.find("# notes one").expect("the first");
    let two = after.find("# notes two").expect("the second");
    assert!(
        one < two && two < after.find("[nets.VBAT]").unwrap(),
        "{after}"
    );
    assert!(!after.contains("# about U8"), "{after}");
}

#[test]
fn a_removed_block_of_a_windows_file_leaves_the_comments_that_are_not_about_it() {
    let before = "# section\r\n\r\n# about X\r\n[blocks.X]\r\ntext = \"x\"\r\n";
    let after = edited(before, no_block("X"));
    assert_eq!(after.trim_end(), "# section");
    assert!(
        !after.replace("\r\n", "").contains(['\r', '\n']),
        "{after:?}"
    );
}

/// Also where a block has no header of its own
#[test]
fn a_renamed_entry_keeps_its_place_and_comment() {
    for before in [
        "[blocks]\n# the pumps\nMotor = { text = \"x\" } # two\n# the clock\nClock = { text = \"y\" }\n",
        "[blocks]\n# the pumps\nMotor.text = \"x\" # two\nMotor.hide = true\n# the clock\nClock.text = \"y\"\n",
        "blocks = { Motor = { text = \"x\" }, Clock = { text = \"y\" } } # all\n",
    ] {
        let rename = Edit::RenameBlock {
            from: "Motor".to_owned(),
            to: "Pumps".to_owned(),
        };
        assert_eq!(edited(before, rename), before.replace("Motor", "Pumps"));
    }
}

#[test]
fn what_does_not_change_stays_as_it_is_written() {
    let before = "[blocks.X]\ntext = 'a \"b\"'\n[blocks.X.parts.U1]\nvalue = 'c\\d'\n";
    let block = ProjectFile::parse(FILE, before).unwrap().config.blocks["X"].clone();
    let edit = Edit::Block {
        name: "X".to_owned(),
        block: Some(BlockDef {
            hide: true,
            ..block
        }),
    };
    let expected = before.replace("\n[blocks.X.parts", "\nhide = true\n[blocks.X.parts");
    assert_eq!(edited(before, edit), expected);
}

#[test]
fn facts_about_the_board_are_stated_changed_and_taken_back() {
    let text = "[intent]\n# indoors\naudio = true\nstage = \"study\" # the first ten\n";
    let mut facts = StatedFacts {
        stage: Some(Stage::Prototype),
        host_board: Some(false),
        power: Some([PowerSource::Usb, PowerSource::Battery].into()),
        leakage: Some(Leakage::VeryLow),
        mounting: Some(Mounting::Smd),
    };
    let out = edited_once(text, Edit::Facts(facts.clone()));
    let stated = "host_board = false\npower = [\"battery\", \"usb\"]\nleakage = \"very_low\"\nmounting = \"smd\"\n";
    assert_eq!(
        out,
        format!("{}{stated}", text.replace("study", "prototype"))
    );
    assert_eq!(
        ProjectFile::parse(FILE, &out)
            .unwrap()
            .config
            .intent
            .facts(),
        facts
    );
    facts.power = Some([PowerSource::Usb].into());
    let out = edited_once(&out, Edit::Facts(facts));
    assert!(
        out.contains("power = [\"usb\"]\n") || out.contains("power = [ \"usb\"]\n"),
        "{out}"
    );
    let none = edited_once(&out, Edit::Facts(StatedFacts::default()));
    assert_eq!(none, "[intent]\n# indoors\naudio = true\n");
    // A table that held nothing else goes, and a file without one stays as it is
    let only = edited(
        TEXT,
        Edit::Facts(StatedFacts {
            host_board: Some(true),
            ..StatedFacts::default()
        }),
    );
    assert_eq!(only, format!("{TEXT}\n[intent]\nhost_board = true\n"));
    assert_eq!(edited(TEXT, Edit::Facts(StatedFacts::default())), TEXT);
}
