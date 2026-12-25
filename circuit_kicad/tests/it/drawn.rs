//! The drawing of the test schematics, read from the circuit alone and compared with KiCad's geometry.

use circuit_kicad::import;
use circuit_model::text::{read, write};
use circuit_model::*;
use circuit_tape::{create, open};
use erc_model::geometry::SheetGeometry;
use erc_model::layout::Pt;
use erc_model::{DirFiles, ImportOptions};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

/// What a wire end meets, besides the wire itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Meets {
    Terminal,
    Label,
    Junction,
    NoConnect,
    WireEnd,
    WireMiddle,
}

/// The lines of a sheet with everything a wire can meet.
#[derive(Default)]
struct Sheet {
    wires: Vec<([Point; 2], bool)>,
    spots: Vec<(Point, Meets)>,
}

impl Sheet {
    /// Every wire end with what it meets there.
    fn ends(&self) -> BTreeMap<Point, BTreeSet<Meets>> {
        let mut out: BTreeMap<Point, BTreeSet<Meets>> = BTreeMap::new();
        let ends = || self.wires.iter().flat_map(|(w, _)| w);
        for end in ends() {
            let meets = out.entry(*end).or_default();
            meets.extend(self.spots.iter().filter(|(at, _)| at == end).map(|s| s.1));
            if ends().filter(|e| *e == end).count() > 1 {
                meets.insert(Meets::WireEnd);
            }
            if self.wires.iter().any(|(w, _)| middle(w, *end)) {
                meets.insert(Meets::WireMiddle);
            }
        }
        out
    }
}

/// Whether the point is on the line and none of its ends.
fn middle([a, b]: &[Point; 2], p: Point) -> bool {
    let within = |i: usize| (a[i].min(b[i])..=a[i].max(b[i])).contains(&p[i]);
    let wide = |v: i64| i128::from(v);
    let cross = wide(b[0] - a[0]) * wide(p[1] - a[1]) - wide(b[1] - a[1]) * wide(p[0] - a[0]);
    p != *a && p != *b && within(0) && within(1) && cross == 0
}

fn in_kicad(g: &SheetGeometry) -> Sheet {
    let at = |p: Pt| [p.x, p.y];
    let mut s = Sheet::default();
    let lines = g.wires.iter().chain(&g.bus_entries).map(|w| (w, false));
    for (w, bus) in lines.chain(g.buses.iter().map(|w| (w, true))) {
        s.wires.push(([at(w.a), at(w.b)], bus));
    }
    let mut spot = |p: Pt, m: Meets| s.spots.push((at(p), m));
    for symbol in &g.symbols {
        for p in &symbol.pins {
            spot(p.at, Meets::Terminal);
        }
        if symbol.power {
            spot(symbol.at, Meets::Label);
        }
    }
    g.labels.iter().for_each(|l| spot(l.at, Meets::Label));
    let sheet_pins = g.sheets.iter().flat_map(|s| &s.pins);
    sheet_pins.for_each(|p| spot(p.at, Meets::Label));
    g.junctions.iter().for_each(|p| spot(*p, Meets::Junction));
    g.no_connects
        .iter()
        .for_each(|p| spot(*p, Meets::NoConnect));
    s
}

/// The points of the sheet where an object can be joined, with the node that each joins.
fn contacts(c: &Circuit, o: &Object) -> Vec<(Point, Option<ObjectId>)> {
    let by_id = |id: ObjectId| c.objects.iter().find(|o| o.id == id);
    let (Some(place), Some(Body::Symbol(s))) = (o.place, o.symbol.and_then(by_id).map(|o| &o.body))
    else {
        return Vec::new();
    };
    let device = match &o.body {
        Body::PartUnit(PartUnit {
            of: Some(Ref::Id(id)),
            ..
        }) => by_id(*id).expect("the unit's device"),
        _ => o,
    };
    let joined = joins(&device.body);
    let contacts = s.contacts.iter();
    contacts
        .map(|c| (place.on_sheet(c.at), joined.get(&c.terminal).copied()))
        .collect()
}

/// The node of each terminal by its name.
fn joins(body: &Body) -> HashMap<String, ObjectId> {
    let id = |r: &Ref| match r {
        Ref::Id(id) => *id,
        Ref::Name(n) => panic!("{n} is not resolved"),
    };
    match body {
        Body::Part(p) => p.pins.iter().map(|(n, r)| (n.clone(), id(r))).collect(),
        Body::PartUnit(p) => p.pins.iter().map(|(n, r)| (n.clone(), id(r))).collect(),
        other => {
            let mut out = HashMap::new();
            other.clone().refs(&mut |target, r| {
                if let Target::Terminal(name) = target {
                    out.insert(name.to_owned(), id(r));
                }
            });
            out
        }
    }
}

fn in_circuit(c: &Circuit, sheet: ScopeId) -> Sheet {
    let mut s = Sheet::default();
    for o in c.objects.iter().filter(|o| o.sheet == Some(sheet)) {
        let mut spot = |m: Meets| {
            let place = o.place.expect("a place");
            s.spots.push(([place.x, place.y], m));
        };
        match &o.body {
            Body::Wire(w) => {
                let ends = [w.points[0], w.points[w.points.len() - 1]];
                s.wires.push((ends, w.bus));
            }
            Body::Label(_) => spot(Meets::Label),
            Body::Junction(_) => spot(Meets::Junction),
            Body::NoConnect(_) => spot(Meets::NoConnect),
            _ => {}
        }
        let contacts = contacts(c, o).into_iter();
        s.spots
            .extend(contacts.map(|(at, _)| (at, Meets::Terminal)));
    }
    s
}

/// Wires that end on a terminal or a label of another node.
fn astray(c: &Circuit, sheet: ScopeId) -> Vec<String> {
    let here = || c.objects.iter().filter(|o| o.sheet == Some(sheet));
    let mut out = Vec::new();
    let mut nodes: Vec<(Point, Option<ObjectId>, &str)> = Vec::new();
    for o in here() {
        let contacts = contacts(c, o).into_iter();
        if !matches!(&o.body, Body::PartUnit(u) if u.of.is_none()) {
            let loose = contacts.clone().filter(|(_, node)| node.is_none());
            out.extend(loose.map(|(at, _)| format!("{at:?} of {} joins nothing", o.name)));
        }
        nodes.extend(contacts.map(|(at, node)| (at, node, o.name.as_str())));
        if let (Body::Label(l), Some(p)) = (&o.body, o.place)
            && let Some(Ref::Id(id)) = &l.node
        {
            nodes.push(([p.x, p.y], Some(*id), &l.text));
        }
    }
    for o in here() {
        let Body::Wire(w) = &o.body else { continue };
        let joins = match &w.node {
            Some(Ref::Id(id)) => Some(*id),
            _ => None,
        };
        for end in &w.points {
            for (_, node, name) in nodes.iter().filter(|(at, ..)| at == end) {
                if !w.bus && node.is_some() && *node != joins {
                    out.push(format!("{end:?} at {name}: {joins:?}, not {node:?}"));
                }
            }
        }
    }
    out
}

fn sources() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources")
}

/// Every sheet is a root of its own here, also one that belongs below another.
fn all() -> Vec<String> {
    let dir = std::fs::read_dir(sources()).expect("the test schematics");
    let names = dir.map(|e| {
        e.expect("an entry")
            .file_name()
            .into_string()
            .expect("a name")
    });
    let mut names: Vec<String> = names.filter(|n| n.ends_with(".kicad_sch")).collect();
    names.sort();
    names
}

#[test]
fn every_wire_end_meets_in_the_circuit_what_it_meets_in_kicad() {
    let files = DirFiles(sources());
    let mut wrong: Vec<String> = Vec::new();
    let mut met: BTreeMap<Meets, usize> = BTreeMap::new();
    let (mut ends, mut sheets) = (0, 0);
    for name in all() {
        let imported = import(&files, &name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let options = ImportOptions {
            no_layout: true,
            ..ImportOptions::default()
        };
        let design = erc_kicad::project::read(&files, &name, &options).expect("it was read before");
        let board = &design.design.boards[0];
        let geometry = &board.geometry.as_ref().expect("a drawing").sheets;
        let (library, circuit) = (&imported.library, &imported.library.circuits[0]);
        let text = read(&write(library)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(text.library == *library, "{name} is another as text");
        let file = open(&create(library).expect("a file")).expect("the file");
        assert!(file.library == *library, "{name} is another as a file");
        assert_eq!(circuit.sheets.len(), board.sheets.len(), "{name}");
        for (sheet, drawn) in circuit.sheets.iter().zip(&board.sheets) {
            let g = geometry.iter().find(|g| g.file == drawn.file);
            let g = g.unwrap_or_else(|| panic!("{name}: {} is not drawn", drawn.file));
            let (kicad, own) = (in_kicad(g), in_circuit(circuit, sheet.id));
            let (mut left, mut right) = (kicad.wires.clone(), own.wires.clone());
            left.sort();
            right.sort();
            if left != right {
                wrong.push(format!("{name} {}: other wires", sheet.name));
            }
            let (left, right) = (kicad.ends(), own.ends());
            for (at, meets) in &left {
                let here = right.get(at).cloned().unwrap_or_default();
                if here != *meets {
                    wrong.push(format!(
                        "{name} {}: {at:?}: {here:?}, not {meets:?}",
                        sheet.name
                    ));
                }
                meets.iter().for_each(|m| *met.entry(*m).or_default() += 1);
            }
            ends += left.len();
            sheets += 1;
            let astray = astray(circuit, sheet.id).into_iter();
            wrong.extend(astray.map(|a| format!("{name} {}: {a}", sheet.name)));
        }
    }
    println!("{ends} wire ends on {sheets} sheets: {met:?}");
    let first: Vec<&String> = wrong.iter().take(40).collect();
    assert!(wrong.is_empty(), "{} wrong: {first:#?}", wrong.len());
    assert!(ends > 1000, "only {ends} wire ends were compared");
    assert_eq!(
        met.len(),
        6,
        "not everything a wire can meet was met: {met:?}"
    );
}

/// The numbers of pins are where KiCad draws them, on each side and however the symbol is turned.
fn numbers_stand_as_in_kicad(files: &DirFiles, name: &str, c: &Circuit) {
    let options = ImportOptions {
        no_layout: true,
        ..ImportOptions::default()
    };
    let design = erc_kicad::project::read(files, name, &options).expect("it was read before");
    let board = &design.design.boards[0];
    let geometry = &board.geometry.as_ref().expect("a drawing").sheets;
    let mut kicad: Vec<(Point, bool, String)> = Vec::new();
    for sheet in &board.sheets {
        let g = geometry.iter().find(|g| g.file == sheet.file);
        for p in g.iter().flat_map(|g| &g.symbols).flat_map(|s| &s.pins) {
            let shown = p
                .number_text
                .as_ref()
                .filter(|_| p.number_box.is_some() && !p.hidden);
            kicad.extend(shown.map(|t| ([t.at.x, t.at.y], t.vertical, t.text.clone())));
        }
    }
    let mut own: Vec<(Point, bool, String)> = Vec::new();
    for o in &c.objects {
        let symbol = c.objects.iter().find(|s| Some(s.id) == o.symbol);
        if let (Some(Body::Symbol(s)), Some(place)) = (symbol.map(|s| &s.body), o.place) {
            let numbers = s.contacts.iter().map(|c| c.on_sheet(&place).number);
            own.extend(numbers.flatten().map(|w| (w.at, w.upwards, w.text)));
        }
    }
    kicad.sort();
    own.sort();
    assert_eq!(own, kicad, "{name}");
}

#[test]
fn symbols_of_one_kind_share_one_drawing_however_they_are_turned() {
    let files = DirFiles(sources());
    let (mut placed, mut symbols, mut turned) = (0, 0, 0);
    for name in all().iter().step_by(3) {
        let imported = import(&files, name).unwrap_or_else(|e| panic!("{name}: {e}"));
        numbers_stand_as_in_kicad(&files, name, &imported.library.circuits[0]);
        let objects = &imported.library.circuits[0].objects;
        let drawn = |id: ObjectId| {
            let mut all = objects.iter();
            all.find(|o| o.id == id).expect("a symbol").name.clone()
        };
        let mut by_kind: BTreeMap<String, BTreeSet<ObjectId>> = BTreeMap::new();
        // One that is not fitted has pins by number and so a symbol of its own
        let fitted = objects.iter();
        for o in fitted.filter(|o| !matches!(o.body, Body::PartUnit(_))) {
            let (Some(id), Some(place)) = (o.symbol, o.place) else {
                continue;
            };
            placed += 1;
            turned += usize::from(place.quarter_turns != 0 || place.mirrored);
            by_kind.entry(drawn(id)).or_default().insert(id);
        }
        symbols += by_kind.len();
        for id in ["Device:R", "Device:C"] {
            let more = by_kind.keys().any(|k| k.starts_with(&format!("{id} (")));
            assert!(!more, "{name}: {id} is drawn in several ways: {by_kind:?}");
        }
    }
    assert!(turned > 20, "only {turned} of {placed} symbols are turned");
    assert!(symbols < placed, "{symbols} drawings for {placed} symbols");
}
