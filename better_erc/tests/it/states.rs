//! The states of a product (NET-29): its switches, their combinations, the states a project names, detached boards,
//! and the project file `berc states` writes.

use crate::workspace::{HOST, drain, fixture, linked_copy, loaded, rail, sources, unwatched};
use better_erc::states::{StateChange, States, StatesError};
use better_erc::workspace::query::{Supply, SwitchOff};
use better_erc::workspace::states::{
    ALL_ON, OFF, ProjectState, StateError, Switch, SwitchKey, SwitchKind, SwitchRow, SwitchSet,
};
use better_erc::workspace::{Event, OpenSpec, ProjectName, Scope, Selection, Workspace};
use std::path::{Path, PathBuf};

/// A rail of the host and its sensor board
const JOINED: &str = "+3V3 = sensor/+3V3";

fn key(text: &str) -> SwitchKey {
    text.parse().unwrap()
}

fn set(keys: &[&str]) -> SwitchSet {
    keys.iter().map(|k| key(k)).collect()
}

fn open(path: &Path) -> (Workspace, ProjectName) {
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(path));
    loaded(&workspace, &name);
    (workspace, name)
}

fn view(workspace: &Workspace) -> Selection {
    workspace.select(&Scope::Workspace)
}

fn supply(view: &Selection, name: &str) -> Supply {
    let [graph] = view.power().try_into().unwrap();
    rail(&graph, name).supply.clone()
}

fn rows(view: &Selection) -> Vec<SwitchRow> {
    let [(_, rows)] = view.switches().try_into().unwrap();
    rows
}

fn row(view: &Selection, key: &str) -> SwitchRow {
    let mut rows = rows(view).into_iter();
    rows.find(|r| r.switch.key.to_string() == key).unwrap()
}

fn names(switch: &Switch) -> Vec<&str> {
    switch.rails.iter().map(|n| n.name.as_str()).collect()
}

/// A design with two sources behind diodes, a supply always on and one with an enable, in a directory of its own
fn supplies(test: &str, project_file: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("states-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let main = dir.join("board.kicad_sch");
    std::fs::copy(sources().join("seq-10_product_states.kicad_sch"), &main).unwrap();
    if !project_file.is_empty() {
        std::fs::write(dir.join("board.berc.toml"), project_file).unwrap();
    }
    main
}

#[test]
fn a_state_reaches_every_query() {
    let (workspace, events) = unwatched();
    let name = workspace.open(OpenSpec::new(fixture(HOST)));
    loaded(&workspace, &name);
    drain(&events);
    let on = view(&workspace);
    let [graph] = on.power().try_into().unwrap();
    let rail_row = rail(&graph, JOINED);
    assert_eq!(rail_row.supply, Supply::On);
    assert_eq!(rail_row.boards, [HOST, "sensor"]);
    let span = rail_row.span.unwrap();
    assert_eq!(rail_row.volts, Some(span.nominal));
    assert!(span.min <= span.nominal && span.nominal <= span.max);
    let SwitchOff::Possible { switches } = &rail_row.switch_off else {
        panic!("{:?}", rail_row.switch_off);
    };
    assert_eq!(switches, &[key("source:J2")]);

    let state = workspace.toggle_switch(&name, &switches[0]).unwrap();
    // The only source: with it absent the product is off
    assert_eq!(state.name.as_deref(), Some(OFF));
    assert!(matches!(
        drain(&events).as_slice(),
        [Event::State { state, lost, .. }] if state.changed == set(&["source:J2"]) && lost.is_empty()
    ));
    let off = view(&workspace);
    assert_ne!(on.key(), off.key());
    let Supply::Off { reason, causes, by } = supply(&off, JOINED) else {
        panic!("the rail is off");
    };
    assert_eq!(reason, "J2 is absent");
    assert_eq!(causes[0].item.to_string(), format!("{HOST}:{HOST}/J2"));
    assert_eq!(by, [key("source:J2")]);
    let part = format!("{HOST}:{HOST}/U1").parse().unwrap();
    let part = off.part(&part).unwrap().row;
    assert!(matches!(part.supply, Some(Supply::Off { .. })));
    // A selection made before keeps its state
    assert_eq!(supply(&on, JOINED), Supply::On);

    // The choice stays over a reload
    assert!(workspace.reload(&name));
    loaded(&workspace, &name);
    assert_eq!(workspace.state(&name), Some(state));
    let wrong = workspace.choose_state(&name, "no such state");
    assert!(matches!(wrong, Err(StateError::NoState { .. })));
    let wrong = workspace.toggle_switch(&name, &key("source:J99"));
    assert!(matches!(wrong, Err(StateError::NoSwitch { .. })));
    assert_eq!(
        workspace.clear_state(&name).unwrap(),
        ProjectState::default()
    );
    assert_eq!(supply(&view(&workspace), JOINED), Supply::On);
}

#[test]
fn switches_combine_and_one_behind_another_says_so() {
    let (workspace, name) = open(&supplies("combine", ""));
    let all = view(&workspace);
    let keys: Vec<String> = rows(&all)
        .iter()
        .map(|r| r.switch.key.to_string())
        .collect();
    assert_eq!(keys, ["source:BT1", "source:J1", "supply:+3V3_SENS"]);
    assert_eq!(rows(&all)[2].switch.key.kind, SwitchKind::Supply);
    // The other source keeps the system rail up
    assert_eq!(names(&row(&all, "source:J1").switch), ["+5V_USB"]);
    assert_eq!(names(&row(&all, "supply:+3V3_SENS").switch), ["+3V3_SENS"]);

    workspace.toggle_switch(&name, &key("source:J1")).unwrap();
    let one = view(&workspace);
    assert_eq!(supply(&one, "+VSYS"), Supply::On);
    assert!(row(&one, "source:J1").is_changed);
    assert!(row(&one, "supply:+3V3_SENS").taken_by.is_empty());

    workspace.toggle_switch(&name, &key("source:BT1")).unwrap();
    let both = view(&workspace);
    assert!(matches!(supply(&both, "+VSYS"), Supply::Off { .. }));
    let sensors = row(&both, "supply:+3V3_SENS");
    assert!(!sensors.is_changed);
    assert!(!sensors.taken_by.is_empty());
    assert_eq!(workspace.state(&name).unwrap().name.as_deref(), Some(OFF));
}

#[test]
fn a_named_state_is_chosen_with_its_voltages() {
    let file = "[states.sleep]\ndescription = \"sensors off\"\noff = [\"+3V3_SENS\"]\n\
                [states.sleep.voltages]\n\"+3V3\" = 1.8\n";
    let (workspace, name) = open(&supplies("named", file));
    let snapshot = workspace.snapshot(&name).unwrap();
    let [sleep] = snapshot.named_states() else {
        panic!("{:?}", snapshot.named_states());
    };
    assert_eq!(sleep.problems(), [""; 0]);
    let state = workspace.choose_state(&name, "sleep").unwrap();
    assert_eq!(state.changed, set(&["supply:+3V3_SENS"]));
    let [graph] = view(&workspace).power().try_into().unwrap();
    assert_eq!(rail(&graph, "+3V3").volts, Some(1.8));
    assert!(matches!(
        rail(&graph, "+3V3_SENS").supply,
        Supply::Off { .. }
    ));
    // Its switches alone are not the state: the voltages are missing
    let alone = workspace.set_state(&name, state.changed).unwrap();
    assert_eq!(alone.name, None);
    let [graph] = view(&workspace).power().try_into().unwrap();
    assert_eq!(rail(&graph, "+3V3").volts, Some(3.3));

    let [table] = view(&workspace).state_tables().try_into().unwrap();
    let columns: Vec<_> = table.states.iter().map(|s| s.name.as_deref()).collect();
    assert_eq!(columns, [Some(OFF), None, Some("sleep")]);
    let sensors = table
        .rails
        .iter()
        .find(|r| r.net.name == "+3V3_SENS")
        .unwrap();
    assert!(matches!(
        sensors.supplies.as_slice(),
        [
            Some(Supply::Off { .. }),
            Some(Supply::On),
            Some(Supply::Off { .. })
        ]
    ));
}

#[test]
fn a_detached_board_goes_with_its_parts_and_pull_ups() {
    let (workspace, name) = open(&fixture(HOST));
    let attached = view(&workspace);
    let has = |view: &Selection, board: &str| {
        let parts = view.parts();
        parts
            .iter()
            .any(|p| p.part.item.to_string().contains(&format!(":{board}/")))
    };
    assert!(has(&attached, "sensor"));
    let switch = row(&attached, "board:sensor").switch;
    let boards: Vec<_> = switch.boards.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(boards, ["sensor"]);
    // It takes its power from the host: no rail of the host goes with it
    assert!(
        names(&switch).iter().all(|n| n.starts_with("sensor/")),
        "{switch:?}"
    );

    workspace
        .toggle_switch(&name, &key("board:sensor"))
        .unwrap();
    let alone = view(&workspace);
    assert!(!has(&alone, "sensor"));
    assert!(has(&alone, HOST));
    assert_eq!(supply(&alone, "+3V3"), Supply::On);
    let nets = alone.nets();
    assert!(nets.iter().all(|n| !n.net.name.contains("sensor/")));
    // The other selection still has it
    assert!(has(&attached, "sensor"));
    workspace
        .toggle_switch(&name, &key("board:sensor"))
        .unwrap();
    assert!(has(&view(&workspace), "sensor"));
}

/// The sensor board as the project, with the board that powers it linked
#[test]
fn a_detached_board_takes_the_power_it_brought() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("states-brings-power");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("boards")).unwrap();
    let from = sources().join(HOST);
    let main = dir.join("sensor.kicad_sch");
    std::fs::copy(from.join("boards/sensor.kicad_sch"), &main).unwrap();
    std::fs::copy(
        from.join(format!("{HOST}.kicad_sch")),
        dir.join("boards/host.kicad_sch"),
    )
    .unwrap();
    let file = "[internals.host]\nschematic = \"boards/host.kicad_sch\"\n\n[parts.J1]\ninternals = \"host:J1\"\n";
    std::fs::write(dir.join("sensor.berc.toml"), file).unwrap();
    let (workspace, name) = open(&main);
    let switch = row(&view(&workspace), "board:host").switch;
    assert!(
        names(&switch).iter().any(|n| n.contains("+3V3")),
        "{switch:?}"
    );
    workspace.toggle_switch(&name, &key("board:host")).unwrap();
    let Supply::Off { by, .. } = supply(&view(&workspace), "+3V3") else {
        panic!("{:?}", supply(&view(&workspace), "+3V3"));
    };
    assert_eq!(by, [key("board:host")]);
}

#[test]
fn each_linked_board_is_a_switch_of_its_own() {
    let (workspace, name) = open(&fixture("rail-3_linked_boards_at_odds"));
    let has = |board: &str| {
        let parts = view(&workspace).parts();
        parts
            .iter()
            .any(|p| p.part.item.to_string().contains(&format!(":{board}/")))
    };
    let boards = rows(&view(&workspace));
    let boards = boards
        .iter()
        .filter(|r| r.switch.key.kind == SwitchKind::Board);
    let keys: Vec<String> = boards.map(|r| r.switch.key.to_string()).collect();
    assert_eq!(keys, ["board:fan", "board:pump"]);
    workspace.toggle_switch(&name, &key("board:fan")).unwrap();
    assert!(!has("fan") && has("pump"));
    workspace.toggle_switch(&name, &key("board:pump")).unwrap();
    assert!(!has("fan") && !has("pump"));
}

#[test]
fn states_are_written_to_the_project_file() {
    let main = supplies("written", "");
    let states = States::open(&main, None).unwrap();
    let before = states.report();
    let listed: Vec<_> = before.states.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(listed, [OFF, ALL_ON]);
    assert_eq!(before.states[0].changed, set(&["source:J1", "source:BT1"]));
    let [missing] = before.missing.as_slice() else {
        panic!("{:?}", before.missing);
    };
    assert!(missing.contains("+3V3_SENS"), "{missing}");

    let change = StateChange {
        switches: Some(set(&["supply:+3V3_SENS"])),
        description: Some("sensors off".to_owned()),
        ..StateChange::default()
    };
    let (path, written) = states.set("sleep", change).unwrap();
    assert!(path.exists());
    assert_eq!(written.in_words(), "+3V3_SENS off");
    // The switches change, the description stays
    let states = States::open(&main, None).unwrap();
    let change = StateChange {
        switches: Some(set(&["supply:+3V3_SENS", "source:J1"])),
        ..StateChange::default()
    };
    states.set("sleep", change).unwrap();
    let states = States::open(&main, None).unwrap();
    let after = states.report();
    assert_eq!(after.states[2].name, "sleep");
    assert_eq!(after.states[2].description.as_deref(), Some("sensors off"));
    assert_eq!(after.states[2].changed.len(), 2);
    assert_eq!(after.states[2].problems, [""; 0]);
    states.remove("sleep").unwrap();
    assert_eq!(States::open(&main, None).unwrap().report().states.len(), 2);
}

#[test]
fn a_wrong_state_is_refused_and_nothing_written() {
    let main = supplies("refused", "");
    let states = States::open(&main, None).unwrap();
    let with = |keys: &[&str]| StateChange {
        switches: Some(set(keys)),
        ..StateChange::default()
    };
    let unknown = states.set("sleep", with(&["source:J99"]));
    assert!(
        matches!(unknown, Err(StatesError::Wrong { .. })),
        "{unknown:?}"
    );
    let own = states.set("all ON", with(&["source:J1"]));
    assert!(matches!(own, Err(StatesError::Own(_))), "{own:?}");
    let empty = states.set("same", StateChange::default());
    assert!(matches!(empty, Err(StatesError::Empty(_))), "{empty:?}");
    assert!(matches!(states.remove("sleep"), Err(StatesError::Edit(_))));
    assert!(!main.with_extension("berc.toml").exists());
}

/// The findings of a check with the states they hold in
fn findings(main: &Path, check: &str) -> Vec<Vec<String>> {
    let (workspace, name) = open(main);
    let snapshot = workspace.snapshot(&name).unwrap();
    let run = snapshot.run.as_ref().unwrap();
    let findings = run.report.findings.iter().filter(|f| f.check == check);
    findings.map(|f| f.states.clone()).collect()
}

/// The pull-ups of the bus are on the sensor board: they are missing in the state that has it detached, and only there
#[test]
fn a_pull_up_lost_with_its_board_is_found_in_that_state() {
    let (main, _) = linked_copy("lost-pull-up");
    assert!(findings(&main, "I2C-1").is_empty());
    let settings = main.with_extension("berc.toml");
    let text = std::fs::read_to_string(&settings).unwrap();
    let state = "\n[states.bare]\ndetached = [\"sensor\"]\n";
    std::fs::write(&settings, text + state).unwrap();
    let found = findings(&main, "I2C-1");
    assert!(!found.is_empty());
    assert!(found.iter().all(|states| states == &["bare"]), "{found:?}");
}
