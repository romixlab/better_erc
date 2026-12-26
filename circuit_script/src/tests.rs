use super::*;
use circuit_model::expr::Expr;
use circuit_model::id::Ref;
use sw_script_engine::FaultKind;

/// A part with the pins A, B, C, EN and VCC and this script
fn scripted(script: &str) -> Scripted {
    let pins = ["A", "B", "C", "EN", "VCC"];
    Scripted {
        pins: pins
            .map(|name| (name.to_owned(), Ref::Name(name.to_owned())))
            .into(),
        script: script.to_owned(),
        values: Vec::new(),
    }
}

fn run_within(script: &str, limits: &Limits) -> Result<ScriptTable, ScriptError> {
    table(Origin::BuiltIn, &scripted(script), limits)
}

fn run(script: &str) -> Result<ScriptTable, ScriptError> {
    run_within(script, &Limits::default())
}

const SWITCH: &str = r#"
fn reads() { #{ EN: "level", VCC: "supply" } }
fn rest(pin) {
    if pin.VCC == "unpowered" { return #{ B: #{ A: "unknown" } }; }
    #{ B: #{ A: if pin.EN == "high" { "closed" } else { "open" } } }
}
"#;

#[test]
fn a_script_is_a_table_of_every_state() {
    let table = run(SWITCH).expect("it runs");
    assert_eq!(table.pins, ["EN", "VCC"]);
    assert_eq!(table.pairs, [("A".to_owned(), "B".to_owned())]);
    let rows: Vec<_> = table
        .rows
        .iter()
        .map(|row| (row.states.as_slice(), row.answers.as_slice()))
        .collect();
    use PinState::{High, Low, Powered, Unpowered};
    use ScriptAnswer::{Closed, Open, Unknown};
    assert_eq!(
        rows,
        [
            (&[High, Powered][..], &[Closed][..]),
            (&[High, Unpowered], &[Unknown]),
            (&[Low, Powered], &[Open]),
            (&[Low, Unpowered], &[Unknown]),
        ]
    );
}

#[test]
fn a_script_of_a_project_does_not_run() {
    // An endless one, too: it is not even read
    for script in [SWITCH, "fn reads() { loop { } }", "no script"] {
        let refused = table(Origin::Project, &scripted(script), &Limits::default());
        assert_eq!(refused, Err(ScriptError::FromProject));
    }
    let why = ScriptError::FromProject.to_string();
    assert!(why.contains("a file of the project"), "{why}");
}

#[test]
fn a_pair_told_of_in_some_states_only_is_not_known_in_the_others() {
    let table = run(r#"
        fn reads() { #{ EN: "level" } }
        fn rest(pin) { if pin.EN == "high" { #{ A: #{ B: "open" } } } else { #{} } }
    "#)
    .expect("it runs");
    let answers: Vec<_> = table.rows.iter().map(|row| row.answers[0]).collect();
    assert_eq!(answers, [ScriptAnswer::Open, ScriptAnswer::Unknown]);
}

#[test]
fn all_runs_together_keep_to_the_steps() {
    let limits = Limits {
        steps_max: 2_000,
        ..Limits::default()
    };
    let endless = r#"fn reads() { #{} } fn rest(pin) { loop { } }"#;
    let caught = r#"fn reads() { #{} } fn rest(pin) { loop { try { loop { } } catch { } } }"#;
    let endless_reads = r#"fn reads() { loop { } } fn rest(pin) { #{} }"#;
    for script in [endless, caught, endless_reads] {
        assert_eq!(run_within(script, &limits), Err(ScriptError::Steps(2_000)));
    }
    // One run of it is far below the limit, its four together are not
    let each = |reads: &str| {
        format!(
            "fn reads() {{ {reads} }} fn rest(pin) {{ let n = 0; while n < 800 {{ n += 1; }} #{{}} }}"
        )
    };
    assert!(run_within(&each("#{}"), &limits).is_ok(), "one run");
    let four = each(r#"#{ EN: "level", VCC: "supply" }"#);
    assert_eq!(run_within(&four, &limits), Err(ScriptError::Steps(2_000)));
}

#[test]
fn states_output_and_table_have_limits() {
    let limits = |states_max, output_pairs_max, table_answers_max| Limits {
        states_max,
        output_pairs_max,
        table_answers_max,
        ..Limits::default()
    };
    let script = r#"
        fn reads() { #{ EN: "level", VCC: "supply" } }
        fn rest(pin) { #{ A: #{ B: "open", C: "open" } } }
    "#;
    // Four states, two pairs, eight answers
    assert!(run_within(script, &limits(4, 2, 8)).is_ok());
    for (limits, why) in [
        (limits(3, 2, 8), ScriptError::States(3)),
        (limits(4, 1, 8), ScriptError::Output(1)),
        (limits(4, 2, 7), ScriptError::Table(7)),
    ] {
        assert_eq!(run_within(script, &limits), Err(why));
    }
}

#[test]
fn the_engine_ends_a_value_that_grows() {
    let grows = "fn reads() { let text = \"x\"; loop { text += text; } }";
    let Err(ScriptError::Ended(fault)) = run(grows) else {
        panic!("the text ends it");
    };
    assert_eq!(fault.kind, FaultKind::Limit);
}

#[test]
fn a_script_has_no_way_out() {
    for call in ["eval(\"1\")", "sleep(1)", "timestamp()", "open_file(\"a\")"] {
        let script = format!("fn reads() {{ {call} }} fn rest(pin) {{ #{{}} }}");
        assert!(matches!(run(&script), Err(ScriptError::Ended(_))), "{call}");
    }
}

#[test]
fn a_mistake_says_what_and_where() {
    let with_rest = |rest: &str| format!("fn reads() {{ #{{}} }}\nfn rest(pin) {{ {rest} }}");
    for (script, why) in [
        ("fn reads() { #{} }".to_owned(), "rest"),
        ("fn rest(pin) { #{} }".to_owned(), "reads"),
        ("fn reads() {".to_owned(), "line 1"),
        (with_rest("pin.EN"), "line 2, character "),
        (with_rest("1"), "`rest` is no map"),
        (with_rest("#{ X: #{ A: \"open\" } }"), "it names X"),
        (with_rest("#{ A: #{ A: \"open\" } }"), "joins A to itself"),
        (with_rest("#{ A: #{ B: \"shut\" } }"), "neither \"closed\""),
        (
            with_rest("#{ A: #{ B: \"open\" }, B: #{ A: \"closed\" } }"),
            "says two things",
        ),
        (
            "fn reads() { #{ EN: \"input\" } } fn rest(pin) { #{} }".to_owned(),
            "neither a \"level\"",
        ),
    ] {
        let told = run(&script).expect_err(&script).to_string();
        assert!(told.contains(why), "`{why}` is not in: {told}");
    }
}

#[test]
fn values_that_no_script_is_given_are_refused() {
    let mut with_values = scripted(SWITCH);
    with_values.values = vec![("k".to_owned(), Expr::Number(2.0))];
    let refused = table(Origin::BuiltIn, &with_values, &Limits::default());
    assert_eq!(refused, Err(ScriptError::Values));
}
