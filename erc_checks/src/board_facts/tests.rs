//! What each fact does to the checks, what wins over it, and what no fact lowers (CFG-15)

use super::*;
use crate::meta::{Tier, registered};
use crate::project_file::ProjectFile;
use crate::testing::{design, linked, with_project};
use crate::{Check, Finding, Report, RunOptions, run_with};
use erc_model::Design;

/// A header with GPIOs of an MCU on it, and a USB receptacle
const GPIOS: &str = "conn-2_gpio_protection";
const INPUTS: &str = "io-10_connector_inputs";
const DIVIDERS: &str = "ana-1_adc_source_resistance";
const ONE_THT: &str = "bom-19_odd_one_out";
const RESETS: &str = "clk-5_reset_pull_ups";
const MIX: &str = "bom-3_assembly_mix";
const LEDS: &str = "dbg-4_power_leds";

const HOST: &str = "[intent]\nhost_board = true\n";
const STUDY: &str = "[intent]\nstage = \"study\"\n";
const LOW_BATTERY: &str = "[intent]\npower = [\"battery\"]\nleakage = \"very_low\"\n";

fn options(case: &str, text: &str) -> RunOptions {
    let mut opts = with_project(case);
    let file = ProjectFile::parse("t.berc.toml", text).expect("a project file");
    opts.config.overlay(&file.config);
    opts.config.file = file.config.file;
    opts
}

fn run_on(design: &Design, id: &str, opts: &RunOptions) -> Report {
    let check: &'static dyn Check = crate::meta::check(id).expect("a check");
    run_with(&[check], design, opts).expect("it runs")
}

fn run(case: &str, id: &str, text: &str) -> Report {
    run_on(&design(case), id, &options(case, text))
}

/// Each finding with its severity and the facts that lowered it
fn rated(report: &Report) -> Vec<(String, Severity, Vec<String>)> {
    let rate = |f: &Finding| {
        let by = f.toned_down.as_ref().map(|t| t.by.clone());
        (f.fingerprint.clone(), f.severity, by.unwrap_or_default())
    };
    report.findings.iter().map(rate).collect()
}

fn all_are(report: &Report, severity: Severity, by: &[&str]) {
    let rated = rated(report);
    assert!(!rated.is_empty(), "no finding");
    for (fingerprint, got, facts) in rated {
        assert_eq!(
            (got, facts),
            (severity, by.iter().map(|s| (*s).to_owned()).collect()),
            "{fingerprint}"
        );
    }
}

#[test]
fn a_study_tones_down_what_is_for_production() {
    all_are(&run(MIX, "BOM-3", ""), Severity::Suggestion, &[]);
    let report = run(MIX, "BOM-3", STUDY);
    all_are(&report, Severity::Info, &["stage = \"study\""]);
    let counted = BTreeMap::from([("stage = \"study\"".to_owned(), report.findings.len())]);
    assert_eq!(report.summary.toned_down, counted);
    for stage in ["prototype", "product"] {
        let text = format!("[intent]\nstage = \"{stage}\"\n");
        all_are(&run(MIX, "BOM-3", &text), Severity::Suggestion, &[]);
    }
}

#[test]
fn a_host_board_tones_down_what_is_at_the_connector_to_it() {
    let by = ["host_board = true"];
    all_are(&run(GPIOS, "CONN-2", HOST), Severity::Info, &by);
    all_are(&run(INPUTS, "IO-10", HOST), Severity::Suggestion, &by);
    let no = "[intent]\nhost_board = false\n";
    all_are(&run(INPUTS, "IO-10", no), Severity::Warning, &[]);
}

#[test]
fn a_power_input_from_outside_keeps_its_severity_with_a_host_board() {
    let case = "pin-4_unfused_inputs";
    let report = run(case, "PIN-4", HOST);
    let board = &design(case).boards[0];
    let opts = options(case, HOST);
    let cx_design = design(case);
    let cx = crate::ctx::Ctx::new(&cx_design, erc_model::BoardId(0), None, &opts.config);
    for f in &report.findings {
        let on = |p: &PartId| {
            let start = format!("{}.", board.part(*p).designator);
            f.subjects.iter().any(|s| s.name.starts_with(&start))
        };
        let is_to_host = cx.host_connectors().iter().any(on);
        assert_eq!(f.toned_down.is_some(), is_to_host, "{}", f.fingerprint);
    }
    assert!(report.findings.iter().any(|f| f.toned_down.is_none()));
}

#[test]
fn a_connector_with_a_cable_is_not_the_one_to_the_host() {
    let text = format!(
        "{HOST}[connectors.J1]\ncable_length = 2\n[connectors.J2]\ncable_length = 2\n[connectors.J3]\ncable_length = 2\n"
    );
    all_are(&run(INPUTS, "IO-10", &text), Severity::Warning, &[]);
}

#[test]
fn a_connector_with_a_passive_part_is_not_the_one_to_the_host() {
    let stated = |own: bool| {
        let table = |j: &str| format!("[connectors.{j}]\nown_supply = {own}\n");
        format!("{HOST}{}{}{}", table("J1"), table("J2"), table("J3"))
    };
    let passive = run(INPUTS, "IO-10", &stated(false));
    all_are(&passive, Severity::Warning, &[]);
    let supplied = run(INPUTS, "IO-10", &stated(true));
    all_are(&supplied, Severity::Suggestion, &["host_board = true"]);
}

#[test]
fn very_low_leakage_on_a_battery_tones_down_a_missing_led() {
    let by = ["power = [\"battery\"] and leakage = \"very_low\""];
    all_are(&run(LEDS, "DBG-4", LOW_BATTERY), Severity::Info, &by);
    for one in ["power = [\"battery\"]", "leakage = \"very_low\""] {
        let text = format!("[intent]\n{one}\n");
        all_are(&run(LEDS, "DBG-4", &text), Severity::Suggestion, &[]);
    }
}

#[test]
fn two_facts_lower_a_finding_once_and_are_both_named() {
    let text = format!("{LOW_BATTERY}stage = \"study\"\n");
    let by = [
        "stage = \"study\"",
        "power = [\"battery\"] and leakage = \"very_low\"",
    ];
    all_are(&run(LEDS, "DBG-4", &text), Severity::Info, &by);
}

#[test]
fn a_severity_of_the_project_wins() {
    let text = format!("{HOST}[checks]\nseverity = {{ \"IO-10\" = \"warning\" }}\n");
    all_are(&run(INPUTS, "IO-10", &text), Severity::Warning, &[]);
}

#[test]
fn a_linked_host_wins() {
    const LINE: &str = "CLK-5:net /ESP_EN|pin U3.3";
    let line = |report: &Report| {
        let mut all = rated(report).into_iter();
        let found = all.find(|(fingerprint, ..)| fingerprint == LINE);
        found.map(|(_, severity, by)| (severity, by))
    };
    let alone = run(RESETS, "CLK-5", HOST);
    let by = vec!["host_board = true".to_owned()];
    assert_eq!(line(&alone), Some((Severity::Suggestion, by)));
    let joined = linked(RESETS, INPUTS);
    let report = run_on(&joined, "CLK-5", &options(RESETS, HOST));
    assert_eq!(line(&report), Some((Severity::Warning, vec![])));
}

#[test]
fn a_finding_that_takes_the_place_of_a_wider_one_stays_toned_down() {
    let checks = ["IO-1", "IO-6", "IO-10"].map(|id| crate::meta::check(id).expect("a check"));
    let report = run_with(&checks, &design(INPUTS), &options(INPUTS, HOST)).expect("it runs");
    let mut inputs = report.findings.iter().filter(|f| f.check == "IO-10");
    assert!(inputs.clone().any(|f| f.also == ["IO-6"]), "{report:#?}");
    assert!(inputs.all(|f| f.severity == Severity::Suggestion && f.toned_down.is_some()));
}

#[test]
fn the_leakage_checks_take_their_budget_from_the_supply() {
    let currents = |text: &str| -> (usize, usize) {
        let report = run(DIVIDERS, "LEAK-1", text);
        let toned = report.findings.iter().filter(|f| f.toned_down.is_some());
        (report.findings.len(), toned.count())
    };
    let (found, _) = currents("");
    assert!(found > 0);
    for text in [
        "[intent]\nleakage = \"normal\"\npower = [\"mains\"]\n",
        "[intent]\npower = [\"battery\", \"usb\"]\n",
        "[intent]\npower = [\"host\"]\n",
    ] {
        assert_eq!(currents(text), (found, 0), "{text}");
    }
    let (tight, toned) = currents("[intent]\nleakage = \"very_low\"\npower = [\"mains\"]\n");
    assert!(tight > found, "{tight} with very_low, {found} without");
    assert_eq!(toned, 0);
    // A more generous budget removes nothing
    let report = run(DIVIDERS, "LEAK-1", "[intent]\npower = [\"mains\"]\n");
    assert_eq!(report.findings.len(), found);
    let toned: Vec<_> = report
        .findings
        .iter()
        .filter_map(|f| f.toned_down.as_ref())
        .collect();
    assert!(!toned.is_empty());
    assert!(toned.iter().all(|t| t.by == ["power = [\"mains\"]"]));
    // The project's own value holds
    let own = "[intent]\npower = [\"mains\"]\n[checks.\"LEAK-1\"]\nmax_current = 100e-6\n";
    assert_eq!(currents(own), (found, 0));
}

/// LEAK-7 takes in the finding of LEAK-1 on the same divider, with its severity
#[test]
fn a_finding_that_a_lowered_one_goes_into_names_the_fact() {
    const CASE: &str = "leak-7_battery_dividers";
    let found = |text: &str| {
        let checks = ["LEAK-1", "LEAK-7"].map(|id| crate::meta::check(id).expect("a check"));
        let report = run_with(&checks, &design(CASE), &options(CASE, text)).expect("it runs");
        let mut taken = report.findings.into_iter();
        let finding = taken.find(|f| f.also == ["LEAK-1"]).expect("the divider");
        (finding.severity, finding.toned_down.map(|t| t.facts()))
    };
    assert_eq!(found(""), (Severity::Warning, None));
    let by = Some("power = [\"mains\"]".to_owned());
    let mains = found("[intent]\npower = [\"mains\"]\n");
    assert_eq!(mains, (Severity::Suggestion, by));
}

#[test]
fn mounting_accepts_the_mix_and_finds_what_contradicts_it() {
    let found = |text: &str| -> Vec<(String, String, bool)> {
        let report = run(ONE_THT, "BOM-3", text);
        let findings = report.findings.iter();
        let shown = |f: &Finding| {
            let is_toned = f.toned_down.is_some();
            (f.fingerprint.clone(), f.message.clone(), is_toned)
        };
        findings.map(shown).collect()
    };
    let of = |found: &[(String, String, bool)], fingerprint: &str| {
        let mut all = found.iter().filter(|(f, ..)| f == fingerprint);
        let (_, message, is_toned) = all.next().expect("the finding").clone();
        (message, is_toned)
    };
    const PART: &str = "BOM-3:part C13";
    assert!(!of(&found(""), PART).1);
    // The mix is what the project says it is not: one finding with both, at its severity
    let (message, is_toned) = of(&found("[intent]\nmounting = \"smd\"\n"), PART);
    assert!(
        message.contains("mounted another way than the project file states"),
        "{message}"
    );
    assert!(message.contains("1 part THT (C13)"), "{message}");
    assert!(!is_toned);
    let tht = found("[intent]\nmounting = \"tht\"\n");
    assert_eq!(
        of(&tht, PART),
        ("1 part THT (C13) among 32 SMD".to_owned(), true)
    );
    let odd = tht
        .iter()
        .find(|(_, m, _)| m.contains("mounted another way"));
    assert!(odd.is_some_and(|(.., is_toned)| !is_toned));
}

#[test]
fn a_fact_that_the_design_contradicts_is_noted() {
    let notes = |case: &str, text: &str| -> Vec<String> {
        let report = run(case, "BOM-3", text);
        let notes = report.notes.into_iter().filter(|n| n.kind == "facts");
        notes.map(|n| n.message).collect()
    };
    assert!(notes(ONE_THT, "").is_empty());
    let smd = notes(ONE_THT, "[intent]\nmounting = \"smd\"\n");
    assert_eq!(smd, ["mounting = \"smd\", but C13 is mounted another way"]);
    let odd = "[intent]\nhost_board = false\npower = [\"host\"]\n";
    assert_eq!(
        notes(MIX, odd),
        ["host_board = false, but power = [\"host\"]"]
    );
    let text = (1..=6).fold(HOST.to_owned(), |text, n| {
        format!("{text}[connectors.J{n}]\ncable_length = 1\n")
    });
    let alone = "host_board = true, but no connector can be the one to a host board";
    assert_eq!(notes(MIX, &text), [alone]);
}

#[test]
fn every_report_names_the_fact_and_counts_its_findings() {
    let report = run(INPUTS, "IO-10", HOST);
    let n = report.findings.len();
    let counted = format!("{n} toned down by host_board = true");
    let text = report.to_text();
    assert!(text.contains(&counted), "{text}");
    assert!(
        text.contains("(warning without host_board = true)"),
        "{text}"
    );
    let markdown = report.to_markdown();
    assert!(markdown.contains(&counted), "{markdown}");
    assert!(
        markdown.contains("(warning without host_board = true)"),
        "{markdown}"
    );
    let sarif = report.to_sarif("", "t.kicad_sch");
    assert!(sarif.contains(&counted), "{sarif}");
    assert!(sarif.contains("\"toned_down\""), "{sarif}");
    let json = serde_json::to_value(&report).expect("JSON");
    assert_eq!(json["summary"]["toned_down"]["host_board = true"], n);
    assert_eq!(json["findings"][0]["toned_down"]["from"], "warning");
}

#[test]
fn no_check_of_damage_is_toned_down() {
    for check in registered() {
        let (meta, rules) = (check.meta(), check.fact_rules());
        let tones = |f: &Follows| matches!(f.effect, Effect::ToneDown { .. });
        let lowered = rules.follows.iter().filter(|f| tones(f));
        for follows in lowered {
            assert_ne!(
                meta.severity,
                Severity::Error,
                "{}: an error is damage",
                meta.id
            );
            assert_ne!(rules.damage, Damage::Possible, "{}", meta.id);
            if matches!(rules.damage, Damage::UnlessHost(_)) {
                assert_eq!(follows.fact, Fact::HostBoard, "{}", meta.id);
            }
        }
        for follows in rules.follows {
            assert!(!follows.reason.is_empty(), "{}", meta.id);
            if let Effect::Budget(budget) = follows.effect {
                let param = meta.params.iter().find(|p| p.name == budget.param);
                assert!(param.is_some(), "{}: no param {}", meta.id, budget.param);
            }
        }
        // A judgement lists what to look at: it has nothing to lower
        assert!(
            meta.tier != Tier::Judgement || rules.follows.is_empty(),
            "{}",
            meta.id
        );
    }
}
