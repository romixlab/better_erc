//! The example chips as pictures. After a wanted change, `BLESS=1 cargo test -p circuit_draw --test it` writes them
//! again; look at each before it is committed.

use super::{builtin, folded, opened};
use circuit_draw::{Colours, ElementState, Layout, Look, Sides, Symbol, TextRole, layout, picture};
use circuit_model::id::ObjectId;
use circuit_model::kinds::Body;
use paint_list::kurbo::{BezPath, PathEl, Point};
use paint_list::{Align, Color, Op};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

const COLOURS: Colours = Colours {
    frame: Color::from_rgb8(40, 40, 40),
    conducts: Color::from_rgb8(0, 130, 60),
    quiet: Color::from_rgb8(130, 130, 130),
};

fn hex(colour: Color) -> String {
    let c = colour.to_rgba8();
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// Two digits, and no minus before a zero
fn number(v: f64) -> String {
    let v = (v * 100.0).round() / 100.0;
    format!("{}", if v == 0.0 { 0.0 } else { v })
}

fn path(path: &BezPath) -> String {
    let at = |p: &Point| format!("{} {}", number(p.x), number(p.y));
    let parts = path.elements().iter().map(|el| match el {
        PathEl::MoveTo(p) => format!("M{}", at(p)),
        PathEl::LineTo(p) => format!("L{}", at(p)),
        PathEl::QuadTo(a, p) => format!("Q{} {}", at(a), at(p)),
        PathEl::CurveTo(a, b, p) => format!("C{} {} {}", at(a), at(b), at(p)),
        PathEl::ClosePath => "Z".to_owned(),
    });
    parts.collect()
}

fn svg(layout: &Layout, state: &dyn Fn(ObjectId) -> ElementState) -> String {
    let bounds = layout.bounds().inflate(1.0, 1.0);
    let view = [bounds.x0, bounds.y0, bounds.width(), bounds.height()].map(number);
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{}\" font-family=\"sans-serif\" font-size=\"1.8\">\n",
        view.join(" ")
    );
    for item in picture(layout, state, &COLOURS).items() {
        match item.op() {
            Op::Fill {
                path: p, colour, ..
            } => {
                writeln!(out, "<path d=\"{}\" fill=\"{}\"/>", path(p), hex(*colour)).unwrap();
            }
            Op::Stroke {
                path: p,
                stroke,
                colour,
            } => {
                let dashes = stroke.dashes.iter().map(|d| number(d * stroke.width));
                let dashes: Vec<String> = dashes.collect();
                let dashes = match dashes.is_empty() {
                    true => String::new(),
                    false => format!(" stroke-dasharray=\"{}\"", dashes.join(" ")),
                };
                let (d, colour, width) = (path(p), hex(*colour), number(stroke.width));
                writeln!(
                    out,
                    "<path d=\"{d}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"{width}\"{dashes}/>"
                )
                .unwrap();
            }
            other => panic!("the picture has only lines and areas: {other:?}"),
        }
    }
    for text in &layout.texts {
        let anchor = match text.align {
            Align::Start => "start",
            Align::Middle => "middle",
            Align::End => "end",
        };
        let colour = hex(match text.role {
            TextRole::Name => COLOURS.frame,
            TextRole::Note => COLOURS.quiet,
        });
        let words = text.text.replace('&', "&amp;").replace('<', "&lt;");
        let (x, y) = (number(text.at.x), number(text.at.y));
        writeln!(
            out,
            "<text x=\"{x}\" y=\"{y}\" text-anchor=\"{anchor}\" fill=\"{colour}\">{words}</text>"
        )
        .unwrap();
    }
    out + "</svg>\n"
}

fn check(name: &str, layout: &Layout, state: &dyn Fn(ObjectId) -> ElementState) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/golden/{name}.svg"));
    let drawn = svg(layout, state);
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(&file, drawn).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(
        drawn == expected,
        "{name} is drawn in another way than {}; BLESS=1 writes it again",
        file.display()
    );
}

/// The switches in one state, everything else in another
fn states(
    layout: &Layout,
    contacts: ElementState,
    others: ElementState,
) -> impl Fn(ObjectId) -> ElementState {
    let switches = layout
        .elements
        .iter()
        .filter(|e| matches!(e.symbol, Symbol::Contact(_)));
    let switches: BTreeSet<ObjectId> = switches.flat_map(|e| e.objects.clone()).collect();
    move |o| match switches.contains(&o) {
        true => contacts,
        false => others,
    }
}

#[test]
fn a_load_switch_that_is_on() {
    let layout = folded(&builtin("AOZ1375DI"), &Sides::new());
    check("aoz1375di", &layout, &|_| ElementState::Conducts);
}

#[test]
fn a_translator_that_is_off_with_its_channels_open() {
    let circuit = builtin("TXS0102");
    let repeats = circuit.drawn().objects.iter();
    let repeats = repeats.filter(|o| matches!(o.body, Body::Repeat(_)));
    let open = repeats.map(|o| o.id).collect();
    let layout = opened(&circuit, &Sides::new(), &open);
    check("txs0102", &layout, &|_| ElementState::Open);
}

#[test]
fn a_port_protector_with_pulls_that_are_not_known() {
    let layout = folded(&builtin("TPD6S300A"), &Sides::new());
    let state = states(&layout, ElementState::Open, ElementState::NotKnown);
    check("tpd6s300a", &layout, &state);
}

/// About a side panel at the size of small text, millimetres
const NARROW: f64 = 36.0;

#[test]
fn a_translator_in_a_narrow_panel() {
    let look = Look {
        width: Some(NARROW),
        ..Look::default()
    };
    let layout = layout(&builtin("TXS0102"), &look);
    check("txs0102_narrow", &layout, &|_| ElementState::Conducts);
}

#[test]
fn a_part_with_gates_in_a_narrow_panel() {
    let look = Look {
        width: Some(NARROW),
        ..Look::default()
    };
    let layout = layout(&builtin("SN74LXC8T245"), &look);
    let state = states(&layout, ElementState::Open, ElementState::Conducts);
    check("sn74lxc8t245_narrow", &layout, &state);
}

/// Two of seven drivers are off
#[test]
fn channels_in_two_states_in_a_narrow_panel() {
    let circuit = builtin("ULN2003A");
    let objects = circuit.flat().objects.iter();
    let drivers = objects.filter(|o| matches!(o.body, Body::Switch(_)));
    let off: BTreeSet<ObjectId> = drivers.map(|o| o.id).skip(2).take(2).collect();
    assert_eq!(off.len(), 2);
    let state = |id: ObjectId| match off.contains(&id) {
        true => ElementState::Open,
        false => ElementState::Conducts,
    };
    let look = Look {
        width: Some(NARROW),
        state: Some(&state),
        ..Look::default()
    };
    check("uln2003a_narrow", &layout(&circuit, &look), &state);
}
