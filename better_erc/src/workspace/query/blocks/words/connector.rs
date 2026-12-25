//! What comes in and goes out at a connector: its interfaces, its supplies with their direction, and the board plugged
//! into it.

use super::part::{Known, Phrase, and_list, capital, is_port, port_name};
use erc_analysis::buses::InterfaceKind;
use erc_analysis::power_tree::VoltageBy;
use erc_model::class::ConnectorKind;
use erc_model::{BoardId, NetId, PartClass, PartId, Subject};

/// The most parts a rail is followed back through to what makes it
const PASSED_MAX: usize = 8;

/// A connector with what is known of it
pub(super) struct Plug {
    kind: Option<ConnectorKind>,
    /// The board of a linked design at its other side
    to: Option<String>,
    ports: Vec<String>,
    /// The supplies it brings, the highest first
    ins: Vec<String>,
    /// The supplies it hands out
    outs: Vec<String>,
}

impl Plug {
    pub fn of(known: &Known<'_, '_>) -> Plug {
        let kind = match known.class {
            PartClass::Connector { kind } => kind,
            _ => None,
        };
        // A USB-C connector with USB on it says it once
        let is_said = |place: usize| match kind {
            Some(
                ConnectorKind::UsbA
                | ConnectorKind::UsbB
                | ConnectorKind::UsbMicro
                | ConnectorKind::UsbC,
            ) => is_port(place, InterfaceKind::Usb),
            Some(ConnectorKind::Card) => is_port(place, InterfaceKind::Sd),
            _ => false,
        };
        let ports = known.ports().into_keys().filter(|at| !is_said(*at));
        let [ins, outs] = supplies(known);
        Plug {
            kind,
            to: other_board(known),
            ports: ports.map(port_name).collect(),
            ins,
            outs,
        }
    }

    /// The line of the connector's block: `USB-C, 5 V in`, `CAN and 5 V out`, `To sensor: I2C and 3.3 V out`
    pub fn text(&self, description: impl FnOnce() -> Option<String>) -> Option<String> {
        let mut items = self.ports.clone();
        let is_nested = self.ins.len() > 1 || self.outs.len() > 1;
        items.extend(self.powers());
        let items = if is_nested {
            items.join(", ")
        } else {
            and_list(&items)
        };
        let lead = self.kind.and_then(told_name);
        let line = match (&self.to, lead) {
            (Some(board), _) if items.is_empty() => format!("To {board}"),
            (Some(board), _) => format!("To {board}: {items}"),
            (None, Some(lead)) if items.is_empty() => lead.to_owned(),
            (None, Some(lead)) => format!("{lead}, {items}"),
            (None, None) => items,
        };
        if !line.is_empty() {
            return Some(capital(&line));
        }
        // What the library calls every connector says nothing of this one
        let says = |text: &String| {
            let text = text.to_lowercase();
            !text.starts_with("generic") && text != "connector"
        };
        let plain = || self.kind.map(|kind| capital(plain_name(kind)));
        description().filter(says).or_else(plain)
    }

    /// `CAN connector with 5 V out`, to be counted with those of a sheet
    pub fn phrase(&self) -> Phrase {
        const ENDS: [&str; 3] = ["socket", "jack", "connector"];
        let name = match self.kind.and_then(told_name) {
            Some(name) if ENDS.iter().any(|end| name.ends_with(end)) => name.to_owned(),
            Some(name) => format!("{name} connector"),
            None if self.ports.is_empty() => "connector".to_owned(),
            None => format!("{} connector", and_list(&self.ports)),
        };
        let mut phrase = Phrase::new(name.clone(), format!("{name}s"));
        phrase.is_told = name != "connector";
        if let Some(board) = &self.to {
            phrase = phrase.with(&format!(" to {board}"));
        }
        let powers = self.powers();
        if powers.is_empty() {
            return phrase;
        }
        phrase.with(&format!(" with {}", powers.join(" and ")))
    }

    /// `24 V in`, `5 V and 3.3 V out`
    fn powers(&self) -> Vec<String> {
        let ways = [(&self.ins, "in"), (&self.outs, "out")];
        let ways = ways.into_iter().filter(|(rails, _)| !rails.is_empty());
        ways.map(|(rails, way)| format!("{} {way}", and_list(rails)))
            .collect()
    }
}

/// What a connector is called when its shape says what it is for
fn told_name(kind: ConnectorKind) -> Option<&'static str> {
    Some(match kind {
        ConnectorKind::UsbA => "USB-A",
        ConnectorKind::UsbB => "USB-B",
        ConnectorKind::UsbMicro => "micro-USB",
        ConnectorKind::UsbC => "USB-C",
        ConnectorKind::Hdmi => "HDMI",
        ConnectorKind::MicroHdmi => "micro-HDMI",
        ConnectorKind::Rj45 => "RJ45",
        ConnectorKind::DSub => "D-sub",
        ConnectorKind::Barrel => "barrel jack",
        ConnectorKind::Card => "card socket",
        ConnectorKind::Coax => "coaxial connector",
        ConnectorKind::TerminalBlock | ConnectorKind::Fpc | ConnectorKind::Header => return None,
    })
}

fn plain_name(kind: ConnectorKind) -> &'static str {
    match kind {
        ConnectorKind::TerminalBlock => "terminal block",
        ConnectorKind::Fpc => "FPC connector",
        ConnectorKind::Header => "pin header",
        _ => told_name(kind).unwrap_or("connector"),
    }
}

/// The name of the board that is linked to a connector
fn other_board(known: &Known<'_, '_>) -> Option<String> {
    let design = &known.boards.selected.snapshot.design;
    let other = design.links.iter().find_map(|link| {
        if link.a == known.at {
            Some(link.b.0)
        } else if link.b == known.at {
            Some(link.a.0)
        } else {
            None
        }
    })?;
    // With the other board taken off, the connector is one to the outside
    let is_there = known.boards.on.contains_key(&other) && known.circuit.has(other);
    is_there.then(|| design.board(other).name.clone())
}

/// The rails a connector brings and those it hands out. A rail of which nothing says where it comes from is neither.
fn supplies(known: &Known<'_, '_>) -> [Vec<String>; 2] {
    let analyses = &known.circuit.analyses;
    let power = &analyses.power;
    let mut rails: Vec<(NetId, bool)> = Vec::new();
    for net in known.nets() {
        if !power.is_power_net(net) || power.is_ground(net) {
            continue;
        }
        let mut sources = analyses.power_states.sources.iter();
        let brings = sources.any(|s| s.part == known.id && s.nets.contains(&net));
        let is_in = if known.class == PartClass::Mated {
            maker(known, net).map(|part| board_of(known, part) != Some(known.at.0))
        } else if brings {
            Some(true)
        } else {
            maker(known, net).map(|_| false)
        };
        rails.extend(is_in.map(|is_in| (net, is_in)));
    }
    let height = |net: NetId| analyses.power_tree.volts(net).unwrap_or(f64::NEG_INFINITY);
    rails.sort_by(|(x, _), (y, _)| height(*y).total_cmp(&height(*x)));
    [true, false].map(|wanted| {
        let mut out: Vec<String> = Vec::new();
        for (net, _) in rails.iter().filter(|(_, is_in)| *is_in == wanted) {
            out.extend(known.rail(*net).filter(|rail| !out.contains(rail)));
        }
        out
    })
}

/// The converter, or the other connector or battery, that a rail comes from
fn maker(known: &Known<'_, '_>, net: NetId) -> Option<PartId> {
    let analyses = &known.circuit.analyses;
    let tree = &analyses.power_tree;
    let mut at = net;
    for _ in 0..PASSED_MAX {
        if let Some(converter) = tree.made_by(at) {
            return Some(converter.part);
        }
        let mut sources = analyses.power_states.sources.iter();
        if let Some(source) = sources.find(|s| s.part != known.id && s.nets.contains(&at)) {
            return Some(source.part);
        }
        match tree.voltage(at)?.value.1 {
            VoltageBy::Passed(from) => at = from,
            _ => return None,
        }
    }
    None
}

fn board_of(known: &Known<'_, '_>, part: PartId) -> Option<BoardId> {
    match known
        .circuit
        .origin(Subject::Part(known.circuit.board, part))
    {
        Subject::Part(board, _) => Some(board),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plug(kind: Option<ConnectorKind>, ports: &[&str], ins: &[&str], outs: &[&str]) -> Plug {
        let owned = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
        Plug {
            kind,
            to: None,
            ports: owned(ports),
            ins: owned(ins),
            outs: owned(outs),
        }
    }

    #[test]
    fn a_connector_says_what_comes_in_and_goes_out() {
        let usb = Some(ConnectorKind::UsbC);
        for (plug, text, phrase) in [
            (
                plug(None, &[], &["24 V"], &[]),
                Some("24 V in"),
                "connector with 24 V in",
            ),
            (
                plug(None, &["CAN"], &[], &["5 V"]),
                Some("CAN and 5 V out"),
                "CAN connector with 5 V out",
            ),
            (plug(usb, &[], &[], &[]), Some("USB-C"), "USB-C connector"),
            (
                plug(usb, &[], &["5 V"], &[]),
                Some("USB-C, 5 V in"),
                "USB-C connector with 5 V in",
            ),
            (
                plug(None, &["UART"], &["5 V", "3.3 V"], &[]),
                Some("UART, 5 V and 3.3 V in"),
                "UART connector with 5 V and 3.3 V in",
            ),
            (plug(None, &[], &[], &[]), None, "connector"),
        ] {
            let generic = || Some("Generic connector, single row".to_owned());
            assert_eq!(plug.text(generic).as_deref(), text);
            assert_eq!(plug.phrase().counted(1), phrase);
        }
    }

    #[test]
    fn a_linked_board_is_named() {
        let mut plug = plug(None, &["I2C"], &[], &["3.3 V"]);
        plug.to = Some("sensor".to_owned());
        assert_eq!(
            plug.text(|| None).as_deref(),
            Some("To sensor: I2C and 3.3 V out")
        );
    }
}
