//! The canonical order of labels and no-connect flags, against the sort keys built one item at a time

use erc_model::canon::natural_cmp;
use erc_model::design::{Board, Label, NoConnect};
use erc_model::dump::{label_lines, nc_lines, tok};
use erc_model::layout::MmPt;
use erc_model::{DirFiles, ImportOptions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The names as tokens, the second and later of one name numbered
fn keyed<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    names
        .map(|n| {
            let k = seen.entry(n).or_insert(0);
            *k += 1;
            if *k > 1 {
                format!("{} #{k}", tok(n))
            } else {
                tok(n)
            }
        })
        .collect()
}

/// The line of one label, the keys of all nets built for it alone
fn label_line(b: &Board, l: &Label) -> String {
    let keys = keyed(b.nets.iter().map(|n| n.name.as_str()));
    let (sheet, text) = (tok(&b.sheet_path(l.sheet)), tok(&l.text));
    let mut line = format!("label {sheet} {} {text}", l.kind.name());
    if let Some(at) = l.at {
        line += &format!(" at {}", MmPt(at));
    }
    if let Some(s) = &l.shape {
        line += &format!(" shape {}", tok(s));
    }
    if let Some(c) = l.child {
        line += &format!(" child {}", tok(&b.sheet_path(c)));
    }
    if let Some(n) = l.net {
        line += &format!(" net {}", keys[n.index()]);
    }
    if l.dangling {
        line += " dangling";
    }
    for (k, v) in &l.fields {
        line += &format!(" field {} {}", tok(k), tok(v));
    }
    line
}

/// The line of one no-connect flag, the keys of all parts built for it alone
fn nc_line(b: &Board, n: &NoConnect) -> String {
    let parts = keyed(b.parts.iter().map(|p| p.designator.as_str()));
    let mut line = format!("nc {} at {}", tok(&b.sheet_path(n.sheet)), MmPt(n.at));
    if let Some(p) = n.pin {
        let pin = b.pin(p);
        let earlier = b.part(pin.part).pins.iter();
        let same = earlier
            .filter(|q| b.pin(**q).number == pin.number && **q < p)
            .count();
        line += &format!(" pin {} {}", parts[pin.part.index()], tok(&pin.number));
        if same > 0 {
            line += &format!(" #{}", same + 1);
        }
    }
    line
}

/// `items` in the natural order of their lines, equal ones as they came
fn sorted<T: Clone>(items: &[T], line: impl Fn(&T) -> String) -> Vec<T> {
    let mut v: Vec<(String, T)> = items.iter().map(|x| (line(x), x.clone())).collect();
    v.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    v.into_iter().map(|(_, x)| x).collect()
}

/// Checks the lines of `board`, and the order it gets back after its labels and flags were turned around
fn same_order(board: &Board, name: &str) {
    let labels: Vec<String> = board.labels.iter().map(|l| label_line(board, l)).collect();
    let flags: Vec<String> = board
        .no_connects
        .iter()
        .map(|n| nc_line(board, n))
        .collect();
    assert_eq!(label_lines(board), labels, "{name}");
    assert_eq!(nc_lines(board), flags, "{name}");
    let mut turned = board.clone();
    turned.labels.reverse();
    turned.no_connects.reverse();
    let labels = sorted(&turned.labels, |l| label_line(board, l));
    let flags = sorted(&turned.no_connects, |n| nc_line(board, n));
    turned.finish();
    assert_eq!(turned.labels, labels, "{name}");
    assert_eq!(turned.no_connects, flags, "{name}");
    assert_eq!(&turned, board, "{name}");
}

/// The board with every label and flag twice, one reference for all parts, and nets of one name and of none
fn with_equal_names(board: &Board) -> Board {
    let mut b = board.clone();
    // Footprints find their parts by reference, which means nothing here
    b.layout = None;
    b.labels.extend(board.labels.iter().cloned());
    b.no_connects.extend(board.no_connects.iter().cloned());
    for p in &mut b.parts {
        p.designator = "U1".into();
    }
    for (i, n) in b.nets.iter_mut().enumerate() {
        n.name = if i % 2 == 0 {
            String::new()
        } else {
            "N".into()
        };
    }
    b.finish();
    b
}

/// The root sheet of every test design
fn designs() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let entries = std::fs::read_dir(dir).unwrap();
    entries
        .filter_map(|e| {
            let path = e.unwrap().path();
            if path.is_dir() {
                let name = format!("{}.kicad_sch", path.file_name()?.to_str()?);
                let root = path.join(name);
                return root.exists().then_some(root);
            }
            (path.extension()? == "kicad_sch").then_some(path)
        })
        .collect()
}

#[test]
fn labels_and_flags_keep_their_order() {
    let designs = designs();
    assert!(designs.len() > 500, "{}", designs.len());
    let check = |path: &PathBuf| {
        let files = DirFiles(path.parent().unwrap().to_path_buf());
        let main = path.file_name().unwrap().to_str().unwrap();
        // Some test designs are broken on purpose
        let Ok(read) = erc_kicad::project::read(&files, main, &ImportOptions::default()) else {
            return (0, 0);
        };
        let mut seen = (0, 0);
        for board in &read.design.boards {
            same_order(board, main);
            same_order(&with_equal_names(board), main);
            seen.0 += board.labels.len();
            seen.1 += board.no_connects.iter().filter(|n| n.pin.is_some()).count();
        }
        seen
    };
    let (labels, flags) = std::thread::scope(|s| {
        let parts = designs.chunks(designs.len().div_ceil(4));
        let threads: Vec<_> = parts
            .map(|part| s.spawn(move || part.iter().map(check).collect::<Vec<_>>()))
            .collect();
        let seen = threads.into_iter().flat_map(|t| t.join().unwrap());
        seen.fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
    });
    assert!(
        labels > 1000 && flags > 100,
        "{labels} labels, {flags} flags"
    );
}
