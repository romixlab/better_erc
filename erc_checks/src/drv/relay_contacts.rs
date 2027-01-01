//! Which pins of a relay or a mechanical switch belong to one pole, and how little current a net can draw, for
//! `DRV-25` and `DRV-26`

use crate::Ctx;
use erc_analysis::conduction::Element;
use erc_analysis::graph::net_pins;
use erc_analysis::pins::PinUse;
use erc_model::class::DiodeKind;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// One pole: its moving contact and the fixed ones
pub(super) struct Pole {
    pub common: PinId,
    pub throws: Vec<PinId>,
    /// What says so
    pub source: Provenance,
}

/// The poles of a relay or of a switch: by the part data, else for a relay by the contact numbers of EN 50005, for a
/// switch by its symbol. Empty when none tells the contacts apart.
pub(super) fn poles(cx: &Ctx, part: PartId) -> Vec<Pole> {
    match cx.classes().get(part) {
        PartClass::Relay => {
            let by_data = by_data(cx, part);
            if by_data.is_empty() {
                by_terminals(cx, part)
            } else {
                by_data
            }
        }
        PartClass::Switch { .. } => by_edges(cx, part),
        _ => Vec::new(),
    }
}

fn by_data(cx: &Ctx, part: PartId) -> Vec<Pole> {
    let b = cx.board();
    let Some(entry) = cx.part_data().get(part) else {
        return Vec::new();
    };
    let numbered = |number: &String| {
        let mut pins = b.part(part).pins.iter().copied();
        pins.find(|p| b.pin(*p).number == *number)
    };
    let contacts = entry.data.contacts.iter();
    contacts
        .filter_map(|contact| {
            let throws = [&contact.normally_open, &contact.normally_closed];
            Some(Pole {
                common: numbered(&contact.common)?,
                throws: throws.into_iter().flatten().filter_map(numbered).collect(),
                source: Provenance::Datasheet {
                    doc: contact.doc.clone(),
                },
            })
        })
        .collect()
}

/// The contact numbers of EN 50005: the first digit counts the poles, the second says what the contact does. 1 is the
/// common contact of 2 (closed at rest) and 4 (open at rest); 3 and 4 alone are a contact that is open at rest. Only
/// for a relay with the coil terminals `A1` and `A2` of the same standard: pin 11 of a DIP relay is just its eleventh.
fn by_terminals(cx: &Ctx, part: PartId) -> Vec<Pole> {
    let b = cx.board();
    let terminal = |wanted: &str| {
        let mut pins = b.part(part).pins.iter().copied();
        pins.find(|p| {
            let pin = b.pin(*p);
            pin.number.eq_ignore_ascii_case(wanted) || pin.name.eq_ignore_ascii_case(wanted)
        })
    };
    if terminal("A1").is_none() || terminal("A2").is_none() {
        return Vec::new();
    }
    (1..=9)
        .filter_map(|pole| {
            let contact = |digit: u8| terminal(&format!("{pole}{digit}"));
            let changeover = contact(1).map(|common| (common, [contact(4), contact(2)]));
            let (common, throws) =
                changeover.or_else(|| Some((contact(3)?, [contact(4), None])))?;
            Some(Pole {
                common,
                throws: throws.into_iter().flatten().collect(),
                source: Provenance::Derived {
                    rule: "contact numbers of EN 50005".into(),
                },
            })
        })
        .filter(|pole| !pole.throws.is_empty())
        .collect()
}

/// The poles of a mechanical switch as its symbol states them: the throws on one common pin
fn by_edges(cx: &Ctx, part: PartId) -> Vec<Pole> {
    let mut throws: BTreeMap<PinId, Vec<PinId>> = BTreeMap::new();
    for edge in &cx.conduction().edges {
        if edge.part == part && edge.element == Element::Switch {
            throws.entry(edge.pins.0).or_default().push(edge.pins.1);
        }
    }
    throws
        .into_iter()
        .map(|(common, throws)| Pole {
            common,
            throws,
            source: Provenance::Derived {
                rule: "contacts of the switch from its symbol".into(),
            },
        })
        .collect()
}

/// The most current that the parts on a net can draw at `volts`, amperes, when resistors alone set it: every other pin
/// there is one of a resistor with a known value, a logic pin of an IC, the gate of a MOSFET, a TVS or a test point.
/// `None` when anything else is on the net. A capacitor takes no steady current, but its charge passes the contact in a
/// pulse: with `steady` it counts as nothing, otherwise as anything else.
pub(super) fn resistor_current(
    cx: &Ctx,
    net: NetId,
    volts: f64,
    except: &BTreeSet<PartId>,
    steady: bool,
) -> Option<f64> {
    let b = cx.board();
    let is_idle = |pin: PinId| {
        draws_nothing(cx, pin) || (steady && cx.classes().get(b.pin(pin).part).is_capacitor())
    };
    let mut amperes = 0.0;
    for pin in net_pins(b, net) {
        let part = b.pin(pin).part;
        if except.contains(&part) || is_idle(pin) {
            continue;
        }
        if !cx.classes().get(part).is_resistor() {
            return None;
        }
        let mut others = b.part(part).pins.iter().filter_map(|p| b.pin(*p).net);
        let far = others.find(|n| *n != net);
        // A series resistor of an input takes no current
        let feeds_input = far.is_some_and(|far| {
            !cx.power().is_power_net(far)
                && net_pins(b, far).all(|p| b.pin(p).part == part || is_idle(p))
        });
        if !feeds_input {
            let ohms = cx.values().get(part).value.filter(|ohms| *ohms > 0.0)?;
            amperes += volts / ohms;
        }
    }
    Some(amperes)
}

/// Whether a pin takes no current worth counting: of a part that is not mounted, a test point, a TVS below its
/// breakdown, the gate of a MOSFET, or a logic pin of an IC
fn draws_nothing(cx: &Ctx, pin: PinId) -> bool {
    let is_gate = cx.pins().what(pin) == Some(PinUse::Gate);
    let pin = cx.board().pin(pin);
    let class = cx.classes().get(pin.part);
    let is_logic = matches!(
        pin.etype.get(),
        Some(EcadPinType::Input | EcadPinType::Bidirectional | EcadPinType::TriState)
    );
    let is_tvs = matches!(
        class,
        PartClass::Diode {
            kind: Some(DiodeKind::Tvs { .. })
        }
    );
    !cx.fitted(pin.part)
        || class == PartClass::TestPoint
        || is_tvs
        || (class.is_mosfet() && is_gate)
        || (class.is_ic() && is_logic)
}
