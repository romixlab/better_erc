//! `ETH-10` PoE device without isolation or a classification resistor

use super::eth_ports::{carries_supply, joined, may_be_driven};
use super::eth_straps::datasheet;
use crate::bkf::bkf_9::debug_connectors;
use crate::meta::*;
use crate::project_file::nets::toml_key;
use crate::text::{designators, pin_list};
use crate::usb::connected;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Element, Limits, Mode};
use erc_analysis::pins::named_pins;
use erc_analysis::power::GroundKind;
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::part_data::{PoeClass, PoeClasses, PoeResistor, PoweredDevice};
use erc_model::{NetId, PartClass, PartId, PinId, Unit};
use std::collections::BTreeSet;

pub struct Eth10;

/// How far a resistor may be from the one of its class: the datasheets ask for 1 % parts
const CLASS_TOLERANCE: f64 = 0.05;

static META: CheckMeta = CheckMeta {
    id: "ETH-10",
    category: "ETH",
    severity: Severity::Error,
    tier: Tier::Hard,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for Eth10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The PoE powered device controllers the part database describes: the classification and detection resistors
    /// that the datasheet asks for, the class against the power that the project states, and the negative supply of the
    /// cable side on a chassis ground or on a connector that brings another device's ground
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (part, entry) in &cx.part_data().entries {
            let Some(device) = &entry.data.powered_device else {
                continue;
            };
            if !cx.fitted(*part) {
                continue;
            }
            let resistors = [
                ("detection", &device.detection),
                ("classification", &device.classification),
            ];
            for (what, resistor) in resistors {
                if let Some(resistor) = resistor {
                    out.extend(without_resistor(cx, *part, what, resistor));
                }
            }
            if let Some(classes) = &device.classes {
                out.extend(wrong_class(cx, *part, device, classes));
            }
            let cable_side = cable_side(cx, *part, device);
            out.extend(not_isolated(cx, *part, device, &cable_side));
            out.extend(on_chassis(cx, *part, device, &cable_side));
        }
        out
    }
}

/// The one pin of a part with this name
fn pin(cx: &Ctx, part: PartId, name: &str) -> Option<PinId> {
    match named_pins(cx.view(), part, &[name.to_owned()])[..] {
        [pin] => Some(pin),
        _ => None,
    }
}

/// What leads from one net to another
enum Between {
    Nothing,
    /// Resistors alone, with their sum
    Resistors(f64, Vec<PartId>),
    /// Joined, side by side, other parts or a value that does not read
    Unclear,
}

fn between(cx: &Ctx, from: NetId, to: NetId) -> Between {
    let graph = cx.conduction();
    // Two resistors side by side make a value that no single path gives
    let beside = graph
        .edges_at(from)
        .filter(|e| matches!(e.element, Element::Resistor(_)))
        .count();
    if from == to || beside > 1 {
        return Between::Unclear;
    }
    let limits = Limits {
        parts_max: 3,
        ..Limits::default()
    };
    let paths = graph.reach(cx.power(), from, Mode::Dc, limits);
    let Some(path) = paths.into_iter().find(|p| p.end == to) else {
        return Between::Nothing;
    };
    let only_resistors = path
        .edges
        .iter()
        .all(|i| matches!(graph.edges[*i].element, Element::Resistor(_)));
    match path.ohms.filter(|_| only_resistors) {
        Some(ohms) => Between::Resistors(ohms, graph.parts(&path).collect()),
        None => Between::Unclear,
    }
}

/// The finding on a resistor that is not there, or whose value the datasheet does not allow
fn without_resistor(cx: &Ctx, part: PartId, what: &str, wanted: &PoeResistor) -> Option<Finding> {
    let b = cx.board();
    let from = pin(cx, part, &wanted.pin)?;
    let to = pin(cx, part, &wanted.to)?;
    let to_net = b.pin(to).net?;
    let effect = match what {
        "detection" => "the power source does not find the device and gives no power",
        _ => "the power source cannot tell how much power the device draws",
    };
    let (parts, message) = match connected(cx, from) {
        None => (
            Vec::new(),
            format!("{} is open: {effect}", pin_list(cx, &[from])),
        ),
        Some(net) => match between(cx, net, to_net) {
            Between::Unclear => return None,
            Between::Nothing if may_be_driven(cx, net, part) => return None,
            Between::Nothing => (
                Vec::new(),
                format!(
                    "no {what} resistor from {} to {}: {effect}",
                    pin_list(cx, &[from]),
                    pin_list(cx, &[to])
                ),
            ),
            Between::Resistors(ohms, parts) => {
                let low = wanted.ohms.min.is_some_and(|min| ohms < min);
                let high = wanted.ohms.max.is_some_and(|max| ohms > max);
                if !low && !high {
                    return None;
                }
                let message = format!(
                    "the {what} resistor of {}, {}, is {}, outside {}",
                    pin_list(cx, &[from]),
                    designators(cx, parts.iter().copied()),
                    format_si(ohms, Unit::Ohm),
                    range(wanted)
                );
                (parts, message)
            }
        },
    };
    let mut f = cx
        .finding(&META)
        .pin(from)
        .related_parts([part])
        .related_parts(parts.iter().copied())
        .related_pins([to])
        .message(format!(
            "PoE powered device {}: {message}",
            designators(cx, [part])
        ))
        .fact(
            format!("{what} resistor"),
            range(wanted),
            datasheet(&wanted.ohms.doc),
        );
    for resistor in parts {
        let value = cx.values().get(resistor);
        if let Some(source) = &value.source {
            f = f.fact(designators(cx, [resistor]), &value.text, source.clone());
        }
        f = f.input(designators(cx, [resistor]), &value.text);
    }
    Some(
        f.fix(format!(
            "a {what} resistor of {} from {} to {}",
            range(wanted),
            wanted.pin,
            wanted.to
        ))
        .build(),
    )
}

/// `23.75 kΩ to 26.25 kΩ`, or the one value the datasheet gives
fn range(wanted: &PoeResistor) -> String {
    let ohms = |v: f64| format_si(v, Unit::Ohm);
    match (wanted.ohms.min, wanted.ohms.max, wanted.ohms.typ) {
        (Some(min), Some(max), _) => format!("{} to {}", ohms(min), ohms(max)),
        (_, _, Some(typ)) => ohms(typ),
        (Some(min), None, None) => format!("{} or more", ohms(min)),
        (None, Some(max), None) => format!("{} or less", ohms(max)),
        (None, None, None) => String::new(),
    }
}

/// The class that the resistor on the classification pin selects, with that resistor. `None` for a value of no class.
fn selected<'c>(
    cx: &Ctx,
    part: PartId,
    classes: &'c PoeClasses,
) -> Option<(&'c PoeClass, PinId, Vec<PartId>)> {
    let from = pin(cx, part, &classes.pin)?;
    let to = cx.board().pin(pin(cx, part, &classes.to)?).net?;
    let mut rows = classes.rows.iter();
    let Some(net) = connected(cx, from) else {
        return Some((rows.find(|row| row.ohms.is_none())?, from, Vec::new()));
    };
    let Between::Resistors(ohms, parts) = between(cx, net, to) else {
        return None;
    };
    let near = |row: &&PoeClass| {
        row.ohms
            .is_some_and(|nominal| (ohms / nominal - 1.0).abs() <= CLASS_TOLERANCE)
    };
    Some((rows.find(near)?, from, parts))
}

/// The power that the project states for the device: the current of its supply at the lowest stated voltage, with the
/// net that has the current and the one that has the voltage
fn stated_power(cx: &Ctx, part: PartId, device: &PoweredDevice) -> Option<(f64, NetId, NetId)> {
    let b = cx.board();
    let net = |name: &String| b.pin(pin(cx, part, name)?).net;
    let [positive, negative] = &device.inputs;
    let supply = net(positive)?;
    let (amperes, carrier) = [Some(supply), net(negative), net(&device.output)]
        .into_iter()
        .flatten()
        .filter_map(|n| Some((cx.project_net(n)?.current?, n)))
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    let volts = cx.project_net(supply).and_then(|facts| facts.voltage);
    let Some(volts) = volts else {
        cx.note(format!(
            "ETH-10: the class of {} is not compared with its load: the project file does not set nets.{}.voltage",
            designators(cx, [part]),
            toml_key(&b.net(supply).name)
        ));
        return None;
    };
    Some((amperes * volts.min, carrier, supply))
}

/// The finding on a class that the datasheet says not to use, or that allows less power than the project states
fn wrong_class(
    cx: &Ctx,
    part: PartId,
    device: &PoweredDevice,
    classes: &PoeClasses,
) -> Option<Finding> {
    let (row, from, resistors) = selected(cx, part, classes)?;
    let by = if resistors.is_empty() {
        format!("{} is open", pin_list(cx, &[from]))
    } else {
        format!(
            "{} on {}",
            designators(cx, resistors.iter().copied()),
            pin_list(cx, &[from])
        )
    };
    let who = designators(cx, [part]);
    let f = cx
        .finding(&META)
        .pin(from)
        .related_parts([part])
        .related_parts(resistors.iter().copied())
        .input("class", row.class);
    let Some(allowed) = row.watts else {
        return Some(
            f.message(format!(
                "PoE powered device {who}: {by} selects class {}, which its datasheet says not to use",
                row.class
            ))
            .fact("power classes", "reserved class", datasheet(&classes.doc))
            .fix("the resistor of the lowest class that covers the power of the device")
            .build(),
        );
    };
    let (watts, carrier, supply) = stated_power(cx, part, device)?;
    if watts <= allowed {
        return None;
    }
    let b = cx.board();
    let fits = classes
        .rows
        .iter()
        .filter(|row| row.watts.is_some_and(|w| w >= watts))
        .min_by(|a, b| {
            a.watts
                .partial_cmp(&b.watts)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    let fix = match fits {
        Some(PoeClass {
            class,
            ohms: Some(ohms),
            ..
        }) => format!(
            "class {class}, {} from {} to {}",
            format_si(*ohms, Unit::Ohm),
            classes.pin,
            classes.to
        ),
        Some(PoeClass { class, .. }) => format!("class {class}, {} open", classes.pin),
        None => "a powered device controller for a higher class, or a lower load".to_owned(),
    };
    let stated = |net: NetId, key: &str| {
        cx.config()
            .source(&format!("nets.{}.{key}", toml_key(&b.net(net).name)))
    };
    Some(
        f.related_nets([carrier, supply])
            .message(format!(
                "PoE powered device {who}: {by}: class {} allows {}, and the device draws {}, so the power source may \
                 switch it off under load",
                row.class,
                format_si(allowed, Unit::Watt),
                format_si(watts, Unit::Watt)
            ))
            .fact(
                format!("power of class {}", row.class),
                format_si(allowed, Unit::Watt),
                datasheet(&classes.doc),
            )
            .fact(
                format!("current of {}", b.net(carrier).name),
                format_si(
                    cx.project_net(carrier)?.current?,
                    Unit::Ampere,
                ),
                stated(carrier, "current"),
            )
            .fact(
                format!("lowest voltage of {}", b.net(supply).name),
                format_si(cx.project_net(supply)?.voltage?.min, Unit::Volt),
                stated(supply, "voltage"),
            )
            .input("power", watts)
            .fix(fix)
            .build(),
    )
}

/// The nets of the negative supply before and after the controller's switch, with what ties and beads join to them
fn cable_side(cx: &Ctx, part: PartId, device: &PoweredDevice) -> BTreeSet<NetId> {
    let b = cx.board();
    let [_, negative] = &device.inputs;
    [negative, &device.output]
        .into_iter()
        .filter_map(|name| b.pin(pin(cx, part, name)?).net)
        .flat_map(|net| joined(cx, net, carries_supply, |_| false))
        .collect()
}

/// A connector by which another device's ground comes onto the board
fn brings_ground(class: PartClass) -> bool {
    use ConnectorKind as K;
    matches!(
        class,
        PartClass::Connector {
            kind: Some(K::UsbA | K::UsbB | K::UsbMicro | K::UsbC | K::Hdmi | K::MicroHdmi)
        }
    )
}

/// The connectors that bring another device's ground onto the board: USB and HDMI, a debug port, and what the
/// project says is plugged into a device with a supply of its own. One that the PoE supply itself comes in on is none.
fn grounding(cx: &Ctx, part: PartId, device: &PoweredDevice) -> BTreeSet<PartId> {
    let b = cx.board();
    let supply: BTreeSet<NetId> = pin(cx, part, &device.inputs[0])
        .and_then(|pin| b.pin(pin).net)
        .map(|net| joined(cx, net, carries_supply, |_| false))
        .unwrap_or_default();
    let debug = debug_connectors(cx);
    let stated = |connector: PartId| {
        let facts = cx.config().connectors.get(&b.part(connector).designator);
        facts.and_then(|facts| facts.own_supply)
    };
    let has_supply = |connector: PartId| {
        let mut nets = b.part(connector).pins.iter().filter_map(|p| b.pin(*p).net);
        nets.any(|net| supply.contains(&net))
    };
    cx.view()
        .fitted_components()
        .filter(|part| stated(*part) != Some(false))
        .filter(|part| {
            brings_ground(cx.classes().get(*part))
                || (cx.classes().get(*part).is_connector()
                    && (debug.contains(part) || stated(*part) == Some(true))
                    && !has_supply(*part))
        })
        .collect()
}

/// The finding on connectors whose ground is the negative supply of the cable
fn not_isolated(
    cx: &Ctx,
    part: PartId,
    device: &PoweredDevice,
    cable_side: &BTreeSet<NetId>,
) -> Option<Finding> {
    let b = cx.board();
    let [_, negative] = &device.inputs;
    let mut connectors: BTreeSet<PartId> = BTreeSet::new();
    let mut shared: BTreeSet<NetId> = BTreeSet::new();
    for connector in grounding(cx, part, device) {
        for net in b.part(connector).pins.iter().filter_map(|p| b.pin(*p).net) {
            if cable_side.contains(&net) && cx.power().is_ground(net) {
                connectors.insert(connector);
                shared.insert(net);
            }
        }
    }
    if connectors.is_empty() {
        return None;
    }
    let names: Vec<&str> = shared.iter().map(|n| b.net(*n).name.as_str()).collect();
    // A debug port may serve only on the bench, where nothing else is plugged in
    let is_certain = connectors.iter().any(|connector| {
        let facts = cx.config().connectors.get(&b.part(*connector).designator);
        brings_ground(cx.classes().get(*connector))
            || facts.and_then(|facts| facts.own_supply) == Some(true)
    });
    let severity = if is_certain {
        META.severity
    } else {
        Severity::Warning
    };
    Some(
        cx.finding(&META)
            .severity(severity)
            .part(part)
            .parts(connectors.iter().copied())
            .related_nets(shared.iter().copied())
            .message(format!(
                "PoE powered device {}: its cable side is not isolated from {} (both on {}), so a device plugged in there grounds the network cable",
                designators(cx, [part]),
                designators(cx, connectors.iter().copied()),
                names.join(", ")
            ))
            .fact(
                "cable side",
                format!("{negative} and {}", device.output),
                datasheet(&device.doc),
            )
            .fix("an isolated converter (flyback, active clamp forward) between the powered device and the rest of the board")
            .build(),
    )
}

/// The finding on a chassis or earth ground that ties or beads join to the negative supply of the cable
fn on_chassis(
    cx: &Ctx,
    part: PartId,
    device: &PoweredDevice,
    cable_side: &BTreeSet<NetId>,
) -> Option<Finding> {
    let b = cx.board();
    let is_chassis = |net: &&NetId| {
        let ground = cx.power().grounds.get(*net);
        ground.is_some_and(|g| matches!(g.kind, GroundKind::Chassis | GroundKind::Earth))
    };
    let chassis: Vec<NetId> = cable_side.iter().filter(is_chassis).copied().collect();
    if chassis.is_empty() {
        return None;
    }
    let names: Vec<&str> = chassis.iter().map(|n| b.net(*n).name.as_str()).collect();
    let [_, negative] = &device.inputs;
    Some(
        cx.finding(&META)
            .part(part)
            .nets(chassis.iter().copied())
            .message(format!(
                "PoE powered device {}: its cable side is joined to the chassis ground {}, so the metal case grounds the network cable",
                designators(cx, [part]),
                names.join(", ")
            ))
            .fact(
                "cable side",
                format!("{negative} and {}", device.output),
                datasheet(&device.doc),
            )
            .fix("no part that conducts DC between the cable side and the chassis, only a capacitor rated 2 kV")
            .build(),
    )
}

inventory::submit!(Registered(&Eth10));

#[cfg(test)]
mod tests {
    use crate::Severity;

    #[test]
    fn powered_devices() {
        // Right: U1 with both resistors on an isolated supply; U4, whose interface has them inside or needs none
        let found = crate::testing::fingerprints(&super::Eth10, "eth-10_powered_device");
        assert_eq!(
            found,
            [
                "ETH-10:part J1|part U2",
                "ETH-10:pin U2.3",
                "ETH-10:pin U3.2",
            ],
            "{found:?}"
        );
    }

    #[test]
    fn a_debug_port_alone_is_a_warning() {
        // The debug header J1 on the cable side of U1; that its probe has a supply of its own is assumed
        let report = crate::testing::report_with(
            &super::Eth10,
            "eth-10_power_class",
            &crate::testing::with_project("eth-10_power_class"),
        );
        let found: Vec<Severity> = report
            .findings
            .iter()
            .filter(|f| f.message.contains("not isolated from J1"))
            .map(|f| f.severity)
            .collect();
        assert_eq!(found, [Severity::Warning]);
    }

    #[test]
    fn classes_and_grounds() {
        // U1: class 1 for a load of 6.0 W, with a debug header on its cable side; U2: the reserved class 4; U3: its
        // cable side on the chassis through a bead. Right: U4, class 2 for the same load, isolated; the USB socket J2,
        // whose device has no supply of its own by the project file
        let found = crate::testing::fingerprints(&super::Eth10, "eth-10_power_class");
        assert_eq!(
            found,
            [
                "ETH-10:net CHASSIS|part U3",
                "ETH-10:part J1|part U1",
                "ETH-10:pin U1.5",
                "ETH-10:pin U2.5",
            ],
            "{found:?}"
        );
    }
}
