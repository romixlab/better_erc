//! Which nets of a sheet have power in a state, and which way charge goes through their wires (VIEW-66).
//!
//! The fixture has a port with a regulator behind it, a second supply, a rail that nothing is known to bring up, and a
//! sheet that both rails go on to.

use crate::workspace::{HOST, fixture, loaded, unwatched};
use better_erc::workspace::query::{PoweredWires, SheetPower};
use better_erc::workspace::states::SwitchKey;
use better_erc::workspace::{Item, ItemRef, OpenSpec, ProjectName, Scope, Selection, Workspace};
use erc_model::Pt;
use erc_model::geometry::Segment;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A point in hundredths of a millimetre
type At = (i64, i64);

/// A way from one point to the next
type Way = (At, At);

const ROOT: &str = "charge";
const LOADS: &str = "Loads";

fn charge() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/charge/charge.kicad_sch")
}

fn open(path: &Path) -> (Workspace, ProjectName) {
    let (workspace, _events) = unwatched();
    let name = workspace.open(OpenSpec::new(path));
    loaded(&workspace, &name);
    (workspace, name)
}

fn everything(workspace: &Workspace) -> Selection {
    workspace.select(&Scope::Workspace)
}

/// The fixture with these switches changed
fn without(switches: &[&str]) -> Selection {
    let (workspace, name) = open(&charge());
    for switch in switches {
        let key: SwitchKey = switch.parse().unwrap();
        workspace.toggle_switch(&name, &key).unwrap();
    }
    everything(&workspace)
}

/// A sheet by its name, the root by its board's
fn sheet(on: &Selection, name: &str) -> ItemRef {
    let trees = on.sheets();
    let mut rows = trees.iter().flat_map(|t| &t.sheets);
    let row = rows.find(|r| r.sheet.name == name);
    row.unwrap_or_else(|| panic!("no sheet {name}"))
        .sheet
        .item
        .clone()
}

fn power(on: &Selection, name: &str) -> SheetPower {
    on.sheet_power(&sheet(on, name)).unwrap()
}

/// The last part of the name of the net
fn net_of(wires: &PoweredWires) -> &str {
    let Item::Net(net) = &wires.net[0].item else {
        panic!("{:?} is no net", wires.net);
    };
    net.name.rsplit('/').next().unwrap()
}

/// The nets that are on, and those berc cannot tell about
fn nets(power: &SheetPower) -> [BTreeSet<&str>; 2] {
    [true, false].map(|is_on| {
        let wires = power.wires.iter().filter(|w| w.is_on == is_on);
        wires.map(net_of).collect()
    })
}

fn at(p: Pt) -> At {
    (p.x / 10_000, p.y / 10_000)
}

/// The ways that charge goes on a net
fn ways(power: &SheetPower, net: &str) -> BTreeSet<Way> {
    let wires = power.wires.iter().filter(|w| net_of(w) == net);
    let runs = wires.flat_map(|w| &w.runs);
    runs.map(|r| (at(r.line.a), at(r.line.b))).collect()
}

/// The ways along a line through these points
fn along(points: &[At]) -> impl Iterator<Item = Way> + '_ {
    points.windows(2).map(|p| (p[0], p[1]))
}

/// From D2, which takes +5V on to +VSYS, by the power symbol at it
const INTO_D2: Way = ((4572, 8890), (4826, 8890));

#[test]
fn the_nets_that_are_on_in_doubt_and_off_differ() {
    let root = power(&without(&[]), ROOT);
    let [is_on, in_doubt] = nets(&root);
    assert_eq!(is_on, BTreeSet::from(["+3V3", "+5V", "+5V_AUX", "+VSYS"]));
    let doubt = BTreeSet::from(["+1V8"]);
    assert_eq!(in_doubt, doubt, "nothing is known to bring it up");

    let on = without(&["source:J1"]);
    let root = power(&on, ROOT);
    let [is_on, in_doubt] = nets(&root);
    assert_eq!(is_on, BTreeSet::from(["+5V_AUX", "+VSYS"]));
    assert_eq!(in_doubt, BTreeSet::from(["+1V8"]));
    assert_eq!(power(&on, LOADS), SheetPower::default());
}

#[test]
fn charge_goes_from_the_port_to_what_takes_it() {
    let root = power(&without(&[]), ROOT);
    // Out of the port and into the regulator. The branch to its enable takes no power.
    let mut expected: BTreeSet<Way> = along(&[
        (3302, 4826),
        (3556, 4826),
        (4572, 4826),
        (5588, 4826),
        (6096, 4826),
        (6350, 4826),
    ])
    .collect();
    // Up to the power symbol: the rail has loads elsewhere
    expected.extend(along(&[(4572, 4826), (4572, 4318)]));
    expected.insert(INTO_D2);
    assert_eq!(ways(&root, "+5V"), expected);

    // Out of the regulator to the load beside it and to the other sheet, not to the pull-up
    let mut expected: BTreeSet<Way> = along(&[
        (7874, 4826),
        (8128, 4826),
        (9144, 4826),
        (9906, 4826),
        (11176, 4826),
        (11430, 4826),
    ])
    .collect();
    expected.extend(along(&[(9906, 4826), (9906, 6604), (12700, 6604)]));
    assert_eq!(ways(&root, "+3V3"), expected);
}

#[test]
fn on_another_sheet_charge_comes_from_the_label_and_the_power_symbol() {
    let loads = power(&without(&[]), LOADS);
    let expected: BTreeSet<Way> = along(&[(2540, 4826), (5080, 4826), (5334, 4826)]).collect();
    assert_eq!(ways(&loads, "+3V3"), expected);
    let wires = loads.wires.iter().find(|w| net_of(w) == "+3V3").unwrap();
    let before: Vec<i64> = wires.runs.iter().map(|r| r.before).collect();
    let far = before.iter().max();
    assert_eq!(
        far,
        Some(&25_400_000),
        "the pin's own line is behind 25.4 mm"
    );
}

#[test]
fn a_loop_glows_and_does_not_move() {
    let loads = power(&without(&[]), LOADS);
    let mut expected: BTreeSet<Way> = along(&[(2540, 10160), (3556, 10160)]).collect();
    expected.extend(along(&[(5080, 10160), (6096, 10160), (6350, 10160)]));
    assert_eq!(ways(&loads, "+5V"), expected);
    let wires = loads.wires.iter().find(|w| net_of(w) == "+5V").unwrap();
    let is_top = |l: &&Segment| at(l.a).1 == 9398 && at(l.b).1 == 9398;
    assert_eq!(wires.lines.iter().filter(is_top).count(), 1);
}

#[test]
fn between_two_sources_nothing_moves_until_one_is_gone() {
    let behind: BTreeSet<Way> =
        along(&[(6604, 10160), (7112, 10160), (7620, 10160), (7874, 10160)]).collect();
    let both = power(&without(&[]), ROOT);
    assert_eq!(ways(&both, "+VSYS"), behind);

    let one = power(&without(&["source:J2"]), ROOT);
    let from_d2 = [(5080, 8890), (5334, 8890), (6604, 8890), (6604, 10160)];
    let expected: BTreeSet<Way> = along(&from_d2).chain(behind).collect();
    assert_eq!(ways(&one, "+VSYS"), expected);
    assert!(!nets(&one)[0].contains("+5V_AUX"));
}

#[test]
fn a_net_in_doubt_does_not_move_and_no_ground_glows() {
    for name in [ROOT, LOADS] {
        let power = power(&without(&[]), name);
        for wires in &power.wires {
            assert!(wires.is_on || wires.runs.is_empty(), "{:?}", wires.net);
            assert_ne!(net_of(wires), "GND");
        }
    }
}

#[test]
fn over_a_connector_charge_goes_from_the_host_to_the_linked_board() {
    let (workspace, _name) = open(&fixture(HOST));
    let on = everything(&workspace);
    let host = ways(&power(&on, HOST), "+3V3");
    let into_j1 = |(from, _): &Way| *from == (2032, 15492);
    assert!(host.iter().any(into_j1), "{host:?}");
    let sensor = ways(&power(&on, "sensor"), "+3V3");
    let out_of_j1 = |(_, to): &Way| *to == (2032, 2492);
    assert!(sensor.iter().any(out_of_j1), "{sensor:?}");
}

#[test]
fn only_a_sheet_with_a_drawing_has_an_answer() {
    let on = without(&[]);
    let mut item = sheet(&on, ROOT);
    item.item = Item::Board;
    assert_eq!(on.sheet_power(&item), None);
}
