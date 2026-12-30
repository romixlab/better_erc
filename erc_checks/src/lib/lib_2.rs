//! `LIB-2` Connector pinout differs from its standard

use crate::conn::{connectors, contacts};
use crate::internals::{InternalsDef, Spec, builtin, named};
use crate::meta::*;
use crate::text::and_list;
use crate::{Ctx, Finding};
use erc_analysis::connector::is_shell_pin;
use erc_analysis::graph::net_pins;
use erc_analysis::names::{Half, Interface, Signal, diff_half, name_signals, pair_halves};
use erc_model::class::{ConnectorKind, TransceiverKind};
use erc_model::system::primary_name;
use erc_model::{
    Facts, NetId, PartClass, PartId, PinId, PinRole, Provenance, RoleKind, natural_cmp,
};
use std::collections::{BTreeMap, BTreeSet};

pub struct Lib2;

static META: CheckMeta = CheckMeta {
    id: "LIB-2",
    category: "LIB",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Rails],
    overlaps: &[],
    params: &[],
};

/// Built-in pinouts of debug headers, which `CONN-15` compares
const DEBUG_HEADERS: [&str; 3] = ["swd-10", "jtag-20", "tc2030"];

/// The built-in pinout of an HDMI type A connector
const HDMI_A: &str = "hdmi-a";

/// The built-in pinout of an RS-232 port on a DE-9
const RS232_DE9: &str = "rs232-de9";

/// The pinout a connector should have
struct Pinout {
    /// The built-in it is, or the internals the project names
    entry: Option<String>,
    /// For the message: `the SATA pinout`
    name: String,
    /// The role of each pin that has one, and where it is stated
    roles: BTreeMap<PinId, (PinRole, Provenance)>,
}

/// What a connector's pin carries against what its pinout has there
struct Clash {
    pin: PinId,
    net: NetId,
    wanted: String,
}

impl Check for Lib2 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each fitted connector with a known pinout: a ground on another net's pin, a supply on a ground or signal pin,
    /// one interface signal on the pin of another, or the two lines of a pair exchanged. The pinout is the one its
    /// internals state, else a built-in one its symbol or footprint claims.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        connectors(cx)
            .into_iter()
            .filter_map(|part| {
                let pinout = stated(cx, part).or_else(|| claimed(cx, part))?;
                let clashes = clashes(cx, part, &pinout);
                (!clashes.is_empty()).then(|| finding(cx, part, &pinout, clashes))
            })
            .collect()
    }
}

/// The pinout the part's internals or the project file's pin roles state. USB connectors and card sockets, whose
/// pins other checks judge, and debug headers have none here.
fn stated(cx: &Ctx, part: PartId) -> Option<Pinout> {
    let b = cx.board();
    let PartClass::Connector { kind } = cx.classes().get(part) else {
        return None;
    };
    if matches!(
        kind,
        Some(
            ConnectorKind::UsbA
                | ConnectorKind::UsbB
                | ConnectorKind::UsbMicro
                | ConnectorKind::UsbC
                | ConnectorKind::Card
        )
    ) {
        return None;
    }
    let host = cx.board_id.index() == 0;
    let entry = named(b, host, b.part(part), cx.config()).and_then(|(text, _)| Spec::parse(&text));
    if entry
        .as_ref()
        .is_some_and(|spec| DEBUG_HEADERS.contains(&spec.name.as_str()))
    {
        return None;
    }
    let roles: BTreeMap<PinId, (PinRole, Provenance)> = b
        .part(part)
        .pins
        .iter()
        .filter_map(|pin| {
            let role = b.internals.roles.get(pin).and_then(Facts::resolve)?;
            Some((*pin, (role.value.clone(), role.source.clone())))
        })
        .collect();
    let name = entry.as_ref().map_or_else(
        || "the pinout stated for it".to_owned(),
        |spec| format!("the {spec} pinout"),
    );
    let entry = entry.map(|spec| spec.name);
    (!roles.is_empty()).then_some(Pinout { entry, name, roles })
}

/// The built-in pinout a connector claims by what it is: a SATA or DisplayPort connector by its symbol or footprint
/// and its number of contacts, an HDMI connector by a name that says type A, a DE-9 by an RS-232 transceiver or its own
/// name, a 4-pin JST SH that carries SDA, SCL, a supply and a ground by its form
fn claimed(cx: &Ctx, part: PartId) -> Option<Pinout> {
    let b = cx.board();
    let numbers: BTreeSet<&str> = b
        .part(part)
        .pins
        .iter()
        .map(|p| b.pin(*p))
        .filter(|p| !is_shell_pin(p))
        .map(|p| p.number.as_str())
        .collect();
    let (entry, what, by) = if is_qwiic(cx, part) {
        (
            "qwiic",
            "the Qwiic and STEMMA QT pinout",
            "a 4-pin JST SH connector with SDA, SCL, a supply and a ground",
        )
    } else if is_hdmi_a(cx, part) {
        (
            HDMI_A,
            "the HDMI type A pinout",
            "symbol or footprint named HDMI type A",
        )
    } else if is_rs232(cx, part) {
        (
            RS232_DE9,
            "the RS-232 pinout",
            "9-pin D-sub named RS-232 or wired to an RS-232 transceiver",
        )
    } else {
        let words = words(cx, part);
        let has = |word: &str| words.iter().any(|w| w == word);
        if has("sata") || has("esata") {
            (
                "sata-data",
                "the Serial ATA pinout",
                "symbol or footprint named SATA",
            )
        } else if has("displayport") && !has("mini") && !has("embedded") {
            (
                "displayport",
                "the DisplayPort pinout",
                "symbol or footprint named DisplayPort",
            )
        } else {
            return None;
        }
    };
    let def: &InternalsDef = builtin::get(entry)?;
    let same_pins = numbers.len() == def.pins.len()
        && numbers.iter().all(|number| def.pins.contains_key(*number));
    let roles = b
        .part(part)
        .pins
        .iter()
        .filter_map(|pin| {
            let role = def.pins.get(&b.pin(*pin).number)?.role.clone();
            let rule = by.to_owned();
            Some((*pin, (role, Provenance::Derived { rule })))
        })
        .collect();
    same_pins.then(|| Pinout {
        entry: Some(entry.to_owned()),
        name: what.to_owned(),
        roles,
    })
}

/// The words of a part's symbol name, description, keywords and footprint, in lower case
fn words(cx: &Ctx, part: PartId) -> Vec<String> {
    let b = cx.board();
    let p = b.part(part);
    let symbol = p.symbol.map(|s| &b.symbols[s.index()]);
    [
        p.lib_id.as_str(),
        symbol.map_or("", |s| s.description.as_str()),
        symbol.map_or("", |s| s.keywords.as_str()),
        cx.view().field(part, "Footprint").unwrap_or(""),
    ]
    .iter()
    .flat_map(|text| text.split(|c: char| !c.is_ascii_alphanumeric()))
    .filter(|w| !w.is_empty())
    .map(str::to_lowercase)
    .collect()
}

/// An HDMI connector whose symbol or footprint says type A and no other type
fn is_hdmi_a(cx: &Ctx, part: PartId) -> bool {
    let kind = Some(ConnectorKind::Hdmi);
    cx.classes().get(part) == PartClass::Connector { kind } && says_type_a(&words(cx, part))
}

fn says_type_a(words: &[String]) -> bool {
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let named = words
        .windows(2)
        .any(|w| matches!(w[0].as_str(), "hdmi" | "type") && w[1] == "a");
    (named || has(&["typea"])) && !has(&["c", "d", "e", "typec", "typed", "typee", "mini", "micro"])
}

/// A D-sub that says RS-232, or with an RS-232 transceiver on one of its lines
fn is_rs232(cx: &Ctx, part: PartId) -> bool {
    let b = cx.board();
    let kind = Some(ConnectorKind::DSub);
    if cx.classes().get(part) != (PartClass::Connector { kind }) {
        return false;
    }
    let value = cx.view().value_text(part).unwrap_or("").to_lowercase();
    let words = words(cx, part);
    let named = ["rs232", "rs-232"].iter().any(|n| value.contains(n))
        || words.iter().any(|w| w.starts_with("rs232"))
        || words.windows(2).any(|w| w[0] == "rs" && w[1] == "232");
    let transceiver = PartClass::Transceiver {
        kind: Some(TransceiverKind::Rs232),
    };
    named
        || contacts(cx, part)
            .into_iter()
            .filter(|(_, net)| !cx.power().is_power_net(*net))
            .flat_map(|(_, net)| net_pins(b, net))
            .map(|pin| b.pin(pin).part)
            .any(|other| cx.fitted(other) && cx.classes().get(other) == transceiver)
}

fn is_qwiic(cx: &Ctx, part: PartId) -> bool {
    let footprint = cx.view().field(part, "Footprint").unwrap_or("");
    if !(footprint.contains("JST_SH_") && footprint.contains("_1x04")) {
        return false;
    }
    let contacts = contacts(cx, part);
    let carries = |signal: Signal| {
        contacts
            .iter()
            .any(|(_, net)| signals(cx, *net).contains(&signal))
    };
    carries(Signal::Sda)
        && carries(Signal::Scl)
        && contacts.iter().any(|(_, net)| cx.power().is_ground(*net))
        && contacts.iter().any(|(_, net)| cx.power().is_rail(*net))
}

/// The interface signals a net's name states; none for a rail or ground
fn signals(cx: &Ctx, net: NetId) -> Vec<Signal> {
    if cx.power().is_power_net(net) {
        return Vec::new();
    }
    name_signals(primary_name(&cx.board().net(net).name))
}

/// The halves of the differential pairs on a connector's contacts, by their net names
fn halves(cx: &Ctx, contacts: &[(PinId, NetId)]) -> BTreeMap<NetId, Half> {
    let b = cx.board();
    let nets: BTreeSet<NetId> = contacts.iter().map(|(_, net)| *net).collect();
    let nets: Vec<NetId> = nets
        .into_iter()
        .filter(|net| !cx.power().is_power_net(*net))
        .collect();
    let names: Vec<&str> = nets
        .iter()
        .map(|net| primary_name(&b.net(*net).name))
        .collect();
    pair_halves(&names)
        .0
        .into_iter()
        .flat_map(|pair| [(nets[pair.pos], Half::Pos), (nets[pair.neg], Half::Neg)])
        .collect()
}

fn clashes(cx: &Ctx, part: PartId, pinout: &Pinout) -> Vec<Clash> {
    let b = cx.board();
    let contacts = contacts(cx, part);
    let halves = halves(cx, &contacts);
    let entry = pinout.entry.as_deref();
    let astray = entry == Some(RS232_DE9) && !has_both_data_lines(cx, pinout, &contacts);
    let mut out: Vec<Clash> = contacts
        .iter()
        .filter_map(|&(pin, net)| {
            let (role, _) = pinout.roles.get(&pin)?;
            let clash = kind_clashes(cx, role, net)
                || signal_clashes(cx, role, net)
                || half_clashes(role, &b.pin(pin).name, halves.get(&net).copied())
                || (entry == Some(HDMI_A) && hdmi_clashes(cx, role, net))
                || (astray && !is_uart(&name_signals(&role.signal)) && is_uart(&signals(cx, net)));
            let wanted = if role.signal.is_empty() {
                role.kind.name().to_owned()
            } else {
                role.signal.clone()
            };
            clash.then_some(Clash { pin, net, wanted })
        })
        .collect();
    out.sort_by(|x, y| natural_cmp(&b.pin(x.pin).number, &b.pin(y.pin).number));
    out
}

fn is_uart(signals: &[Signal]) -> bool {
    signals.iter().any(|s| s.interface() == Interface::Uart)
}

/// Whether both data contacts of an RS-232 port carry a data line. If not, a data line on another contact is one that
/// belongs there; if so, it is a second port on the same connector.
fn has_both_data_lines(cx: &Ctx, pinout: &Pinout, contacts: &[(PinId, NetId)]) -> bool {
    let data = contacts.iter().filter(|(pin, net)| {
        let role = pinout.roles.get(pin);
        role.is_some_and(|(role, _)| is_uart(&name_signals(&role.signal)))
            && is_uart(&signals(cx, *net))
    });
    data.count() >= 2
}

/// Another line of HDMI than the pinout has: a pair on the contacts of another pair, on a shield or on the supply, and
/// CEC or hot plug detect on another contact
fn hdmi_clashes(cx: &Ctx, role: &PinRole, net: NetId) -> bool {
    if cx.power().is_power_net(net) {
        return false;
    }
    let name = primary_name(&cx.board().net(net).name);
    hdmi_net_line(name).is_some_and(|line| hdmi_line(&role.signal) != Some(line))
}

/// The line of HDMI a net's name states. The number of a pair counts only in a name with HDMI or TMDS and as a data
/// line (`HDMI_D2_P`, `TMDS_DATA2+`): a transmitter may number its outputs (`TX0`, `LANE0`) in another order.
fn hdmi_net_line(name: &str) -> Option<&'static str> {
    let line = hdmi_line(name)?;
    let upper = name.to_uppercase();
    (diff_half(name).is_none() || upper.contains("HDMI") || upper.contains("TMDS")).then_some(line)
}

fn hdmi_line(name: &str) -> Option<&'static str> {
    let half = diff_half(name);
    let stem = half
        .as_ref()
        .map_or(name, |h| h.base.as_str())
        .to_uppercase();
    let last = stem
        .rsplit(|c: char| !c.is_ascii_alphanumeric())
        .find(|w| !w.is_empty())?;
    match (half.is_some(), last) {
        (true, "D0" | "DAT0" | "DATA0") => Some("D0"),
        (true, "D1" | "DAT1" | "DATA1") => Some("D1"),
        (true, "D2" | "DAT2" | "DATA2") => Some("D2"),
        (true, "CK" | "CLK" | "CLOCK") => Some("CK"),
        (false, "HPD" | "HOTPLUG") => Some("HPD"),
        (false, "CEC") => Some("CEC"),
        _ => None,
    }
}

/// A supply or a known signal on a ground pin, a ground or a known signal on a supply pin, and a supply or ground on
/// an output, on the pin of a known signal or on a data pin of a port with no fixed direction. A ground pin on a net of any other name may be switched (a fan's).
fn kind_clashes(cx: &Ctx, role: &PinRole, net: NetId) -> bool {
    let power = cx.power();
    let signal = !signals(cx, net).is_empty();
    match role.kind {
        RoleKind::Ground => power.is_rail(net) || signal,
        kind if kind.is_power() => power.is_ground(net) || signal,
        RoleKind::Output => power.is_power_net(net),
        RoleKind::Shield | RoleKind::NotConnected => false,
        _ => {
            let bus = |s: &Signal| matches!(s.interface(), Interface::I2c | Interface::Can);
            let differential = diff_half(&role.signal).is_some();
            let wanted = name_signals(&role.signal);
            let data = role.kind == RoleKind::Passive && is_uart(&wanted);
            power.is_power_net(net) && (differential || data || wanted.iter().any(bus))
        }
    }
}

/// Another signal than the pinout has. TX and RX, chip selects and SPI data are named from either side, and swapped
/// lines of CAN are `SER-12`'s.
fn signal_clashes(cx: &Ctx, role: &PinRole, net: NetId) -> bool {
    let plain =
        |s: &Signal| s.interface() != Interface::Uart && !matches!(s, Signal::SpiData | Signal::Cs);
    let wanted = name_signals(&role.signal);
    let carried = signals(cx, net);
    let known = !wanted.is_empty()
        && !carried.is_empty()
        && wanted.iter().all(plain)
        && carried.iter().all(plain);
    let can = |list: &[Signal]| list.iter().all(|s| s.interface() == Interface::Can);
    known
        && !(can(&wanted) && can(&carried))
        && !carried.iter().any(|c| wanted.iter().any(|w| c.fits(*w)))
}

/// The other line of the pair the pinout has. A pin whose symbol names the right line is left to the checks that
/// follow the pair by pin names (`HS-2`, `HS-10`).
fn half_clashes(role: &PinRole, pin_name: &str, carried: Option<Half>) -> bool {
    let line = |name: &str| diff_half(name).map(|d| d.half);
    // `TX-` reads as a UART line too
    let is_bus = name_signals(&role.signal)
        .iter()
        .any(|s| s.interface() != Interface::Uart);
    match (line(&role.signal), carried) {
        (Some(wanted), Some(carried)) if !is_bus => {
            wanted != carried && line(pin_name) != Some(wanted)
        }
        _ => false,
    }
}

fn finding(cx: &Ctx, part: PartId, pinout: &Pinout, clashes: Vec<Clash>) -> Finding {
    let b = cx.board();
    let list: Vec<String> = clashes
        .iter()
        .map(|c| {
            format!(
                "pin {} is {}, not {}",
                b.pin(c.pin).number,
                b.net(c.net).name,
                c.wanted
            )
        })
        .collect();
    let mut finding = cx
        .finding(&META)
        .part(part)
        .related_pins(clashes.iter().map(|c| c.pin))
        .related_nets(clashes.iter().map(|c| c.net))
        .message(format!(
            "connector {} does not follow {}: {}; what is made to the standard and plugged in connects the wrong lines",
            b.part(part).designator,
            pinout.name,
            and_list(&list)
        ));
    for clash in clashes {
        if let Some((_, source)) = pinout.roles.get(&clash.pin) {
            finding = finding.fact(
                format!("{} by the pinout", b.pin_name(clash.pin)),
                clash.wanted,
                source.clone(),
            );
        }
    }
    finding
        .fix("wire the pins as the pinout has them; for a pinout of its own, a connector that no standard cable fits, or the pin roles under [parts.REF.pins] in the project file")
        .build()
}

inventory::submit!(Registered(&Lib2));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdmi_lines() {
        for (name, line) in [
            ("HDMI_D2_P", Some("D2")),
            ("TMDS_DATA0+", Some("D0")),
            ("HDMI_CLK_N", Some("CK")),
            ("HDMI_HPD", Some("HPD")),
            ("CEC", Some("CEC")),
            // the order of a transmitter's outputs is its own
            ("HDMI_TX0_P", None),
            ("DDI1_LANE0_P", None),
            // no HDMI in the name
            ("SD_D2_P", None),
            ("HDMI_SCL", None),
        ] {
            assert_eq!(hdmi_net_line(name), line, "{name}");
        }
    }

    #[test]
    fn hdmi_types() {
        let says = |text: &str| {
            let words: Vec<String> = text.split(' ').map(str::to_owned).collect();
            says_type_a(&words)
        };
        assert!(says("connector hdmi a"));
        assert!(says("hdmi typea receptacle"));
        assert!(!says("hdmi c mini"));
        assert!(!says("hdmi connector"));
        // a type A symbol on a micro HDMI footprint is `CONN-8`'s
        assert!(!says("connector hdmi a hdmi micro d"));
    }

    // J1 HDMI with two pairs exchanged and hot plug detect on the +5 V contact, J3 RS-232 with the contacts of its
    // plug mirrored (ground on 1, the receive line on 4), J5 RS-232 with a supply on contact 5. Right: J2 and J4; J6, a
    // DE-9 without RS-232, is not judged. J7 and J8 are the other ends of the HDMI lines
    #[test]
    fn hdmi_and_rs232() {
        let found = crate::testing::fingerprints(&Lib2, "lib-2_hdmi_and_rs232");
        assert_eq!(
            found,
            ["LIB-2:part J1", "LIB-2:part J3", "LIB-2:part J5"],
            "{found:?}"
        );
    }

    #[test]
    fn standard_pinouts() {
        // J1 a Qwiic connector the other way round, J3 SATA with the receive lines exchanged, J6 a UART cable header
        // the other way round, J7 DisplayPort with DP_PWR and its return exchanged. Right: J2, J4, J5 and J8
        let found = crate::testing::fingerprints(&super::Lib2, "lib-2_standard_pinouts");
        assert_eq!(
            found,
            [
                "LIB-2:part J1",
                "LIB-2:part J3",
                "LIB-2:part J6",
                "LIB-2:part J7",
            ],
            "{found:?}"
        );
    }
}
