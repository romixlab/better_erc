use super::*;
use crate::internals::PartSettings;
use crate::meta::Check;
use crate::testing::{design, report_with, with_project};

const CASE: &str = "rail-18_module_schematic";

/// The case's design and config, J5 naming `internals` from the project file when given
fn case(internals: &[(&str, &str)]) -> (Design, Config) {
    let mut config = with_project(CASE).config;
    for (part, text) in internals {
        config.parts.insert(
            (*part).to_owned(),
            PartSettings {
                internals: Some((*text).to_owned()),
                ..PartSettings::default()
            },
        );
    }
    (design(CASE), config)
}

#[test]
fn a_header_part_links_its_board() {
    let (design, config) = case(&[]);
    let (linked, notes) = apply(&design, &config);
    assert!(notes.is_empty(), "{notes:?}");
    let names: Vec<&str> = linked.boards.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, [CASE, "sensor-board"]);
    let module = &linked.boards[1];
    assert_eq!(module.sheets[0].file, "modules/sensor-board.kicad_sch");
    let drawn = module
        .geometry
        .as_ref()
        .expect("a sheet file has a drawing");
    assert_eq!(drawn.sheets[0].file, module.sheets[0].file);
    let [link] = &linked.links[..] else {
        panic!("one link: {:?}", linked.links)
    };
    assert_eq!(linked.boards[0].part(link.a.1).designator, "J5");
    assert_eq!(
        (link.b.0, module.part(link.b.1).designator.as_str()),
        (BoardId(1), "J1")
    );
    assert_eq!(link.map, LinkMap::ByNumber);
    assert_eq!(link.pairs(&linked).len(), 4);
}

#[test]
fn instances_are_boards_of_their_own() {
    let (design, config) = case(&[("J5", "sensor-board@A:J1"), ("U4", "sensor-board@B:J1")]);
    let (linked, notes) = apply(&design, &config);
    assert!(notes.is_empty(), "{notes:?}");
    let names: Vec<&str> = linked.boards.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, [CASE, "sensor-board@A", "sensor-board@B"]);
    assert_eq!(linked.links.len(), 2);
}

#[test]
fn what_cannot_be_linked_is_noted() {
    let (design, config) = case(&[("J5", "sensor-board"), ("U4", "sensor-board:J7")]);
    let (linked, notes) = apply(&design, &config);
    assert!(linked.links.is_empty());
    assert_eq!(
        notes,
        [
            "project file parts.J5.internals: \"sensor-board\" names no header part of sensor-board: write sensor-board:REF, not linked",
            "project file parts.U4.internals: modules/sensor-board.kicad_sch has no part J7, not linked",
        ]
    );
    let (design, config) = case(&[("U4", "sensor-board:J1")]);
    let (linked, notes) = apply(&design, &config);
    assert_eq!(linked.links.len(), 1);
    assert_eq!(
        notes,
        [
            "project file parts.U4.internals: J5 is also sensor-board:J1; name the instances (sensor-board@A:J1, sensor-board@B:J1), not linked"
        ]
    );
    let (design, mut config) = case(&[]);
    config
        .linked
        .get_mut("sensor-board")
        .expect("in the case")
        .board = None;
    let (_, notes) = apply(&design, &config);
    assert_eq!(
        notes,
        ["J5 field Internals: the board of sensor-board was not read, not linked"]
    );
}

#[test]
fn no_link_leaves_the_design_alone() {
    let design = design("drv-14_fan_header");
    let (d, notes) = apply(&design, &Config::default());
    assert!(matches!(d, Cow::Borrowed(_)));
    assert!(notes.is_empty());
}

#[test]
fn nets_join_through_the_header_only() {
    let case = "i2c-1_pull_ups_on_linked_board";
    let (design, opts) = (design(case), with_project(case));
    let (linked, notes) = apply(&design, &opts.config);
    assert!(notes.is_empty(), "{notes:?}");
    let system = erc_model::system::flatten(&linked);
    let names: Vec<&str> = system.design.boards[0]
        .nets
        .iter()
        .map(|n| n.name.as_str())
        .collect();
    for joined in [
        "/SDA = sensor/SDA",
        "/SCL = sensor/SCL",
        "+3V3 = sensor/+3V3",
    ] {
        assert!(names.contains(&joined), "{joined} in {names:?}");
    }
    // Both boards name a net INT; the header carries neither
    assert!(
        names.contains(&"/INT") && names.contains(&"sensor/INT"),
        "{names:?}"
    );
}

#[test]
fn a_finding_only_the_flipped_plug_has_names_the_orientation() {
    // The adapter wires only the plug's A row; the host has GND on B4, which meets the plug's VBUS when flipped
    let case = "conn-13_usb_c_flipped";
    let short_1 = *crate::meta::registered()
        .iter()
        .find(|c| c.meta().id == "SHORT-1")
        .expect("SHORT-1 is registered");
    let report = crate::testing::report_with(short_1, case, &with_project(case));
    let messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
    assert!(!messages.is_empty(), "the flipped plug shorts VBUS to GND");
    assert!(
        messages.iter().all(|m| m.ends_with("(J1: plug flipped)")),
        "{messages:?}"
    );
}

fn registered(id: &str) -> &'static dyn Check {
    *crate::meta::registered()
        .iter()
        .find(|c| c.meta().id == id)
        .expect("the check is registered")
}

/// The locations of the findings of `check` on the case reported under `board` (the host's name for one whose
/// subjects span boards): what is there, its file and whether it has a position
fn locations_on(check: &str, case: &str, board: &str) -> Vec<Vec<(String, String, bool)>> {
    let report = report_with(registered(check), case, &with_project(case));
    report
        .findings
        .iter()
        .filter(|f| f.board == board)
        .map(|f| {
            f.locations
                .iter()
                .map(|l| (l.what.clone(), l.file.clone(), l.at.is_some()))
                .collect()
        })
        .collect()
}

#[test]
fn a_finding_on_a_linked_board_shows_on_the_host_connector() {
    let case = "short-5_fixture_short";
    // The shorted net is the host's GND too, so the finding is the host's
    let [found] = &locations_on("SHORT-5", case, case)[..] else {
        panic!("one SHORT-5")
    };
    let host = format!("{case}.kicad_sch");
    assert!(
        found.contains(&("linked board dut through J1".to_owned(), host, true)),
        "{found:?}"
    );
    assert!(
        found.iter().all(|(what, _, _)| !what.contains("probe")),
        "the finding names nothing of the probe: {found:?}"
    );
}

#[test]
fn a_finding_on_a_board_on_needles_shows_on_a_needle() {
    let case = "test-8_pogo_needles";
    let found = locations_on("BOM-14", case, "dut");
    let host: Vec<Vec<&str>> = found
        .iter()
        .map(|f| {
            f.iter()
                .filter(|(_, file, _)| *file == format!("{case}.kicad_sch"))
                .map(|(what, _, _)| what.as_str())
                .collect()
        })
        .collect();
    assert_eq!(host, [["linked board dut through TP1"]]);
}

/// A board linked through J1 and J2: a finding on J2 shows on J2, not on the first connector of the board
#[test]
fn a_subject_that_links_the_board_gets_the_marker() {
    let case = "conn-13_mirrored_mezzanine";
    let (design, opts) = (design(case), with_project(case));
    let mut linked = apply(&design, &opts.config).0.into_owned();
    let of = |designator: &str| {
        linked
            .links
            .iter()
            .position(|l| linked.boards[0].part(l.a.1).designator == designator)
            .expect("in the case")
    };
    let (first, second) = (of("J1"), of("J2"));
    let mezz = linked.links[first].b;
    linked.links[second].b = mezz;
    let mut report = report_with(registered("CONN-13"), case, &opts);
    for (designator, fingerprint) in [("J1", "CONN-13:part J1"), ("J2", "CONN-13:part J2")] {
        let finding = report
            .findings
            .iter_mut()
            .find(|f| f.fingerprint == fingerprint)
            .expect("the case has both");
        finding.locations.clear();
        for s in &mut finding.related {
            s.subject = erc_model::Subject::Part(mezz.0, mezz.1);
        }
        locate::add_host_locations(&linked, std::iter::once(&mut *finding));
        let whats: Vec<&str> = finding.locations.iter().map(|l| l.what.as_str()).collect();
        assert_eq!(whats, [format!("linked board mezz through {designator}")]);
    }
}
