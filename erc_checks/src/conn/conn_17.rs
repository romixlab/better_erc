//! `CONN-17` Two identical connectors with incompatible pinouts

use super::{connectors, contacts};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_model::{NetId, PartId, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};

pub struct Conn17;

static META: CheckMeta = CheckMeta {
    id: "CONN-17",
    category: "CONN",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// The fields a part number is written in
const MPN_FIELDS: &[&str] = &[
    "MPN",
    "Mpn1",
    "MPN1",
    "Manufacturer_Part_Number",
    "Manufacturer Part Number",
];

/// The series whose headers, upright or lying, through the board or on it, take one and the same plug, as KiCad's
/// footprint names begin
const SERIES: &[&str] = &[
    "JST_EH_",
    "JST_GH_",
    "JST_PH_",
    "JST_SH_",
    "JST_VH_",
    "JST_XH_",
    "JST_ZH_",
    "Molex_KK-254_",
    "Molex_KK-396_",
    "Molex_Micro-Fit_3.0_",
    "Molex_Mini-Fit_Jr_",
    "Molex_Nano-Fit_",
    "Molex_PicoBlade_",
    "PinHeader_",
    "PinSocket_",
    "IDC-Header_",
];

/// The series of a footprint with its rows, columns and pitch (`JST_PH 1x04 P2.00mm`): two connectors with the same
/// one take the same plug
fn series(footprint: &str) -> Option<String> {
    let name = footprint.rsplit(':').next()?;
    let series = SERIES.iter().find(|s| name.starts_with(**s))?;
    let words = || name[series.len()..].split('_');
    let grid = words()
        // Mounting pads are counted behind the contacts: `1x04-1MP`
        .map(|word| word.split('-').next().unwrap_or(word))
        .find(|word| {
            word.split_once('x').is_some_and(|(rows, columns)| {
                let number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
                number(rows) && number(columns)
            })
        })?;
    let pitch = words().find(|word| {
        word.strip_prefix('P').is_some_and(|rest| {
            rest.ends_with("mm") && rest.starts_with(|c: char| c.is_ascii_digit())
        })
    })?;
    Some(format!("{} {grid} {pitch}", series.trim_end_matches('_')))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Power,
    Ground,
    Signal,
}

impl Check for Conn17 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Fitted connectors grouped by the series in the footprint name, else by footprint, else by part number; within a
    /// group, two connectors where a pin number is on a rail on one and on a ground or a signal on the other. Connectors
    /// linked by such pins are one finding.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let view = cx.view();
        let mut groups: BTreeMap<String, Vec<PartId>> = BTreeMap::new();
        for part in connectors(cx) {
            let key = view
                .field(part, "Footprint")
                .filter(|f| !f.is_empty())
                .map(|f| match series(f) {
                    Some(series) => format!("series {series}"),
                    None => format!("footprint {f}"),
                })
                .or_else(|| {
                    MPN_FIELDS
                        .iter()
                        .find_map(|f| view.field(part, f).filter(|v| !v.is_empty()))
                        .map(|m| format!("part number {m}"))
                });
            if let Some(key) = key {
                groups.entry(key).or_default().push(part);
            }
        }
        groups
            .into_iter()
            .flat_map(|(key, mut parts)| {
                parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
                let roles: BTreeMap<PartId, Roles> =
                    parts.iter().map(|part| (*part, roles(cx, *part))).collect();
                clashing(&parts, &roles)
                    .into_iter()
                    .map(|parts| finding(cx, &key, &parts, &roles))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// What each connected contact of a connector carries, by pin number
type Roles = BTreeMap<String, (Role, NetId)>;

fn roles(cx: &Ctx, part: PartId) -> Roles {
    let power = cx.power();
    contacts(cx, part)
        .into_iter()
        .map(|(pin, net)| {
            let role = if power.is_ground(net) {
                Role::Ground
            } else if power.is_rail(net) {
                Role::Power
            } else {
                Role::Signal
            };
            (cx.board().pin(pin).number.clone(), (role, net))
        })
        .collect()
}

/// Whether a pin is on a rail on one connector and on a ground or a signal on the other
fn clash(x: &Roles, y: &Roles) -> bool {
    x.iter().any(|(number, (role, _))| {
        y.get(number)
            .is_some_and(|(other, _)| (*role == Role::Power) != (*other == Role::Power))
    })
}

/// The connectors of one type that clash, those linked by a clash together, each set in the order of `parts`
fn clashing(parts: &[PartId], roles: &BTreeMap<PartId, Roles>) -> Vec<Vec<PartId>> {
    let mut open = parts.to_vec();
    let mut out = Vec::new();
    while let Some(first) = open.first().copied() {
        open.remove(0);
        let mut linked = vec![first];
        let mut next = 0;
        while let Some(x) = linked.get(next).copied() {
            next += 1;
            let (joined, rest): (Vec<PartId>, Vec<PartId>) =
                open.into_iter().partition(|y| clash(&roles[&x], &roles[y]));
            open = rest;
            linked.extend(joined);
        }
        if linked.len() > 1 {
            out.push(
                parts
                    .iter()
                    .copied()
                    .filter(|p| linked.contains(p))
                    .collect(),
            );
        }
    }
    out
}

fn finding(cx: &Ctx, key: &str, parts: &[PartId], roles: &BTreeMap<PartId, Roles>) -> Finding {
    let b = cx.board();
    let names = |parts: &[PartId]| -> String {
        let names: Vec<&str> = parts
            .iter()
            .map(|p| b.part(*p).designator.as_str())
            .collect();
        and_list(&names)
    };
    let mut numbers: Vec<&String> = parts.iter().flat_map(|p| roles[p].keys()).collect();
    numbers.sort_by(|x, y| natural_cmp(x, y));
    numbers.dedup();
    let mut nets = BTreeSet::new();
    let mut list = Vec::new();
    for number in numbers {
        // The nets of the pin in the order of the connectors, each with its connectors
        let mut on: Vec<(NetId, Vec<PartId>)> = Vec::new();
        let (mut power, mut other) = (false, false);
        for part in parts {
            let Some((role, net)) = roles[part].get(number) else {
                continue;
            };
            if *role == Role::Power {
                power = true;
            } else {
                other = true;
            }
            match on.iter_mut().find(|(n, _)| n == net) {
                Some((_, parts)) => parts.push(*part),
                None => on.push((*net, vec![*part])),
            }
        }
        if !(power && other) {
            continue;
        }
        nets.extend(on.iter().map(|(net, _)| *net));
        let each: Vec<String> = on
            .iter()
            .map(|(net, parts)| format!("{} on {}", b.net(*net).name, names(parts)))
            .collect();
        list.push(format!("pin {number}: {}", each.join(", ")));
    }
    cx.finding(&META)
        .parts(parts.iter().copied())
        .related_nets(nets)
        .message(format!(
            "{} {} with power in different places: {}; a cable or module meant for one fits the other",
            names(parts),
            same_plug(cx, key, parts),
            list.join("; ")
        ))
        .fix("the same power and ground positions on every connector of a type, or different connector types, keyings or colours for different functions")
        .build()
}

/// What makes the connectors take one plug: the same footprint, or the series that all are of
fn same_plug(cx: &Ctx, key: &str, parts: &[PartId]) -> String {
    let footprints: BTreeSet<&str> = parts
        .iter()
        .map(|part| cx.view().field(*part, "Footprint").unwrap_or(""))
        .collect();
    match footprints.first() {
        Some(one) if footprints.len() == 1 && !one.is_empty() => {
            format!("are the same connector (footprint {one})")
        }
        _ if footprints.len() == 1 => format!("are the same connector ({key})"),
        _ => format!("take the same plug ({key})"),
    }
}

inventory::submit!(Registered(&Conn17));

#[cfg(test)]
mod tests {
    #[test]
    fn look_alike_connectors() {
        let found = crate::testing::fingerprints(&super::Conn17, "conn-17_look_alike_pinouts");
        assert_eq!(found, ["CONN-17:part J5|part J6|part J9"], "{found:?}");
    }

    #[test]
    fn one_plug_for_two_footprints() {
        // J1 upright and J2 lying are both JST PH with 4 contacts, with the supply on the other end. J3 lying with
        // the pinout of J1 clashes with J2 too: one finding. Right: J4 of the XH series
        let found = crate::testing::fingerprints(&super::Conn17, "conn-17_one_plug_series");
        assert_eq!(found, ["CONN-17:part J1|part J2|part J3"], "{found:?}");
    }

    #[test]
    fn series_of_footprints() {
        let of = |name: &str| super::series(name);
        let ph = Some("JST_PH 1x04 P2.00mm".to_owned());
        assert_eq!(
            of("Connector_JST:JST_PH_B4B-PH-K_1x04_P2.00mm_Vertical"),
            ph
        );
        assert_eq!(
            of("Connector_JST:JST_PH_S4B-PH-SM4-TB_1x04-1MP_P2.00mm_Horizontal"),
            ph
        );
        assert_eq!(
            of("Connector_Molex:Molex_Micro-Fit_3.0_43045-0400_2x02_P3.00mm_Horizontal"),
            Some("Molex_Micro-Fit_3.0 2x02 P3.00mm".to_owned())
        );
        assert_eq!(of("Connector_USB:USB_C_Receptacle_GCT_USB4105"), None);
        assert_eq!(of("Package_SO:SOIC-8_3.9x4.9mm_P1.27mm"), None);
    }
}
