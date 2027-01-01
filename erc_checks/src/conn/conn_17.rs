//! `CONN-17` Two identical connectors with incompatible pinouts

use super::{connectors, contacts};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_model::{NetId, PartId, natural_cmp};
use std::collections::BTreeMap;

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
        word.strip_prefix('P')
            .is_some_and(|rest| rest.ends_with("mm") && rest.starts_with(|c: char| c.is_ascii_digit()))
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
    /// group, two connectors where a pin number is on a rail on one and on a ground or a signal on the other
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let power = cx.power();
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
        let roles = |part: PartId| -> BTreeMap<String, (Role, NetId)> {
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
                    (b.pin(pin).number.clone(), (role, net))
                })
                .collect()
        };
        let mut out = Vec::new();
        for (key, mut parts) in groups {
            parts.sort_by(|x, y| natural_cmp(&b.part(*x).designator, &b.part(*y).designator));
            for (i, &x) in parts.iter().enumerate() {
                for &y in &parts[i + 1..] {
                    let (rx, ry) = (roles(x), roles(y));
                    let mut clashes: Vec<(&String, NetId, NetId)> = rx
                        .iter()
                        .filter_map(|(number, (r1, n1))| {
                            let (r2, n2) = ry.get(number)?;
                            let clash = (*r1 == Role::Power && *r2 != Role::Power)
                                || (*r2 == Role::Power && *r1 != Role::Power);
                            clash.then_some((number, *n1, *n2))
                        })
                        .collect();
                    if clashes.is_empty() {
                        continue;
                    }
                    clashes.sort_by(|a, c| natural_cmp(a.0, c.0));
                    let list: Vec<String> = clashes
                        .iter()
                        .map(|(number, n1, n2)| {
                            format!(
                                "pin {number}: {} on {}, {} on {}",
                                b.net(*n1).name,
                                b.part(x).designator,
                                b.net(*n2).name,
                                b.part(y).designator
                            )
                        })
                        .collect();
                    out.push(
                        cx.finding(&META)
                            .parts([x, y])
                            .related_nets(clashes.iter().flat_map(|(_, n1, n2)| [*n1, *n2]))
                            .message(format!(
                                "{} and {} {} with power in different places: {}; a cable or module meant for one fits the other",
                                b.part(x).designator,
                                b.part(y).designator,
                                same_plug(cx, &key, x, y),
                                list.join("; ")
                            ))
                            .fix("the same power and ground positions on every connector of a type, or different connector types, keyings or colours for different functions")
                            .build(),
                    );
                }
            }
        }
        out
    }
}

/// What makes two connectors take one plug: the same footprint, or the series that both are of
fn same_plug(cx: &Ctx, key: &str, x: PartId, y: PartId) -> String {
    let footprint = |part| cx.view().field(part, "Footprint").unwrap_or("");
    let own = footprint(x);
    if own.is_empty() {
        format!("are the same connector ({key})")
    } else if own == footprint(y) {
        format!("are the same connector (footprint {own})")
    } else {
        format!("take the same plug ({key})")
    }
}

inventory::submit!(Registered(&Conn17));

#[cfg(test)]
mod tests {
    #[test]
    fn look_alike_connectors() {
        let found = crate::testing::fingerprints(&super::Conn17, "conn-17_look_alike_pinouts");
        assert_eq!(
            found,
            ["CONN-17:part J5|part J6", "CONN-17:part J6|part J9",],
            "{found:?}"
        );
    }

    #[test]
    fn one_plug_for_two_footprints() {
        // J1 upright and J2 lying are both JST PH with 4 contacts, with the supply on the other end. Right: J3 lying with
        // the pinout of J1, J4 of the XH series
        let found = crate::testing::fingerprints(&super::Conn17, "conn-17_one_plug_series");
        assert_eq!(
            found,
            ["CONN-17:part J1|part J2", "CONN-17:part J2|part J3"],
            "{found:?}"
        );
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
