//! What a circuit file costs: bytes of one chip and of an edit, bytes and time of many objects.
//!
//! `cargo run --release -p circuit_tape --example numbers [FILE.circuit]` also writes the one-chip file when named.

use circuit_model::*;
use std::time::Instant;

const CHIPS: &str = include_str!("../../circuit_model/tests/data/chips.toml");

fn ladder(resistors: usize) -> Library {
    let mut b = Builder::new("ladder");
    for i in 0..resistors {
        let (a, to) = (b.node(&format!("n{i}")), b.node(&format!("n{}", i + 1)));
        let ohms = Some(Limits::of(Expr::Number(1e3 + i as f64)).into());
        let model = None;
        b.add(
            Object::new(Resistor {
                a,
                b: to,
                ohms,
                on: None,
                model,
            })
            .named(format!("R{i}")),
        );
    }
    Library {
        circuits: vec![b.finish().0],
    }
}

fn main() {
    let mut chips = text::read(CHIPS).expect("the examples read").library;
    let whole = circuit_tape::create(&chips).expect("three chips");
    println!(
        "three chips, {} objects: {} B",
        chips
            .circuits
            .iter()
            .map(|c| c.objects.len())
            .sum::<usize>(),
        whole.len()
    );
    chips.circuits.truncate(1);
    let one = circuit_tape::create(&chips).expect("one chip");
    println!(
        "one chip, {} objects: {} B",
        chips.circuits[0].objects.len(),
        one.len()
    );
    if let Some(path) = std::env::args().nth(1) {
        std::fs::write(path, &one).expect("the path named can be written");
    }
    let mut file = one;
    for edit in 1..=3 {
        chips.circuits[0].title = format!("edit {edit}");
        let next = circuit_tape::update(&file, &chips).expect("an edit");
        println!("  edit {edit}: + {} B", next.len() - file.len());
        file = next;
    }
    for resistors in [500, 5000] {
        let l = ladder(resistors);
        let time = Instant::now();
        let file = circuit_tape::create(&l).expect("a ladder");
        let write = time.elapsed();
        // The fastest of a few: the others are what else the computer does
        let open = (0..5).map(|_| {
            let time = Instant::now();
            assert!(
                circuit_tape::open(&file)
                    .expect("the ladder opens")
                    .losses
                    .is_empty(),
                "a whole file"
            );
            time.elapsed()
        });
        let open = open.min().expect("five runs");
        let count = l.circuits[0].objects.len();
        println!(
            "{count} objects: {} B, write {write:.1?}, open {open:.1?}",
            file.len()
        );
    }
}
