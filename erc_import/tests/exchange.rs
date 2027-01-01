//! A board from an exchange file against the same board from its KiCad file: layers, stackup, parts, nets, drills and
//! copper. The fixtures in `fixtures/exchange` are kicad-cli's exports of a test board (`just exchange-fixtures`).
//!
//! An importer that is not built yet has to say so. Once it reads the file, the same test compares what it read, so
//! nothing here changes when it is built.

use erc_import::Registry;
use erc_model::layout::{Layout, StackupRole};
use erc_model::{Board, DirFiles, ImportError, ImportOptions, NetKind, Source};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The sheet and the board that the fixtures are exported from
const DESIGN: &str = "lay-26_split_planes.kicad_sch";

/// How far a length may be off, nm: the exports round to 1 nm, an arc or a round corner made of pieces to more
const LENGTH_OFF_MAX: f64 = 2_000.0;
/// How much a filled area may be off, as a share of it
const AREA_OFF_MAX: f64 = 0.005;

const NM2_PER_MM2: f64 = 1e12;

fn read(dir: &str, main: &str) -> Result<Board, ImportError> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let files = DirFiles(dir);
    let source = Source::new(main, &files);
    let imported = Registry::default().import(&source, &ImportOptions::default())?;
    Ok(imported
        .design
        .boards
        .into_iter()
        .next()
        .expect("one board"))
}

fn kicad() -> Board {
    read("../test_schematics/sources", DESIGN).unwrap()
}

fn layout(board: &Board) -> &Layout {
    board.layout.as_ref().expect("a board with a layout")
}

/// What is measured of a board, by name: numbers to compare within a limit
type Measured = BTreeMap<String, f64>;

fn lengths(layout: &Layout) -> Measured {
    let mut out = Measured::new();
    let mut add = |name: String, by: f64| *out.entry(name).or_default() += by;
    if let Some(thickness) = layout.thickness {
        add("the board's thickness".into(), thickness as f64);
    }
    // Dielectrics have names of the tool's own, so they go by their place between the copper layers
    for (i, layer) in layout.stackup.iter().enumerate() {
        let is_told = matches!(layer.role, StackupRole::Dielectric)
            || matches!(layer.role, StackupRole::Layer(role) if role.depth().is_some());
        if let Some(thickness) = layer.thickness.filter(|_| is_told) {
            add(
                format!("thickness of layer {i} of the stackup"),
                thickness as f64,
            );
        }
    }
    // By length and centre, so a tool may cut a track in pieces or turn it around
    let mut tracks: BTreeMap<String, [f64; 3]> = BTreeMap::new();
    for track in layout.tracks.iter().filter(|t| t.mid.is_none()) {
        let (a, b) = (track.start, track.end);
        let length = ((b.x - a.x) as f64).hypot((b.y - a.y) as f64);
        let net = track.net_name.as_deref().unwrap_or_default();
        let role = track.layer.role;
        let name = format!("tracks of {net} on {role:?}, {} nm wide", track.width);
        let sums = tracks.entry(name).or_default();
        let middle = [1.0, (a.x + b.x) as f64 / 2.0, (a.y + b.y) as f64 / 2.0];
        for (sum, of) in sums.iter_mut().zip(middle) {
            *sum += length * of;
        }
    }
    for (name, [length, x, y]) in tracks.into_iter().filter(|(_, s)| s[0] > 0.0) {
        add(format!("{name}: length"), length);
        add(format!("{name}: middle x"), x / length);
        add(format!("{name}: middle y"), y / length);
    }
    for footprint in &layout.footprints {
        let pads = layout.pads_of(footprint);
        for pad in pads {
            let name = format!("{} pad {}", footprint.reference, pad.number);
            add(format!("{name} x"), pad.at.x as f64);
            add(format!("{name} y"), pad.at.y as f64);
        }
    }
    out
}

/// The filled area of each net on each layer, mm²
fn areas(layout: &Layout) -> Measured {
    let mut out = Measured::new();
    for zone in layout.all_zones() {
        for fill in &zone.fills {
            let corners: Vec<_> = fill.corners().collect();
            let next = corners.iter().cycle().skip(1);
            let twice: f64 = corners
                .iter()
                .zip(next)
                .map(|(a, b)| a.x as f64 * b.y as f64 - b.x as f64 * a.y as f64)
                .sum();
            let net = zone.net_name.as_deref().unwrap_or_default();
            let name = format!("pours of {net} on {:?}", fill.layer.role);
            *out.entry(name).or_default() += twice.abs() / 2.0 / NM2_PER_MM2;
        }
    }
    out
}

/// What is the same or not, without a limit
fn facts(board: &Board) -> BTreeSet<String> {
    let layout = layout(board);
    let layers = layout
        .copper()
        .into_iter()
        .map(|l| format!("copper layer {}", l.name));
    let parts = layout
        .footprints
        .iter()
        .map(|f| format!("{} on {:?}", f.reference, f.side));
    let vias = layout.vias.iter().map(|v| {
        let net = v.net_name.as_deref().unwrap_or_default();
        format!(
            "via of {net} at {} {}, {} nm in {}",
            v.at.x, v.at.y, v.drill, v.size
        )
    });
    let holes = layout.pads.iter().filter_map(|p| {
        let drill = p.drill.as_ref()?;
        Some(format!("hole at {} {}: {drill:?}", p.at.x, p.at.y))
    });
    // KiCad exports a pin without a connection with no net at all
    let connected = board.nets.iter().filter(|n| n.kind != NetKind::Unconnected);
    let nets = connected.flat_map(|net| {
        let pins = net.pins.iter().map(|pin| board.pin_name(*pin));
        pins.map(|pin| format!("{pin} on {}", net.name))
    });
    layers
        .chain(parts)
        .chain(vias)
        .chain(holes)
        .chain(nets)
        .collect()
}

/// Each thing that is not the same on the two boards
fn differences(kicad: &Board, other: &Board) -> Vec<String> {
    let (a, b) = (facts(kicad), facts(other));
    let missing = a.difference(&b).map(|fact| format!("missing: {fact}"));
    let extra = b.difference(&a).map(|fact| format!("not in KiCad: {fact}"));
    let mut out: Vec<String> = missing.chain(extra).collect();
    let mut compare = |a: Measured, b: Measured, off_max: &dyn Fn(f64) -> f64| {
        let names: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
        for name in names {
            let of = |m: &Measured| m.get(name).copied();
            let same = match (of(&a), of(&b)) {
                (Some(a), Some(b)) => (a - b).abs() <= off_max(a),
                _ => false,
            };
            if !same {
                out.push(format!("{name}: {:?} and {:?}", of(&a), of(&b)));
            }
        }
    };
    let (a, b) = (layout(kicad), layout(other));
    compare(lengths(a), lengths(b), &|_| LENGTH_OFF_MAX);
    compare(areas(a), areas(b), &|area| area * AREA_OFF_MAX);
    out
}

/// Compares a fixture with the KiCad board, or checks that it is refused with the feature that will read it
fn exchanged(main: &str, feature_wanted: &str) {
    match read("tests/fixtures/exchange", main) {
        Ok(board) => assert_eq!(differences(&kicad(), &board), Vec::<String>::new()),
        Err(ImportError::NotBuilt { feature, .. }) => assert_eq!(feature, feature_wanted),
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn ipc2581() {
    exchanged("split_planes.ipc2581.zip", "IMP-23");
}

#[test]
fn odb() {
    exchanged("split_planes.odb.zip", "IMP-24");
}

/// The comparison has something to compare, and sees one change of each kind
#[test]
fn the_comparison_sees_what_is_changed() {
    let board = kicad();
    assert!(!lengths(layout(&board)).is_empty() && areas(layout(&board)).len() == 4);
    assert_eq!(differences(&board, &board), Vec::<String>::new());
    let changed = |change: &dyn Fn(&mut Layout)| {
        let mut other = kicad();
        change(other.layout.as_mut().unwrap());
        differences(&board, &other)
    };
    for track in [0, 1] {
        assert!(!changed(&|l| l.tracks[track].end.x += 500_000).is_empty());
        assert!(!changed(&|l| l.tracks[track].end.y += 500_000).is_empty());
    }
    assert_eq!(changed(&|l| l.vias[0].at.x += 1_000).len(), 2);
    assert_eq!(changed(&|l| l.pads[0].at.y += 5_000).len(), 1);
    // The first zones are the rule areas that cut the slots
    let filled = layout(&board)
        .zones
        .iter()
        .position(|z| !z.fills.is_empty());
    let filled = filled.expect("a filled zone");
    assert_eq!(changed(&|l| l.zones[filled].fills.clear()).len(), 1);
    assert_eq!(changed(&|l| l.thickness = None).len(), 1);
    assert_eq!(changed(&|l| l.stackup[1].thickness = Some(70_000)).len(), 1);
    assert!(!changed(&|l| l.footprints[0].reference.push('9')).is_empty());
}
