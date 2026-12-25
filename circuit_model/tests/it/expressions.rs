use circuit_model::expr::{Syntax, spice_number};
use circuit_model::{Binary, Expr};

fn plain(text: &str) -> Expr {
    Expr::parse(text, Syntax::Plain).unwrap_or_else(|e| panic!("{text}: {e}"))
}

#[test]
fn an_expression_is_written_as_it_is_read() {
    for text in [
        "1.0",
        "-2.5",
        "a + b * c",
        "(a + b) * c",
        "a - (b - c)",
        "a - b - c",
        "a / (b * c)",
        "2.0**-1.0",
        "(-2.0)**2.0",
        "-(2.0**2.0)",
        "-(2.0)",
        "-a",
        "--a",
        "!(a > 1.0) && b <= 20e3 || c != 0.0",
        "V(out) * 2.0 + V(a, b) - I(R1)",
        "V(\"net 1\", \"0\")",
        "a > 0.0 ? 1.0 : b > 0.0 ? 2.0 : 3.0",
        "(a ? b : c) ? 1.0 : 2.0",
        "limit(time * 1e6, 0.0, vmax)",
        "\"time\" + \"a b\"",
        "\"v\"(a)",
    ] {
        let e = plain(text);
        assert_eq!(plain(&e.to_string()), e, "{text} was written {e}");
    }
    assert_eq!(plain("a + b * c").to_string(), "a + b * c");
    assert_eq!(plain("((a))+(b*c)").to_string(), "a + b * c");
}

#[test]
fn a_minus_before_a_power_is_outside_of_it() {
    assert_eq!(plain("-2**2").constant(&|_| None), Some(-4.0));
    assert_eq!(plain("(-2)**2").constant(&|_| None), Some(4.0));
}

#[test]
fn spice_numbers_have_suffixes_and_units() {
    for (text, value) in [
        ("4.7u", 4.7e-6),
        ("10k", 10e3),
        ("1meg", 1e6),
        ("1MEGohm", 1e6),
        ("3.3m", 3.3e-3),
        ("100nF", 100e-9),
        ("2.2pF", 2.2e-12),
        ("5V", 5.0),
        ("1e-3k", 1.0),
        (".5", 0.5),
        ("1f", 1e-15),
        ("1mil", 25.4e-6),
    ] {
        assert_eq!(spice_number(text), Some((value, "")), "{text}");
    }
    assert_eq!(spice_number("k1"), None);
    assert_eq!(spice_number("1e400"), None);
}

#[test]
fn spice_expressions_know_its_signs_and_names() {
    let e = Expr::parse("{Ron*2k + V(x.1#int)^2}", Syntax::Spice).unwrap();
    assert_eq!(e.to_string(), "Ron * 2000.0 + V(\"x.1#int\")**2.0");
    assert!(matches!(e, Expr::Binary(Binary::Add, ..)));
}
