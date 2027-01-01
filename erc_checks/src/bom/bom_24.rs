//! `BOM-24` BOM or placement file does not match the board

use crate::meta::*;
use crate::text::{and_list, designators, first_of};
use crate::{Ctx, Finding};
use erc_analysis::fab_list::{self, FabList, ListKind, ListRow};
use erc_analysis::value;
use erc_model::class::PartClass;
use erc_model::layout::{Footprint, Side};
use erc_model::{PartId, Provenance, Subject, Value, View, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bom24;

const FILES: Param = Param {
    name: "files",
    default: 0.0,
    unit: PATHS,
    doc: "the exported BOM and placement files (CSV, or with tabs or semicolons), relative to the project directory; \
          the columns tell which is which",
    choices: &[],
};

/// [`FILES`] as the project file and `--set` name it
const FILES_KEY: &str = "BOM-24.files";

static META: CheckMeta = CheckMeta {
    id: "BOM-24",
    category: "BOM",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Variant,
        Need::Project(FILES_KEY),
    ],
    overlaps: &[],
    params: &[FILES],
};

/// Designators a message names before it counts the rest; the finding carries every part
const NAMES_MAX: usize = 8;

/// How far two values may differ as fractions and be the same one written differently
const SAME_VALUE: f64 = 1e-6;

/// The files of one kind, with what each says of each part
struct Lists<'c> {
    kind: ListKind,
    files: Vec<&'c str>,
    /// By designator: the rows that list it, with their file
    rows: BTreeMap<String, Vec<(&'c str, ListRow)>>,
}

impl<'c> Lists<'c> {
    fn new(kind: ListKind, read: &[(&'c str, FabList)]) -> Option<Lists<'c>> {
        let mut out = Lists {
            kind,
            files: Vec::new(),
            rows: BTreeMap::new(),
        };
        for (file, list) in read.iter().filter(|(_, l)| l.kind == kind) {
            out.files.push(*file);
            for row in &list.rows {
                for d in &row.designators {
                    let rows = out.rows.entry(d.clone()).or_default();
                    rows.push((*file, row.clone()));
                }
            }
        }
        (!out.files.is_empty()).then_some(out)
    }

    /// Whether a row lists the part as one to buy or place
    fn mounts(&self, designator: &str) -> bool {
        self.rows
            .get(designator)
            .is_some_and(|rows| rows.iter().any(|(_, r)| !r.not_fitted))
    }
}

/// The board as the variants in question mount it
struct Mounted<'c, 'a> {
    cx: &'c Ctx<'a>,
    /// The variant of the run, else the base design and every variant: the files may be of any of them
    views: Vec<View<'a>>,
    footprints: BTreeMap<PartId, &'a Footprint>,
}

impl<'c, 'a> Mounted<'c, 'a> {
    fn new(cx: &'c Ctx<'a>) -> Mounted<'c, 'a> {
        let b = cx.board();
        let mut views = vec![cx.view()];
        if cx.view().variant.is_none() {
            let all = (0..b.variants.len()).map(erc_model::VariantId::from_index);
            views.extend(all.map(|v| b.view(Some(v))));
        }
        let placed = b.layout.iter().flat_map(|l| &l.footprints);
        Mounted {
            cx,
            views,
            footprints: placed.filter_map(|f| Some((f.part?, f))).collect(),
        }
    }

    /// Fitted whichever variant the files are of, and something to buy: no test pad, fiducial or net tie
    fn is_bought(&self, part: PartId) -> bool {
        let class = self.cx.classes().get(part);
        self.views.iter().all(|v| v.in_bom(part))
            && !class.is_mechanical()
            && !matches!(class, PartClass::NetTie | PartClass::TestPoint)
    }

    /// Fitted in none of them
    fn is_left_out(&self, part: PartId) -> bool {
        self.views.iter().all(|v| !v.fitted(part))
    }

    /// The footprint of a part that belongs into the placement file
    fn placed(&self, part: PartId) -> Option<&'a Footprint> {
        let f = self.footprints.get(&part).copied()?;
        let listed = !f.attrs.exclude_from_pos_files
            && self
                .views
                .iter()
                .all(|v| v.flag(part, "in_pos_files") != Some(false));
        (listed && self.is_bought(part)).then_some(f)
    }
}

fn is_smd(f: &Footprint) -> bool {
    f.attrs.mount.as_deref() == Some("smd")
}

/// The parts the files of a kind should list. A placement file may be of one side, or of the SMD parts only: what it
/// has none of is not expected.
fn expected(m: &Mounted, lists: &Lists) -> Vec<PartId> {
    let b = m.cx.board();
    let listed = |p: PartId| lists.rows.contains_key(&b.part(p).designator);
    if lists.kind == ListKind::Bom {
        return m.cx.components().filter(|p| m.is_bought(*p)).collect();
    }
    let here: Vec<&Footprint> = m
        .footprints
        .iter()
        .filter(|(p, _)| listed(**p))
        .map(|(_, f)| *f)
        .collect();
    let sides: Vec<Side> = here.iter().map(|f| f.side).collect();
    let others = here.iter().any(|f| !is_smd(f));
    m.cx.components()
        .filter(|p| {
            m.placed(*p)
                .is_some_and(|f| sides.contains(&f.side) && (is_smd(f) || others))
        })
        .collect()
}

/// A designator's letters, when it has the plain form of letters and a number (`R12`, `U3A`)
fn letters(designator: &str) -> Option<&str> {
    let at = designator.find(|c: char| c.is_ascii_digit())?;
    let (letters, rest) = designator.split_at(at);
    let number = rest.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let plain = letters.chars().all(|c| c.is_ascii_alphabetic())
        && rest.len() - number.len() <= 1
        && number.chars().all(|c| c.is_ascii_digit());
    (!letters.is_empty() && plain).then_some(letters)
}

/// The listed designators that neither the schematic nor the board has. Kinds of part the design has none of (a bare
/// board, a screw) are added to a BOM on purpose, and without the board file nobody knows what only the board has.
fn strangers(m: &Mounted, lists: &Lists) -> BTreeSet<String> {
    let b = m.cx.board();
    if lists.kind == ListKind::Placement && b.layout.is_none() {
        return BTreeSet::new();
    }
    let kinds: BTreeSet<&str> =
        m.cx.components()
            .filter_map(|p| letters(&b.part(p).designator))
            .collect();
    let on_board: BTreeSet<&str> = b
        .layout
        .iter()
        .flat_map(|l| &l.footprints)
        .map(|f| f.reference.as_str())
        .collect();
    lists
        .rows
        .keys()
        .filter(|d| lists.mounts(d))
        .filter(|d| letters(d).is_some_and(|l| kinds.contains(l)))
        .filter(|d| b.part_by_designator(d).is_none() && !on_board.contains(d.as_str()))
        .cloned()
        .collect()
}

/// What is wrong, one finding for each and the kinds of file it is wrong in
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    Missing,
    LeftOut,
    Stranger,
}

impl Fault {
    fn key(self) -> &'static str {
        match self {
            Fault::Missing => "missing",
            Fault::LeftOut => "not fitted",
            Fault::Stranger => "not on the board",
        }
    }
}

/// `a.csv and b.csv`
fn names(lists: &[&Lists]) -> String {
    let files: Vec<&str> = lists.iter().flat_map(|l| l.files.iter().copied()).collect();
    and_list(&files)
}

/// What the files of these kinds are used for, as a participle
fn uses(lists: &[&Lists]) -> String {
    let words: Vec<&str> = lists
        .iter()
        .map(|l| match l.kind {
            ListKind::Bom => "bought",
            ListKind::Placement => "placed",
        })
        .collect();
    and_list(&words)
}

fn origin(file: &str) -> Provenance {
    Provenance::Placement { file: file.into() }
}

const FIX: &str = "export the BOM and the placement file again from the design as it is, for the variant that is built";

/// One finding over the parts or names with one fault in the files of the same kinds
fn finding(cx: &Ctx, fault: Fault, lists: &[&Lists], who: &BTreeSet<String>) -> Finding {
    let b = cx.board();
    let parts: Vec<PartId> = who.iter().filter_map(|d| b.part_by_designator(d)).collect();
    let (files, used) = (names(lists), uses(lists));
    let message = match fault {
        Fault::Missing => format!(
            "{}: fitted by the schematic, but {files} leaves them out or marks them as not fitted, so not {used}",
            designators(cx, parts.iter().copied())
        ),
        Fault::LeftOut => format!(
            "{}: not fitted by the schematic, but in {files} without a mark of that, so {used} all the same",
            designators(cx, parts.iter().copied())
        ),
        Fault::Stranger => {
            let mut all: Vec<&str> = who.iter().map(String::as_str).collect();
            all.sort_by(|a, b| natural_cmp(a, b));
            format!(
                "{}: in {files}, but neither in the schematic nor on the board",
                first_of(&all, NAMES_MAX)
            )
        }
    };
    let board = Subject::Board(cx.board_id);
    let mut f = cx.finding(&META).message(message).fix(FIX);
    f = if parts.is_empty() {
        f.subject(board)
    } else {
        f.parts(parts)
    };
    for l in lists {
        let kind = match l.kind {
            ListKind::Bom => "BOM",
            ListKind::Placement => "placement file",
        };
        f = f.key(format!("{} {kind}", fault.key()));
        for file in &l.files {
            f = f.fact(format!("{kind} read"), file, origin(file));
        }
    }
    for d in who {
        f = f.input(fault.key(), d);
    }
    f.build()
}

/// The parts a placement file puts on the other side than the board
fn wrong_sides(m: &Mounted, lists: &Lists) -> Option<Finding> {
    let (cx, b) = (m.cx, m.cx.board());
    let word = |s: Side| match s {
        Side::Front => "top",
        Side::Back => "bottom",
    };
    let wrong: Vec<(PartId, Side, Side, &str)> = m
        .footprints
        .iter()
        .filter_map(|(p, f)| {
            let rows = lists.rows.get(&b.part(*p).designator)?;
            // A panel lists a part several times: one row on the right side is enough
            if rows.iter().any(|(_, r)| r.side.is_none_or(|s| s == f.side)) {
                return None;
            }
            let (file, row) = rows.first()?;
            Some((*p, row.side?, f.side, *file))
        })
        .collect();
    if wrong.is_empty() {
        return None;
    }
    let told: Vec<String> = wrong
        .iter()
        .map(|(p, file, board, _)| {
            format!(
                "{} on the {} for {} on the board",
                b.part(*p).designator,
                word(*file),
                word(*board)
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .parts(wrong.iter().map(|w| w.0))
        .key("side")
        .message(format!(
            "{} has parts on the wrong side: {}",
            names(&[lists]),
            first_of(&told, NAMES_MAX)
        ))
        .fix(FIX);
    for (p, side, _, file) in &wrong {
        let name = format!("{} side", b.part(*p).designator);
        f = f
            .fact(name.clone(), word(*side), origin(file))
            .input(name, word(*side));
    }
    Some(f.build())
}

/// The parts whose value is another quantity in the BOM than in the schematic. Texts that are no quantities are not
/// compared: many exports write the part number there.
fn other_values(m: &Mounted, lists: &Lists) -> Option<Finding> {
    let (cx, b) = (m.cx, m.cx.board());
    let differs = |p: PartId, listed: &str| -> Option<String> {
        // A bare `10k` has the unit of the part's class
        let unit = cx.values().get(p).unit?;
        let there = Value::read(listed, Some(unit)).value.quantity()?;
        let mut drawn = None;
        for view in &m.views {
            let read = value::read(*view, p, Some(unit));
            let here = read.value?;
            let larger = here.abs().max(there.value.abs());
            if read.unit != Some(there.unit) || (here - there.value).abs() <= larger * SAME_VALUE {
                return None;
            }
            drawn.get_or_insert(read.text);
        }
        drawn
    };
    let mut wrong: Vec<(PartId, String, String, &str)> = Vec::new();
    for p in cx.components() {
        let rows = lists.rows.get(&b.part(p).designator);
        let first = rows.into_iter().flatten().find_map(|(file, row)| {
            let listed = row.value.as_deref()?;
            Some((p, listed.to_owned(), differs(p, listed)?, *file))
        });
        wrong.extend(first);
    }
    if wrong.is_empty() {
        return None;
    }
    let told: Vec<String> = wrong
        .iter()
        .map(|(p, listed, drawn, _)| {
            format!(
                "{} {listed} for {drawn} in the schematic",
                b.part(*p).designator
            )
        })
        .collect();
    let mut f = cx
        .finding(&META)
        .parts(wrong.iter().map(|w| w.0))
        .key("value")
        .message(format!(
            "{} has other values: {}",
            names(&[lists]),
            first_of(&told, NAMES_MAX)
        ))
        .fix(FIX);
    for (p, listed, _, file) in &wrong {
        let name = format!("{} listed value", b.part(*p).designator);
        f = f
            .fact(name.clone(), listed, origin(file))
            .input(name, listed);
    }
    Some(f.build())
}

/// Whether the files are of this design at all: most of what they list is here, and most of what they should list is
/// there. Else a note says so, and nothing is compared.
fn is_ours(m: &Mounted, lists: &Lists, wanted: &[PartId]) -> bool {
    let b = m.cx.board();
    let known = lists
        .rows
        .keys()
        .filter(|d| b.part_by_designator(d).is_some())
        .count();
    let found = wanted
        .iter()
        .filter(|p| lists.rows.contains_key(&b.part(**p).designator))
        .count();
    let ours = known * 2 >= lists.rows.len() && found * 2 >= wanted.len() && known > 0;
    if !ours {
        m.cx.note(format!(
            "BOM-24: {} is not compared with the board: of {} listed designators {known} are in the schematic, and \
             of {} parts that should be listed {found} are",
            names(&[lists]),
            lists.rows.len(),
            wanted.len()
        ));
    }
    ours
}

impl Check for Bom24 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The files of `BOM-24.files` against the parts of the board. A fault that the BOM and the placement file share
    /// is one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let Some(Ok(files)) = cx.path_files(FILES_KEY) else {
            return Vec::new();
        };
        let mut read = Vec::new();
        for (file, text) in files {
            match fab_list::read(text) {
                Some(list) => read.push((file, list)),
                None => cx.note(format!(
                    "BOM-24: {file} has no header row with a designator column: it is not compared"
                )),
            }
        }
        let b = cx.board();
        let m = Mounted::new(cx);
        let mut ours = Vec::new();
        for kind in [ListKind::Bom, ListKind::Placement] {
            if let Some(lists) = Lists::new(kind, &read) {
                let wanted = expected(&m, &lists);
                if is_ours(&m, &lists, &wanted) {
                    ours.push((lists, wanted));
                }
            }
        }
        // Each fault of each designator, with the files it is in by their place in `ours`
        let mut faults: BTreeMap<(Fault, String), Vec<usize>> = BTreeMap::new();
        for (i, (lists, wanted)) in ours.iter().enumerate() {
            let name = |p: &PartId| b.part(*p).designator.clone();
            let missing = wanted.iter().map(name);
            let missing = missing.filter(|d| !lists.mounts(d));
            let left_out = m.cx.components().filter(|p| m.is_left_out(*p));
            let left_out = left_out.map(|p| name(&p)).filter(|d| lists.mounts(d));
            let all = missing
                .map(|d| (Fault::Missing, d))
                .chain(left_out.map(|d| (Fault::LeftOut, d)))
                .chain(
                    strangers(&m, lists)
                        .into_iter()
                        .map(|d| (Fault::Stranger, d)),
                );
            for fault in all {
                faults.entry(fault).or_default().push(i);
            }
        }
        let mut groups: BTreeMap<(Fault, Vec<usize>), BTreeSet<String>> = BTreeMap::new();
        for ((fault, d), of) in faults {
            groups.entry((fault, of)).or_default().insert(d);
        }
        let mut out: Vec<Finding> = groups
            .iter()
            .map(|((fault, of), who)| {
                let lists: Vec<&Lists> = of.iter().map(|i| &ours[*i].0).collect();
                finding(cx, *fault, &lists, who)
            })
            .collect();
        for (lists, _) in &ours {
            match lists.kind {
                ListKind::Bom => out.extend(other_values(&m, lists)),
                ListKind::Placement => out.extend(wrong_sides(&m, lists)),
            }
        }
        out
    }
}

inventory::submit!(Registered(&Bom24));

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    // Exported before the last changes. Not in either file: R4, added since. In both without a mark: R2, which is not
    // fitted. R11 is in both and gone from the board. R5 is on the other side, R6 has another value. Right: R3 is
    // marked DNP in the BOM and not placed, R9 is kept out of position files, R10 is 0.01M for 10k, PCB1 is no part.
    #[test]
    fn old_files() {
        assert_eq!(
            testing::fingerprints(&Bom24, "bom-24_old_exports"),
            [
                "BOM-24:board bom-24_old_exports",
                "BOM-24:part R2",
                "BOM-24:part R4",
                "BOM-24:part R5",
                "BOM-24:part R6",
            ]
        );
    }

    /// The same board with the files of today
    #[test]
    fn fresh_files() {
        assert!(testing::fingerprints(&Bom24, "bom-24_fresh_exports").is_empty());
    }

    /// The old board's files on a sheet they are not of: a note, no findings
    #[test]
    fn files_of_another_board() {
        let mut opts = testing::with_project("bom-24_old_exports");
        let name = "bom-24_old_exports-bom.csv".to_owned();
        opts.config
            .paths
            .insert(FILES_KEY.into(), vec![name.clone()]);
        opts.config
            .files
            .insert(name, "Designator,Value\nU1,x\nU2,x\nU3,x\nR1,10k\n".into());
        let report = testing::report_with(&Bom24, "bom-24_old_exports", &opts);
        assert!(report.findings.is_empty(), "{:?}", report.findings);
        assert!(
            report
                .notes
                .iter()
                .any(|n| n.message.contains("is not compared")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn plain_designators() {
        assert_eq!(letters("R12"), Some("R"));
        assert_eq!(letters("U3A"), Some("U"));
        for other in ["R", "12", "R1_2", "TP", "J1-2", "R1AB"] {
            assert_eq!(letters(other), None, "{other}");
        }
    }
}
