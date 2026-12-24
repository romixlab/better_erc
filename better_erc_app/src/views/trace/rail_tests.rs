//! Traces from rails of the test schematics.

use super::super::follow::trace;
use super::super::query::{TraceQuery, Traced};
use super::*;
use better_erc::workspace::query::Supply;
use better_erc::workspace::states::SwitchKey;
use better_erc::workspace::{OpenSpec, Scope, Workspace, WorkspaceOptions};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Four sources, two converters, a load switch and a driven transistor
const POWER: &str = "bkf-4_live_output";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
/// Rails made from rails
const MANY: &str = "test-4_forty_rails";

fn schematic(design: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../test_schematics/sources")
        .join(design)
        .with_extension("kicad_sch")
}

fn on(path: &Path, absent: Option<&str>) -> Selection {
    let (workspace, _events) = Workspace::new(WorkspaceOptions {
        watch: false,
        ..WorkspaceOptions::default()
    });
    let project = workspace.open(OpenSpec::new(path));
    assert!(workspace.wait_idle(Duration::from_secs(60)), "a load hangs");
    if let Some(source) = absent {
        let source = SwitchKey::source(source);
        workspace.toggle_switch(&project, &source).unwrap();
        assert!(workspace.wait_idle(Duration::from_secs(60)), "a load hangs");
    }
    workspace.select(&Scope::Workspace)
}

fn ask(on: &Selection, start: &str, parts_max: usize, further: &[&str]) -> Traced {
    let query = TraceQuery {
        start: Some(start.parse().unwrap()),
        parts_max,
        further: further.iter().map(|f| f.parse().unwrap()).collect(),
    };
    trace(&query, on)
}

/// The trace from a net of the design's own board
fn rail(on: &Selection, net: &str, parts_max: usize, further: &[&str]) -> RailTrace {
    let own = board_of(&on.parts()[0].part.item).project;
    let full = |net: &str| format!("{own}:{own}/net:{net}");
    let further: Vec<String> = further.iter().map(|f| full(f)).collect();
    let further: Vec<&str> = further.iter().map(String::as_str).collect();
    match ask(on, &full(net), parts_max, &further) {
        Traced::Rail(trace) => *trace,
        other => panic!("{net}: {other:?}"),
    }
}

fn rails(trace: &RailTrace) -> Vec<&str> {
    let rails = trace.map().rails.iter();
    rails.map(|r| r.row.net.name.as_str()).collect()
}

fn sources(trace: &RailTrace) -> Vec<&str> {
    let sources = trace.map().sources.iter();
    sources.map(|s| s.part.name.as_str()).collect()
}

/// The names in the box of a kind on a board
fn loads(trace: &RailTrace, place: usize, is_kind: impl Fn(Kind) -> bool) -> Vec<&str> {
    let mut groups = trace.groups.iter();
    let group = groups.find(|g| g.at.1 == place && is_kind(g.kind));
    let loads = group.iter().flat_map(|g| &g.loads);
    loads.map(|l| l.part.name.as_str()).collect()
}

#[test]
fn a_rail_is_followed_back_to_every_source() {
    let on = on(&schematic(POWER), None);
    let trace = rail(&on, "+5V", 9, &[]);
    assert_eq!(rails(&trace), ["+5V", "+5V_AUX", "+12V"]);
    assert_eq!(sources(&trace), ["J1", "J2"]);
    let converters = trace.map().parts.iter().filter(|p| p.is_converter);
    let converters: Vec<_> = converters.map(|p| p.part.name.as_str()).collect();
    assert_eq!(converters, ["U1"]);
    // Its inductor is a part of the converter
    assert_eq!(trace.loads(), 0, "{:?}", trace.groups);
    assert!(trace.stops.is_empty());
}

#[test]
fn a_rail_is_followed_on_to_the_rails_made_from_it() {
    let on = on(&schematic(MANY), None);
    let trace = rail(&on, "+12V", 9, &[]);
    let made = [
        "+8V_AUX", "+8V_CORE", "+8V_IO", "+8V_MEM", "+8V_PLL", "+8V_RF", "+8V_SENS",
    ];
    assert_eq!(rails(&trace)[..7], made);
    // The other rails of its source are not on the way
    assert_eq!(rails(&trace)[7..], ["+12V", "+20V"]);
    assert_eq!(trace.loads(), 7);
}

#[test]
fn a_limit_stops_it_and_further_goes_on() {
    let on = on(&schematic(MANY), None);
    let trace = rail(&on, "+8V_CORE", 1, &[]);
    assert_eq!(rails(&trace), ["+8V_CORE", "+12V"]);
    let stop = |s: &Stop| (trace.map().place(s.at).net.name.clone(), s.way, s.left);
    let stops: Vec<_> = trace.stops.iter().map(stop).collect();
    assert_eq!(stops, [("+12V".to_owned(), Way::Back, 1)]);

    let trace = rail(&on, "+8V_CORE", 1, &["+12V"]);
    assert_eq!(rails(&trace), ["+8V_CORE", "+12V", "+20V"]);
    assert_eq!(sources(&trace), ["J1"]);
    assert!(trace.stops.is_empty());
}

#[test]
fn a_rail_off_in_the_state_says_so() {
    let on = on(&schematic(POWER), Some("J3"));
    let trace = rail(&on, "+3V3_SW", 9, &[]);
    let supplies = trace.map().rails.iter();
    let off = supplies.filter(|r| matches!(r.row.supply, Supply::Off { .. }));
    let off: Vec<_> = off.map(|r| r.row.net.name.as_str()).collect();
    assert_eq!(off, ["+3V3_IN"]);
}

#[test]
fn loads_are_sorted_by_kind_on_each_linked_board() {
    let on = on(&schematic(LINKED), None);
    let trace = rail(&on, "+3V3", 9, &[]);
    assert_eq!(trace.map().boards.len(), 2);
    assert_eq!(trace.members().len(), 2);
    assert_eq!(rails(&trace).len(), 2, "{:?}", rails(&trace));
    for (place, pull_ups) in [(0, &["R1"][..]), (1, &["R1", "R2", "R3"])] {
        assert_eq!(loads(&trace, place, |k| k == Kind::Ics), ["U1"]);
        assert_eq!(loads(&trace, place, |k| k == Kind::PullUps), pull_ups);
    }
    let is_capacitors = |k| matches!(k, Kind::Capacitors { .. });
    assert_eq!(loads(&trace, 0, is_capacitors), ["C2", "C3", "C4"]);
    let capacitors = trace.groups.iter().find(|g| is_capacitors(g.kind));
    let Kind::Capacitors { farads, unknown } = capacitors.unwrap().kind else {
        unreachable!()
    };
    assert!((farads - 10.2e-6).abs() < 1e-12, "{farads}");
    assert_eq!(unknown, 0);
    assert_eq!(trace.loads(), 6, "capacitors are no loads");
}

#[test]
fn a_ground_is_refused() {
    let on = on(&schematic(POWER), None);
    let traced = ask(&on, &format!("{POWER}:{POWER}/net:GND"), 9, &[]);
    assert_eq!(traced, Traced::Ground("GND".to_owned()));
}
