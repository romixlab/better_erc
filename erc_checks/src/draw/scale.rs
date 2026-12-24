//! The work of the `DRAW` checks grows with a sheet, not with the pairs of things on it

use super::near::work;
use crate::{RunOptions, run_with};
use erc_model::Design;
use std::fmt::Write;

/// How many resistors stand in one column
const ROWS: usize = 20;

/// A sheet of `n` resistors in columns, each pin wired to a global label it shares with the next resistor
fn sheet(n: usize) -> String {
    const EFFECTS: &str = "(effects (font (size 1.27 1.27)))";
    let uuid = |i: usize| format!("(uuid \"e9000000-0000-4000-8000-{i:012x}\")");
    let pin = |at: &str, number: u8| {
        format!(
            "(pin passive line (at {at}) (length 1.27) (name \"~\" {EFFECTS}) (number \"{number}\" {EFFECTS}))"
        )
    };
    let mut s = format!(
        "(kicad_sch (version 20231120) (generator \"eeschema\") (generator_version \"8.0\") {} (paper \"A0\") \
         (lib_symbols (symbol \"Test:R\" (pin_numbers (hide yes)) (pin_names (hide yes)) \
         (property \"Reference\" \"R\" (at 0 0 0) {EFFECTS}) (property \"Value\" \"R\" (at 0 0 0) {EFFECTS}) \
         (symbol \"R_0_1\" (rectangle (start -2.54 -1.016) (end 2.54 1.016) (stroke (width 0.254) (type default)) \
         (fill (type none)))) (symbol \"R_1_1\" {} {})))",
        uuid(0),
        pin("-3.81 0 0", 1),
        pin("3.81 0 180", 2),
    );
    for i in 0..n {
        let (x, y) = (
            50.8 + 50.8 * (i / ROWS) as f64,
            25.4 + 7.62 * (i % ROWS) as f64,
        );
        let id = |k: usize| uuid(1 + i * 5 + k);
        let r = i + 1;
        let _ = write!(
            s,
            "(symbol (lib_id \"Test:R\") (at {x:.2} {y:.2} 0) (unit 1) {} \
             (property \"Reference\" \"R{r}\" (at {x:.2} {:.2} 0) {EFFECTS}) \
             (property \"Value\" \"10k\" (at {x:.2} {:.2} 0) {EFFECTS}) (instances (project \"t\" \
             (path \"/e9000000-0000-4000-8000-000000000000\" (reference \"R{r}\") (unit 1)))))",
            id(0),
            y - 2.54,
            y + 2.54,
        );
        for (k, (side, turn, justify)) in [(-1.0, 180, "right"), (1.0, 0, "left")]
            .into_iter()
            .enumerate()
        {
            let (pin, end) = (x + side * 3.81, x + side * 8.89);
            let _ = write!(
                s,
                "(wire (pts (xy {pin:.2} {y:.2}) (xy {end:.2} {y:.2})) (stroke (width 0) (type default)) {}) \
                 (global_label \"N{}\" (shape input) (at {end:.2} {y:.2} {turn}) \
                 (effects (font (size 1.27 1.27)) (justify {justify})) {})",
                id(1 + k),
                i + k,
                id(3 + k),
            );
        }
    }
    s.push_str("(sheet_instances (path \"/\" (page \"1\"))))");
    s
}

#[test]
fn four_times_the_symbols_is_about_four_times_the_work() {
    let design = |n: usize| {
        let files = erc_model::MemFiles::default().with("sheet.kicad_sch", sheet(n));
        let read = erc_kicad::project::read(&files, "sheet.kicad_sch", &Default::default());
        read.unwrap().design
    };
    let (small, large) = (design(3 * ROWS), design(12 * ROWS));
    let mut looked_up = 0;
    for check in crate::meta::registered() {
        if check.meta().category != "DRAW" {
            continue;
        }
        let looked = |design: &Design| {
            work::of(|| {
                run_with(&[check], design, &RunOptions::default()).unwrap();
            })
        };
        let (few, many) = (looked(&small), looked(&large));
        looked_up += usize::from(few > 0);
        // A walk over all pairs would be 16 times the work; a column at the edge has fewer neighbours than one inside
        assert!(
            many <= 6 * few,
            "{}: {few} boxes looked at for {} resistors, {many} for {}",
            check.meta().id,
            3 * ROWS,
            12 * ROWS
        );
    }
    assert!(looked_up > 10, "only {looked_up} checks look boxes up");
}
