use super::*;
use crate::odb::lzw::tests::pack;
use erc_model::layout::Covers;
use erc_model::{MemFiles, dump};

const INCH: i64 = 25_400_000;
const MIL: i64 = 25_400;

/// The files of a job of another tool than KiCad: three copper layers, lengths in inches, R1 on the top and U1 on the
/// bottom, a via through the board. `eda/data` has the nets and no links from features to them.
struct Sample(BTreeMap<String, String>);

const LAYERS: &str = "steps/pcb/layers";

fn row(row: usize, kind: &str, name: &str, more: &str) -> String {
    format!("LAYER {{\n ROW={row}\n CONTEXT=BOARD\n TYPE={kind}\n NAME={name}\n{more}}}\n")
}

impl Sample {
    fn new() -> Sample {
        let matrix = [
            "STEP {\n COL=1\n NAME=PCB\n}\n".to_owned(),
            row(1, "COMPONENT", "COMP_+_TOP", ""),
            row(2, "SILK_SCREEN", "SST", ""),
            row(3, "SOLDER_PASTE", "SPT", ""),
            row(4, "SOLDER_MASK", "SMT", ""),
            row(5, "SIGNAL", "TOP", ""),
            row(6, "POWER_GROUND", "GND", ""),
            row(7, "SIGNAL", "BOT", ""),
            row(8, "SOLDER_MASK", "SMB", ""),
            row(9, "SOLDER_PASTE", "SPB", ""),
            row(10, "COMPONENT", "COMP_+_BOT", ""),
            row(11, "DRILL", "D_1_3", " START_NAME=TOP\n END_NAME=BOT\n"),
            row(12, "DRILL", "D_1_2", " START_NAME=TOP\n END_NAME=GND\n"),
        ];
        let mut out = Sample(BTreeMap::new());
        out.set("matrix/matrix", &matrix.concat());
        out.set("misc/info", "JOB_NAME=sample\nODB_VERSION_MAJOR=7\n");
        out.set(
            "steps/pcb/profile",
            "S P 0\nOB 0 0 I\nOS 0 2\nOS 3 2\nOS 3 0\nOS 0 0\nOE\nSE\n",
        );
        out.set(
            "steps/pcb/eda/data",
            "HDR any\nLYR top gnd bot d_1_3 smt spt\nNET GND\nNET SIG\n\
             PKG R0402 .04 0 0 1 1\nPIN 1 S 0 0 0 E S\nPIN 2 S 0 0 0 E S\n\
             PKG SOT 0.1 0 0 1 1\nPIN A S 0 0 0 E S\n",
        );
        out.layer(
            "comp_+_top/components",
            "@0 .comp_mount_type\nCMP 0 1.05 1 90 N R1 RES-10K;0=1\nPRP VALUE '10k'\nPRP Rating '0.1 W'\n\
             TOP 0 1 1 0 N 0 0 1\nTOP 1 1.1 1 0 N 1 0 2\n",
        );
        out.layer(
            "comp_+_bot/components",
            "CMP 1 2 1 90 M U1 SOT-X\nTOP 0 2 1 0 M 1 1 A\n",
        );
        out.layer("sst/features", "$0 r5\nL 0 0 1 0 0 P 0\n");
        out.layer(
            "top/features",
            "$0 rect40x60\n$1 r24\n$2 r10\nP 1 1 0 P 0 0\nP 1.1 1 0 P 0 0\nP 1.5 1.5 1 P 0 0\nL 1.1 1 1.5 1.5 2 P 0\n",
        );
        out.layer("gnd/features", "$0 r24\nP 1.5 1.5 0 P 0 0\n");
        out.layer(
            "bot/features",
            "$0 r24\n$1 rect40x60\nP 1.5 1.5 0 P 0 0\nP 2 1 1 P 0 1\n",
        );
        out.layer(
            "smt/features",
            "$0 rect44x64\nP 1 1 0 P 0 0\nP 1.1 1 0 P 0 0\n",
        );
        out.layer("smb/features", "$0 rect44x64\nP 2 1 0 P 0 1\n");
        out.layer(
            "spt/features",
            "$0 rect40x60\nP 1 1 0 P 0 0\nP 1.1 1 0 P 0 0\n",
        );
        out.layer("spb/features", "$0 rect40x60\nP 2 1 0 P 0 1\n");
        out.layer(
            "d_1_3/features",
            "@0 .drill\n$0 r12\nP 1.5 1.5 0 P 0 0;0=2\n",
        );
        out
    }

    fn set(&mut self, path: &str, text: &str) {
        self.0.insert(path.to_owned(), text.to_owned());
    }

    fn layer(&mut self, path: &str, text: &str) {
        self.set(&format!("{LAYERS}/{path}"), text);
    }

    /// Lines at the end of a file of a layer
    fn add(&mut self, path: &str, text: &str) {
        let file = self.0.entry(format!("{LAYERS}/{path}")).or_default();
        file.push_str(text);
    }

    fn change(&mut self, path: &str, from: &str, to: &str) {
        let text = self.0.get_mut(path).unwrap();
        assert!(text.contains(from), "{path}: {from}");
        *text = text.replace(from, to);
    }

    fn files(&self) -> MemFiles {
        let files = self.0.iter();
        MemFiles(
            files
                .map(|(k, v)| (k.clone(), v.clone().into_bytes()))
                .collect(),
        )
    }

    fn read(&self) -> Imported {
        super::read(&self.files(), "", "job.zip").unwrap()
    }

    fn layout(&self) -> Layout {
        layout(self.read())
    }

    fn notes(&self) -> Vec<String> {
        let notes = self.read().notes;
        notes
            .into_iter()
            .map(|n| format!("{}: {}", n.at, n.message))
            .collect()
    }
}

fn layout(imported: Imported) -> Layout {
    let board = imported.design.boards.into_iter().next().unwrap();
    board.layout.unwrap()
}

/// The roles of a list of layers, as a dump writes them
fn roles(list: &[LayerSet]) -> Vec<String> {
    let role = |l: &LayerSet| match l.covers {
        Covers::One(role) => role.dumped(),
        ref other => panic!("{other:?}"),
    };
    list.iter().map(role).collect()
}

/// A line of the format goes up with y, the model down; and without a unit the numbers are inches and mils
#[test]
fn the_frame_and_the_units() {
    let board = Sample::new().layout();
    let track = &board.tracks[0];
    assert_eq!(track.start, Pt::new(INCH * 11 / 10, -INCH));
    assert_eq!(track.end, Pt::new(INCH * 3 / 2, -INCH * 3 / 2));
    assert_eq!(track.width, 10 * MIL);

    let mut metric = Sample::new();
    metric.change("misc/info", "JOB_NAME", "UNITS=MM\nJOB_NAME");
    let track = &metric.layout().tracks[0];
    assert_eq!(track.start, Pt::new(1_100_000, -1_000_000));
    assert_eq!(track.width, 10_000);
}

#[test]
fn parts_with_their_side_and_angle() {
    let board = Sample::new().layout();
    let [r1, u1] = &board.footprints[..] else {
        panic!("{:?}", board.footprints);
    };
    assert_eq!((r1.reference.as_str(), r1.side), ("R1", Side::Front));
    // 90 degrees clockwise
    assert_eq!(r1.rotation, 270.0);
    assert_eq!((r1.lib_id.as_str(), r1.value.as_str()), ("R0402", "10k"));
    assert_eq!(r1.attrs.mount.as_deref(), Some("smd"));
    let fields: Vec<&str> = r1.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(fields, ["Part Name", "Rating"]);
    assert_eq!((u1.reference.as_str(), u1.side), ("U1", Side::Back));
    assert_eq!((u1.at, u1.rotation), (Pt::new(2 * INCH, -INCH), 270.0));

    // At another angle the two sides differ: the top turns against the sign, the bottom with it and half a turn
    let mut turned = Sample::new();
    turned.change(
        &format!("{LAYERS}/comp_+_top/components"),
        "1 90 N",
        "1 30 N",
    );
    turned.change(
        &format!("{LAYERS}/comp_+_bot/components"),
        "1 90 M",
        "1 30 M",
    );
    let angles: Vec<f64> = turned
        .layout()
        .footprints
        .iter()
        .map(|f| f.rotation)
        .collect();
    assert_eq!(angles, [330.0, 210.0]);
}

/// Without links from the features the place tells which pad is that of a pin
#[test]
fn pads_by_their_place() {
    let board = Sample::new().layout();
    assert_eq!(board.pads.len(), 3);
    let pad = &board.pads[0];
    assert_eq!(
        (pad.number.as_str(), pad.net_name.as_deref()),
        ("1", Some("GND"))
    );
    assert_eq!((pad.shape.as_str(), pad.kind.as_str()), ("rect", "smd"));
    assert_eq!((pad.at, pad.rotation), (Pt::new(INCH, -INCH), 0.0));
    assert_eq!(pad.size, Pt::new(40 * MIL, 60 * MIL));
    assert_eq!(pad.solder_mask_margin, Some(2 * MIL));
    assert_eq!(pad.solder_paste_margin, Some(0));
    assert_eq!(
        roles(&pad.layers),
        ["paste:front", "mask:front", "copper:front"]
    );
    // A quarter clockwise, on the bottom
    let pad = &board.pads[2];
    assert_eq!((pad.number.as_str(), pad.rotation), ("A", 270.0));
    assert_eq!(
        roles(&pad.layers),
        ["copper:back", "mask:back", "paste:back"]
    );
}

#[test]
fn links_go_before_places() {
    let mut job = Sample::new();
    // The second pad of the layer is said to be that of pin 1, and the line a part of GND
    job.change(
        "steps/pcb/eda/data",
        "NET SIG\n",
        "SNT TOP T 0 0\nFID C 0 1\nSNT TRC\nFID C 0 3\nNET SIG\nSNT TOP T 0 1\nFID C 0 0\nSNT VIA\nFID C 0 2\n",
    );
    let board = job.layout();
    let offset = |i: usize| board.pads[i].details.drill_offset;
    assert_eq!(offset(0), Some(Pt::new(INCH / 10, 0)));
    assert_eq!(offset(1), Some(Pt::new(-INCH / 10, 0)));
    assert_eq!(board.tracks[0].net_name.as_deref(), Some("GND"));
    assert_eq!(board.vias[0].net_name.as_deref(), Some("SIG"));
}

#[test]
fn copper_that_the_job_puts_on_no_net_is_a_drawing() {
    let mut job = Sample::new();
    job.change(
        "steps/pcb/eda/data",
        "NET SIG\n",
        "NET SIG\nSNT TOP T 0 0\nFID C 0 0\n",
    );
    let board = job.layout();
    assert!(board.tracks.is_empty());
    let on_top = |s: &&Shape| s.layer.role == LayerRole::parse("copper:front").unwrap();
    assert_eq!(board.graphics.iter().filter(on_top).count(), 1);
}

#[test]
fn vias_with_their_span() {
    let mut job = Sample::new();
    job.add("d_1_2/features", "$0 r8\nP 0.5 0.5 0 P 0 0\n");
    for layer in ["top", "gnd"] {
        job.add(&format!("{layer}/features"), "$9 r20\nP 0.5 0.5 9 P 0 0\n");
    }
    // An opening of the top mask over the first via
    job.add("smt/features", "$9 r24\nP 1.5 1.5 9 P 0 0\n");
    let board = job.layout();
    // In the order of their places
    let [blind, through] = &board.vias[..] else {
        panic!("{:?}", board.vias);
    };
    assert_eq!((through.drill, through.size), (12 * MIL, 24 * MIL));
    assert_eq!(through.at, Pt::new(INCH * 3 / 2, -INCH * 3 / 2));
    let ends = |via: &Via| {
        via.layers
            .iter()
            .map(|l| l.role.dumped())
            .collect::<Vec<_>>()
    };
    assert_eq!(ends(through), ["copper:front", "copper:back"]);
    assert_eq!(
        (through.kind.as_str(), blind.kind.as_str()),
        ("through", "blind")
    );
    assert_eq!(ends(blind), ["copper:front", "copper:1"]);
    assert_eq!((blind.drill, blind.size), (8 * MIL, 20 * MIL));
    let tented = |via: &Via| (via.cover.tented_front, via.cover.tented_back);
    assert_eq!(tented(through), (Some(false), Some(true)));
    assert_eq!(tented(blind), (Some(true), Some(true)));
    // Nothing says whether the vias are filled
    assert!(!board.states.has(BoardData::ViaFill));
}

#[test]
fn how_a_via_is_filled() {
    let mut job = Sample::new();
    job.layer(
        "d_1_3/features",
        "@0 .drill\n@1 .ipc_via_type_top\n&0 7\n$0 r12\nP 1.5 1.5 0 P 0 0;0=2,1=0\n",
    );
    let board = job.layout();
    let cover = board.vias[0].cover;
    assert_eq!((cover.filled, cover.capped), (Some(true), Some(true)));
    assert_eq!(cover.plugged, Some(false));
    assert!(board.states.has(BoardData::ViaFill));
}

#[test]
fn holes_of_the_board_and_slots() {
    let mut job = Sample::new();
    // A hole without copper, a plated slot drawn as a line that goes up, and one as an oval
    job.add(
        "d_1_3/features",
        "$1 r100\n$2 oval40x20\nP 0.2 0.2 1 P 0 0;0=1\nL 2.5 0.5 2.5 0.6 0 P 0;0=0\nP 2.5 1.5 2 P 0 0;0=0\n",
    );
    let board = job.layout();
    assert_eq!(board.vias.len(), 1);
    // The holes of the board come before the parts, in the order of their places
    let [plain, oval, slot, ..] = &board.pads[..] else {
        panic!("{:?}", board.pads);
    };
    assert_eq!(plain.kind, "np_thru_hole");
    assert_eq!(plain.drill, Some(Pt::new(100 * MIL, 100 * MIL)));
    assert_eq!((slot.kind.as_str(), slot.rotation), ("thru_hole", 90.0));
    assert_eq!(slot.drill, Some(Pt::new(112 * MIL, 12 * MIL)));
    assert_eq!(slot.at, Pt::new(INCH * 5 / 2, -INCH * 55 / 100));
    assert_eq!(oval.drill, Some(Pt::new(40 * MIL, 20 * MIL)));
    let owner = board.footprint(plain.footprint);
    assert!(owner.reference.is_empty() && owner.attrs.board_only);
    assert!(board.states.has(BoardData::Drills));
}

#[test]
fn a_hole_at_a_pin_is_that_of_its_pad() {
    let mut job = Sample::new();
    job.change("steps/pcb/eda/data", "PIN A S", "PIN A T");
    job.add("d_1_3/features", "P 2 1 0 P 0 0;0=0\n");
    let board = job.layout();
    let pad = &board.pads[2];
    assert_eq!(
        (pad.kind.as_str(), pad.drill),
        ("thru_hole", Some(Pt::new(12 * MIL, 12 * MIL)))
    );
    assert_eq!(board.vias.len(), 1);
}

#[test]
fn a_drill_from_a_layer_that_is_not_there() {
    let mut job = Sample::new();
    job.change(
        "matrix/matrix",
        "START_NAME=TOP\n END_NAME=GND",
        "START_NAME=LOST\n END_NAME=GND",
    );
    job.add("d_1_2/features", "$0 r8\nP 0.5 0.5 0 P 0 0\n");
    let board = job.layout();
    assert_eq!(board.vias.len(), 1);
    assert!(!board.states.has(BoardData::Drills));
}

const SQUARE_WITH_HOLE: &str = "S P 0\nOB 0 0 I\nOS 0 1\nOS 1 1\nOS 1 0\nOS 0 0\nOE\n\
    OB .25 .25 H\nOS .75 .25\nOS .75 .75\nOS .25 .75\nOS .25 .25\nOE\nSE\n";

/// The area a zone fills, in square inches
fn filled(zone: &Zone) -> f64 {
    let corners: Vec<Pt> = zone.fills[0].corners().collect();
    let next = corners.iter().cycle().skip(1);
    let twice = corners.iter().zip(next);
    let twice: f64 = twice
        .map(|(a, b)| a.x as f64 * b.y as f64 - b.x as f64 * a.y as f64)
        .sum();
    twice.abs() / 2.0 / (INCH as f64).powi(2)
}

/// The area of a circle, both in inches
fn circle(diameter: f64) -> f64 {
    std::f64::consts::PI / 4.0 * diameter.powi(2)
}

#[test]
fn an_area_with_a_hole_and_its_net() {
    let mut job = Sample::new();
    job.add("gnd/features", SQUARE_WITH_HOLE);
    job.change(
        "steps/pcb/eda/data",
        "NET SIG\n",
        "SNT PLN S E 0\nFID C 1 1\nNET SIG\n",
    );
    let board = job.layout();
    let zone = &board.zones[0];
    assert_eq!(zone.net_name.as_deref(), Some("GND"));
    assert!(zone.filled && board.states.has(BoardData::Fills));
    let inches = filled(zone);
    assert!((inches - 0.75).abs() < 1e-9, "{inches}");
    // What the tool drew is not in the job
    assert!(!board.states.has(BoardData::Zones));
}

#[test]
fn copper_is_taken_away_from_what_was_drawn_before() {
    let cleared = "P 0.1 0.1 0 N 0 0\n";
    for (text, wanted) in [
        ([SQUARE_WITH_HOLE, cleared], 0.75 - circle(0.024)),
        ([cleared, SQUARE_WITH_HOLE], 0.75),
    ] {
        let mut job = Sample::new();
        job.add("gnd/features", &text.concat());
        let board = job.layout();
        assert_eq!(board.zones.len(), 1);
        let got = filled(&board.zones[0]);
        assert!((got - wanted).abs() < 1e-5, "{got} {wanted}");
        assert!(board.states.has(BoardData::Fills) && board.states.has(BoardData::Copper));
    }
}

/// The model has a pad or a track only as a whole
#[test]
fn a_pad_that_is_cut_leaves_the_copper_unstated() {
    let mut job = Sample::new();
    job.add("gnd/features", "P 1.51 1.5 0 N 0 0\n");
    let board = job.layout();
    assert!(!board.states.has(BoardData::Fills) && !board.states.has(BoardData::Copper));
    let notes = job.notes();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("layer GND: 1 pads or tracks")),
        "{notes:?}"
    );
}

const NEGATIVE: [&str; 3] = [
    "matrix/matrix",
    "NAME=GND\n}",
    "NAME=GND\n POLARITY=NEGATIVE\n}",
];

/// The plane is the board less the clearance of the via and the thermal of the pin, whose net it has
#[test]
fn a_negative_layer_is_a_plane() {
    let mut job = Sample::new();
    let [path, from, to] = NEGATIVE;
    job.change(path, from, to);
    job.change("steps/pcb/eda/data", "PIN A S", "PIN A T");
    job.add("d_1_3/features", "P 2 1 0 P 0 0;0=0\n");
    job.add("gnd/features", "$1 ths60x40x45x4x10\nP 2 1 1 P 0 0\n");
    let board = job.layout();
    let [plane] = &board.zones[..] else {
        panic!("{:?}", board.zones);
    };
    assert_eq!(plane.net_name.as_deref(), Some("SIG"));
    assert!(plane.on(LayerRole::parse("copper:1").unwrap()));
    let thermal = circle(0.06) - circle(0.04) - 4.0 * 0.01 * 0.01;
    let (got, wanted) = (filled(plane), 6.0 - circle(0.024) - thermal);
    assert!((got - wanted).abs() < 2e-5, "{got} {wanted}");
    assert!(board.states.has(BoardData::Fills) && board.states.has(BoardData::Copper));
}

#[test]
fn a_negative_layer_that_is_not_known() {
    let [path, from, to] = NEGATIVE;
    let why = |job: &Sample| {
        let board = job.layout();
        assert!(board.zones.is_empty() && !board.states.has(BoardData::Fills));
        let notes = job.notes();
        let told = "layer GND: a negative layer whose copper is not known: ";
        let mut told = notes.iter().filter_map(|n| n.strip_prefix(told));
        told.next()
            .unwrap_or_else(|| panic!("{notes:?}"))
            .to_owned()
    };
    // Both pins of R1 go through the plane without a clearance
    let mut job = Sample::new();
    job.change(path, from, to);
    job.change(
        "steps/pcb/eda/data",
        "PIN 1 S 0 0 0 E S\nPIN 2 S",
        "PIN 1 T 0 0 0 E S\nPIN 2 T",
    );
    job.add("d_1_3/features", "P 1 1 0 P 0 0;0=0\nP 1.1 1 0 P 0 0;0=0\n");
    assert_eq!(
        why(&job),
        "one piece of its copper joins several nets (GND, SIG)"
    );

    let mut job = Sample::new();
    job.change(path, from, to);
    job.add("gnd/features", "$1 odd_shape\nP 1 1 1 P 0 0\n");
    assert_eq!(why(&job), "a feature has a symbol that is not known");

    let mut job = Sample::new();
    job.change(path, from, to);
    job.set("steps/pcb/profile", "");
    assert_eq!(
        why(&job),
        "the step has no outline to take its features from"
    );
}

/// A job that draws its texts with lines names the text each line is a part of
#[test]
fn texts_drawn_as_lines() {
    let mut job = Sample::new();
    // `R1` as an upright and a slanted line, `7` twice, far apart, and a text without a digit
    job.layer(
        "sst/features",
        "$0 r5\n@0 .string\n&0 R1\n&1 7\n&2 on\nL 1 1.2 1 1.24 0 P 0;0=0\nL 1.03 1.2 1.05 1.24 0 P 0;0=0\n\
         L 2 1.2 2 1.25 0 P 0;0=1\nL 2.5 1.2 2.5 1.25 0 P 0;0=1\nL 0.5 0.5 0.6 0.53 0 P 0;0=2\nL 0 0 1 0 0 P 0\n",
    );
    let board = job.layout();
    assert!(board.states.has(BoardData::Texts));
    let r1 = board.footprints.iter().find(|f| f.reference == "R1");
    let [own] = &r1.unwrap().texts[..] else {
        panic!("{:?}", r1.unwrap().texts);
    };
    assert_eq!((own.text.as_str(), own.mirrored), ("R1", false));
    assert_eq!(own.at, Pt::new(1_025 * MIL, -1_220 * MIL));
    let mut others: Vec<(&str, i64)> = board
        .texts
        .iter()
        .map(|t| (t.text.as_str(), t.size))
        .collect();
    others.sort();
    assert_eq!(others, [("7", 50 * MIL), ("7", 50 * MIL), ("on", 0)]);
    let lines = board
        .graphics
        .iter()
        .filter(|s| s.layer.kind() == LayerKind::Silk);
    assert_eq!(lines.count(), 6, "the lines stay");

    // Lines that name no text may be one
    assert!(!Sample::new().layout().states.has(BoardData::Texts));
}

/// The silkscreen is stated when each side with parts has one that is read whole, and never whose it is
#[test]
fn silk_is_stated_without_its_parts() {
    let states = |bottom: Option<&str>| {
        let mut job = Sample::new();
        job.change(
            "matrix/matrix",
            "SOLDER_PASTE\n NAME=SPB",
            "SILK_SCREEN\n NAME=SSB",
        );
        if let Some(text) = bottom {
            job.layer("ssb/features", text);
        }
        job.layout().states
    };
    let whole = states(Some("$0 r5\nL 0 0 1 0 0 P 0\n"));
    assert!(whole.has(BoardData::Silk) && !whole.has(BoardData::PartSilk));
    for bottom in [
        None,
        Some("$0 r5\nL 0 0 1 0 0 N 0\n"),
        Some("$0 odd_shape\nP 1 1 0 P 0 0\n"),
    ] {
        assert!(!states(bottom).has(BoardData::Silk), "{bottom:?}");
    }
    // The sample has a part on the bottom and no silkscreen there
    assert!(!Sample::new().layout().states.has(BoardData::Silk));
}

/// A symbol that is not known is never taken for a pad without copper
#[test]
fn a_symbol_that_is_not_known() {
    let mut job = Sample::new();
    job.change(
        &format!("{LAYERS}/top/features"),
        "$0 rect40x60",
        "$0 odd_shape",
    );
    let board = job.layout();
    assert!(!board.states.has(BoardData::Pads) && board.states.has(BoardData::Positions));
    let notes = job.notes();
    assert!(
        notes.iter().any(|n| n.starts_with("symbol odd_shape")),
        "{notes:?}"
    );

    let mut job = Sample::new();
    job.change(&format!("{LAYERS}/top/features"), "$2 r10", "$2 odd_shape");
    assert!(!job.layout().states.has(BoardData::Copper));
}

#[test]
fn a_mask_and_a_stencil_with_shapes_of_their_own() {
    let mut job = Sample::new();
    // One opening over both pads of R1, and four small ones of the stencil on its first pad
    job.layer("smt/features", "$0 rect200x80\nP 1.05 1 0 P 0 0\n");
    job.layer(
        "spt/features",
        "$0 r8\nP .99 .99 0 P 0 0\nP 1.01 .99 0 P 0 0\nP .99 1.01 0 P 0 0\nP 1.01 1.01 0 P 0 0\n",
    );
    let board = job.layout();
    let layers = |i: usize| roles(&board.pads[i].layers);
    assert_eq!(layers(0), ["paste:front", "mask:front", "copper:front"]);
    assert_eq!(layers(1), ["mask:front", "copper:front"]);
    assert_eq!(board.pads[0].solder_mask_margin, None);
    assert!(board.states.has(BoardData::Mask) && board.states.has(BoardData::Paste));
}

#[test]
fn layers_that_are_not_in_the_job() {
    let mut job = Sample::new();
    for layer in ["smb", "spt"] {
        job.0.remove(&format!("{LAYERS}/{layer}/features"));
    }
    job.0.remove("steps/pcb/profile");
    let states = job.layout().states;
    for data in [
        BoardData::Mask,
        BoardData::Paste,
        BoardData::Outline,
        BoardData::Stackup,
    ] {
        assert!(!states.has(data), "{data:?}");
    }
    for data in [
        BoardData::Positions,
        BoardData::Pads,
        BoardData::Copper,
        BoardData::Nets,
    ] {
        assert!(states.has(data), "{data:?}");
    }

    // A copper layer without a file is not one without copper
    let mut job = Sample::new();
    job.0.remove(&format!("{LAYERS}/gnd/features"));
    assert!(!job.layout().states.has(BoardData::Copper));
}

#[test]
fn arcs_of_tracks_and_of_the_edge() {
    let mut job = Sample::new();
    // A quarter clockwise to the eye from the left of its centre to above it
    job.add("top/features", "A 0 1 1 2 1 1 2 P 0 Y\n");
    job.set(
        "steps/pcb/profile",
        "S P 0\nOB 0 0 I\nOS 0 2\nOC 2 2 1 2 Y\nOS 2 0\nOS 0 0\nOE\nOB 1.5 1 H\nOC 1.5 1 1 1 Y\nOE\nSE\n",
    );
    let board = job.layout();
    let arc = board.tracks.iter().find(|t| t.mid.is_some()).unwrap();
    let near = |p: Pt, x: f64, y: f64| {
        let (x, y) = (x * INCH as f64, y * INCH as f64);
        (p.x as f64 - x).hypot(p.y as f64 - y) < 2_000.0
    };
    let eighth = 0.5_f64.sqrt();
    assert!(
        near(arc.mid.unwrap(), 1.0 - eighth, -1.0 - eighth),
        "{arc:?}"
    );
    let arcs: Vec<[Pt; 3]> = board
        .outline()
        .filter_map(|s| match s.geom {
            Geom::Arc { start, mid, end } => Some([start, mid, end]),
            _ => None,
        })
        .collect();
    // The top edge, and the round cutout in two halves
    assert_eq!(arcs.len(), 3);
    assert!(near(arcs[0][1], 1.0, -3.0), "{arcs:?}");
    assert!(
        near(arcs[1][1], 1.0, -1.5) && near(arcs[2][1], 1.0, -0.5),
        "{arcs:?}"
    );
    assert_eq!(board.outline().count(), 6);
    assert!(board.states.has(BoardData::Outline));
}

#[test]
fn a_panel_gives_its_board_once() {
    let mut job = Sample::new();
    job.change(
        "matrix/matrix",
        "STEP {",
        "STEP {\n COL=2\n NAME=PANEL\n}\nSTEP {",
    );
    job.set(
        "steps/panel/stephdr",
        "STEP-REPEAT {\n NAME=PCB\n X=0\n Y=0\n DX=4\n DY=3\n NX=3\n NY=2\n}\n",
    );
    assert_eq!(job.layout().footprints.len(), 2);
    let notes = job.notes();
    let told = "step panel: a panel with `pcb` 3 × 2 times; the board is read once";
    assert!(notes.iter().any(|n| n == told), "{notes:?}");
}

#[test]
fn members_packed_with_compress() {
    let job = Sample::new();
    let mut files = job.files();
    let path = format!("{LAYERS}/top/features");
    let text = files.0.remove(&path).unwrap();
    files.0.insert(format!("{path}.Z"), pack(&text, 16));
    let packed = super::read(&files, "", "job.zip").unwrap();
    assert_eq!(layout(packed), job.layout());

    files
        .0
        .insert(format!("{path}.Z"), b"no such file".to_vec());
    let error = super::read(&files, "", "job.zip").unwrap_err().to_string();
    assert!(error.contains("layers/TOP/features"), "{error}");
}

#[test]
fn what_is_no_job() {
    let error = |job: &Sample| {
        let read = super::read(&job.files(), "", "job.zip");
        read.unwrap_err().to_string()
    };
    let mut job = Sample::new();
    job.set("matrix/matrix", "STEP {\n NAME=PCB\n}\n");
    assert!(
        error(&job).contains("the matrix lists no layers"),
        "{}",
        error(&job)
    );
    let matrix = row(1, "SIGNAL", "TOP", "");
    job.set("matrix/matrix", &matrix);
    assert!(error(&job).contains("the matrix lists no step"));
    job.0.remove("matrix/matrix");
    assert!(error(&job).contains("no matrix/matrix"));
}

/// Every file of a job cut and with words changed: an error, or a board that a dump writes and reads back
/// The parts that the broken files are tried in, side by side
const BROKEN_PARTS: usize = 4;

/// Every file of the sample cut off after each line, and with each word replaced; every fourth of them from `part` on
fn broken_files_never_panic(part: usize) {
    let mut number = 0;
    let mut whole = Sample::new();
    whole.add("gnd/features", SQUARE_WITH_HOLE);
    whole.add(
        "top/features",
        "A 0 1 1 2 1 1 2 P 0 Y\nA 0 1 0 1 1 1 2 P 0 N\n",
    );
    whole.change(
        "steps/pcb/eda/data",
        "NET SIG\n",
        "SNT TOP T 0 0\nFID C 0 0\nNET SIG\n",
    );
    let words = [
        "-1",
        "99999999999999999999",
        "1e300",
        "NaN",
        "é",
        ";",
        "'",
        "{",
        "N",
        "",
    ];
    for (path, text) in whole.0.clone() {
        let lines: Vec<&str> = text.lines().collect();
        let mut broken = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            broken.push(lines[..i].join("\n"));
            let parts: Vec<&str> = line.split(' ').collect();
            for at in 0..parts.len() {
                for word in words {
                    let mut parts = parts.clone();
                    parts[at] = word;
                    let line = parts.join(" ");
                    let mut lines = lines.clone();
                    lines[i] = &line;
                    broken.push(lines.join("\n"));
                }
            }
        }
        for text in broken {
            number += 1;
            if number % BROKEN_PARTS != part {
                continue;
            }
            let mut job = Sample(whole.0.clone());
            job.set(&path, &text);
            let Ok(imported) = super::read(&job.files(), "", "job.zip") else {
                continue;
            };
            let written = dump::write(&imported.design);
            let back = dump::read(&written).unwrap_or_else(|e| panic!("{path}: {e}\n{text}"));
            assert_eq!(dump::write(&back), written, "{path}\n{text}");
        }
    }
}

#[test]
fn broken_files_first_part() {
    broken_files_never_panic(0);
}

#[test]
fn broken_files_second_part() {
    broken_files_never_panic(1);
}

#[test]
fn broken_files_third_part() {
    broken_files_never_panic(2);
}

#[test]
fn broken_files_fourth_part() {
    broken_files_never_panic(3);
}
