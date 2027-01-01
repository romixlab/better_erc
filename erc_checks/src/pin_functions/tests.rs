use super::*;
use crate::dbg::dbg_8::Dbg8;
use crate::project_file::ProjectFile;
use crate::testing::{design, fingerprints_of_with, fingerprints_with, report_with, with_project};
use crate::{RunOptions, engine};
use erc_model::Provenance;
use erc_model::{FunctionKind, PartVariant, Variant};

/// U2 is a PMIC with the pins `1 VIN`, `2 GND`, `3 ~{IRQ}`
const CASE: &str = "dbg-8_open_drain_pull_ups";
const PMIC_IRQ: &str = "DBG-8:net /PMIC_IRQ|pin U2.3";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board";

fn options(text: &str) -> RunOptions {
    let file = ProjectFile::parse("board.berc.toml", text).unwrap();
    let mut opts = RunOptions::default();
    opts.config.overlay(&file.config);
    opts.config.file = Some("board.berc.toml".to_owned());
    opts
}

/// What the case's `REF.PIN` is stated to do, and the key that does
fn stated_of(text: &str, designator: &str, number: &str) -> Option<(String, String)> {
    let design = design(CASE);
    let (design, _) = apply(&design, &options(text).config, None);
    let board = &design.boards[0];
    let part = board.part_by_designator(designator).unwrap();
    let pins = &board.part(part).pins;
    let pin = pins.iter().find(|p| board.pin(**p).number == number);
    let fact = board.pin(*pin.unwrap()).function.clone()?;
    let Provenance::ProjectFile { file, key } = fact.source else {
        panic!("{:?}", fact.source)
    };
    assert_eq!(file, "board.berc.toml");
    Some((fact.value.words(), key))
}

fn told(text: &str) -> Vec<String> {
    misfits(&design(CASE), &options(text).config)
        .into_iter()
        .map(|m| format!("{}: {}", m.key, m.message))
        .collect()
}

#[test]
fn a_reference_goes_before_a_part_number() {
    let by_number = "[functions.\"PMIC*\"]\n3 = \"power_good\"\n";
    let of = |text: &str| stated_of(text, "U2", "3");
    let is = |words: &str, key: &str| Some((words.to_owned(), key.to_owned()));
    assert_eq!(of(""), None);
    assert_eq!(
        of(by_number),
        is("power good, active high", "functions.\"PMIC*\".3")
    );
    let both = format!("{by_number}[parts.U2.functions]\n\"~{{IRQ}}\" = \"fault\"\n");
    assert_eq!(
        of(&both),
        is("fault, active low", "parts.U2.functions.\"~{IRQ}\"")
    );
    let longer = format!("{by_number}[functions.\"PMI*\"]\n3 = \"reset\"\n");
    assert_eq!(
        of(&longer),
        is("power good, active high", "functions.\"PMIC*\".3")
    );
    assert_eq!(told(&both), Vec::<String>::new());
    assert_eq!(told(&longer), Vec::<String>::new());
}

#[test]
fn a_pin_is_named_without_case_and_overbars() {
    let text = "[parts.U2.functions]\nirq = { function = \"interrupt\", active = \"high\" }\n";
    let (words, _) = stated_of(text, "U2", "3").unwrap();
    assert_eq!(words, "interrupt, active high");
    assert_eq!(stated_of(text, "U2", "1"), None);
    assert_eq!(stated_of(text, "U3", "3"), None);
}

#[test]
fn a_pin_that_is_not_there_names_those_that_are() {
    let pins = "U2 has no pin 9; its pins: 1 VIN, 2 GND, 3 ~{IRQ}";
    assert_eq!(
        told("[parts.U2.functions]\n9 = \"reset\"\n"),
        [format!("parts.U2.functions.9: {pins}")]
    );
    assert_eq!(
        told("[functions.PMIC]\n9 = \"reset\"\n"),
        [format!("functions.PMIC.9: {pins}")]
    );
    assert_eq!(
        told("[parts.U2.holds]\nIRQ = \"pull_up\"\n9 = \"low\"\n"),
        [format!("parts.U2.holds.9: {pins}")]
    );
}

#[test]
fn two_functions_for_one_pin_are_refused() {
    let told = told("[parts.U2.functions]\n3 = \"reset\"\nIRQ = \"fault\"\n");
    assert_eq!(
        told,
        [
            "parts.U2.functions.IRQ: U2.3 is fault, active low here and reset, active low by parts.U2.functions.3"
        ]
    );
}

#[test]
fn a_part_number_no_part_has_is_noted() {
    let opts = options("[functions.\"XYZ*\"]\n1 = \"reset\"\n");
    let design = design(CASE);
    let (_, notes) = apply(&design, &opts.config, None);
    assert_eq!(
        notes,
        ["project file functions.\"XYZ*\": no part has a part number like this"]
    );
    assert_eq!(misfits(&design, &opts.config), []);
}

#[test]
fn a_part_number_reaches_a_linked_board() {
    let mut opts = with_project(LINKED);
    let stated = options("[functions.\"PCA9536*\"]\n1 = \"interrupt\"\n");
    opts.config.overlay(&stated.config);
    let design = design(LINKED);
    let (design, _) = engine::applied(&design, &opts.config, None);
    let count = |board: &Board| {
        let stated = board.pins.iter().filter_map(|p| p.function.as_ref());
        stated
            .filter(|f| f.value.kind == FunctionKind::Interrupt)
            .count()
    };
    let counts: Vec<usize> = design.boards.iter().map(count).collect();
    assert_eq!(counts, [0, 1]);
}

#[test]
fn a_part_number_is_read_in_the_variant() {
    let mut design = design(CASE);
    let board = &mut design.boards[0];
    let part = board.part_by_designator("U2").unwrap();
    board.variants.push(Variant {
        name: "Lite".to_owned(),
        description: None,
    });
    let mut fields = board.part(part).fields.clone();
    let value = fields.iter_mut().find(|f| f.name == "Value").unwrap();
    value.value = erc_model::Facts::one(Fact::new(
        "LITE2".to_owned(),
        Provenance::Schematic {
            file: String::new(),
        },
    ));
    let flags = board.part(part).flags.clone();
    board.parts[part.index()].variants.push(PartVariant {
        variant: VariantId::from_index(0),
        flags,
        fields,
        symbol: None,
        pin_map: Default::default(),
    });
    let opts = options("[functions.LITE2]\n3 = \"reset\"\n");
    let count = |variant: Option<&str>| {
        let (design, notes) = apply(&design, &opts.config, variant);
        let pins = design.boards[0].pins.iter();
        (pins.filter(|p| p.function.is_some()).count(), notes.len())
    };
    assert_eq!(count(None), (0, 1));
    assert_eq!(count(Some("Lite")), (1, 0));
    assert_eq!(misfits(&design, &opts.config), []);
}

/// The stated function silences a check that the name sets off, and sets it off where the name says nothing
#[test]
fn a_check_reads_the_stated_function() {
    let clock = options("[parts.U2.functions]\n3 = \"clock_out\"\n");
    assert!(fingerprints_with(&Dbg8, CASE, &clock).is_empty());

    let source =
        include_str!("../../../test_schematics/sources/dbg-8_open_drain_pull_ups.kicad_sch");
    let unnamed = source.replace("~{IRQ}", "X7");
    let none = fingerprints_of_with(&Dbg8, &unnamed, &RunOptions::default());
    assert!(none.is_empty(), "{none:?}");
    let interrupt = options("[functions.PMIC]\nX7 = \"interrupt\"\n");
    let found = fingerprints_of_with(&Dbg8, &unnamed, &interrupt);
    assert_eq!(found, [PMIC_IRQ]);
}

#[test]
fn a_finding_says_where_the_function_is_stated() {
    let of = |opts: &RunOptions| {
        let report = report_with(&Dbg8, CASE, opts);
        let facts = &report.findings[0].facts;
        let fact = facts.iter().find(|f| f.name.ends_with(" function"));
        fact.map(|f| (f.value.clone(), f.source.clone()))
    };
    assert_eq!(of(&RunOptions::default()), None);
    let stated = of(&options("[parts.U2.functions]\n3 = \"fault\"\n"));
    let source = Provenance::ProjectFile {
        file: "board.berc.toml".to_owned(),
        key: "parts.U2.functions.3".to_owned(),
    };
    assert_eq!(stated, Some(("fault, active low".to_owned(), source)));
}
