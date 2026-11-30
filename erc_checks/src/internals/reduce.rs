//! A module's own schematic reduced to an internals entry (CFG-11): its connectors are its headers, by designator,
//! and each header pin gets the role of what the module has on that pin's net.
//!
//! | On the pin's net inside the module | Role |
//! |---|---|
//! | a ground | `ground` |
//! | a regulator's output | `regulator_out`, with the rail's voltage |
//! | another rail with a source on the module (a battery) | `supply`, with its voltage |
//! | a rail nothing on the module feeds | `supply_in`, with its voltage |
//! | a fitted IC's logic pin | that pin's type (`output`, `open_collector`, `bidirectional`, `input`) |
//! | nothing that drives | `passive` |
//!
//! A resistor from a signal net to a rail or a ground on the module is a pull. Header pins on one net are joined.

use super::def::{InternalsDef, PinDef};
use erc_analysis::feed::SourceKind;
use erc_analysis::graph::net_pins;
use erc_analysis::{Feeds, PartClasses, Power, Values};
use erc_model::{Board, EcadPinType, NetId, PartId, PinRole, Pull, RoleKind, View};
use std::collections::BTreeMap;

/// The role of what the module has on `net`, the header parts left out
fn role_on(
    view: View,
    classes: &PartClasses,
    power: &Power,
    feeds: &Feeds,
    headers: &[PartId],
    net: NetId,
) -> (RoleKind, Option<f64>, Option<Pull>) {
    let b = view.board;
    if power.is_ground(net) {
        return (RoleKind::Ground, None, None);
    }
    if power.is_rail(net) {
        let sources: Vec<SourceKind> = feeds
            .sources_on(net)
            .iter()
            .filter(|s| !headers.contains(&s.part))
            .map(|s| s.kind)
            .collect();
        let kind = if sources.contains(&SourceKind::Regulator) {
            RoleKind::RegulatorOut
        } else if sources.is_empty() {
            RoleKind::SupplyIn
        } else {
            RoleKind::Supply
        };
        return (kind, power.volts(net), None);
    }
    let inside = || {
        net_pins(b, net).filter(|p| {
            let part = b.pin(*p).part;
            view.fitted(part) && !headers.contains(&part)
        })
    };
    let rank = |t: Option<&EcadPinType>| match t {
        Some(EcadPinType::Output | EcadPinType::TriState) => Some((0, RoleKind::Output)),
        Some(EcadPinType::OpenCollector) => Some((1, RoleKind::OpenCollector)),
        Some(EcadPinType::Bidirectional) => Some((2, RoleKind::Bidirectional)),
        Some(EcadPinType::Input) => Some((3, RoleKind::Input)),
        _ => None,
    };
    let kind = inside()
        .filter(|p| classes.get(b.pin(*p).part).is_ic())
        .filter_map(|p| rank(b.pin(p).etype.get()))
        .min()
        .map_or(RoleKind::Passive, |(_, k)| k);
    let pull = inside().find_map(|p| {
        let part = b.pin(p).part;
        if !classes.get(part).is_resistor() || b.part(part).pins.len() != 2 {
            return None;
        }
        let far = b.part(part).pins.iter().find(|q| **q != p)?;
        let far = b.pin(*far).net?;
        if power.is_ground(far) {
            Some(Pull::Down)
        } else if power.is_rail(far) {
            Some(Pull::Up)
        } else {
            None
        }
    });
    (kind, None, pull)
}

/// The entry of a module whose schematic is `board`: its fitted connectors are the headers
pub fn reduce(board: &Board, description: &str) -> Result<InternalsDef, String> {
    let view = View::new(board, None);
    let classes = PartClasses::of(board);
    let values = Values::of(view, &classes);
    let power = Power::of(view, &classes, &values);
    let feeds = Feeds::of(view, &classes, &values, &power);
    let headers: Vec<PartId> = view
        .fitted_components()
        .filter(|p| classes.get(*p).is_connector())
        .collect();
    if headers.is_empty() {
        return Err("the module's schematic has no connector to be its header".to_owned());
    }
    let mut def = InternalsDef {
        description: description.to_owned(),
        ..InternalsDef::default()
    };
    let mut on_net: BTreeMap<NetId, usize> = BTreeMap::new();
    for h in &headers {
        for p in &board.part(*h).pins {
            if let Some(n) = board.pin(*p).net {
                *on_net.entry(n).or_default() += 1;
            }
        }
    }
    for h in &headers {
        let part = board.part(*h);
        let mut pins: Vec<&erc_model::PinInst> = part.pins.iter().map(|p| board.pin(*p)).collect();
        pins.sort_by(|a, b| erc_model::natural_cmp(&a.number, &b.number));
        // A host part pairs with a header by pin number, as the header's position in its list
        if pins
            .iter()
            .enumerate()
            .any(|(i, p)| p.number != (i + 1).to_string())
        {
            return Err(format!(
                "header {}: its pins are not numbered 1 to {}",
                part.designator,
                pins.len()
            ));
        }
        let mut list = Vec::new();
        for pin in pins {
            let number = format!("{}.{}", part.designator, pin.number);
            let (kind, volts, pull, net) = match pin.net {
                Some(n) => {
                    let (k, v, pull) = role_on(view, &classes, &power, &feeds, &headers, n);
                    let joined = on_net.get(&n).copied().unwrap_or(0) > 1;
                    (k, v, pull, joined.then(|| board.net(n).name.clone()))
                }
                None => (RoleKind::NotConnected, None, None, None),
            };
            let signal = pin
                .net
                .map_or_else(|| pin.name.clone(), |n| board.net(n).name.clone());
            def.pins.insert(
                number.clone(),
                PinDef {
                    role: PinRole {
                        kind,
                        signal,
                        volts,
                        inductive: false,
                        pull,
                    },
                    net,
                },
            );
            list.push(number);
        }
        def.headers.insert(part.designator.clone(), list);
    }
    Ok(def)
}
