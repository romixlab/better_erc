use super::*;
use crate::design::{LinkMap, Mate, Part, PartFlags, PinInst, Sheet};
use crate::fact::{Facts, Provenance};

/// A board of two-pin parts, each pin on the net named beside it (`""` for no net)
fn board(name: &str, parts: &[(&str, [&str; 2])]) -> Board {
    let mut b = Board {
        name: name.into(),
        sheets: vec![Sheet {
            name: String::new(),
            file: format!("{name}.kicad_sch"),
            parent: None,
            uuid_path: String::new(),
            page: None,
            rev: None,
            ref_suffix: String::new(),
        }],
        ..Board::default()
    };
    for (designator, nets) in parts {
        let part = PartId::from_index(b.parts.len());
        let mut pins = Vec::new();
        for (i, net) in nets.iter().enumerate() {
            let pin = PinId::from_index(b.pins.len());
            let net = (!net.is_empty()).then(|| match b.net_by_name(net) {
                Some(n) => n,
                None => {
                    b.nets.push(Net {
                        name: (*net).into(),
                        kind: if net.starts_with("Net-(") {
                            NetKind::Auto
                        } else if net.starts_with('+') || *net == "GND" {
                            NetKind::Power
                        } else {
                            NetKind::Named
                        },
                        class: Facts::default(),
                        pins: Vec::new(),
                        labels: Vec::new(),
                    });
                    NetId::from_index(b.nets.len() - 1)
                }
            });
            if let Some(n) = net {
                b.nets[n.index()].pins.push(pin);
            }
            b.pins.push(PinInst {
                part,
                number: (i + 1).to_string(),
                name: String::new(),
                unit: 1,
                etype: Facts::default(),
                hidden: false,
                net,
                no_connect: false,
                alt: None,
                function: None,
            });
            pins.push(pin);
        }
        b.parts.push(Part {
            designator: (*designator).into(),
            symbol: None,
            lib_id: String::new(),
            sheet: SheetId(0),
            units: Vec::new(),
            fields: Vec::new(),
            blank_fields: Vec::new(),
            value: Facts::default(),
            flags: PartFlags::default(),
            variants: Vec::new(),
            pins,
            ties: Vec::new(),
        });
    }
    b
}

fn link(a: (usize, usize), b: (usize, usize), map: LinkMap) -> BoardLink {
    BoardLink {
        a: (BoardId::from_index(a.0), PartId::from_index(a.1)),
        b: (BoardId::from_index(b.0), PartId::from_index(b.1)),
        map,
        source: Provenance::Assumed {
            rule: "test".into(),
        },
    }
}

fn net_names(d: &Design) -> Vec<String> {
    let mut n: Vec<String> = d.boards[0].nets.iter().map(|n| n.name.clone()).collect();
    n.sort();
    n
}

#[test]
fn joins_only_through_linked_pins() {
    // Host J1 carries /3V3_EXT and GND; the module's header P1 carries +3V3 and GND. Both boards have a VBUS net
    // of their own, which no link pairs.
    let host = board(
        "host",
        &[
            ("J1", ["/3V3_EXT", "GND"]),
            ("R1", ["/3V3_EXT", "VBUS"]),
            ("#PWR01", ["GND", ""]),
        ],
    );
    let module = board(
        "bluepill@A",
        &[("P1", ["+3V3", "GND"]), ("U1", ["+3V3", "VBUS"])],
    );
    let design = Design {
        boards: vec![host, module],
        links: vec![link((0, 0), (1, 0), LinkMap::ByNumber)],
    };
    let sys = flatten(&design);
    assert_eq!(
        net_names(&sys.design),
        [
            "/3V3_EXT = bluepill@A/+3V3",
            "GND = bluepill@A/GND",
            "VBUS",
            "bluepill@A/VBUS"
        ]
    );
    let flat = &sys.design.boards[0];
    let designators: Vec<&str> = flat.parts.iter().map(|p| p.designator.as_str()).collect();
    assert_eq!(
        designators,
        ["J1", "R1", "#PWR01", "bluepill@A/P1", "bluepill@A/U1"]
    );
    assert!(
        !flat.is_component(PartId(2)),
        "a virtual part stays virtual"
    );
    let rail = flat.net_by_name("/3V3_EXT = bluepill@A/+3V3").unwrap();
    assert_eq!(flat.net(rail).kind, NetKind::Power);
    assert_eq!(flat.net(rail).pins.len(), 4);
    assert_eq!(primary_name(&flat.net(rail).name), "/3V3_EXT");
    assert_eq!(
        sys.map.subject(Subject::Net(BoardId(0), rail)),
        Subject::Net(BoardId(0), NetId(0)),
        "a joined net maps to its host member"
    );
    assert_eq!(
        sys.map.members(rail),
        [(BoardId(0), NetId(0)), (BoardId(1), NetId(0))]
    );
    let own = flat.net_by_name("bluepill@A/VBUS").unwrap();
    let was = design.boards[1].net_by_name("VBUS").unwrap();
    assert_eq!(sys.map.members(own), [(BoardId(1), was)]);
    let u1 = flat.part_by_designator("bluepill@A/U1").unwrap();
    assert_eq!(
        sys.map.subject(Subject::Part(BoardId(0), u1)),
        Subject::Part(BoardId(1), PartId(1))
    );
    assert_eq!(flat.sheet_path(flat.part(u1).sheet), "/bluepill@A/");
    assert_eq!(sys.design.links.len(), 1);
}

#[test]
fn maps_pair_pins() {
    let host = board("host", &[("J1", ["A", "B"])]);
    let module = board("m", &[("P1", ["X", "Y"])]);
    let run = |map: LinkMap| {
        net_names(
            &flatten(&Design {
                boards: vec![host.clone(), module.clone()],
                links: vec![link((0, 0), (1, 0), map)],
            })
            .design,
        )
    };
    assert_eq!(run(LinkMap::ByNumber), ["A = m/X", "B = m/Y"]);
    assert_eq!(run(LinkMap::Reversed), ["A = m/Y", "B = m/X"]);
    assert_eq!(
        run(LinkMap::Table(vec![("2".into(), "1".into())])),
        ["A", "B = m/X", "m/Y"]
    );
}

#[test]
fn contacts_that_meet_are_mated() {
    // Contact 2 of J1 meets contact 1 of P1; the other two meet nothing. P1's own has no net before the link
    let host = board("host", &[("J1", ["A", "B"]), ("R1", ["B", "A"])]);
    let module = board("m", &[("P1", ["", "Y"])]);
    let design = Design {
        boards: vec![host, module],
        links: vec![link(
            (0, 0),
            (1, 0),
            LinkMap::Table(vec![("2".into(), "1".into())]),
        )],
    };
    assert!(design.boards.iter().all(|b| b.mated.is_empty()));
    let sys = flatten(&design);
    let flat = &sys.design.boards[0];
    let mated: Vec<String> = flat.mated.iter().map(|p| flat.pin_name(*p)).collect();
    assert_eq!(mated, ["J1.2", "m/P1.1"]);
}

#[test]
fn mate_families_pair_pins_per_orientation() {
    let renumber = |mut b: Board, numbers: [&str; 2]| {
        for (p, n) in b.pins.iter_mut().zip(numbers) {
            p.number = n.into();
        }
        b
    };
    let run = |map: LinkMap, host: &Board, module: &Board, orientation: usize| {
        net_names(
            &flatten_oriented(
                &Design {
                    boards: vec![host.clone(), module.clone()],
                    links: vec![link((0, 0), (1, 0), map)],
                },
                &[orientation],
            )
            .design,
        )
    };
    let host = renumber(board("host", &[("J1", ["/CC1", "/CC2"])]), ["A5", "B5"]);
    let plug = renumber(board("plug", &[("P1", ["/CC", ""])]), ["A5", "B5"]);
    let usb_c = LinkMap::Mate(Mate::UsbC);
    assert_eq!(
        run(usb_c.clone(), &host, &plug, 0),
        ["/CC1 = plug/CC", "/CC2"]
    );
    assert_eq!(
        run(usb_c.clone(), &host, &plug, 1),
        ["/CC1", "/CC2 = plug/CC"]
    );
    assert_eq!(
        flatten(&Design {
            boards: vec![host.clone(), plug.clone()],
            links: vec![link((0, 0), (1, 0), usb_c)],
        })
        .design
        .boards[0]
            .nets
            .len(),
        2,
        "flatten mates as drawn"
    );

    let host = board("host", &[("J1", ["A", "B"])]);
    let module = board("m", &[("P1", ["X", "Y"])]);
    let unkeyed = LinkMap::Mate(Mate::Unkeyed);
    assert_eq!(
        run(unkeyed.clone(), &host, &module, 0),
        ["A = m/X", "B = m/Y"]
    );
    assert_eq!(run(unkeyed, &host, &module, 1), ["A = m/Y", "B = m/X"]);
}

#[test]
fn a_link_can_short_two_host_nets() {
    // The module ties its header's two pins together: the system has a short the host alone does not
    let host = board("host", &[("J1", ["/A", "/B"])]);
    let module = board("fixture", &[("P1", ["/X", "/X"])]);
    let sys = flatten(&Design {
        boards: vec![host, module],
        links: vec![link((0, 0), (1, 0), LinkMap::ByNumber)],
    });
    assert_eq!(net_names(&sys.design), ["/A = /B = fixture/X"]);
}

#[test]
fn unnamed_nets_take_the_given_name() {
    let host = board("host", &[("J1", ["Net-(J1-Pad1)", ""])]);
    let module = board("m", &[("P1", ["/SDA", "/SCL"])]);
    let sys = flatten(&Design {
        boards: vec![host, module],
        links: vec![link((0, 0), (1, 0), LinkMap::ByNumber)],
    });
    assert_eq!(net_names(&sys.design), ["m/SCL", "m/SDA"]);
    let flat = &sys.design.boards[0];
    let scl = flat.net_by_name("m/SCL").unwrap();
    assert_eq!(
        flat.net(scl).pins.len(),
        2,
        "the host pin on no net joins its partner's"
    );
}

/// A host with a module on J1, a sensor on the module's P2 and a display on J2
fn chain() -> Design {
    let host = board(
        "host",
        &[
            ("J1", ["/3V3_EXT", "GND"]),
            ("J2", ["+5V", "GND"]),
            ("R1", ["/3V3_EXT", "+5V"]),
        ],
    );
    let module = board(
        "module",
        &[("P1", ["+3V3", "GND"]), ("P2", ["+3V3", "GND"])],
    );
    let sensor = board("sensor", &[("P1", ["VDD", "GND"])]);
    let display = board("display", &[("P1", ["VIN", "GND"])]);
    Design {
        boards: vec![host, module, sensor, display],
        links: vec![
            link((0, 0), (1, 0), LinkMap::ByNumber),
            link((1, 1), (2, 0), LinkMap::ByNumber),
            link((0, 1), (3, 0), LinkMap::ByNumber),
        ],
    }
}

#[test]
fn a_board_taken_off_leaves_its_connector_open() {
    let design = chain();
    let left = detach(&design, &BTreeSet::from(["display"]));
    assert_eq!(left.links.len(), 2);
    let flat = &flatten(&left).design.boards[0];
    let open: Vec<(&str, &str)> = flat
        .open
        .iter()
        .map(|(part, name)| (flat.part(*part).designator.as_str(), name.as_str()))
        .collect();
    assert_eq!(open, [("J2", "display")]);
    assert!(flat.part_by_designator("display/P1").is_none());
    assert!(flat.part_by_designator("sensor/P1").is_some());
    let joined = net_names(&flatten(&left).design);
    assert!(joined.contains(&"+5V".to_owned()), "{joined:?}");
}

#[test]
fn a_board_linked_through_another_goes_with_it() {
    let design = chain();
    let ids = |names: &[&str]| -> Vec<u32> {
        let gone = gone_with(&design, &names.iter().copied().collect());
        gone.into_iter().map(|b| b.0).collect()
    };
    assert_eq!(ids(&["module"]), [1, 2]);
    assert_eq!(ids(&["sensor"]), [2]);
    assert_eq!(ids(&["module", "display"]), [1, 2, 3]);
    assert!(ids(&[]).is_empty());
    assert!(ids(&["host", "nowhere"]).is_empty());
    let left = detach(&design, &BTreeSet::from(["sensor"]));
    let flat = &flatten(&left).design.boards[0];
    let open: Vec<&str> = flat
        .open
        .keys()
        .map(|part| flat.part(*part).designator.as_str())
        .collect();
    assert_eq!(open, ["module/P2"], "the connector of a linked board");
}

#[test]
fn the_sheets_as_drawn_name_their_linked_board() {
    use crate::geometry::{Geometry, SheetGeometry};
    let mut design = chain();
    // The display has no drawing: a netlist
    for b in &mut design.boards[..3] {
        b.geometry = Some(Geometry {
            sheets: vec![SheetGeometry {
                file: "main.kicad_sch".to_owned(),
                ..SheetGeometry::default()
            }],
        });
    }
    let flat = flatten(&design).design.boards.remove(0);
    let drawn = flat.geometry.expect("drawn");
    let boards: Vec<&str> = drawn.sheets.iter().map(|s| &*s.linked_board).collect();
    assert_eq!(boards, ["", "module", "sensor"]);
    let left = detach(&design, &BTreeSet::from(["module"]));
    let flat = flatten(&left).design.boards.remove(0);
    assert_eq!(flat.geometry.expect("drawn").sheets.len(), 1);
}

#[test]
fn a_variant_keeps_its_symbol() {
    use crate::design::{PartVariant, SymbolDef, Variant};
    // Each board has one symbol; the module's part uses the module's in a variant
    let mut boards = vec![
        board("host", &[("J1", ["A", "B"])]),
        board("m", &[("P1", ["X", "Y"])]),
    ];
    for b in &mut boards {
        b.symbols.push(SymbolDef {
            name: format!("Lib:{}", b.name),
            ..SymbolDef::default()
        });
    }
    boards[1].variants.push(Variant {
        name: "Plus".into(),
        description: None,
    });
    boards[1].parts[0].variants.push(PartVariant {
        variant: VariantId(0),
        flags: PartFlags::default(),
        fields: Vec::new(),
        symbol: Some(SymbolId(0)),
        pin_map: Default::default(),
    });
    let design = Design {
        boards,
        links: vec![link((0, 0), (1, 0), LinkMap::ByNumber)],
    };
    let sys = flatten(&design);
    let flat = &sys.design.boards[0];
    let part = flat.part(flat.part_by_designator("m/P1").unwrap());
    let symbol = part.variants[0].symbol.unwrap();
    assert_eq!(flat.symbols[symbol.index()].name, "Lib:m");
}
