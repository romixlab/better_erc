//! The workspace: linked projects and one alone, reloads that never show half a change, item references, queries.

use better_erc::checks::Severity;
use better_erc::checks::mated::Meeting;
use better_erc::model::layout::PadId;
use better_erc::model::{BoardId, LabelId, NetId, PartId, PinId, SheetId, Subject};
use better_erc::workspace::query::{FindingRow, NetDetail, PowerGraph, Supply, SwitchOff, arrange};
use better_erc::workspace::{
    Event, Events, FindingFilter, GroupBy, Item, ItemRef, LoadState, OpenSpec, ProjectInfo,
    ProjectName, Scope, Snapshot, Workspace, WorkspaceOptions,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Only a hang takes this long
const HANG: Duration = Duration::from_secs(120);

pub(crate) const HOST: &str = "i2c-1_pull_ups_on_linked_board";

pub(crate) fn sources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources")
}

/// The main schematic of a fixture in a directory of its own
pub(crate) fn fixture(name: &str) -> PathBuf {
    sources().join(name).join(format!("{name}.kicad_sch"))
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// The host with its linked sensor board in a fresh directory: the main schematic and the sensor's
pub(crate) fn linked_copy(test: &str) -> (PathBuf, PathBuf) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("workspace-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&sources().join(HOST), &dir);
    (
        dir.join(format!("{HOST}.kicad_sch")),
        dir.join("boards/sensor.kicad_sch"),
    )
}

fn replace(file: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains(from), "{from} in {}", file.display());
    std::fs::write(file, text.replace(from, to)).unwrap();
}

pub(crate) fn unwatched() -> (Workspace, Events) {
    Workspace::new(WorkspaceOptions {
        watch: false,
        ..WorkspaceOptions::default()
    })
}

pub(crate) fn loaded(workspace: &Workspace, name: &ProjectName) -> Arc<Snapshot> {
    assert!(workspace.wait_idle(HANG), "a load hangs");
    let info = info(workspace, name);
    assert_eq!(info.state, LoadState::Ready, "{:?}", info.error);
    workspace.snapshot(name).unwrap()
}

fn info(workspace: &Workspace, name: &ProjectName) -> ProjectInfo {
    let mut projects = workspace.projects().into_iter();
    projects.find(|p| p.name == *name).unwrap()
}

pub(crate) fn drain(events: &Events) -> Vec<Event> {
    std::iter::from_fn(|| events.try_next()).collect()
}

fn net_names(snapshot: &Snapshot) -> Vec<String> {
    let boards = snapshot.design.boards.iter();
    boards
        .flat_map(|b| b.nets.iter().map(|n| format!("{}{}", b.name, n.name)))
        .collect()
}

/// An Altium pair whose files are in two directories: read once while neither changes
#[test]
fn a_pair_of_picked_files_is_kept() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("workspace-picked");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../erc_import/tests/fixtures");
    let edif = dir.join("edif/netlist_altium_edif.edf");
    let wirelist = dir.join("wirelist/netlist_altium_wirelist.net");
    for file in [&edif, &wirelist] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::copy(from.join(file.file_name().unwrap()), file).unwrap();
    }
    let (workspace, _events) = unwatched();
    let pair = workspace.open(OpenSpec {
        others: vec![wirelist.clone()],
        ..OpenSpec::new(&edif)
    });
    let first = loaded(&workspace, &pair);
    assert_eq!(workspace.imports(), 1);

    assert!(workspace.reload(&pair));
    let again = loaded(&workspace, &pair);
    assert!(again.generation > first.generation);
    assert_eq!(workspace.imports(), 1, "neither file changed");

    let mut text = std::fs::read(&wirelist).unwrap();
    text.push(b'\n');
    std::fs::write(&wirelist, text).unwrap();
    workspace.files_changed(&[wirelist]);
    loaded(&workspace, &pair);
    assert_eq!(workspace.imports(), 2, "the picked file counts where it is");
}

#[test]
fn linked_boards_and_one_alone() {
    let (workspace, events) = unwatched();
    let host = workspace.open(OpenSpec::new(fixture(HOST)));
    let sensor = sources().join(HOST).join("boards/sensor.kicad_sch");
    let sensor = workspace.open(OpenSpec::new(sensor));
    assert_eq!(
        (host.as_str(), sensor.as_str()),
        (HOST, "sensor"),
        "named by their files"
    );
    let system = loaded(&workspace, &host);
    let alone = loaded(&workspace, &sensor);

    assert!(system.is_system());
    assert_eq!((system.own_boards, system.design.boards.len()), (1, 2));
    assert_eq!(system.circuits.len(), 1, "one circuit over both boards");
    assert!(!alone.is_system());
    assert_eq!(alone.design.boards.len(), 1);
    assert_eq!(workspace.imports(), 2, "the sensor board is read once");

    let events = drain(&events);
    let loads = events.iter().filter(|e| matches!(e, Event::Loaded { .. }));
    assert_eq!(loads.count(), 2, "{events:?}");

    // The same file again is the same project, another one of that name is not
    assert_eq!(workspace.open(OpenSpec::new(fixture(HOST))), host);
    let (copy, _) = linked_copy("names");
    let copy = workspace.open(OpenSpec::new(copy));
    assert_eq!(copy.as_str(), format!("{HOST}~2"));
    loaded(&workspace, &copy);

    // Each scope has its boards
    let boards = |scope| {
        let selection = workspace.select(&scope);
        let count = selection.projects.iter().map(|p| p.boards.len());
        count.collect::<Vec<_>>()
    };
    assert_eq!(boards(Scope::Workspace), [2, 1, 2]);
    assert_eq!(boards(Scope::Project(host.clone())), [1]);
    assert_eq!(boards(Scope::System(host.clone())), [2]);
    let far = format!("{HOST}:sensor/U1").parse().unwrap();
    assert_eq!(boards(Scope::Board(far)), [1]);

    assert!(workspace.close(&host));
    assert!(!workspace.close(&host));
    assert!(workspace.snapshot(&host).is_none());
    assert_eq!(system.design.boards.len(), 2, "a held snapshot stays");
}

#[test]
fn a_reload_is_whole_or_not_at_all() {
    let (main, sensor) = linked_copy("reload");
    let (workspace, events) = unwatched();
    let name = workspace.open(OpenSpec::new(&main));
    let first = loaded(&workspace, &name);
    let before = net_names(&first);
    let key = workspace.select(&Scope::Workspace).key();
    drain(&events);

    // The same contents: nothing is loaded
    workspace.files_changed(std::slice::from_ref(&main));
    let same = loaded(&workspace, &name);
    assert!(Arc::ptr_eq(&first, &same));
    assert!(drain(&events).is_empty());
    assert_eq!(workspace.select(&Scope::Workspace).key(), key);

    // A net renamed on both boards comes on both at once
    replace(&main, "\"SCL\"", "\"SCL_NEW\"");
    replace(&sensor, "\"SCL\"", "\"SCL_NEW\"");
    workspace.files_changed(std::slice::from_ref(&sensor));
    let second = loaded(&workspace, &name);
    assert!(second.generation > first.generation);
    let renamed = net_names(&second);
    let new = renamed.iter().filter(|n| n.ends_with("/SCL_NEW"));
    assert_eq!(new.count(), 2, "{renamed:?}");
    assert!(!renamed.iter().any(|n| n.ends_with("/SCL")));
    assert_eq!(net_names(&first), before, "the old one is as it was");
    assert_ne!(workspace.select(&Scope::Workspace).key(), key);

    // A file that does not read: the last good snapshot stays, with the error
    drain(&events);
    let good = std::fs::read(&sensor).unwrap();
    std::fs::write(&sensor, "(kicad_sch").unwrap();
    workspace.files_changed(std::slice::from_ref(&sensor));
    assert!(workspace.wait_idle(HANG));
    let failed = info(&workspace, &name);
    assert_eq!(failed.state, LoadState::Failed);
    assert!(failed.error.is_some());
    assert_eq!(failed.generation, Some(second.generation));
    let kept = workspace.snapshot(&name).unwrap();
    assert!(Arc::ptr_eq(&kept, &second));
    let events = drain(&events);
    assert!(
        matches!(events.last(), Some(Event::Failed { .. })),
        "{events:?}"
    );

    std::fs::write(&sensor, good).unwrap();
    workspace.files_changed(&[sensor]);
    let mended = loaded(&workspace, &name);
    assert_eq!(net_names(&mended), renamed);
}

/// The file of each board, in the design's order
fn board_files(snapshot: &Snapshot) -> Vec<(String, Option<PathBuf>)> {
    let boards = snapshot.design.boards.iter().enumerate();
    boards
        .map(|(at, board)| {
            let file = snapshot.board_source(BoardId::from_index(at));
            (board.name.clone(), file.map(Path::to_path_buf))
        })
        .collect()
}

#[test]
fn a_board_and_its_project_opened_alone_have_one_file() {
    const FIXTURE: &str = "short-5_fixture_short";
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("workspace-board-files");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&sources().join(FIXTURE), &dir);
    let dir = dir.canonicalize().unwrap();
    let main = dir.join(format!("{FIXTURE}.kicad_sch"));
    let project_file = main.with_extension("berc.toml");
    let entries = "[internals.dut]\nproject = \"dut\"\n\n\
                   [internals.probe]\nschematic = \"boards/../boards/probe.kicad_sch\"\n\n";

    // The probe is plugged into the device, which is plugged into the fixture
    let chain = "[parts.J2]\ninternals = \"pc-fan-4pin\"\n\n\
                 [parts.\"dut/J2\"]\ninternals = \"probe:J1\"\n";
    std::fs::write(&project_file, format!("{entries}{chain}")).unwrap();
    let (workspace, _events) = unwatched();
    let host = workspace.open(OpenSpec::new(&main));
    let dut = workspace.open(OpenSpec::new(dir.join("dut/dut.kicad_sch")));
    let system = loaded(&workspace, &host);
    let device = dir.join("dut/dut.kicad_pro");
    let files: Vec<Option<PathBuf>> = board_files(&system).into_iter().map(|(_, f)| f).collect();
    let probe = dir.join("boards/probe.kicad_sch");
    assert_eq!(files, [Some(main), Some(device.clone()), Some(probe)]);
    let alone = loaded(&workspace, &dut);
    let own = BoardId::from_index(0);
    assert_eq!(alone.board_source(own), Some(device.as_path()));
    assert_eq!(alone.board_source(BoardId::from_index(1)), None);

    let twice = "[parts.J1]\ninternals = \"dut@A:J1\"\n\n\
                 [parts.J2]\ninternals = \"dut@B:J1\"\n";
    std::fs::write(&project_file, format!("{entries}{twice}")).unwrap();
    workspace.files_changed(&[project_file]);
    let system = loaded(&workspace, &host);
    let linked = &board_files(&system)[1..];
    let instance = |name: &str| (name.to_owned(), Some(device.clone()));
    assert_eq!(linked, [instance("dut@A"), instance("dut@B")]);
}

#[test]
fn a_changed_project_file_is_read() {
    let (main, _) = linked_copy("project-file");
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(&main));
    assert!(loaded(&workspace, &name).is_system());
    let project_file = main.with_file_name(format!("{HOST}.berc.toml"));
    std::fs::remove_file(&project_file).unwrap();
    workspace.files_changed(&[project_file]);
    assert!(!loaded(&workspace, &name).is_system());
}

#[test]
fn a_watched_file_loads_its_project() {
    let (main, sensor) = linked_copy("watch");
    let (workspace, events) = Workspace::new(WorkspaceOptions {
        debounce: Duration::from_millis(20),
        ..WorkspaceOptions::default()
    });
    let name = workspace.open(OpenSpec::new(main));
    let first = loaded(&workspace, &name);
    replace(&sensor, "\"SCL\"", "\"SCL_NEW\"");
    let new = loop {
        match events.next_within(HANG).expect("the change is seen") {
            Event::Loaded { generation, .. } if generation > first.generation => {
                break workspace.snapshot(&name).unwrap();
            }
            Event::NotWatching { why } => panic!("{why}"),
            _ => {}
        }
    };
    assert!(net_names(&new).iter().any(|n| n == "sensor/SCL_NEW"));
}

/// Every item of a snapshot
fn subjects(snapshot: &Snapshot) -> Vec<Subject> {
    let mut out = Vec::new();
    for (i, b) in snapshot.design.boards.iter().enumerate() {
        let id = BoardId::from_index(i);
        out.push(Subject::Board(id));
        out.extend((0..b.parts.len()).map(|i| Subject::Part(id, PartId::from_index(i))));
        out.extend((0..b.pins.len()).map(|i| Subject::Pin(id, PinId::from_index(i))));
        out.extend((0..b.nets.len()).map(|i| Subject::Net(id, NetId::from_index(i))));
        out.extend((0..b.sheets.len()).map(|i| Subject::Sheet(id, SheetId::from_index(i))));
        out.extend((0..b.labels.len()).map(|i| Subject::Label(id, LabelId::from_index(i))));
        let pads = b.layout.as_ref().map_or(0, |l| l.pads.len());
        out.extend((0..pads).map(|i| Subject::Pad(id, PadId::from_index(i))));
    }
    out
}

#[test]
fn every_item_comes_back_from_its_text() {
    let (workspace, _events) = unwatched();
    let names = [HOST, "test-8_pogo_needles"].map(|n| workspace.open(OpenSpec::new(fixture(n))));
    let mut kinds = [0; 7];
    for name in names {
        let snapshot = loaded(&workspace, &name);
        for subject in subjects(&snapshot) {
            let item = snapshot.item(subject).unwrap();
            let kind = match item.item {
                Item::Board => 0,
                Item::Part(_) => 1,
                Item::Pin { .. } => 2,
                Item::Net(_) => 3,
                Item::Sheet(_) => 4,
                Item::Label { .. } => 5,
                Item::Pad { .. } => 6,
                Item::Drawn { .. } => unreachable!("no subject is a drawn thing"),
            };
            kinds[kind] += 1;
            let text = item.to_string();
            let read: ItemRef = text.parse().unwrap();
            assert_eq!(read, item, "{text}");
            let (found_in, found) = workspace.resolve(&read).unwrap();
            assert!(Arc::ptr_eq(&found_in, &snapshot));
            assert_eq!(found, subject, "{text}");
        }
    }
    assert!(
        kinds.iter().all(|n| *n > 0),
        "a kind is untested: {kinds:?}"
    );
    let gone: ItemRef = format!("{HOST}:sensor/U99").parse().unwrap();
    assert!(workspace.resolve(&gone).is_none());
}

#[test]
fn queries_over_linked_boards() {
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(fixture(HOST)));
    loaded(&workspace, &name);
    let system = workspace.select(&Scope::System(name.clone()));

    // A joined net is one row, found by either member
    let nets = system.nets();
    let rail = nets.iter().find(|n| n.net.name == "+3V3 = sensor/+3V3");
    let rail = rail.unwrap();
    assert_eq!(rail.members.len(), 2);
    assert_eq!(rail.supply, Some(Supply::On));
    let far: ItemRef = format!("{HOST}:sensor/net:+3V3").parse().unwrap();
    assert!(rail.members.contains(&far));
    let NetDetail { row, pins } = system.net(&far).unwrap();
    assert_eq!(row, *rail);
    assert_eq!(pins.len(), rail.pins);
    assert!(pins.iter().any(|p| p.pin.name == "sensor/U1.8"), "{pins:?}");

    // The project's own parts, and the system's
    let own = workspace.select(&Scope::Project(name.clone())).parts();
    let all = system.parts();
    assert!(own.len() < all.len());
    assert!(own.iter().all(|p| !p.part.name.starts_with("sensor/")));
    let expander: ItemRef = format!("{HOST}:sensor/U1").parse().unwrap();
    let detail = system.part(&expander).unwrap();
    assert!(all.contains(&detail.row));
    assert!(detail.row.findings.is_some());
    assert_eq!(detail.row.rails.len(), 1);
    assert!(
        workspace
            .select(&Scope::Project(name.clone()))
            .part(&expander)
            .is_none()
    );

    // One link by pin number, without a clash
    let [link] = system.links().try_into().unwrap();
    assert_eq!(
        (link.host.board.as_str(), link.far.board.as_str()),
        (HOST, "sensor")
    );
    let [plugged] = link.orientations.try_into().unwrap();
    assert!(
        plugged
            .rows
            .iter()
            .all(|r| r.host.number == r.far.number && r.meeting == Meeting::Fits)
    );
    assert!(plugged.unpaired.is_empty());

    // Findings: by check, and those about one part
    let by_check = system.findings(&FindingFilter::default(), GroupBy::Check);
    assert!(by_check.iter().all(|g| !g.findings.is_empty()));
    let about = FindingFilter {
        item: Some(expander.clone()),
        ..FindingFilter::default()
    };
    let about = system.findings(&about, GroupBy::Severity);
    let all: usize = by_check.iter().map(|g| g.findings.len()).sum();
    let some: usize = about.iter().map(|g| g.findings.len()).sum();
    assert!(0 < some && some < all, "{some} of {all}");
    assert!(system.not_checked().is_empty());
}

/// How the pins of `host` meet those of the other board: the pin's number with how it goes, but those that fit
fn wrong(design: &str, host: &str) -> Vec<(String, Meeting)> {
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(fixture(design)));
    loaded(&workspace, &name);
    let links = workspace.select(&Scope::System(name)).links();
    let link = links.iter().find(|l| l.host.part.name == host).unwrap();
    let rows = link.orientations[0].rows.iter();
    rows.filter(|r| r.meeting != Meeting::Fits)
        .map(|r| (r.host.number.clone(), r.meeting))
        .collect()
}

#[test]
fn the_rows_of_a_link_say_what_its_checks_do() {
    let (supply, signals) = (Meeting::Supply, Meeting::Signals);
    let of = |rows: &[(&str, Meeting)]| -> Vec<(String, Meeting)> {
        rows.iter().map(|(n, m)| ((*n).to_owned(), *m)).collect()
    };
    let mezzanine = [
        ("1", supply),
        ("2", supply),
        ("3", signals),
        ("4", signals),
        ("5", signals),
        ("6", signals),
        ("7", supply),
        ("8", supply),
    ];
    assert_eq!(wrong("conn-13_mirrored_mezzanine", "J1"), of(&mezzanine));
    let swapped = [
        ("3", signals),
        ("4", signals),
        ("5", signals),
        ("6", signals),
    ];
    assert_eq!(wrong("conn-21_swapped_signals", "J1"), of(&swapped));
    // A detect pin on ground
    let panel = wrong("conn-21_swapped_signals", "J2");
    assert!(panel.is_empty(), "{panel:?}");
}

/// The boards and what they are together show also when the checks could not run
#[test]
fn a_run_that_does_not_start_leaves_the_circuits() {
    let (workspace, _events) = unwatched();
    let mut spec = OpenSpec::new(fixture(HOST));
    spec.check.run.variant = Some("none".to_owned());
    let name = workspace.open(spec);
    let snapshot = loaded(&workspace, &name);
    let error = snapshot.run.as_ref().unwrap_err();
    assert!(error.to_string().contains("none"), "{error}");
    assert_eq!(snapshot.design.boards.len(), 2);
    let [circuit] = snapshot.circuits.as_slice() else {
        panic!("{} circuits", snapshot.circuits.len());
    };
    assert_eq!(circuit.variant, None);
    assert!(!circuit.states().is_empty());
}

/// The rows of a list as the reports show them: each once, a consequence under its cause or, without it, alone
#[test]
fn findings_are_arranged_by_cause_and_message() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("arranged");
    std::fs::create_dir_all(&dir).unwrap();
    let source = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../test_schematics/sources/rail-9_no_headroom.kicad_sch"
    );
    // A 3.3 V regulator on a rail named for 3.6 V, fed from 3.5 V: RAIL-3 and, for that reason, RAIL-9
    let text = std::fs::read_to_string(source).unwrap();
    let path = dir.join("arranged.kicad_sch");
    std::fs::write(&path, text.replace("+3V3_B", "+3V6_B")).unwrap();
    let (workspace, events) = unwatched();
    let name = workspace.open(OpenSpec::new(path));
    loaded(&workspace, &name);
    drain(&events);
    let on = workspace.select(&Scope::Project(name));
    let groups = on.findings(&FindingFilter::default(), GroupBy::Severity);
    let rows: Vec<&FindingRow> = groups.iter().flat_map(|g| &g.findings).collect();

    let blocks = arrange(&rows);
    let members = blocks.iter().flat_map(|b| &b.members);
    let mut places: Vec<usize> = members
        .flat_map(|m| std::iter::once(m.row).chain(m.consequences.iter().copied()))
        .collect();
    places.sort_unstable();
    assert_eq!(places, (0..rows.len()).collect::<Vec<_>>());
    assert!(blocks.iter().any(|b| b.members.len() > 1));

    let is_folded = |r: &&FindingRow| r.check == "RAIL-9" && r.cause.is_some();
    let folded = rows.iter().position(is_folded).unwrap();
    let mut members = blocks.iter().flat_map(|b| &b.members);
    let cause = members
        .find(|m| m.consequences.contains(&folded))
        .expect("RAIL-9 is under its cause");
    let cause = rows[cause.row];
    assert_eq!(cause.check, "RAIL-3");
    assert_eq!(cause.severity, Severity::Error);
    assert_eq!(cause.own_severity, Some(Severity::Warning));

    let alone = arrange(&[rows[folded]]);
    assert_eq!(alone[0].members[0].row, 0);
    assert_eq!(alone[0].message, rows[folded].message);
}

pub(crate) fn rail<'g>(
    graph: &'g PowerGraph,
    name: &str,
) -> &'g better_erc::workspace::query::RailRow {
    graph.rails.iter().find(|r| r.net.name == name).unwrap()
}

/// The rails of a test schematic with everything on
fn rails_of(schematic: &str) -> PowerGraph {
    let (workspace, _events) = unwatched();
    let path = sources().join(format!("{schematic}.kicad_sch"));
    let name = workspace.open(OpenSpec::new(path));
    loaded(&workspace, &name);
    let [graph] = workspace
        .select(&Scope::Workspace)
        .power()
        .try_into()
        .unwrap();
    graph
}

#[test]
fn a_rail_says_why_it_is_not_on() {
    let graph = rails_of("rail-5_unsourced_rail");
    let row = rail(&graph, "+3V3_SW");
    let Supply::Unknown { reason, causes } = &row.supply else {
        panic!("{:?}", row.supply);
    };
    assert_eq!(
        reason,
        "what switches Q1 is not known: nothing sets Q1.1 (G)"
    );
    assert_eq!(causes[0].name, "Q1");
    let same = SwitchOff::Impossible {
        reason: reason.clone(),
    };
    assert_eq!(row.switch_off, same);

    let graph = rails_of("rail-15_enable_levels");
    let row = rail(&graph, "/OUT9");
    let Supply::Off { reason, causes, .. } = &row.supply else {
        panic!("{:?}", row.supply);
    };
    assert_eq!(reason, "U9 is held off: U9.3 (EN) is tied to ground");
    assert_eq!(causes[0].name, "U9.3");

    // Enables that wait for each other
    let graph = rails_of("seq-2_enable_loops");
    let row = rail(&graph, "+1V8");
    let Supply::Off { reason, .. } = &row.supply else {
        panic!("{:?}", row.supply);
    };
    assert!(reason.ends_with("which is off"), "{reason}");
}

#[test]
fn a_mate_has_a_table_for_each_way_to_plug() {
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(fixture("conn-13_usb_c_flipped")));
    loaded(&workspace, &name);
    let [link] = workspace
        .select(&Scope::Workspace)
        .links()
        .try_into()
        .unwrap();
    assert_eq!(link.map, "usb-c");
    let names: Vec<_> = link
        .orientations
        .iter()
        .map(|o| o.name.as_deref())
        .collect();
    assert_eq!(names, [Some("plug upright"), Some("plug flipped")]);
    let upright = &link.orientations[0].rows[0];
    let flipped = &link.orientations[1].rows[0];
    assert_eq!(
        (upright.host.number.as_str(), upright.far.number.as_str()),
        ("A1", "A1")
    );
    assert_eq!(
        (flipped.host.number.as_str(), flipped.far.number.as_str()),
        ("A1", "B1")
    );
}

#[test]
fn an_i2c_bus_with_its_parts() {
    let (workspace, _events) = unwatched();
    let path = sources().join("i2c-17_address_straps.kicad_sch");
    let name = workspace.open(OpenSpec::new(path));
    loaded(&workspace, &name);
    let buses = workspace.select(&Scope::Workspace).i2c();
    assert!(!buses.is_empty());
    let pull_up = buses.iter().find_map(|b| b.pull_up.as_ref()).unwrap();
    assert!(pull_up.scl_value.is_some() && pull_up.supply.is_some());
    let devices = buses.iter().flat_map(|b| &b.nodes);
    assert!(devices.filter_map(|n| n.device.as_ref()).count() > 0);
}

/// The entries name items of the snapshot, and an input goes to its own calculation
#[test]
fn calculations_name_items_and_take_inputs() {
    use better_erc::calc::{Given, Value};
    use std::collections::BTreeMap;

    let (workspace, _events) = unwatched();
    let path = sources().join("pas-23_high_voltage_divider.kicad_sch");
    let name = workspace.open(OpenSpec::new(path));
    let snapshot = loaded(&workspace, &name);
    let selection = workspace.select(&Scope::Project(name));
    let dividers = |given: &BTreeMap<String, Given>| {
        let sections = selection.calculate(given);
        let divider = sections.into_iter().find(|s| s.name == "divider");
        divider.expect("dividers are a calculation")
    };
    let found = dividers(&BTreeMap::new());
    assert!(!found.entries.is_empty());
    assert_eq!(found.entries[0].on, None, "one board needs no name");
    for item in found.entries.iter().flat_map(|e| &e.entry.subjects) {
        assert!(!item.members.is_empty(), "{:?}", item.named);
        for member in &item.members {
            assert!(snapshot.resolve(member).is_some(), "{member}");
        }
    }

    let given = |key: &str, value: &str| {
        let inputs = Given::from([(key.to_owned(), value.to_owned())]);
        BTreeMap::from([("divider".to_owned(), inputs)])
    };
    let at_top = dividers(&given("top", "100"));
    let mut tops = at_top.entries[0].entry.figures.iter();
    let top = tops.find(|f| f.name == "Top voltage").unwrap();
    assert!(
        matches!(top.value, Value::Number { nominal: 100.0, .. }),
        "{top:?}"
    );
    let wrong = dividers(&given("top", "high"));
    assert!(wrong.entries.is_empty());
    assert!(wrong.error.is_some());
}

#[test]
fn calculations_read_the_projects_part_files() {
    let (main, _) = linked_copy("part-files");
    let parts = main.parent().unwrap().join("parts");
    std::fs::create_dir_all(&parts).unwrap();
    let data = "[docs]\nTEST = \"Made up for this test\"\n\n[[part]]\nname = \"BENCH\"\nmatch = [\"BENCH\"]\n\n\
                [part.bias]\nleft = [[0, 1.0], [10, 0.5]]\ndoc = \"TEST p. 1\"\n";
    std::fs::write(parts.join("bench.toml"), data).unwrap();
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(&main));
    let snapshot = loaded(&workspace, &name);
    let cx = snapshot.circuits[0].calc(None);
    let texts: Vec<&String> = cx.part_files.values().collect();
    assert_eq!(texts, [data]);
}

#[test]
fn a_stated_pin_function_shows_on_the_part() {
    let (main, _) = linked_copy("pin-functions");
    let settings = main.with_extension("berc.toml");
    let text = std::fs::read_to_string(&settings).unwrap();
    let stated = "\n[functions.\"PCA9536*\"]\n1 = \"interrupt\"\n";
    std::fs::write(&settings, text + stated).unwrap();
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(&main));
    loaded(&workspace, &name);
    let system = workspace.select(&Scope::System(name));
    let expander: ItemRef = format!("{HOST}:sensor/U1").parse().unwrap();
    let pins = system.part(&expander).unwrap().pins;
    let shown: Vec<_> = pins.iter().filter_map(|p| p.stated.as_ref()).collect();
    let [function] = shown.try_into().unwrap();
    assert_eq!(function.value.words(), "interrupt, active low");
    let key = "functions.\"PCA9536*\".1";
    assert!(
        function.source.args().contains(&key),
        "{:?}",
        function.source
    );
}
