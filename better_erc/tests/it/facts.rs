//! What the app's inspector asks about one item: a part, a pin, a net, a sheet and the drawn things.

use better_erc::model::Subject;
use better_erc::model::geometry::Dir;
use better_erc::workspace::query::{
    CircuitFacts, DrawnFacts, NetFacts, NoCircuit, PullSide, SheetFacts, WayFact, WayState,
};
use better_erc::workspace::states::{OFF, ProjectState, SwitchSet};
use better_erc::workspace::{
    DrawnKind, Item, ItemRef, Nth, OpenSpec, Scope, Selection, Workspace, WorkspaceOptions,
};
use std::path::Path;
use std::time::Duration;

/// Only a hang takes this long
const HANG: Duration = Duration::from_secs(120);

const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";
const REPEATED: &str = "draw-57_repeated_circuit/draw-57_repeated_circuit";
const BUS_MEMBERS: &str = "wire-16_bus_members/wire-16_bus_members";

/// A test schematic by its name under `test_schematics/sources`
fn design(name: &str) -> Selection {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    open(&sources.join(name).with_extension("kicad_sch"))
}

fn open(path: &Path) -> Selection {
    let (workspace, _events) = Workspace::new(WorkspaceOptions {
        watch: false,
        ..WorkspaceOptions::default()
    });
    workspace.open(OpenSpec::new(path));
    assert!(workspace.wait_idle(HANG), "a load hangs");
    workspace.select(&Scope::default())
}

/// The design with the TXS0102 as U2, which has 1.8 V at VCCA and OE, 3.3 V at VCCB and lines at A1, A2, B1 and B2,
/// with `value` in the place of U2 and these other names for its pins
fn with_chip(name: &str, value: &str, pins: &[(&str, &str)]) -> Selection {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let sheet = sources.join("bkf-10_translator_pull_ups.kicad_sch");
    let mut text = std::fs::read_to_string(sheet).unwrap();
    for (from, to) in pins {
        let (from, to) = (format!("(name \"{from}\""), format!("(name \"{to}\""));
        assert!(text.contains(&from), "{from}");
        text = text.replace(&from, &to);
    }
    // The first one is U2
    let chip = "\"Value\" \"TXS0102\"";
    assert!(text.contains(chip));
    let text = text.replacen(chip, &format!("\"Value\" \"{value}\""), 1);
    let dir = std::env::temp_dir().join(format!("berc-facts-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("chip.kicad_sch");
    std::fs::write(&path, text).unwrap();
    let on = open(&path);
    std::fs::remove_dir_all(&dir).unwrap();
    on
}

/// An item of the design's one board
fn item(on: &Selection, item: Item) -> ItemRef {
    let root = on.sheets()[0].sheets[0].sheet.item.clone();
    ItemRef { item, ..root }
}

fn net(on: &Selection, name: &str) -> NetFacts {
    let item = item(on, Item::Net(Nth::first(name)));
    on.net_facts(&item).expect("the design has the net")
}

fn sheet(on: &Selection, name: &str) -> SheetFacts {
    let trees = on.sheets();
    let mut rows = trees.iter().flat_map(|t| &t.sheets);
    let row = rows.find(|r| r.sheet.name == name).expect("a sheet");
    on.sheet_facts(&row.sheet.item).expect("it is a sheet")
}

/// Every drawn thing of a kind on a sheet with its text
fn drawn(on: &Selection, name: &str, kind: DrawnKind) -> Vec<(String, DrawnFacts)> {
    let sheet = on.sheet(&sheet(on, name).sheet.item).expect("it is drawn");
    let own = sheet.items().iter().filter_map(|i| i.drawn.as_ref());
    let own = own.filter_map(|d| on.drawn(&d.item));
    own.filter(|d| d.kind == kind)
        .map(|d| (d.text.clone(), on.drawn_facts(&d).expect("it has facts")))
        .collect()
}

fn names(items: &[better_erc::workspace::query::Named]) -> Vec<&str> {
    items.iter().map(|i| i.name.as_str()).collect()
}

#[test]
fn a_line_has_its_pulls_drivers_bus_and_levels() {
    let on = design(SENSORS);
    let sda = net(&on, "A_SDA");
    let [pull] = &sda.pulls[..] else {
        panic!("one pull-up: {:?}", sda.pulls);
    };
    assert_eq!(
        (pull.part.name.as_str(), pull.to.name.as_str()),
        ("R2", "+3V3")
    );
    assert_eq!((pull.side, pull.ohms), (PullSide::Up, Some(4700.0)));
    let drivers: Vec<&str> = sda.drivers.iter().map(|d| d.pin.name.as_str()).collect();
    assert_eq!(drivers, ["U2.5", "U4.4", "U5.5", "U7.4"]);
    assert_eq!(sda.buses, [("I2C A_I2C".to_owned(), "SDA".to_owned())]);
    assert_eq!(sda.sheets.len(), 2);
    let level = sda
        .levels
        .iter()
        .find(|l| l.receiver.name == "U4.4")
        .unwrap();
    assert_eq!(
        (level.volts, level.volts_max.as_ref().map(|v| v.value)),
        (3.3, Some(6.0))
    );
}

#[test]
fn a_rail_has_its_voltage_in_every_state() {
    let on = design(SENSORS);
    let states = net(&on, "+3V3_SENS").states;
    let volts: Vec<Option<f64>> = states.iter().map(|s| s.volts).collect();
    // Off, All on, and the state of the project file that has it off
    assert_eq!(volts, [None, Some(3.3), None]);
    assert_eq!(states[2].state.name.as_deref(), Some("3v3_sens_off"));

    // A pin on the rail has the same, and one on a signal none
    let pin = |part: &str, pin: &str| {
        let (part, pin) = (Nth::first(part), Nth::first(pin));
        on.pin_facts(&item(&on, Item::Pin { part, pin })).unwrap()
    };
    assert_eq!(pin("U4", "1").states, states);
    assert!(pin("U4", "4").states.is_empty());
}

#[test]
fn a_part_says_its_role_and_why_a_rating_is_not_known() {
    let on = design(SENSORS);
    let part = |name: &str| {
        on.part_facts(&item(&on, Item::Part(Nth::first(name))))
            .unwrap()
    };
    let pull = part("R2");
    assert_eq!(pull.roles[0].role.value, "pull resistor");
    assert!(names(&pull.roles[0].serves).contains(&"U4.4"));
    let unknown = pull.ratings.iter().filter_map(|r| r.value.as_ref().err());
    let unknown: Vec<&String> = unknown.collect();
    assert!(!unknown.is_empty());
    assert!(
        unknown.iter().all(|why| why.contains("would")),
        "{unknown:?}"
    );
    assert_eq!(part("U4").entry.as_deref(), Some("INA226"));
}

#[test]
fn a_sheet_pin_has_the_net_on_both_sides_and_one_of_a_bus_says_so() {
    let sheet = sheet(&design(REPEATED), "Switch A");
    assert_eq!(sheet.path, "/Switch A/");
    assert_eq!(sheet.page.unwrap().count, 7);
    let input = &sheet.pins[0];
    assert_eq!((input.name.as_str(), input.is_bus), ("IN", false));
    let inside = input.inside.as_ref().unwrap().as_ref();
    assert_eq!(input.outside.as_ref().unwrap().name, "/SW_A_IN");
    assert_eq!(inside, input.outside.as_ref());

    let memory = self::sheet(&design(BUS_MEMBERS), "Memory");
    assert!(memory.pins.iter().all(|p| p.is_bus), "{:?}", memory.pins);
}

#[test]
fn a_bus_has_the_nets_that_only_the_sheets_behind_it_name() {
    let on = design(BUS_MEMBERS);
    let buses = drawn(&on, "wire-16_bus_members", DrawnKind::Bus);
    let net = |label: &str, line: &str| {
        let mut buses = buses.iter().filter_map(|(_, d)| d.bus.as_ref());
        let bus = buses.find(|b| b.names.iter().any(|n| n == label)).unwrap();
        let line = bus.members.iter().find(|m| m.name == line).unwrap();
        line.net.as_ref().map(|n| n.name.clone())
    };
    assert_eq!(net("A[0..3]", "A0").as_deref(), Some("/MCU/A0"));
    assert_eq!(net("{SCL SDA INT}", "SCL").as_deref(), Some("/MCU/SCL"));
    // KiCad joins vectors by place: line 0 is Q4 of the latch
    assert_eq!(net("Q[0..7]", "Q0").as_deref(), Some("/Latch/Q4"));
    assert_eq!(net("D[0..7]", "D2"), None);
}

#[test]
fn an_alias_stands_for_its_lines() {
    let on = design("wire-1_unlabelled_bus_apart/wire-1_unlabelled_bus_apart");
    let buses = drawn(&on, "Controller", DrawnKind::Bus);
    let bus = buses[0].1.bus.as_ref().unwrap();
    assert_eq!(bus.names, ["{LINK}"]);
    let lines = vec!["SIG_A".to_owned(), "SIG_CS".to_owned()];
    assert_eq!(bus.aliases, [("LINK".to_owned(), lines)]);
    let nets: Vec<&str> = bus
        .members
        .iter()
        .flat_map(|m| &m.net)
        .map(|n| n.name.as_str())
        .collect();
    assert_eq!(nets, ["/Controller/SIG_A", "/Controller/SIG_CS"]);
}

#[test]
fn a_label_has_its_other_places_and_a_text_the_parts_it_names() {
    let on = design(REPEATED);
    let labels = drawn(&on, "Switch A", DrawnKind::Label);
    let (_, base) = labels.iter().find(|(text, _)| text == "BASE").unwrap();
    let places = &base.label.as_ref().unwrap().places;
    assert!(places.iter().all(|p| p.drawn.is_some()), "{places:?}");
    // The same local name on the sheet beside is another net
    let apart = places.iter().filter(|p| p.sheet.name == "Switch B");
    let apart: Vec<bool> = apart.map(|p| p.other_net.is_some()).collect();
    assert!(!apart.is_empty() && apart.iter().all(|a| *a), "{places:?}");

    let texts = drawn(&on, "draw-57_repeated_circuit", DrawnKind::Text);
    let named: Vec<Vec<&str>> = texts.iter().map(|(_, d)| names(&d.mentions)).collect();
    assert!(named.contains(&vec!["R204", "C202"]), "{named:?}");
}

#[test]
fn a_chip_and_its_pins_have_the_ways_inside() {
    let on = design("bkf-10_translator_pull_ups");
    let shifter = || Nth::first("U2");
    let facts = |it: Item| on.circuit_facts(&item(&on, it)).expect("on the board");
    let circuit = facts(Item::Part(shifter())).expect("its part file has a circuit");
    assert_eq!(circuit.entry, "TXS0102");
    assert_eq!(circuit.stopped, Vec::<String>::new());
    assert!(circuit.ways.iter().all(|w| !w.doc.is_empty()));
    assert!(circuit.ways.iter().all(|w| w.conducts == WayState::Closed));

    // A pin has only the ways that end at its net
    let pin = Item::Pin {
        part: shifter(),
        pin: Nth::first("1"),
    };
    let own = facts(pin).expect("the same circuit").ways;
    assert!(!own.is_empty() && own.len() < circuit.ways.len(), "{own:?}");
    assert!(own.iter().all(|w| circuit.ways.contains(w)));

    let without =
        design(SENSORS).circuit_facts(&item(&design(SENSORS), Item::Part(Nth::first("U5"))));
    let Some(Err(NoCircuit::Entry { entry, .. })) = without else {
        panic!("an entry without a circuit: {without:?}");
    };
    assert_eq!(entry, "TCA6408A");
}

/// The circuit of `U2` on `on`
fn shifter(on: &Selection) -> CircuitFacts {
    let facts = on.circuit_facts(&item(on, Item::Part(Nth::first("U2"))));
    facts.expect("on the board").expect("it has a circuit")
}

/// The same design with every source absent
fn off(on: &Selection) -> Selection {
    let project = on.sheets()[0].sheets[0].sheet.item.project.clone();
    let mut state = ProjectState::of(SwitchSet::default());
    state.name = Some(OFF.to_owned());
    on.in_state(&project, &state).expect("every project has it")
}

#[test]
fn a_way_that_is_open_says_what_keeps_it_open() {
    let on = design("bkf-10_translator_pull_ups");
    let ways = shifter(&off(&on)).ways;
    let why = |word: &str| {
        let way = ways.iter().find(|w| w.text.starts_with(word)).unwrap();
        match &way.conducts {
            WayState::Open(why) => why.clone(),
            other => panic!("open without a supply: {other:?}"),
        }
    };
    // SCES640L p. 17: the channel needs both supplies
    let channel = why("switch");
    assert!(channel.contains("VCCA has no supply"), "{channel}");
    assert!(channel.contains("VCCB has no supply"), "{channel}");
    assert!(why("resistor").contains(" has no supply"));
}

#[test]
fn a_part_has_the_picture_of_its_circuit_and_a_pin_has_none() {
    let on = design("bkf-10_translator_pull_ups");
    let closed = shifter(&on).picture.expect("a part has one");
    // The symbol has the supply of side A, A1, A2 and OE on its left
    assert_eq!(closed.sides.get("A1"), Some(&Dir::Left));
    assert_eq!(closed.sides.get("OE"), Some(&Dir::Left));
    assert_eq!(closed.sides.get("B1"), Some(&Dir::Right));
    // Two channels, each of a transistor and a pull-up on both sides
    assert_eq!(closed.elements.len(), 6);
    assert!(closed.elements.values().all(|s| *s == WayState::Closed));
    let open = shifter(&off(&on)).picture.expect("a part has one");
    let is_open = |s: &WayState| matches!(s, WayState::Open(_));
    assert!(open.elements.values().all(is_open), "{:?}", open.elements);

    let circuit = shifter(&on);
    let known: Vec<u64> = closed.elements.keys().copied().collect();
    let on_ways = circuit.ways.iter().flat_map(|w| &w.objects);
    assert!(on_ways.clone().count() >= 6);
    assert!(on_ways.clone().all(|id| known.contains(id)));

    let pin = Item::Pin {
        part: Nth::first("U2"),
        pin: Nth::first("1"),
    };
    let own = on.circuit_facts(&item(&on, pin)).unwrap().unwrap();
    assert_eq!(own.picture, None);
}

/// What the one element of a way does in the picture
fn state_of(circuit: &CircuitFacts, is_it: impl Fn(&WayFact) -> bool) -> WayState {
    let mut ways = circuit.ways.iter();
    let way = ways.find(|w| is_it(w)).expect("it has the way");
    let [object] = way.objects[..] else {
        panic!("one element: {way:?}");
    };
    let picture = circuit.picture.as_ref().expect("a part has one");
    picture.elements[&object].clone()
}

#[test]
fn an_open_switch_is_open_beside_its_body_diode() {
    let pins = [
        ("VCCB", "VPWR"),
        ("A1", "CC1"),
        ("B1", "C_CC1"),
        ("OE", "FLT"),
    ];
    let on = with_chip("protector", "TPD6S300A", &pins);
    let is_contact = |w: &WayFact| w.text.starts_with("switch") && w.text.contains("mΩ");
    assert_eq!(state_of(&shifter(&on), is_contact), WayState::Closed);
    // SLVSEL8 p. 18: off without a supply, with the diode from the side of the system left
    let circuit = shifter(&off(&on));
    let found = state_of(&circuit, is_contact);
    assert_eq!(found, WayState::Open("VPWR has no supply".to_owned()));
    let diode = |w: &&WayFact| w.objects.len() == 1 && w.conducts == WayState::Closed;
    assert!(circuit.ways.iter().any(|w| diode(&w)), "{circuit:?}");
    // The part has only one of the two channels
    let pins = circuit.picture.expect("a part has one").pins;
    assert!(
        pins.contains("C_CC1") && !pins.contains("C_CC2"),
        "{pins:?}"
    );
}

/// Two change-over contacts of COM1 with SEL1 high
fn changeover(name: &str) -> Selection {
    let pins = [
        ("VCCA", "VCC"),
        ("OE", "SEL1"),
        ("A1", "COM1"),
        ("B1", "NO1"),
        ("B2", "NC1"),
        ("VCCB", "X1"),
        ("A2", "X2"),
    ];
    with_chip(name, "TS3A5223", &pins)
}

#[test]
fn an_open_channel_is_open_where_its_off_state_is_not_stated() {
    let circuit = shifter(&changeover("changeover"));
    // SCDS339B table 1 p. 11: SEL high joins COM and NO, and opens COM and NC
    let is_contact = |w: &WayFact| w.text.contains("450 mΩ");
    let closed = |w: &WayFact| is_contact(w) && w.conducts == WayState::Closed;
    let open = |w: &WayFact| is_contact(w) && matches!(w.conducts, WayState::Open(_));
    assert_eq!(state_of(&circuit, closed), WayState::Closed);
    let expected = WayState::Open("SEL1 is not low".to_owned());
    assert_eq!(state_of(&circuit, open), expected);
}

#[test]
fn only_the_driver_of_the_chosen_direction_is_closed() {
    let pins = [
        ("OE", "DIR"),
        ("A1", "A"),
        ("B1", "B"),
        ("A2", "X1"),
        ("B2", "X2"),
    ];
    let on = with_chip("direction", "SN74LVC1T45", &pins);
    let picture = shifter(&on).picture.expect("a part has one");
    let state = |name: &str| {
        let mut objects = picture.circuit.flat().objects.iter();
        let own = objects.find(|o| o.name == name).expect("it has the switch");
        picture.elements[&own.id.0].clone()
    };
    // SCES515N table 7-1 p. 14: DIR high drives B from A
    assert_eq!(state("to B, output"), WayState::Closed);
    let expected = WayState::Open("DIR is not low".to_owned());
    assert_eq!(state("to A, output"), expected);
}

#[test]
fn a_contact_and_a_diode_between_the_same_pins_are_two_ways() {
    let on = changeover("two_ways");
    let snapshot = &on.projects[0].snapshot;
    let circuit = snapshot.circuit(on.projects[0].boards[0]).unwrap();
    let conduction = &circuit.analyses.conduction;
    let pin = |id| circuit.on().pin(id);
    let mut kinds = 0;
    for (i, inner) in &conduction.inner.edges {
        let edge = &conduction.edges[*i];
        let own = |id| snapshot.item(circuit.origin(Subject::Pin(circuit.board, id)));
        let (a, b) = (own(edge.pins.0).unwrap(), own(edge.pins.1).unwrap());
        if circuit.on().part(edge.part).designator == "U2" {
            let way = on.way_inside((&a, &b), inner).expect("the state has it");
            assert_eq!(way.text, inner.words(&|id| pin(id).name.clone()));
            kinds += 1;
        }
    }
    // Two contacts, each with a diode either way that is not known
    assert!(kinds >= 6, "{kinds}");
}
