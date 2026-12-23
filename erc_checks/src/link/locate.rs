//! Where a finding about a linked board shows on the host (NET-13).
//!
//! An editor of the host project places markers only on the host's own sheets; a linked board's items sit in
//! another project's files. A finding that names a linked board's items gets a location on the host part the
//! board is linked through: the connector whose `Internals` names it, or for a board placed on a breakout's
//! needles, the needle part. A board linked to another linked board shows on the host part that links the first.

use crate::finding::{Finding, locations, sort_locations};
use erc_model::{BoardId, Design, NetId, PartId, Subject};
use std::collections::{BTreeMap, BTreeSet};

/// The most host parts one linked board adds to a finding's locations (a board on many needles)
pub const HOST_PARTS_MAX: usize = 4;

/// The host is the design's first board
const HOST: BoardId = BoardId(0);

/// Adds to each finding that names a linked board's items a location on the host part that board is linked
/// through (`linked board dut through J2`)
pub(crate) fn add_host_locations<'f>(
    design: &Design,
    findings: impl Iterator<Item = &'f mut Finding>,
) {
    if design.links.is_empty() {
        return;
    }
    let via = host_parts(design);
    for f in findings {
        add(design, &via, f);
    }
}

/// The host locations of one finding: for each linked board it names, the host parts that are its subjects, else
/// those with a pin on a host net it names, else the first host part that links the board
fn add(design: &Design, via: &[BTreeSet<PartId>], f: &mut Finding) {
    let host = design.board(HOST);
    let named: Vec<Subject> = f
        .subjects
        .iter()
        .chain(&f.related)
        .map(|s| s.subject)
        .collect();
    let boards: BTreeSet<BoardId> = named
        .iter()
        .map(|s| s.board())
        .filter(|b| *b != HOST)
        .collect();
    if boards.is_empty() {
        return;
    }
    let nets: BTreeSet<NetId> = named
        .iter()
        .filter_map(|s| match *s {
            Subject::Net(b, n) if b == HOST => Some(n),
            Subject::Pin(b, p) if b == HOST => host.pin(p).net,
            _ => None,
        })
        .collect();
    let on_nets = |p: &PartId| {
        host.part(*p)
            .pins
            .iter()
            .any(|pin| host.pin(*pin).net.is_some_and(|n| nets.contains(&n)))
    };
    let subjects: BTreeSet<PartId> = f
        .subjects
        .iter()
        .filter_map(|s| match s.subject {
            Subject::Part(b, p) if b == HOST => Some(p),
            _ => None,
        })
        .collect();
    let mut added = false;
    for b in boards {
        let Some(parts) = via.get(b.index()) else {
            continue;
        };
        let mut chosen: Vec<PartId> = parts
            .intersection(&subjects)
            .copied()
            .take(HOST_PARTS_MAX)
            .collect();
        if chosen.is_empty() {
            chosen.extend(parts.iter().copied().filter(on_nets).take(HOST_PARTS_MAX));
        }
        if chosen.is_empty() {
            chosen.extend(parts.first());
        }
        let name = &design.board(b).name;
        for p in chosen {
            for mut l in locations(host, Subject::Part(HOST, p)) {
                let part = l.what.strip_prefix("symbol ").unwrap_or(&l.what);
                l.what = format!("linked board {name} through {part}");
                f.locations.push(l);
                added = true;
            }
        }
    }
    if added {
        sort_locations(&mut f.locations);
    }
}

/// For each board of the design, the host parts it is linked through by the fewest links; empty for the host and
/// for a board no link reaches
fn host_parts(design: &Design) -> Vec<BTreeSet<PartId>> {
    let mut via: Vec<Option<BTreeSet<PartId>>> = vec![None; design.boards.len()];
    via[HOST.index()] = Some(BTreeSet::new());
    // Each round reaches the boards one link further from the host
    loop {
        let mut next: BTreeMap<usize, BTreeSet<PartId>> = BTreeMap::new();
        for l in &design.links {
            for (near, far) in [(l.a, l.b), (l.b, l.a)] {
                let (Some(parts), None) = (&via[near.0.index()], &via[far.0.index()]) else {
                    continue;
                };
                let entry = next.entry(far.0.index()).or_default();
                if near.0 == HOST {
                    entry.insert(near.1);
                } else {
                    entry.extend(parts);
                }
            }
        }
        if next.is_empty() {
            break;
        }
        for (b, parts) in next {
            via[b] = Some(parts);
        }
    }
    via.into_iter().map(Option::unwrap_or_default).collect()
}
