use super::*;
use crate::testing::{design, with_project};
use erc_model::layout::{FootprintId, PadDetails, pt_mm};

const CASE: &str = "test-8_pogo_needles";

fn pad(shape: &str, at: Pt, rotation: f64, size: Pt) -> Pad {
    Pad {
        footprint: FootprintId(0),
        number: "1".into(),
        kind: "smd".into(),
        shape: shape.into(),
        at,
        rotation,
        size,
        drill: None,
        layers: erc_model::layer::kicad::layer_sets(&["B.Cu"]),
        net_name: None,
        net: None,
        property: None,
        pin_function: None,
        pin_type: None,
        solder_mask_margin: None,
        solder_paste_margin: None,
        solder_paste_ratio: None,
        zone_connect: None,
        primitives: Vec::new(),
        details: PadDetails::default(),
    }
}

fn mm(x: f64, y: f64) -> Pt {
    pt_mm(x, y)
}

#[test]
fn margin_inside_and_outside_each_shape() {
    let circle = pad("circle", mm(10.0, 10.0), 0.0, mm(1.5, 1.5));
    assert_eq!(margin_nm(&circle, mm(10.0, 10.0)), 750_000);
    assert_eq!(margin_nm(&circle, mm(10.6, 10.0)), 150_000);
    assert_eq!(margin_nm(&circle, mm(11.0, 10.0)), -250_000);

    let rect = pad("rect", mm(0.0, 0.0), 0.0, mm(3.0, 2.0));
    assert_eq!(margin_nm(&rect, mm(1.0, 0.0)), 500_000);
    assert_eq!(margin_nm(&rect, mm(0.0, 0.9)), 100_000);
    // Off a corner: the distance to the corner
    assert_eq!(margin_nm(&rect, mm(1.8, 1.4)), -500_000);

    // A rectangle turned by 90 degrees is tall
    let turned = pad("roundrect", mm(0.0, 0.0), 90.0, mm(3.0, 2.0));
    assert_eq!(margin_nm(&turned, mm(0.0, 1.0)), 500_000);
    assert_eq!(margin_nm(&turned, mm(1.0, 0.0)), 0);

    // An oval 3 x 1 mm: a capsule along x with round ends of 0.5 mm
    let oval = pad("oval", mm(0.0, 0.0), 0.0, mm(3.0, 1.0));
    assert_eq!(margin_nm(&oval, mm(1.0, 0.0)), 500_000);
    assert_eq!(margin_nm(&oval, mm(1.3, 0.0)), 200_000);
    assert_eq!(margin_nm(&oval, mm(0.0, 0.4)), 100_000);
}

#[test]
fn glob_patterns() {
    assert!(glob("TP*", "TP12"));
    assert!(glob("TP*", "TP"));
    assert!(!glob("TP*", "J1"));
    assert!(glob("P?", "P1"));
    assert!(!glob("P?", "P12"));
    assert!(glob("*N*", "PIN1"));
    assert!(glob("TP1", "TP1"));
    assert!(!glob("TP1", "TP10"));
}

fn def(at: (f64, f64), rotation_deg: f64, side: Side, origin: Origin) -> PositionDef {
    PositionDef {
        breakout: "b".into(),
        board: "d".into(),
        at_mm: at,
        rotation_deg,
        side,
        tolerance_mm: 0.3,
        origin,
        needles: vec![NEEDLES_DEFAULT.into()],
    }
}

#[test]
fn placement_turns_mirrors_and_moves() {
    let empty = Layout::default();
    // Turned by 180 degrees about the board's origin, moved to (200, 150)
    let p = Placement::new(
        &def((200.0, 150.0), 180.0, Side::Back, Origin::Page),
        &empty,
        &empty,
    )
    .expect("page origin");
    assert_eq!(p.to_board(mm(100.0, 50.0), false), mm(100.0, 100.0));
    // Turned by 90 degrees counter-clockwise: the board's +x points up (-y) on the breakout
    let p = Placement::new(
        &def((10.0, 10.0), 90.0, Side::Back, Origin::Page),
        &empty,
        &empty,
    )
    .expect("page origin");
    assert_eq!(p.to_board(mm(10.0, 7.0), false), mm(3.0, 0.0));
    // Mirrored left to right: the board's +x points to the breakout's -x
    let p = Placement::new(
        &def((10.0, 10.0), 0.0, Side::Front, Origin::Page),
        &empty,
        &empty,
    )
    .expect("page origin");
    assert_eq!(p.to_board(mm(7.0, 12.0), true), mm(3.0, 2.0));
}

#[test]
fn aux_origins_measure_both_boards() {
    let with_aux = |x: f64, y: f64| Layout {
        setup: vec![("aux_axis_origin".into(), format!("{x} {y}"))],
        ..Layout::default()
    };
    let (breakout, board) = (with_aux(50.0, 60.0), with_aux(100.0, 100.0));
    let p = Placement::new(
        &def((0.0, 0.0), 0.0, Side::Back, Origin::Aux),
        &breakout,
        &board,
    )
    .expect("both set an aux origin");
    assert_eq!(p.to_board(mm(52.0, 61.0), false), mm(102.0, 101.0));
    let missing = Placement::new(
        &def((0.0, 0.0), 0.0, Side::Back, Origin::Aux),
        &breakout,
        &Layout::default(),
    );
    assert_eq!(
        missing.err().as_deref(),
        Some("the board sets no aux origin")
    );
}

/// The case's design placed by its project file
fn placed() -> (Design, Config) {
    let config = with_project(CASE).config;
    let read = design(CASE);
    let (placed, notes) = apply(&read, &config);
    assert!(notes.is_empty(), "{notes:?}");
    (placed.into_owned(), config)
}

#[test]
fn a_position_link_places_the_board_and_links_each_needle_on_a_net() {
    let (design, _) = placed();
    let names: Vec<&str> = design.boards.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, [CASE, "dut"]);
    // TP1 on +3V3, TP2 on GND (near the edge), TP3 and TP4 both on J1.1; TP5 in a hole and TP6 on nothing are not
    // linked
    let pairs: Vec<String> = design
        .links
        .iter()
        .map(|l| {
            let (a, b) = (design.board(l.a.0), design.board(l.b.0));
            let [(pa, pb)] = l.pairs(&design)[..] else {
                panic!("one pin pair per needle")
            };
            format!("{} {}", a.pin_name(pa), b.pin_name(pb))
        })
        .collect();
    assert_eq!(
        pairs,
        ["TP1.1 TP1.1", "TP2.1 TP2.1", "TP3.1 J1.1", "TP4.1 J1.1"]
    );
}

#[test]
fn the_table_says_where_each_needle_landed() {
    let (design, config) = placed();
    let [t] = &tables(&design, &config)[..] else {
        panic!("one table")
    };
    let rows: Vec<(&str, Option<&str>, NeedleState)> = t
        .rows
        .iter()
        .map(|r| (r.needle.as_str(), r.pad.as_deref(), r.state))
        .collect();
    assert_eq!(
        rows,
        [
            ("TP1.1", Some("TP1.1"), NeedleState::Ok),
            ("TP2.1", Some("TP2.1"), NeedleState::Edge),
            ("TP3.1", Some("J1.1"), NeedleState::Shared),
            ("TP4.1", Some("J1.1"), NeedleState::Shared),
            ("TP5.1", Some("H1"), NeedleState::NoNet),
            ("TP6.1", None, NeedleState::Miss),
        ]
    );
    assert_eq!(t.rows[1].margin_mm, Some(0.15));
    assert_eq!(t.rows[0].pad_net.as_deref(), Some("+3V3"));
}

#[test]
fn what_cannot_be_placed_is_noted() {
    let mut config = with_project(CASE).config;
    let head = config.positions.get_mut("head").expect("the case's link");
    head.board = "nowhere".into();
    let read = design(CASE);
    let (placed, notes) = apply(&read, &config);
    assert!(placed.links.is_empty());
    assert_eq!(
        notes,
        [
            "links.head: no board nowhere: name the host, a linked board's instance or an [internals] entry with project or schematic, not linked"
        ]
    );
}

#[test]
fn the_report_carries_the_table() {
    let check = crate::registered()
        .into_iter()
        .find(|c| c.meta().id == "TEST-8")
        .expect("TEST-8 is registered");
    let report = crate::testing::report_with(check, CASE, &with_project(CASE));
    let text = report.to_text();
    let table: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with("Needles of"))
        .take(4)
        .collect();
    assert_eq!(
        table,
        [
            "Needles of links.head: test-8_pogo_needles on dut, 6 needles, 5 not ok",
            "  needle net pad   net  in mm state",
            "  TP1.1  /N1 TP1.1 +3V3 0.75  ok",
            "  TP2.1  /N2 TP2.1 GND  0.15  edge",
        ]
    );
    let md = report.to_markdown();
    assert!(
        md.contains("| TP5.1 | /N5 | H1 | - | 1.60 | no net |"),
        "{md}"
    );
    let back = crate::Report::from_json(&report.to_json()).expect("the JSON reads back");
    assert_eq!(back.needles, report.needles);
}
