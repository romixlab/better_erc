//! The geometry on a small board with four layers, 60 by 40 mm: top, ground at 0.2 mm below it, a split supply plane at
//! 1.0 mm below that, bottom at 0.2 mm below that

use super::NM_PER_MM;
use super::copper::Copper;
use super::graph::{BoardCopper, Node};
use super::path::{Hole, Leg, Path};
use super::planes::Crossing;
use erc_model::layout::*;
use erc_model::{NetId, Pt, pt_mm};
use std::collections::BTreeSet;

/// Top, the two inner layers, bottom
const NAMES: [&str; 4] = ["top", "gnd", "pwr", "bottom"];
const SIG: usize = 0;
const GND: usize = 1;
const OTHER: usize = 2;
const NETS: [&str; 5] = ["SIG", "GND", "OTHER", "3V3", "5V"];

fn layer(i: usize) -> Layer {
    let depth = Depth::nth(i, NAMES.len()).unwrap();
    Layer::new(NAMES[i], LayerRole::Copper(depth))
}

fn mm(v: f64) -> i64 {
    (v * NM_PER_MM).round() as i64
}

fn board() -> Layout {
    let mut out = Layout::default();
    for (i, own) in NAMES.iter().enumerate() {
        out.layers.push(LayerDef {
            ordinal: i as i32,
            layer: layer(i),
            kind: "signal".into(),
            user_name: None,
        });
        let stacked = |name: &str, role, thickness, epsilon_r| StackupLayer {
            name: name.into(),
            kind: String::new(),
            role,
            thickness: Some(mm(thickness)),
            material: None,
            epsilon_r,
        };
        let copper = StackupRole::Layer(layer(i).role);
        out.stackup.push(stacked(own, copper, 0.035, None));
        if let Some(height) = [0.2, 1.0, 0.2].get(i) {
            let role = StackupRole::Dielectric;
            out.stackup.push(stacked("core", role, *height, Some(4.0)));
        }
    }
    out
}

/// A surface-mount pad of 1 by 1 mm on the top or the bottom
fn pad(board: &mut Layout, net: usize, on: usize, at: (f64, f64)) -> PadId {
    let role = layer(on).role;
    board.pads.push(Pad {
        footprint: FootprintId::from_index(0),
        number: "1".into(),
        kind: "smd".into(),
        shape: "rect".into(),
        at: pt_mm(at.0, at.1),
        rotation: 0.0,
        size: Pt::new(mm(1.0), mm(1.0)),
        drill: None,
        layers: vec![LayerSet::new(NAMES[on], Covers::One(role))],
        net_name: Some(NETS[net].into()),
        net: Some(NetId::from_index(net)),
        property: None,
        pin_function: None,
        pin_type: None,
        solder_mask_margin: None,
        solder_paste_margin: None,
        solder_paste_ratio: None,
        zone_connect: None,
        primitives: Vec::new(),
        details: PadDetails::default(),
    });
    PadId::from_index(board.pads.len() - 1)
}

fn track(board: &mut Layout, net: usize, on: usize, corners: &[(f64, f64)]) {
    for two in corners.windows(2) {
        board.tracks.push(Track {
            layer: layer(on),
            start: pt_mm(two[0].0, two[0].1),
            mid: None,
            end: pt_mm(two[1].0, two[1].1),
            width: mm(0.2),
            net_name: Some(NETS[net].into()),
        });
    }
}

fn via(board: &mut Layout, net: usize, at: (f64, f64)) {
    board.vias.push(Via {
        at: pt_mm(at.0, at.1),
        size: mm(0.6),
        drill: mm(0.3),
        layers: vec![layer(0), layer(3)],
        kind: "through".into(),
        net_name: Some(NETS[net].into()),
        cover: ViaCover::default(),
    });
}

/// A filled zone over a rectangle
fn plane(board: &mut Layout, net: usize, on: usize, from: (f64, f64), to: (f64, f64)) {
    poured(board, net, on, &[from, (to.0, from.1), to, (from.0, to.1)]);
}

/// The same with an opening of 1 by 1 mm around a place, joined to the rim by a slit as KiCad writes it
fn pierced(board: &mut Layout, net: usize, on: usize, to: (f64, f64), at: (f64, f64)) {
    let (x, y) = at;
    let hole = [
        (-0.5, 0.0),
        (-0.5, 0.5),
        (0.5, 0.5),
        (0.5, -0.5),
        (-0.5, -0.5),
        (-0.5, 0.0),
    ];
    let mut corners = vec![(0.0, 0.0), (to.0, 0.0), to, (0.0, to.1), (0.0, y)];
    corners.extend(hole.map(|(dx, dy)| (x + dx, y + dy)));
    corners.push((0.0, y));
    poured(board, net, on, &corners);
}

fn poured(board: &mut Layout, net: usize, on: usize, corners: &[(f64, f64)]) {
    let corners: Vec<Pt> = corners.iter().map(|(x, y)| pt_mm(*x, *y)).collect();
    board.zones.push(Zone {
        name: None,
        net_name: Some(NETS[net].into()),
        layers: vec![LayerSet::new(NAMES[on], Covers::One(layer(on).role))],
        outline: corners.clone(),
        priority: 0,
        connect_pads: String::new(),
        clearance: None,
        min_thickness: None,
        thermal_gap: None,
        thermal_bridge_width: None,
        keepout: Vec::new(),
        filled: true,
        fills: vec![ZoneFill::new(layer(on), &corners).unwrap()],
    });
}

fn net(i: usize) -> NetId {
    NetId::from_index(i)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.02 * NM_PER_MM
}

fn path(copper: &BoardCopper, from: PadId, to: PadId) -> Path {
    copper
        .path(net(SIG), from, to)
        .expect("copper joins the two pads")
}

#[test]
fn a_way_through_a_via() {
    let mut b = board();
    let from = pad(&mut b, SIG, 0, (5.0, 5.0));
    let to = pad(&mut b, SIG, 3, (25.0, 15.0));
    track(&mut b, SIG, 0, &[(5.0, 5.0), (15.0, 5.0)]);
    via(&mut b, SIG, (15.0, 5.0));
    track(&mut b, SIG, 3, &[(15.0, 5.0), (15.0, 15.0), (25.0, 15.0)]);
    let copper = BoardCopper::of(&b);
    let path = path(&copper, from, to);
    assert!(near(path.length, 30.0 * NM_PER_MM), "{}", path.length);
    assert!(
        near(path.height().unwrap(), mm(1.47) as f64),
        "{:?}",
        path.height()
    );
    let holes: Vec<&Leg> = path.holes().collect();
    assert!(
        matches!(
            holes[..],
            [Leg::Through {
                hole: Hole::Via(0),
                ..
            }]
        ),
        "{holes:?}"
    );
    let on: Vec<LayerRole> = path.stretches().iter().map(|s| s.layer).collect();
    assert_eq!(on, [layer(0).role, layer(3).role]);
    let stretches = path.stretches();
    assert!(stretches[0].hole.is_none() && stretches[1].hole.is_some());
    // 30 mm of microstrip at an effective permittivity of about 3.0, and 1.47 mm of via at 4.0
    let delay = copper.delay(&path).unwrap();
    assert!((170.0..195.0).contains(&delay), "{delay} ps");
}

#[test]
fn pads_without_copper_between_them() {
    let mut b = board();
    let from = pad(&mut b, SIG, 0, (5.0, 5.0));
    let to = pad(&mut b, SIG, 0, (25.0, 5.0));
    track(&mut b, SIG, 0, &[(5.0, 5.0), (15.0, 5.0)]);
    let copper = BoardCopper::of(&b);
    assert_eq!(copper.path(net(SIG), from, to), None);
    assert_eq!(copper.path(net(GND), from, to), None);
    assert!(copper.net(net(GND)).is_none());
}

#[test]
fn branches_and_the_order_of_pads() {
    let mut b = board();
    let from = pad(&mut b, SIG, 0, (5.0, 5.0));
    let to = pad(&mut b, SIG, 0, (35.0, 5.0));
    // In the way, and at the end of a branch of 6 mm
    let passed = pad(&mut b, SIG, 0, (10.0, 5.0));
    let aside = pad(&mut b, SIG, 0, (20.0, 11.0));
    track(&mut b, SIG, 0, &[(5.0, 5.0), (35.0, 5.0)]);
    track(&mut b, SIG, 0, &[(20.0, 5.0), (20.0, 11.0)]);
    // A track that ends in nothing
    track(&mut b, SIG, 0, &[(28.0, 5.0), (28.0, 2.0)]);
    let copper = BoardCopper::of(&b);
    let path = path(&copper, from, to);
    let order: Vec<(PadId, f64, f64)> = copper
        .order(&path)
        .iter()
        .map(|m| {
            (
                m.pad,
                (m.along / NM_PER_MM).round(),
                (m.off / NM_PER_MM).round(),
            )
        })
        .collect();
    assert_eq!(
        order,
        [
            (from, 0.0, 0.0),
            (passed, 5.0, 0.0),
            (aside, 15.0, 6.0),
            (to, 30.0, 0.0)
        ]
    );
    let branches = copper.branches(&path);
    let stubs: Vec<bool> = branches.iter().map(|b| b.is_stub()).collect();
    assert_eq!(stubs, [false, true], "{branches:?}");
    assert!(near(branches[1].length, 3.0 * NM_PER_MM), "{branches:?}");
    assert_eq!(branches[1].tip, pt_mm(28.0, 2.0));
}

/// Two pads on the top, 50 mm apart, over what `planes` puts on the layer below
fn over(planes: impl Fn(&mut Layout)) -> (Layout, PadId, PadId) {
    let mut b = board();
    let from = pad(&mut b, SIG, 0, (5.0, 20.0));
    let to = pad(&mut b, SIG, 0, (55.0, 20.0));
    track(&mut b, SIG, 0, &[(5.0, 20.0), (55.0, 20.0)]);
    planes(&mut b);
    (b, from, to)
}

#[test]
fn gaps_in_a_plane() {
    let whole = |b: &mut Layout| plane(b, GND, 1, (0.0, 0.0), (60.0, 40.0));
    let slot = |b: &mut Layout| {
        plane(b, GND, 1, (0.0, 0.0), (30.0, 40.0));
        plane(b, GND, 1, (32.0, 0.0), (60.0, 40.0));
    };
    let split = |b: &mut Layout| {
        plane(b, 3, 1, (0.0, 0.0), (30.0, 40.0));
        plane(b, 4, 1, (30.5, 0.0), (60.0, 40.0));
    };
    let edge = |b: &mut Layout| plane(b, GND, 1, (0.0, 0.0), (45.0, 40.0));
    type Case<'a> = (&'a dyn Fn(&mut Layout), Option<(Crossing, f64)>);
    let cases: [Case; 4] = [
        (&whole, None),
        (&slot, Some((Crossing::Gap, 2.0))),
        (&split, Some((Crossing::Split, 0.5))),
        // As far as the pad, whose copper begins at 54.5 mm
        (&edge, Some((Crossing::Edge, 9.5))),
    ];
    for (planes, expected) in cases {
        let (b, from, to) = over(planes);
        let copper = BoardCopper::of(&b);
        let beside = copper.planes(&path(&copper, from, to)).unwrap();
        assert_eq!(beside.len(), 1);
        assert!(beside[0].above.is_none());
        let below = beside[0].below.as_ref().unwrap();
        assert_eq!(below.layer, layer(1));
        assert_eq!(below.height, Some(mm(0.2) as f64));
        let found = below.breaks.first();
        let kind = found.map(|gap| copper.crossing(gap));
        assert_eq!(kind, expected.map(|(kind, _)| kind), "{below:?}");
        if let (Some(gap), Some((_, length))) = (found, expected) {
            // To two places looked at
            let off = (gap.length / NM_PER_MM - length).abs();
            assert!(off <= 0.21, "{gap:?}");
        }
    }
}

#[test]
fn a_zone_without_a_fill_is_no_guess() {
    let (mut b, from, to) = over(|b| plane(b, GND, 1, (0.0, 0.0), (60.0, 40.0)));
    b.zones[0].filled = false;
    b.zones[0].fills.clear();
    let copper = BoardCopper::of(&b);
    let refused = copper.planes(&path(&copper, from, to)).unwrap_err();
    assert_eq!(refused.zones, ["GND"]);
}

#[test]
fn a_change_of_the_plane() {
    let mut b = board();
    let from = pad(&mut b, SIG, 0, (5.0, 20.0));
    let to = pad(&mut b, SIG, 3, (55.0, 20.0));
    track(&mut b, SIG, 0, &[(5.0, 20.0), (30.0, 20.0)]);
    via(&mut b, SIG, (30.0, 20.0));
    track(&mut b, SIG, 3, &[(30.0, 20.0), (55.0, 20.0)]);
    pierced(&mut b, GND, 1, (60.0, 40.0), (30.0, 20.0));
    pierced(&mut b, 3, 2, (60.0, 40.0), (30.0, 20.0));
    let copper = BoardCopper::of(&b);
    let path = path(&copper, from, to);
    let changes = copper.plane_changes(&path).unwrap();
    let [change] = &changes[..] else {
        panic!("{changes:?}")
    };
    assert_eq!(change.hole, Hole::Via(0));
    assert_eq!(change.from, [(layer(1), 0)]);
    assert_eq!(change.to[0], (layer(2), 1));
    let near: Vec<usize> = copper
        .vias_near(change.at, 0.1 * NM_PER_MM)
        .iter()
        .map(|(i, _)| *i)
        .collect();
    assert_eq!(near, [0]);
    assert!(near_edge(&copper, pt_mm(59.0, 20.0), 1.0));
}

fn near_edge(copper: &BoardCopper, at: Pt, off: f64) -> bool {
    near(copper.to_edge(0, at), off * NM_PER_MM)
}

#[test]
fn tracks_side_by_side() {
    let mut b = board();
    pad(&mut b, SIG, 0, (5.0, 5.0));
    track(&mut b, SIG, 0, &[(5.0, 5.0), (35.0, 5.0)]);
    // 0.3 mm from edge to edge for 10 mm, then off at a right angle; and the same on another layer
    for on in [0, 3] {
        track(&mut b, OTHER, on, &[(10.0, 5.5), (20.0, 5.5), (20.0, 15.0)]);
    }
    let copper = BoardCopper::of(&b);
    let found = copper.along(net(SIG), 0.4 * NM_PER_MM);
    let [along] = &found[..] else {
        panic!("{found:?}")
    };
    assert_eq!((along.net, along.layer), ("OTHER", layer(0).role));
    assert!(near(along.gap, 0.3 * NM_PER_MM), "{along:?}");
    assert!((along.length / NM_PER_MM - 10.0).abs() < 1.0, "{along:?}");
    assert!(copper.along(net(SIG), 0.2 * NM_PER_MM).is_empty());
}

#[test]
fn what_joins_a_pad_and_a_loop() {
    let mut b = board();
    // A capacitor at the left and a switch at the right, 10 mm apart and 4 mm between the two lines
    let corners = [
        pad(&mut b, SIG, 0, (10.0, 10.0)),
        pad(&mut b, SIG, 0, (20.0, 10.0)),
        pad(&mut b, GND, 0, (20.0, 14.0)),
        pad(&mut b, GND, 0, (10.0, 14.0)),
    ];
    track(&mut b, SIG, 0, &[(10.0, 10.0), (20.0, 10.0)]);
    track(&mut b, GND, 0, &[(10.0, 14.0), (20.0, 14.0)]);
    via(&mut b, GND, (20.2, 14.2));
    plane(&mut b, GND, 1, (0.0, 0.0), (60.0, 40.0));
    let copper = BoardCopper::of(&b);
    let joined = copper.joined(corners[2]);
    assert_eq!((joined.tracks.len(), &joined.vias[..]), (1, &[0][..]));
    assert!(joined.pours.is_empty(), "the plane is on another layer");
    let around = copper.loop_through(&corners).unwrap();
    assert!((around.mm2 - 40.0).abs() < 1.5, "{around:?}");
    assert!(near(around.length, 28.0 * NM_PER_MM), "{around:?}");
    let held = copper.copper_around(net(GND), layer(1).role, pt_mm(30.0, 20.0), 5.0 * NM_PER_MM);
    assert!((held - 78.5).abs() < 2.0, "{held} mm²");
}

#[test]
fn near_a_noisy_net_through_the_board() {
    // A track on the top, and copper of another net on the layer below the next one, under 10 mm of it
    let (mut b, _, _) = over(|_| ());
    pad(&mut b, OTHER, 3, (20.0, 20.0));
    plane(&mut b, OTHER, 2, (15.0, 18.0), (25.0, 22.0));
    let copper = BoardCopper::of(&b);
    let found = copper.close_to(net(SIG), net(OTHER), 0.5 * NM_PER_MM).unwrap();
    let on: Vec<LayerRole> = found.iter().map(|c| c.other).collect();
    // The pour, and the pad of 1 mm on the bottom with nothing but that pour between
    assert_eq!(on, [layer(2).role, layer(3).role], "{found:?}");
    assert_eq!((found[0].layer, found[0].gap), (layer(0).role, 0.0));
    let length = found[0].length / NM_PER_MM;
    assert!((10.0..=11.4).contains(&length), "{length} mm");
    // A ground plane between the two
    plane(&mut b, GND, 1, (0.0, 0.0), (60.0, 40.0));
    let copper = BoardCopper::of(&b);
    let found = copper.close_to(net(SIG), net(OTHER), 0.5 * NM_PER_MM);
    assert_eq!(found, Ok(Vec::new()));
    // One that is not filled decides nothing
    b.zones[1].filled = false;
    b.zones[1].fills.clear();
    let copper = BoardCopper::of(&b);
    let found = copper.close_to(net(SIG), net(OTHER), 0.5 * NM_PER_MM);
    assert_eq!(found.unwrap_err().zones, ["GND"]);
}

#[test]
fn near_a_track_beside_it() {
    let (mut b, _, _) = over(|_| ());
    pad(&mut b, OTHER, 0, (10.0, 30.0));
    // 0.3 mm from edge to edge for 10 mm
    track(&mut b, OTHER, 0, &[(10.0, 20.5), (20.0, 20.5)]);
    let copper = BoardCopper::of(&b);
    let found = copper.close_to(net(SIG), net(OTHER), 0.4 * NM_PER_MM).unwrap();
    let [close] = &found[..] else {
        panic!("{found:?}")
    };
    assert!(near(close.gap, 0.3 * NM_PER_MM), "{close:?}");
    assert!((close.length / NM_PER_MM - 10.0).abs() < 1.0, "{close:?}");
}

#[test]
fn under_a_part() {
    // A part on the bottom between two pads, across the track on the top
    let (mut b, _, _) = over(|_| ());
    let cover = Copper {
        points: vec![pt_mm(30.0, 15.0), pt_mm(30.0, 25.0)],
        radius: mm(1.5),
        closed: false,
    };
    let copper = BoardCopper::of(&b);
    let found = copper.under(net(SIG), &cover, Side::Back).unwrap();
    let [close] = &found[..] else {
        panic!("{found:?}")
    };
    assert_eq!((close.layer, close.other), (layer(0).role, layer(3).role));
    assert!((close.length / NM_PER_MM - 3.0).abs() < 0.5, "{close:?}");
    plane(&mut b, GND, 1, (0.0, 0.0), (60.0, 40.0));
    let copper = BoardCopper::of(&b);
    let found = copper.under(net(SIG), &cover, Side::Back);
    assert_eq!(found, Ok(Vec::new()));
}

#[test]
fn from_pad_to_pad_along_the_copper() {
    let mut b = board();
    let from = pad(&mut b, SIG, 0, (5.0, 5.0));
    let beside = pad(&mut b, SIG, 0, (5.0, 8.0));
    let apart = pad(&mut b, SIG, 0, (15.0, 5.0));
    // There, across and back: 23 mm from middle to middle, a little less where the way cuts the corner in a pad
    let corners = [(5.0, 5.0), (15.0, 5.0), (15.0, 8.0), (5.0, 8.0)];
    track(&mut b, SIG, 0, &corners);
    let alone = pad(&mut b, GND, 0, (30.0, 5.0));
    let other = pad(&mut b, GND, 0, (30.0, 8.0));
    let copper = BoardCopper::of(&b);
    let reach = |a, b| copper.reach(a, b) / NM_PER_MM;
    assert!((reach(from, beside) - 22.0).abs() < 0.5);
    assert!((reach(from, apart) - 9.0).abs() < 0.05);
    assert!((reach(alone, other) - 2.0).abs() < 0.05, "no copper: straight");
}

#[test]
fn the_copper_of_a_net() {
    let mut b = board();
    pad(&mut b, SIG, 0, (20.0, 20.0));
    plane(&mut b, SIG, 0, (10.0, 10.0), (30.0, 25.0));
    plane(&mut b, SIG, 3, (10.0, 10.0), (20.0, 20.0));
    let copper = BoardCopper::of(&b);
    let area = copper.net_mm2(net(SIG)).unwrap();
    assert!((area - 400.0).abs() < 12.0, "{area} mm²");
    b.zones[1].filled = false;
    b.zones[1].fills.clear();
    assert_eq!(BoardCopper::of(&b).net_mm2(net(SIG)), None);
}

/// A pour on the top with a waist of 1 mm by `length` mm in its middle, between two pads
fn waisted(length: f64) -> (Layout, [PadId; 2]) {
    let mut b = board();
    let ends = [
        pad(&mut b, SIG, 0, (5.0, 20.0)),
        pad(&mut b, SIG, 0, (55.0, 20.0)),
    ];
    let (left, right) = (30.0 - length / 2.0, 30.0 + length / 2.0);
    let corners = [
        (0.0, 10.0),
        (left, 10.0),
        (left, 19.5),
        (right, 19.5),
        (right, 10.0),
        (60.0, 10.0),
        (60.0, 30.0),
        (right, 30.0),
        (right, 20.5),
        (left, 20.5),
        (left, 30.0),
        (0.0, 30.0),
    ];
    poured(&mut b, SIG, 0, &corners);
    (b, ends)
}

/// The neck narrower than `needed` mm and longer than 2 mm between two pads in a pour
fn neck_of(b: &Layout, ends: [PadId; 2], needed: f64) -> Option<(f64, usize)> {
    let copper = BoardCopper::of(b);
    let of_net = copper.net(net(SIG)).unwrap();
    let pour = of_net
        .nodes
        .iter()
        .position(|n| matches!(n, Node::Pour(_)))
        .unwrap();
    let [from, to] = ends.map(|id| BTreeSet::from([of_net.of_pad(id).unwrap()]));
    let through = copper.through_pour(of_net, pour, &from, &to)?;
    let neck = copper.neck(
        of_net,
        pour,
        &through,
        needed * NM_PER_MM,
        2.0 * NM_PER_MM,
    )?;
    assert_eq!(neck.layer, layer(0).role);
    for (_, at) in &neck.ways {
        assert!((20.0..40.0).contains(&(at.x as f64 / NM_PER_MM)), "{neck:?}");
    }
    let width: f64 = neck.ways.iter().map(|(width, _)| width).sum();
    Some((width / NM_PER_MM, neck.ways.len()))
}

#[test]
fn a_waist_in_a_pour() {
    let (b, ends) = waisted(8.0);
    let (width, ways) = neck_of(&b, ends, 2.0).unwrap();
    assert!((width - 1.0).abs() < 0.3, "{width} mm");
    assert_eq!(ways, 1);
    assert_eq!(neck_of(&b, ends, 0.8), None, "wide enough");
    let (b, ends) = waisted(1.5);
    assert_eq!(neck_of(&b, ends, 2.0), None, "a short one");
}

#[test]
fn a_waist_beside_another_way() {
    // A track of the same net beside the waist adds its width
    let (mut b, ends) = waisted(8.0);
    track(&mut b, SIG, 0, &[(20.0, 15.0), (40.0, 15.0)]);
    let (width, ways) = neck_of(&b, ends, 2.0).unwrap();
    assert!((1.1..1.8).contains(&width), "{width} mm");
    assert_eq!(ways, 2);
    // One on another layer leaves the share of the pour open
    let (mut b, ends) = waisted(8.0);
    via(&mut b, SIG, (10.0, 15.0));
    via(&mut b, SIG, (50.0, 15.0));
    track(&mut b, SIG, 3, &[(10.0, 15.0), (50.0, 15.0)]);
    assert_eq!(neck_of(&b, ends, 2.0), None);
}
