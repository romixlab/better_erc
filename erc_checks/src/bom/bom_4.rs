//! `BOM-4` Propose consolidating identical resistors into resistor networks

use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::graph::net_pins;
use erc_analysis::package::Package;
use erc_analysis::value::format_si;
use erc_model::layout::{Pt, mm_to_nm};
use erc_model::{ESeries, EcadPinType, NetId, NetKind, PartId, Unit, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Bom4;

static META: CheckMeta = CheckMeta {
    id: "BOM-4",
    category: "BOM",
    severity: Severity::Suggestion,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &[],
    params: &[
        Param {
            name: "min_group",
            default: 4.0,
            unit: "parts",
            doc: "the smallest group of identical resistors worth an array (common arrays hold 2 or 4 elements)",
            choices: &[],
        },
        Param {
            name: "spread_max",
            default: 10.0,
            unit: "mm",
            doc: "how far apart on the board the resistors of a group may sit, centre to centre, to share an array",
            choices: &[],
        },
    ],
};

/// A kind of isolated chip resistor array that several makers stock: the case size of each element, the element
/// counts, and the E24 value range. From the Panasonic EXB datasheet (AOC0000C14, 2020: EXB14V/18V 0201 × 2 and × 4,
/// EXB24V/28V 0402 × 2 and × 4, EXB34V/38V 0603 × 2 and × 4, 10 Ω to 1 MΩ E24 at 5 %) and the Samsung chip resistor
/// catalogue (2022: 0201 and 0402 element arrays of 2 and 4, 10 Ω to 1 MΩ).
struct ArrayKind {
    element: &'static str,
    elements: &'static [usize],
    ohms_min: f64,
    ohms_max: f64,
}

const ARRAYS: &[ArrayKind] = &[
    ArrayKind {
        element: "0201",
        elements: &[2, 4],
        ohms_min: 10.0,
        ohms_max: 1e6,
    },
    ArrayKind {
        element: "0402",
        elements: &[2, 4],
        ohms_min: 10.0,
        ohms_max: 1e6,
    },
    ArrayKind {
        element: "0603",
        elements: &[2, 4],
        ohms_min: 10.0,
        ohms_max: 1e6,
    },
];

/// The array kind that holds resistors of this case size and value, if one is common
fn array_kind(size: &str, ohms: f64) -> Option<&'static ArrayKind> {
    ARRAYS.iter().find(|a| {
        a.element == size
            && (a.ohms_min..=a.ohms_max).contains(&ohms)
            && ESeries::E24.contains(ohms)
    })
}

/// The arrays that place `n` resistors: as many of the largest array as fit, then the smaller ones, then the
/// discrete rest (`2 × 4-element 0402 arrays and 1 discrete`)
fn arrays_for(kind: &ArrayKind, n: usize) -> String {
    let mut sizes: Vec<usize> = kind.elements.to_vec();
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    let mut left = n;
    let mut parts = Vec::new();
    for size in sizes {
        let count = left / size;
        if count > 0 {
            let s = if count > 1 { "s" } else { "" };
            parts.push(format!(
                "{count} × {size}-element {} array{s}",
                kind.element
            ));
            left -= count * size;
        }
    }
    if left > 0 {
        parts.push(format!("{left} discrete"));
    }
    parts.join(" and ")
}

/// The board positions of the resistors' footprints; `None` without a layout or with a resistor not on it
fn positions(cx: &Ctx, rs: &[PartId]) -> Option<Vec<(PartId, Pt)>> {
    let layout = cx.board().layout.as_ref()?;
    rs.iter()
        .map(|r| {
            layout
                .footprints
                .iter()
                .find(|f| f.part == Some(*r))
                .map(|f| (*r, f.at))
        })
        .collect()
}

fn distance_nm(a: Pt, b: Pt) -> f64 {
    let (dx, dy) = ((a.x - b.x) as f64, (a.y - b.y) as f64);
    dx.hypot(dy)
}

/// The largest set of the placed resistors that all sit within `spread_nm` of each other: for each resistor, the
/// others by distance from it, each kept when it is within reach of all kept so far
fn cluster(placed: &[(PartId, Pt)], spread_nm: f64) -> Vec<PartId> {
    let mut best: Vec<(PartId, Pt)> = Vec::new();
    for (_, anchor) in placed {
        let mut near: Vec<&(PartId, Pt)> = placed
            .iter()
            .filter(|(_, p)| distance_nm(*anchor, *p) <= spread_nm)
            .collect();
        near.sort_by(|a, b| distance_nm(*anchor, a.1).total_cmp(&distance_nm(*anchor, b.1)));
        let mut kept: Vec<(PartId, Pt)> = Vec::new();
        for (r, p) in near {
            if kept.iter().all(|(_, q)| distance_nm(*p, *q) <= spread_nm) {
                kept.push((*r, *p));
            }
        }
        if kept.len() > best.len() {
            best = kept;
        }
    }
    let mut out: Vec<PartId> = best.into_iter().map(|(r, _)| r).collect();
    out.sort();
    out
}

/// A group of identical resistors: value key, package, the parts on their near ends, the net their far ends
/// share (none: in series)
type Group = (String, String, Vec<PartId>, Option<NetId>);

/// A resistor's place in a group: the net of its end on the shared part, the net of its other end
struct Member {
    resistor: PartId,
    near: NetId,
    far: NetId,
}

impl Check for Bom4 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted two-pin resistors of one value and package whose one end is on pins of the same IC or connector
    /// (each on its own net) and whose other ends share a net (pull-ups to a rail) or are all apart (series
    /// resistors); a group of `min_group` or more is a finding, once per set of resistors, when a common array
    /// ([`ARRAYS`]) holds its case size and value. With a layout, only the resistors within `spread_max` of each
    /// other count; without one, the finding says placement was not checked.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let classes = cx.classes();
        let values = cx.values();
        let min = cx.param(&META, "min_group").max(2.0) as usize;
        let spread_mm = cx.param(&META, "spread_max");
        // (value, package, part on the near end) -> members
        let mut groups: BTreeMap<(String, String, PartId), Vec<Member>> = BTreeMap::new();
        let mut shown_value: BTreeMap<String, String> = BTreeMap::new();
        for r in cx.view().fitted_components() {
            if !classes.get(r).is_resistor() {
                continue;
            }
            let pins = &b.part(r).pins;
            let v = values.get(r);
            let (Some(q), [a, c]) = (v.quantity(), pins.as_slice()) else {
                continue;
            };
            let (Some(na), Some(nc)) = (b.pin(*a).net, b.pin(*c).net) else {
                continue;
            };
            if na == nc || q.unit != Unit::Ohm || q.value == 0.0 {
                continue;
            }
            let pkg = Package::of(b, r)
                .map(|p| p.short().to_owned())
                .unwrap_or_default();
            let value = format!("{:.6e}", q.value);
            shown_value
                .entry(value.clone())
                .or_insert_with(|| format_si(q.value, Unit::Ohm));
            for (near, far) in [(na, nc), (nc, na)] {
                // A supply net is the shared end, never the end on the host's signal pins
                let supply = b.net(near).pins.iter().any(|p| {
                    matches!(
                        b.pin(*p).etype.get(),
                        Some(EcadPinType::PowerIn | EcadPinType::PowerOut)
                    )
                });
                if supply || b.net(near).kind == NetKind::Power {
                    continue;
                }
                let hosts: BTreeSet<PartId> = net_pins(b, near)
                    .map(|p| b.pin(p).part)
                    .filter(|p| {
                        let c = classes.get(*p);
                        *p != r && cx.fitted(*p) && (c.is_ic() || c.is_connector())
                    })
                    .collect();
                for host in hosts {
                    groups
                        .entry((value.clone(), pkg.clone(), host))
                        .or_default()
                        .push(Member {
                            resistor: r,
                            near,
                            far,
                        });
                }
            }
        }
        // resistor set -> (value, package, hosts, far net shared)
        let mut sets: BTreeMap<Vec<PartId>, Group> = BTreeMap::new();
        for ((value, pkg, host), members) in groups {
            // One resistor per near net (two on one pin are not two array elements)
            let mut seen = BTreeSet::new();
            let members: Vec<Member> = members
                .into_iter()
                .filter(|m| seen.insert(m.near))
                .collect();
            let mut by_far: BTreeMap<NetId, Vec<&Member>> = BTreeMap::new();
            for m in &members {
                by_far.entry(m.far).or_default().push(m);
            }
            let mut subgroups: Vec<(Vec<PartId>, Option<NetId>)> = Vec::new();
            let mut apart = Vec::new();
            for (far, ms) in by_far {
                if ms.len() > 1 {
                    subgroups.push((ms.iter().map(|m| m.resistor).collect(), Some(far)));
                } else {
                    apart.push(ms[0].resistor);
                }
            }
            subgroups.push((apart, None));
            for (mut rs, far) in subgroups {
                rs.sort();
                rs.dedup();
                if rs.len() < min {
                    continue;
                }
                sets.entry(rs)
                    .or_insert_with(|| (value.clone(), pkg.clone(), Vec::new(), far))
                    .2
                    .push(host);
            }
        }
        let keys: Vec<Vec<PartId>> = sets.keys().cloned().collect();
        let mut out = Vec::new();
        for (rs, (value, pkg, hosts, far)) in sets {
            // A group inside a bigger one is the bigger one's finding
            let set: BTreeSet<PartId> = rs.iter().copied().collect();
            if keys
                .iter()
                .any(|k| k.len() > rs.len() && set.iter().all(|r| k.contains(r)))
            {
                continue;
            }
            let Some(kind) = value
                .parse::<f64>()
                .ok()
                .and_then(|ohms| array_kind(&pkg, ohms))
            else {
                continue;
            };
            let (rs, placement) = match positions(cx, &rs) {
                Some(placed) => {
                    let near = cluster(&placed, mm_to_nm(spread_mm) as f64);
                    let placement = format!(
                        ", placed within {} of each other",
                        cx.units().len(mm_to_nm(spread_mm))
                    );
                    (near, placement)
                }
                None => (rs, "; placement not checked (no layout)".to_owned()),
            };
            if rs.len() < min {
                continue;
            }
            let mut names: Vec<&str> = rs.iter().map(|p| b.part(*p).designator.as_str()).collect();
            names.sort_by(|x, y| natural_cmp(x, y));
            let mut host_names: Vec<&str> = hosts
                .iter()
                .map(|p| b.part(*p).designator.as_str())
                .collect();
            host_names.sort_by(|x, y| natural_cmp(x, y));
            let other = match far {
                Some(n) => format!("and {}", b.net(n).name),
                None => "in series".to_string(),
            };
            let pkg = if pkg.is_empty() {
                String::new()
            } else {
                format!(" {pkg}")
            };
            let mut f = cx
                .finding(&META)
                .parts(rs.iter().copied())
                .related_parts(hosts.iter().copied())
                .message(format!(
                    "{} × {}{pkg} ({}) between {} {other}{placement}: {} instead of {} placements",
                    rs.len(),
                    shown_value[&value],
                    names.join(", "),
                    host_names.join(" and "),
                    arrays_for(kind, rs.len()),
                    rs.len()
                ))
                .fact("min_group", min, cx.param_source(&META, "min_group"))
                .fact(
                    "spread_max",
                    format!("{spread_mm} mm"),
                    cx.param_source(&META, "spread_max"),
                )
                .fix(format!(
                    "{} isolated resistor arrays (Panasonic EXB class) where the routing allows; keep discrete parts where rework or precision matters",
                    kind.element
                ));
            if let Some(n) = far {
                f = f.net(n);
            }
            out.push(f.build());
        }
        out
    }
}

inventory::submit!(Registered(&Bom4));

#[cfg(test)]
mod tests {
    #[test]
    fn array_candidates() {
        // R1..R4 10k 0402 from U1's D0..D3 to +3V3; R5..R6 33R in series from U1 to J1 (below min_group); R7
        // 10k 0603 to +3V3 (other package); R8 4k7 from U1 to +3V3 alone
        assert_eq!(
            crate::testing::fingerprints(&super::Bom4, "bom-4_resistor_arrays"),
            ["BOM-4:net /+3V3|part R1|part R2|part R3|part R4"]
        );
        let report = crate::testing::report_with(
            &super::Bom4,
            "bom-4_resistor_arrays",
            &crate::RunOptions::default(),
        );
        let message = &report.findings[0].message;
        assert!(
            message.ends_with("placement not checked (no layout): 1 × 4-element 0402 array instead of 4 placements"),
            "{message}"
        );
    }

    #[test]
    fn arrays_placed_together() {
        // R1..R4 10k 0402 together on the board, R5 and R6 of the same group 50 mm away; R7..R10 10k 20 mm apart;
        // R11..R14 10.2k, a value no common array has
        assert_eq!(
            crate::testing::fingerprints(&super::Bom4, "bom-4_placement"),
            ["BOM-4:net /+3V3|part R1|part R2|part R3|part R4"]
        );
    }

    #[test]
    fn array_sizes() {
        let kind = super::array_kind("0402", 22.0).expect("22 Ω 0402 arrays exist");
        assert_eq!(super::arrays_for(kind, 4), "1 × 4-element 0402 array");
        assert_eq!(
            super::arrays_for(kind, 7),
            "1 × 4-element 0402 array and 1 × 2-element 0402 array and 1 discrete"
        );
        assert!(super::array_kind("0805", 22.0).is_none());
        assert!(super::array_kind("0402", 10_200.0).is_none());
        assert!(super::array_kind("0402", 4.7).is_none());
    }
}
