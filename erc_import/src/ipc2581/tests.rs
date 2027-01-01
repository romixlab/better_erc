//! Small made-up boards through the whole importer

use super::*;
use erc_model::MemFiles;
use erc_model::layout::{Footprint, Geom, LayerKind, Pad, Pt, Side, Stated};

/// A document of these parts; the lengths in them are in `units`
fn document(units: &str, content: &str, cad: &str, rest: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
        <IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581"><Content>{content}</Content>{rest}
        <Ecad name="Design"><CadHeader units="{units}"/><CadData>{cad}</CadData></Ecad></IPC-2581>"#
    )
}

fn import(text: &str) -> Result<Imported, ImportError> {
    let files = MemFiles::default().with("board.xml", text);
    let source = Source::new("board.xml", &files);
    Ipc2581Importer.import(&source, &ImportOptions::default())
}

fn layout(text: &str) -> Layout {
    let imported = import(text).unwrap();
    let board = imported.design.boards.into_iter().next().unwrap();
    board.layout.unwrap()
}

fn layer(name: &str, function: &str, side: &str) -> String {
    format!(
        r#"<Layer name="{name}" layerFunction="{function}" side="{side}" polarity="POSITIVE"/>"#
    )
}

/// Two copper layers with a mask, a stencil and a drawing on each side, and a layer for the holes
fn layers() -> String {
    let all = [
        layer("TOP", "CONDUCTOR", "TOP"),
        layer("BOT", "CONDUCTOR", "BOTTOM"),
        layer("MT", "SOLDERMASK", "TOP"),
        layer("MB", "SOLDERMASK", "BOTTOM"),
        layer("PT", "PASTEMASK", "TOP"),
        layer("PB", "PASTEMASK", "BOTTOM"),
        layer("ST", "SILKSCREEN", "TOP"),
        layer("SB", "SILKSCREEN", "BOTTOM"),
        layer("DR", "DRILL", "ALL"),
    ];
    all.concat()
}

fn feature(layer: &str, sets: &str) -> String {
    format!(r#"<LayerFeature layerRef="{layer}">{sets}</LayerFeature>"#)
}

fn board(layers: &str, step: &str) -> String {
    let cad = format!(r#"{layers}<Step name="board">{step}</Step>"#);
    document("MILLIMETER", "", &cad, "")
}

/// A board with one thing of each kind, its lengths written in a unit of this many millimetres
fn small(units: &str, unit: f64) -> String {
    let n = |mm: f64| (mm / unit).to_string();
    let at = |tag: &str, x: f64, y: f64| format!(r#"<{tag} x="{}" y="{}"/>"#, n(x), n(y));
    let entry =
        |id: &str, shape: String| format!(r#"<EntryStandard id="{id}">{shape}</EntryStandard>"#);
    let round = |id: &str, d: f64| entry(id, format!(r#"<Circle diameter="{}"/>"#, n(d)));
    let rect = |id: &str, w: f64, h: f64| {
        let shape = format!(r#"<RectCenter width="{}" height="{}"/>"#, n(w), n(h));
        entry(id, shape)
    };
    let shapes = [
        round("C8", 0.8),
        round("C9", 0.9),
        rect("PAD", 1.0, 2.0),
        rect("OPEN", 1.1, 2.1),
        rect("PASTE", 0.9, 1.9),
    ];
    let content = format!(
        r#"<StepRef name="board"/><DictionaryStandard units="{units}">{}</DictionaryStandard>"#,
        shapes.concat()
    );
    let pad = |x: f64, y: f64, shape: &str, pin: &str| {
        let place = at("Location", x, y);
        format!(r#"<Pad>{place}<StandardPrimitiveRef id="{shape}"/>{pin}</Pad>"#)
    };
    let pin = |number: u32| format!(r#"<PinRef componentRef="R1" pin="{number}"/>"#);
    let set = |attributes: &str, inner: String| format!("<Set {attributes}>{inner}</Set>");
    let line = |[a, b, c, d]: [f64; 4], width: f64| {
        let ends = format!(
            r#"startX="{}" startY="{}" endX="{}" endY="{}""#,
            n(a),
            n(b),
            n(c),
            n(d)
        );
        let width = format!(r#"<LineDesc lineWidth="{}" lineEnd="ROUND"/>"#, n(width));
        (ends, width)
    };
    let (ends, width) = line([11.0, 20.0, 20.0, 20.0], 0.25);
    let track = format!("<Features><Line {ends}>{width}</Line></Features>");
    let (ends, width) = line([20.0, 20.0, 22.0, 22.0], 0.25);
    let center = format!(
        r#"centerX="{}" centerY="{}" clockwise="false""#,
        n(20.0),
        n(22.0)
    );
    let arc = format!("<Features><Arc {ends} {center}>{width}</Arc></Features>");
    let (ends, width) = line([9.0, 23.0, 10.0, 24.0], 0.15);
    let letters = format!(
        r#"<NonstandardAttribute name="TEXT" value="R1" type="STRING"/><Features><Line {ends}>{width}</Line></Features>"#
    );
    let outline = |corners: &[(f64, f64)]| {
        let steps = corners[1..]
            .iter()
            .map(|(x, y)| at("PolyStepSegment", *x, *y));
        at("PolyBegin", corners[0].0, corners[0].1) + &steps.collect::<String>()
    };
    let edge = outline(&[
        (0.0, 0.0),
        (50.0, 0.0),
        (50.0, 40.0),
        (0.0, 40.0),
        (0.0, 0.0),
    ]);
    let pour = outline(&[
        (15.0, 5.0),
        (25.0, 5.0),
        (25.0, 15.0),
        (15.0, 15.0),
        (15.0, 5.0),
    ]);
    let hole = outline(&[
        (18.0, 8.0),
        (20.0, 8.0),
        (20.0, 10.0),
        (18.0, 10.0),
        (18.0, 8.0),
    ]);
    let pour = format!(
        "<Features><Contour><Polygon>{pour}</Polygon><Cutout>{hole}</Cutout></Contour></Features>"
    );
    let bore = |x: f64, y: f64, d: f64, plating: &str| {
        format!(
            r#"<Hole name="H" diameter="{}" platingStatus="{plating}" plusTol="0" minusTol="0" x="{}" y="{}"/>"#,
            n(d),
            n(x),
            n(y)
        )
    };
    let via = set(r#"net="GND" padUsage="VIA""#, pad(20.0, 20.0, "C8", ""));
    let both = |x: f64, shape: &str| pad(x - 1.0, 20.0, shape, "") + &pad(x + 1.0, 20.0, shape, "");
    let features = [
        feature(
            "TOP",
            &[
                set(r#"net="VCC""#, pad(9.0, 20.0, "PAD", &pin(1))),
                set(
                    r#"net="GND""#,
                    pad(11.0, 20.0, "PAD", &pin(2)) + &track + &arc,
                ),
                via.clone(),
            ]
            .concat(),
        ),
        feature(
            "BOT",
            &[
                via,
                set(r#"net="GND""#, pad(31.0, 20.0, "PAD", "") + &pour),
                set(r#"net="VCC""#, pad(29.0, 20.0, "PAD", "")),
            ]
            .concat(),
        ),
        feature("MT", &set("", both(10.0, "OPEN"))),
        feature(
            "MB",
            &set("", both(30.0, "OPEN") + &pad(20.0, 20.0, "C9", "")),
        ),
        feature("PT", &set("", both(10.0, "PASTE"))),
        feature("PB", &set("", both(30.0, "PASTE"))),
        feature("ST", &set(r#"componentRef="R1""#, letters)),
        feature("SB", ""),
        feature(
            "DR",
            &[
                set(r#"net="GND""#, bore(20.0, 20.0, 0.4, "VIA")),
                set("", bore(5.0, 5.0, 3.0, "NONPLATED")),
            ]
            .concat(),
        ),
    ];
    let of_package = |number: u32, x: f64| {
        let place = at("Location", x, 0.0);
        format!(
            r#"<Pin number="{number}" type="SURFACE" electricalType="ELECTRICAL">{place}</Pin>"#
        )
    };
    let component = |name: &str, layer: &str, x: f64, turn: &str| {
        let place = at("Location", x, 20.0);
        format!(
            r#"<Component refDes="{name}" packageRef="R_0603" layerRef="{layer}" part="RES" mountType="SMT">{turn}{place}</Component>"#
        )
    };
    let circle = at("PolyBegin", 25.0, 30.0)
        + &format!(
            r#"<PolyStepCurve x="{}" y="{}" centerX="{}" centerY="{}" clockwise="true"/>"#,
            n(25.0),
            n(30.0),
            n(24.0),
            n(30.0)
        );
    let step = [
        format!("<Profile><Polygon>{edge}</Polygon><Cutout>{circle}</Cutout></Profile>"),
        format!(
            r#"<Package name="R_0603" type="OTHER">{}{}</Package>"#,
            of_package(1, -1.0),
            of_package(2, 1.0)
        ),
        component("R1", "TOP", 10.0, ""),
        component("R2", "BOT", 30.0, r#"<Xform rotation="0" mirror="true"/>"#),
        features.concat(),
    ];
    let stacked = |name: &str, thickness: f64| {
        let thickness = n(thickness);
        format!(r#"<StackupLayer layerOrGroupRef="{name}" thickness="{thickness}"/>"#)
    };
    let cad = format!(
        r#"{}{}<Stackup><StackupGroup>{}{}{}</StackupGroup></Stackup><Step name="board">{}</Step>"#,
        layers(),
        layer("D1", "DIELCORE", "INTERNAL"),
        stacked("TOP", 0.035),
        stacked("D1", 1.53),
        stacked("BOT", 0.035),
        step.concat()
    );
    let bill = r#"<Bom name="BOM"><BomItem OEMDesignNumberRef="P1" quantity="2">
        <RefDes name="R1" packageRef="R_0603" populate="true"/><RefDes name="R2" packageRef="R_0603" populate="false"/>
        <Characteristics category="ELECTRICAL"><Textual textualCharacteristicName="VALUE" textualCharacteristicValue="10k"/>
        </Characteristics></BomItem></Bom>
        <Avl name="AVL"><AvlItem OEMDesignNumber="P1"><AvlVmpn><AvlMpn name="RES-10K"/></AvlVmpn></AvlItem></Avl>"#;
    document(units, &content, &cad, bill)
}

/// The footprint of a part: a board puts its footprints in an order of its own
fn footprint<'l>(layout: &'l Layout, reference: &str) -> &'l Footprint {
    let found = layout.footprints.iter().find(|f| f.reference == reference);
    found.unwrap_or_else(|| panic!("no footprint {reference}"))
}

fn pad<'l>(layout: &'l Layout, reference: &str, number: &str) -> &'l Pad {
    let mut pads = layout.pads_of(footprint(layout, reference));
    pads.find(|p| p.number == number)
        .unwrap_or_else(|| panic!("{reference} has no pad {number}"))
}

const MM: i64 = 1_000_000;

#[test]
fn parts_and_pads() {
    let layout = layout(&small("MILLIMETER", 1.0));
    // y goes down in the layout and up in the file
    let r1 = footprint(&layout, "R1");
    assert_eq!(
        (r1.at, r1.side, r1.rotation),
        (Pt::new(10 * MM, -20 * MM), Side::Front, 0.0)
    );
    assert_eq!((r1.value.as_str(), r1.lib_id.as_str()), ("10k", "R_0603"));
    assert!(!r1.attrs.dnp);
    assert_eq!(r1.texts[0].text, "R1");
    let field = |name: &str| r1.fields.iter().find(|f| f.name == name);
    let mpn = field("Mpn1").and_then(|f| f.value.get());
    assert_eq!(mpn.map(|t| t.to_string()).as_deref(), Some("RES-10K"));
    let one = pad(&layout, "R1", "1");
    assert_eq!(
        (one.at, one.size),
        (Pt::new(9 * MM, -20 * MM), Pt::new(MM, 2 * MM))
    );
    assert_eq!((one.kind.as_str(), one.shape.as_str()), ("smd", "rect"));
    assert_eq!(one.net_name.as_deref(), Some("VCC"));
    assert_eq!(
        (one.solder_mask_margin, one.solder_paste_margin),
        (Some(50_000), Some(-50_000))
    );
    for kind in [LayerKind::Copper, LayerKind::Mask, LayerKind::Paste] {
        assert!(one.on_side(kind, Side::Front), "{kind:?}");
        assert!(!one.on_side(kind, Side::Back), "{kind:?}");
    }
}

/// The pads on the back have no pin in the file: the package, flipped over, says which is which
#[test]
fn a_part_on_the_back_is_mirrored() {
    let layout = layout(&small("MILLIMETER", 1.0));
    let r2 = footprint(&layout, "R2");
    assert_eq!(
        (r2.at, r2.side, r2.rotation),
        (Pt::new(30 * MM, -20 * MM), Side::Back, 180.0)
    );
    assert!(r2.attrs.dnp);
    let (one, two) = (pad(&layout, "R2", "1"), pad(&layout, "R2", "2"));
    assert_eq!(
        (one.at, one.net_name.as_deref()),
        (Pt::new(31 * MM, -20 * MM), Some("GND"))
    );
    assert_eq!(
        (two.at, two.net_name.as_deref()),
        (Pt::new(29 * MM, -20 * MM), Some("VCC"))
    );
    assert!(one.on_side(LayerKind::Mask, Side::Back));
}

#[test]
fn tracks_vias_holes_and_pours() {
    let layout = layout(&small("MILLIMETER", 1.0));
    let [line, arc] = layout.tracks.as_slice() else {
        panic!("two tracks, not {}", layout.tracks.len());
    };
    assert_eq!(
        (line.start, line.end),
        (Pt::new(11 * MM, -20 * MM), Pt::new(20 * MM, -20 * MM))
    );
    assert_eq!(
        (line.width, line.net_name.as_deref()),
        (250_000, Some("GND"))
    );
    assert_eq!(arc.mid, Some(Pt::new(21_414_214, -20_585_786)));
    let [via] = layout.vias.as_slice() else {
        panic!("one via, not {}", layout.vias.len());
    };
    assert_eq!(
        (via.at, via.size, via.drill),
        (Pt::new(20 * MM, -20 * MM), 800_000, 400_000)
    );
    assert_eq!(
        (via.kind.as_str(), via.net_name.as_deref()),
        ("through", Some("GND"))
    );
    let cover = via.cover;
    assert_eq!(
        (cover.tented_front, cover.tented_back),
        (Some(true), Some(false))
    );
    assert_eq!(
        (cover.filled, cover.plugged, cover.capped),
        (None, None, None)
    );
    let hole = layout
        .pads
        .iter()
        .find(|p| p.kind == "np_thru_hole")
        .unwrap();
    assert_eq!(
        (hole.at, hole.drill),
        (Pt::new(5 * MM, -5 * MM), Some(Pt::new(3 * MM, 3 * MM)))
    );
    assert!(layout.footprint(hole.footprint).reference.is_empty());
    let [zone] = layout.zones.as_slice() else {
        panic!("one pour, not {}", layout.zones.len());
    };
    assert_eq!(zone.net_name.as_deref(), Some("GND"));
    assert!(zone.fills[0].layer.is(LayerKind::Copper, Side::Back));
}

#[test]
fn edge_stackup_and_what_is_stated() {
    let layout = layout(&small("MILLIMETER", 1.0));
    let edge: Vec<&Geom> = layout.outline().map(|s| &s.geom).collect();
    assert_eq!(edge.len(), 5);
    let center = Pt::new(24 * MM, -30 * MM);
    assert!(edge.contains(&&Geom::Circle { center, radius: MM }));
    assert_eq!(layout.thickness, Some(1_600_000));
    let thick: Vec<Option<i64>> = layout.stackup.iter().map(|l| l.thickness).collect();
    assert_eq!(thick, [Some(35_000), Some(1_530_000), Some(35_000)]);
    let stated = Stated::of(&[
        BoardData::Positions,
        BoardData::Pads,
        BoardData::Nets,
        BoardData::Copper,
        BoardData::Fills,
        BoardData::Mask,
        BoardData::Paste,
        BoardData::Silk,
        BoardData::Texts,
        BoardData::PartSilk,
        BoardData::Outline,
        BoardData::Stackup,
        BoardData::Drills,
    ]);
    assert_eq!(layout.states, stated);
}

/// The same board in each unit
#[test]
fn units() {
    let wanted = layout(&small("MILLIMETER", 1.0));
    assert_eq!(layout(&small("MICRON", 0.001)), wanted);
    assert_eq!(layout(&small("INCH", 25.4)), wanted);
    for units in ["FURLONG", ""] {
        let text = small("MILLIMETER", 1.0).replace(
            r#"<CadHeader units="MILLIMETER"/>"#,
            &format!(r#"<CadHeader units="{units}"/>"#),
        );
        let error = import(&text).unwrap_err().to_string();
        assert!(error.contains("MILLIMETER, MICRON or INCH"), "{error}");
    }
}

#[test]
fn pins_and_nets() {
    let design = import(&small("MILLIMETER", 1.0)).unwrap().design;
    let board = &design.boards[0];
    assert_eq!(
        (board.name.as_str(), board.source.tool.as_str()),
        ("board", "ipc2581")
    );
    let mut found: Vec<String> = Vec::new();
    for net in &board.nets {
        for pin in &net.pins {
            found.push(format!("{} {}", net.name, board.pin_name(*pin)));
        }
    }
    found.sort();
    assert_eq!(found, ["GND R1.2", "GND R2.1", "VCC R1.1", "VCC R2.2"]);
}

/// A tool may draw the silkscreen without its parts: then a part without a mark is not known to have none
#[test]
fn silk_without_its_parts_is_said() {
    let small = small("MILLIMETER", 1.0);
    let line = |part: &str| {
        let line = r#"<Line startX="1" startY="1" endX="2" endY="1"><LineDesc lineWidth="0.1" lineEnd="ROUND"/></Line>"#;
        let open = r#"<LayerFeature layerRef="ST">"#;
        let set = format!("{open}<Set {part}><Features>{line}</Features></Set>");
        layout(&small.replace(open, &set)).states
    };
    let (own, loose) = (line(r#"componentRef="R1""#), line(""));
    assert!(own.has(BoardData::Silk) && own.has(BoardData::PartSilk));
    assert!(loose.has(BoardData::Silk) && !loose.has(BoardData::PartSilk));
}

/// What a file leaves out is not stated, whatever else is there
#[test]
fn a_layer_that_is_left_out_is_not_stated() {
    let small = small("MILLIMETER", 1.0);
    for (layer, data) in [
        ("PB", BoardData::Paste),
        ("MB", BoardData::Mask),
        ("BOT", BoardData::Copper),
        ("ST", BoardData::Silk),
        ("SB", BoardData::Silk),
    ] {
        let text = small.replace(
            &format!(r#"<LayerFeature layerRef="{layer}">"#),
            r#"<LayerFeature layerRef="GONE">"#,
        );
        let imported = import(&text).unwrap();
        let layout = imported.design.boards[0].layout.as_ref().unwrap();
        assert!(!layout.states.has(data), "{data:?}");
        assert!(imported.notes.iter().any(|n| n.at == "GONE"));
    }
    let text = small.replace(
        r#"<Set net="GND">"#,
        r#"<Set net="GND" polarity="NEGATIVE">"#,
    );
    let states = layout(&text).states;
    assert!(!states.has(BoardData::Fills));
}

const VIA_PAD: &str = r#"<Pad><Location x="5" y="5"/><Circle diameter="0.8"/></Pad>"#;

/// A blind via, and one that the layers for fillings and caps name
#[test]
fn vias_of_every_kind() {
    let span = |name: &str, function: &str, from: &str, to: &str| {
        format!(
            r#"<Layer name="{name}" layerFunction="{function}" side="ALL" polarity="POSITIVE"><Span fromLayer="{from}" toLayer="{to}"/></Layer>"#
        )
    };
    let layers = [
        layer("L1", "CONDUCTOR", "TOP"),
        layer("L2", "CONDUCTOR", "INTERNAL"),
        layer("L3", "CONDUCTOR", "INTERNAL"),
        layer("L4", "CONDUCTOR", "BOTTOM"),
    ];
    let pads = |names: &[&str]| {
        let set = format!(r#"<Set net="A" padUsage="VIA">{VIA_PAD}</Set>"#);
        names.iter().map(|n| feature(n, &set)).collect::<String>()
    };
    let hole =
        r#"<Set net="A"><Hole name="H" diameter="0.3" platingStatus="VIA" x="5" y="5"/></Set>"#;
    for (from, to, on, kind) in [
        ("L2", "L1", ["L1", "L2"], "blind"),
        ("L2", "L3", ["L2", "L3"], "buried"),
        ("L1", "L4", ["L1", "L4"], "through"),
    ] {
        let layers =
            layers.concat() + &span("DR", "DRILL", from, to) + &span("FI", "HOLEFILL", from, to);
        let step =
            pads(&on) + &feature("DR", hole) + &feature("FI", &format!("<Set>{VIA_PAD}</Set>"));
        let layout = layout(&board(&layers, &step));
        let [via] = layout.vias.as_slice() else {
            panic!("one via, not {}", layout.vias.len());
        };
        let names: Vec<&str> = via.layers.iter().map(|l| &*l.name).collect();
        assert_eq!((via.kind.as_str(), names), (kind, on.to_vec()));
        assert_eq!(
            (via.cover.filled, via.cover.tented_front),
            (Some(true), None)
        );
        assert!(layout.states.has(BoardData::ViaFill));
    }
}

/// A long hole in a pad, in the three ways that tools write it
#[test]
fn slots() {
    let corners = [(4.0, 4.5), (6.0, 4.5), (6.0, 5.5), (4.0, 5.5)];
    let steps = corners.map(|(x, y)| format!(r#"<PolyStepSegment x="{x}" y="{y}"/>"#));
    let outline = format!(
        r#"<Outline><Polygon><PolyBegin x="4" y="5.5"/>{}</Polygon></Outline>"#,
        steps.concat()
    );
    let oval = r#"<Oval width="2" height="1"/>"#;
    let turned = r#"<Location x="5" y="5"/><Xform rotation="90"/><Oval width="1" height="2"/>"#;
    let placed = format!(r#"<Location x="5" y="5"/>{oval}"#);
    let pad = r#"<Set net="A"><Pad><Location x="5" y="5"/><Oval width="3" height="2"/>
        <PinRef componentRef="J1" pin="1"/></Pad></Set>"#;
    let part = r#"<Component refDes="J1" packageRef="J" layerRef="TOP"><Location x="5" y="5"/></Component>"#;
    let read = |slot: &str| {
        let slot = format!(
            r#"<Set net="A"><SlotCavity name="S" platingStatus="PLATED">{slot}</SlotCavity></Set>"#
        );
        let step = [
            part.to_owned(),
            feature("TOP", pad),
            feature("BOT", pad),
            feature("DR", &slot),
        ];
        layout(&board(&layers(), &step.concat()))
    };
    for slot in [outline.as_str(), turned, placed.as_str()] {
        let layout = read(slot);
        let found = super::tests::pad(&layout, "J1", "1");
        assert_eq!(
            (found.kind.as_str(), found.at),
            ("thru_hole", Pt::new(5 * MM, -5 * MM))
        );
        assert_eq!(
            (found.size, found.drill),
            (Pt::new(3 * MM, 2 * MM), Some(Pt::new(2 * MM, MM))),
            "{slot}"
        );
        assert!(layout.states.has(BoardData::Drills));
    }
    // Without a place the slot could be anywhere
    let layout = read(oval);
    assert!(layout.pads[0].drill.is_none() && !layout.states.has(BoardData::Drills));
}

/// The pads and holes of the first revision stand beside the layers, and each name has that of the board before it
#[test]
fn the_first_revision() {
    let pad = |layer: &str| {
        format!(
            r#"<LayerPad layerRef="{layer}"><Location x="5" y="5"/><Circle diameter="0.8"/></LayerPad>"#
        )
    };
    let hole = r#"<LayerHole name="H" diameter="0.3" platingStatus="PLATED" x="5" y="5"><Span fromLayer="TOP" toLayer="BOT"/></LayerHole>"#;
    let cad = format!(
        r#"<LayerDesc name="b">{}</LayerDesc><StepList name="b"><Step name="b"><PadStack net="b:GND">{hole}{}{}</PadStack></Step></StepList>"#,
        layers(),
        pad("TOP"),
        pad("BOT")
    );
    let layout = layout(&document("MILLIMETER", "", &cad, ""));
    let [via] = layout.vias.as_slice() else {
        panic!("one via, not {}", layout.vias.len());
    };
    assert_eq!(
        (via.size, via.drill, via.net_name.as_deref()),
        (800_000, 300_000, Some("GND"))
    );
}

/// A name that the list of nets lacks stands for a pin without a connection
#[test]
fn nets_that_the_list_lacks_are_none() {
    let set = |net: &str, x: u32| {
        format!(
            r#"<Set net="{net}"><Features><Line startX="{x}" startY="0" endX="{x}" endY="9"><LineDesc lineWidth="0.2"/></Line></Features></Set>"#
        )
    };
    let list = r#"<LogicalNet name="GND"/>"#;
    let top = feature("TOP", &(set("GND", 1) + &set("Unused_1", 2)));
    let layout = layout(&board(&layers(), &(list.to_owned() + &top)));
    let nets: Vec<Option<&str>> = layout
        .tracks
        .iter()
        .map(|t| t.net_name.as_deref())
        .collect();
    assert_eq!(nets, [Some("GND"), None]);
    assert_eq!(layout.net_names, ["GND"]);
}

/// A plated hole with a pin of a part that the file does not list is a pad and no via
#[test]
fn a_pad_without_its_part() {
    let pad = r#"<Set net="A"><Pad><Location x="5" y="5"/><Circle diameter="2"/><PinRef componentRef="J1" pin="1"/></Pad></Set>"#;
    let hole =
        r#"<Set net="A"><Hole name="H" diameter="1" platingStatus="PLATED" x="5" y="5"/></Set>"#;
    let step = feature("TOP", pad) + &feature("BOT", pad) + &feature("DR", hole);
    let layout = layout(&board(&layers(), &step));
    assert!(layout.vias.is_empty());
    let [pad] = layout.pads.as_slice() else {
        panic!("one pad, not {}", layout.pads.len());
    };
    assert_eq!(
        (pad.kind.as_str(), pad.net_name.as_deref()),
        ("thru_hole", Some("A"))
    );
    assert!(!layout.states.has(BoardData::Pads) && !layout.states.has(BoardData::Positions));
}

/// The board is read and not the panel that repeats it
#[test]
fn the_step_of_the_board() {
    let edge = r#"<Profile><Polygon><PolyBegin x="0" y="0"/><PolyStepSegment x="9" y="0"/><PolyStepSegment x="0" y="9"/></Polygon></Profile>"#;
    let cad = format!(
        r#"{}<Step name="panel">{edge}<StepRepeat stepRef="one" x="0" y="0" nx="2" ny="1"/></Step><Step name="other">{edge}</Step><Step name="one">{edge}</Step>"#,
        layers()
    );
    for (content, wanted) in [
        (r#"<StepRef name="one"/>"#, "one"),
        (r#"<StepRef name="panel"/>"#, "other"),
    ] {
        let imported = import(&document("MILLIMETER", content, &cad, "")).unwrap();
        assert_eq!(imported.design.boards[0].name, wanted);
        assert!(
            imported
                .notes
                .iter()
                .any(|n| n.message.contains("several steps"))
        );
    }
}

#[test]
fn a_stackup_alone_and_no_board() {
    let stackup = |sheet: &str| {
        let lines = format!(
            r#"<StackupLayer layerOrGroupRef="TOP" thickness="0.035"/><StackupLayer layerOrGroupRef="D1" {sheet}/>"#
        );
        let stackup = format!("<Stackup><StackupGroup>{lines}</StackupGroup></Stackup>");
        let layers = layers() + &layer("D1", "DIELCORE", "INTERNAL");
        layout(&document("MILLIMETER", "", &(layers + &stackup), ""))
    };
    assert_eq!(
        stackup(r#"thickness="1.5""#).states,
        Stated::of(&[BoardData::Stackup])
    );
    assert_eq!(stackup("").states, Stated::default());
    for text in [
        r#"<IPC-2581 revision="C"/>"#.to_owned(),
        document("MILLIMETER", "", &layers(), ""),
    ] {
        let error = import(&text).unwrap_err().to_string();
        assert!(error.contains("IPC-2581 without a board"), "{error}");
    }
    for text in ["<IPC-2581><Content>", "<IPC-2581></Content>", "<svg/>"] {
        assert!(
            matches!(import(text), Err(ImportError::Invalid { .. })),
            "{text}"
        );
    }
    let none = MemFiles::default();
    let missing = Ipc2581Importer.import(&Source::new("x.xml", &none), &ImportOptions::default());
    assert!(matches!(missing, Err(ImportError::Missing(_))));
}

/// A set of `net` with what is in it, on the layer
fn on(layer: &str, net: &str, inner: &str) -> String {
    feature(layer, &format!(r#"<Set net="{net}">{inner}</Set>"#))
}

const SQUARE: &str = r#"<PolyBegin x="1" y="1"/><PolyStepSegment x="9" y="1"/><PolyStepSegment x="9" y="9"/><PolyStepSegment x="1" y="9"/><PolyStepSegment x="1" y="1"/>"#;

/// The line around a filled area is no track. It makes the copper larger than its outline, so the fills are not stated.
#[test]
fn the_line_around_a_pour_is_no_track() {
    for (width, is_stated) in [("0.1", false), ("0", true)] {
        let pour = format!(
            r#"<Features><Contour><Polygon>{SQUARE}<LineDesc lineWidth="{width}"/><FillDesc fillProperty="FILL"/></Polygon></Contour></Features>"#
        );
        let step = on("TOP", "GND", &pour) + &feature("BOT", "");
        let layout = layout(&board(&layers(), &step));
        assert!(layout.tracks.is_empty(), "{:?}", layout.tracks);
        assert_eq!(layout.zones.len(), 1);
        assert!(layout.states.has(BoardData::Copper));
        assert_eq!(layout.states.has(BoardData::Fills), is_stated, "{width}");
    }
}

/// A hole that takes the plating out of a part of a via or of a pin is no hole of its own, wherever its layer stands
#[test]
fn backdrills_are_noted_and_left_out() {
    let inner = layer("IN", "CONDUCTOR", "INTERNAL");
    let back = r#"<Layer name="BD" layerFunction="DRILL" side="ALL" polarity="POSITIVE"><Span fromLayer="IN" toLayer="BOT"/></Layer>"#;
    let layers = layers() + &inner + back;
    let part = r#"<Component refDes="J1" packageRef="J" layerRef="TOP"><Location x="15" y="5"/></Component>"#;
    let pin = r#"<Pad><Location x="15" y="5"/><Circle diameter="1.8"/><PinRef componentRef="J1" pin="1"/></Pad>"#;
    let pads = [
        on("TOP", "A", &format!("{VIA_PAD}{pin}")),
        on("BOT", "A", &format!("{VIA_PAD}{pin}")),
    ];
    let hole = |x: u32, diameter: f64, plating: &str| {
        format!(r#"<Hole name="H" diameter="{diameter}" platingStatus="{plating}" x="{x}" y="5"/>"#)
    };
    let second = on(
        "BD",
        "A",
        &(hole(5, 0.5, "NONPLATED") + &hole(15, 1.2, "NONPLATED")),
    );
    let first = on("DR", "A", &(hole(5, 0.3, "VIA") + &hole(15, 1.0, "PLATED")));
    for holes in [second.clone() + &first, first + &second] {
        let text = board(&layers, &(part.to_owned() + &pads.concat() + &holes));
        let notes = import(&text).unwrap().notes;
        assert!(
            notes.iter().any(|n| n.message.contains("second drills")),
            "{notes:?}"
        );
        let layout = layout(&text);
        assert_eq!(layout.vias.len(), 1);
        let [pad] = layout.pads.as_slice() else {
            panic!("one pad, not {}", layout.pads.len());
        };
        assert_eq!(
            (pad.kind.as_str(), pad.drill),
            ("thru_hole", Some(Pt::new(MM, MM)))
        );
        assert!(layout.states.has(BoardData::Drills));
    }
    // One that ends inside the board where no other hole is
    let alone = on("BD", "A", &hole(25, 1.0, "NONPLATED"));
    let layout = layout(&board(&layers, &alone));
    assert!(layout.pads.is_empty() && !layout.states.has(BoardData::Drills));
}

/// A pad with an opening for its drill, its pin named by the file or found by the package
#[test]
fn a_ring_around_its_drill_is_a_pad() {
    let hole = on(
        "DR",
        "A",
        r#"<Hole name="H" diameter="1" platingStatus="PLATED" x="5" y="5"/>"#,
    );
    let part = r#"<Package name="J"><Pin number="1" type="THRU"><Location x="0" y="0"/></Pin></Package><Component refDes="J1" packageRef="J" layerRef="TOP"><Location x="5" y="5"/></Component>"#;
    for pin in [r#"<PinRef componentRef="J1" pin="1"/>"#, ""] {
        let ring = format!(
            r#"<Pad><Location x="5" y="5"/><Donut shape="ROUND" outerDiameter="1.8" innerDiameter="1"/>{pin}</Pad>"#
        );
        let step = part.to_owned() + &on("TOP", "A", &ring) + &on("BOT", "A", &ring) + &hole;
        let layout = layout(&board(&layers(), &step));
        assert!(layout.vias.is_empty());
        let found = super::tests::pad(&layout, "J1", "1");
        assert_eq!(
            (found.kind.as_str(), found.shape.as_str(), found.drill),
            ("thru_hole", "circle", Some(Pt::new(MM, MM)))
        );
        assert!((found.size.x - 1_800_000).abs() < 5_000, "{:?}", found.size);
    }
}

/// The line around a filled land counts for its size
#[test]
fn a_line_makes_a_land_larger() {
    let land = |line: &str| {
        format!(
            r#"<Pad><Location x="5" y="5"/><RectCenter width="0.5" height="0.5">{line}<FillDesc fillProperty="FILL"/></RectCenter></Pad>"#
        )
    };
    let land = land(r#"<LineDesc lineWidth="0.1" lineEnd="ROUND"/>"#);
    let hole = r#"<Hole name="H" diameter="0.3" platingStatus="VIA" x="5" y="5"/>"#;
    let step = on("TOP", "A", &land) + &on("BOT", "A", &land) + &on("DR", "A", hole);
    let layout = layout(&board(&layers(), &step));
    assert_eq!(layout.vias[0].size, 600_000);
}

/// The box around a text gives the height of its letters only where a letter is as high as the font, and where the
/// box is surely wider than high
#[test]
fn the_height_of_letters() {
    let height = |text: &str, w: f64, h: f64| {
        let inner = format!(
            r#"<Features><Location x="5" y="5"/><Text textString="{text}"><BoundingBox lowerLeftX="0" lowerLeftY="0" upperRightX="{w}" upperRightY="{h}"/></Text></Features>"#
        );
        let layout = layout(&board(
            &layers(),
            &feature("ST", &format!("<Set>{inner}</Set>")),
        ));
        layout.texts[0].size
    };
    for (text, w, h, wanted) in [
        ("R1", 1.6, 1.0, MM),
        ("R1", 1.0, 1.6, MM),
        ("1", 0.4, 1.0, MM),
        ("com", 2.4, 0.67, 0),
        ("--", 2.0, 0.0, 0),
        ("I.", 0.4, 1.0, 0),
        ("R1&#10;C2", 1.6, 2.6, 0),
    ] {
        assert_eq!(height(text, w, h), wanted, "{text}");
    }
}

/// A part number that is a characteristic too is not said twice, and the others of the list stay
#[test]
fn part_numbers_that_the_bill_has_already() {
    let fields = |characteristic: &str| -> Vec<(String, String)> {
        let rest = format!(
            r#"<LogisticHeader><Enterprise id="Y" name="Yageo"/></LogisticHeader>
            <Bom name="B"><BomItem OEMDesignNumberRef="P1" quantity="1"><RefDes name="R1" packageRef="R" populate="true"/>
            <Characteristics category="ELECTRICAL">{characteristic}</Characteristics></BomItem></Bom>
            <Avl name="A"><AvlItem OEMDesignNumber="P1">
            <AvlVmpn><AvlMpn name="RES-A"/><AvlVendor enterpriseRef="Y"/></AvlVmpn><AvlVmpn><AvlMpn name="RES-B"/></AvlVmpn>
            </AvlItem></Avl>"#
        );
        let part = r#"<Component refDes="R1" packageRef="R" layerRef="TOP"><Location x="5" y="5"/></Component>"#;
        let cad = format!(r#"{}<Step name="board">{part}</Step>"#, layers());
        let layout = layout(&document("MILLIMETER", "", &cad, &rest));
        let fields = footprint(&layout, "R1").fields.iter();
        let text = |f: &erc_model::Field| f.value.get().map(|t| t.to_string());
        fields
            .filter_map(|f| Some((f.name.clone(), text(f)?)))
            .collect()
    };
    let textual = |name: &str, value: &str| {
        format!(
            r#"<Textual textualCharacteristicName="{name}" textualCharacteristicValue="{value}"/>"#
        )
    };
    let pairs = |all: &[(&str, &str)]| -> Vec<(String, String)> {
        let owned = |(a, b): &(&str, &str)| ((*a).to_owned(), (*b).to_owned());
        all.iter().map(owned).collect()
    };
    assert_eq!(
        fields(&textual("Manufacturer", "Yageo")),
        pairs(&[
            ("Manufacturer", "Yageo"),
            ("Mfg1", "Yageo"),
            ("Mpn1", "RES-A"),
            ("Mpn2", "RES-B")
        ])
    );
    assert_eq!(
        fields(&textual("Part number", "RES-A")),
        pairs(&[("Mpn2", "RES-B"), ("Part number", "RES-A")])
    );
}
