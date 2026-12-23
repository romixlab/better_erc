//! The lowest voltage a regulator's input falls to, for `RAIL-9` and `RAIL-25`: the low end of the rail it is on, or
//! of a rail that feeds it through a diode, less the diode's drop. `RAIL-12` reads it for its highest duty cycle.

use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::meta::{CheckMeta, Param};
use crate::usb::usb_vbus_ports::usb_kind;
use erc_analysis::RailKind;
use erc_analysis::feed::{Link, LinkKind, MAX_FEED_OHMS};
use erc_analysis::graph::net_parts;
use erc_analysis::power_tree::{ConverterKind, VoltageBy};
use erc_analysis::value::format_si;
use erc_model::class::ConnectorKind;
use erc_model::{NetId, PartId, Provenance, Unit};
use std::collections::BTreeSet;

/// What the VBUS of a USB port falls to, by its connector
pub(super) const USB_PARAMS: &[Param] = &[USB_VBUS_MIN, USB_C_VBUS_MIN];

const USB_VBUS_MIN: Param = Param {
    name: "usb_vbus_min",
    default: 4.40,
    unit: "V",
    doc: "the lowest VBUS of a USB port with a Type-A, Type-B, Mini or Micro connector, or one of unknown kind, for a VBUS net the project file gives no voltage",
    choices: &[],
};

const USB_C_VBUS_MIN: Param = Param {
    name: "usb_c_vbus_min",
    default: 4.75,
    unit: "V",
    doc: "the lowest VBUS of a USB Type-C port, for a VBUS net the project file gives no voltage",
    choices: &[],
};

/// The diode between a rail and the input
struct DiodeDrop {
    part: PartId,
    volts: f64,
    source: Provenance,
}

/// What is stated of a rail's low end
struct Stated {
    volts: f64,
    /// Whether the rail is also higher than that
    moves: bool,
    source: Provenance,
}

/// The low end of an input
pub(super) struct LowEnd {
    /// At the input, volts
    pub volts: f64,
    /// The rail it comes from: the input itself, or the one in front of a diode
    rail: NetId,
    stated: Stated,
    diode: Option<DiodeDrop>,
}

/// The low end of `input`. An input without a voltage of its own takes that of the lowest rail in front of its
/// diodes, as each of them may be the only one with power. `None` when nothing states a voltage, when a diode has no
/// forward voltage in the part data, and when something besides diodes feeds the input.
///
/// A voltage that only the name of the input states gives way to a lower one behind its diodes: a `+5V` that a
/// diode feeds from VBUS is not at 5 V.
pub(super) fn low_end(cx: &Ctx, meta: &CheckMeta, input: NetId) -> Option<LowEnd> {
    if let Some(stated) = stated(cx, meta, input) {
        let behind = behind_diodes_of_named(cx, meta, input).filter(|l| l.volts < stated.volts);
        return Some(behind.unwrap_or(LowEnd {
            volts: stated.volts,
            rail: input,
            stated,
            diode: None,
        }));
    }
    let feeds = cx.feeds();
    let by_diodes = feeds.sources_on(input).is_empty()
        && feeds
            .links_at(input)
            .all(|l| !matches!(l.kind, LinkKind::Transistor | LinkKind::Switch));
    if !by_diodes {
        return None;
    }
    lowest_behind_diodes(cx, meta, input)
}

/// The low end of the lowest rail in front of the diodes that conduct into `net`. The rail a regulator makes from
/// that net is no feed of it: its diode only discharges the output when the input falls.
fn lowest_behind_diodes(cx: &Ctx, meta: &CheckMeta, net: NetId) -> Option<LowEnd> {
    cx.feeds()
        .links_at(net)
        .filter(|l| l.kind == LinkKind::Diode && l.forward == Some(net))
        .filter(|l| !made_from(cx, if l.a == net { l.b } else { l.a }, net))
        .filter_map(|l| behind_diode(cx, meta, net, l))
        .min_by(|a, b| a.volts.total_cmp(&b.volts))
}

/// The nets on one rail with `net`: over ferrites, inductors, fuses, jumpers and small resistors
fn joined(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let joins = |l: &Link| match l.kind {
        LinkKind::Diode | LinkKind::Transistor | LinkKind::Switch => false,
        LinkKind::Resistor => l.ohms.is_none_or(|r| r <= MAX_FEED_OHMS),
        _ => true,
    };
    cx.feeds().region([net], &joins).into_keys().collect()
}

/// Whether regulators or load switches make `rail` from `input`, over other rails too. The rail of a charger is not
/// counted: its battery has power of its own.
fn made_from(cx: &Ctx, rail: NetId, input: NetId) -> bool {
    let inputs = joined(cx, input);
    let mut seen = joined(cx, rail);
    let mut open: Vec<NetId> = seen.iter().copied().collect();
    while let Some(net) = open.pop() {
        let makers = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| c.output == Some(net) && c.kind != ConverterKind::Charger);
        for from in makers.filter_map(|c| c.power_input) {
            if inputs.contains(&from) {
                return true;
            }
            for next in joined(cx, from) {
                if seen.insert(next) {
                    open.push(next);
                }
            }
        }
    }
    false
}

/// The low end behind the diodes of an input whose voltage only names state. `None` when anything but diodes may
/// bring power to it, over ferrites, inductors, fuses, jumpers and small resistors too: a regulator holds its rail
/// at the voltage in the name.
fn behind_diodes_of_named(cx: &Ctx, meta: &CheckMeta, input: NetId) -> Option<LowEnd> {
    let (feeds, tree) = (cx.feeds(), cx.power_tree());
    let joined = joined(cx, input);
    let by_name = |net: NetId| {
        tree.voltage(net)
            .is_none_or(|f| matches!(f.value.1, VoltageBy::Name | VoltageBy::Passed(_)))
    };
    let only_diodes = joined.iter().all(|net| {
        by_name(*net)
            && tree.made_by(*net).is_none()
            && feeds.sources_on(*net).is_empty()
            && feeds
                .links_at(*net)
                .all(|l| !matches!(l.kind, LinkKind::Transistor | LinkKind::Switch))
    });
    if !only_diodes {
        return None;
    }
    joined
        .into_iter()
        .filter_map(|net| lowest_behind_diodes(cx, meta, net))
        .min_by(|a, b| a.volts.total_cmp(&b.volts))
}

/// The low end behind a diode that conducts into `input`
fn behind_diode(cx: &Ctx, meta: &CheckMeta, input: NetId, link: &Link) -> Option<LowEnd> {
    let rail = if link.a == input { link.b } else { link.a };
    let stated = stated(cx, meta, rail)?;
    let entry = cx.part_data().get(link.part)?;
    let figure = entry.data.figures.get("forward_voltage")?;
    let drop = figure.typ.or(figure.min).or(figure.max)?;
    let rule = format!("forward voltage at the current of {}", figure.doc);
    Some(LowEnd {
        volts: stated.volts - drop,
        rail,
        stated,
        diode: Some(DiodeDrop {
            part: link.part,
            volts: drop,
            source: Provenance::Assumed { rule },
        }),
    })
}

/// The lowest voltage of a positive rail with its source: what the project file, the regulator that makes it or its
/// name says, else the least a USB port gives on a net named VBUS
fn stated(cx: &Ctx, meta: &CheckMeta, net: NetId) -> Option<Stated> {
    if let Some(fact) = cx.power_tree().voltage(net) {
        let span = fact.value.0;
        return (span.min > 0.0).then(|| Stated {
            volts: span.min,
            moves: span.min < span.nominal,
            source: fact.source.clone(),
        });
    }
    let rail = cx.power().rails.get(&net)?;
    if rail.kind != RailKind::Usb {
        return None;
    }
    let least = if from_type_c(cx, net) {
        &USB_C_VBUS_MIN
    } else {
        &USB_VBUS_MIN
    };
    let source = match cx.param_source(meta, least.name) {
        set @ Provenance::ProjectFile { .. } => set,
        _ => Provenance::Assumed {
            rule: format!("{}.{}", meta.id, least.name),
        },
    };
    Some(Stated {
        volts: cx.param(meta, least.name),
        moves: true,
        source,
    })
}

/// Whether Type-C connectors, and no others, bring in a VBUS net: on it, or in front of its fuses, ferrites, switches
/// and load switches. No connector there says nothing of the port, so it counts as an older one.
fn from_type_c(cx: &Ctx, net: NetId) -> bool {
    let b = cx.board();
    let pass = |link: &Link| !matches!(link.kind, LinkKind::Diode | LinkKind::Resistor);
    let mut nets = BTreeSet::from([net]);
    loop {
        let joined: BTreeSet<NetId> = cx.feeds().region(nets.clone(), &pass).into_keys().collect();
        let in_front = cx
            .power_tree()
            .converters
            .iter()
            .filter(|c| c.kind == ConverterKind::LoadSwitch)
            .filter(|c| c.output.is_some_and(|o| joined.contains(&o)))
            .filter_map(|c| c.power_input);
        let grown: BTreeSet<NetId> = joined.iter().copied().chain(in_front).collect();
        if grown == nets {
            break;
        }
        nets = grown;
    }
    let nets: Vec<NetId> = nets.into_iter().collect();
    let mut connectors = net_parts(b, &nets)
        .into_iter()
        .filter(|p| cx.fitted(*p) && cx.classes().get(*p).is_connector())
        .peekable();
    connectors.peek().is_some() && connectors.all(|p| usb_kind(cx, p) == Some(ConnectorKind::UsbC))
}

impl LowEnd {
    /// `+3V5 at 3.5 V`, `VBAT, which goes down to 3 V`, or `VBUS through D1, which leaves 4.28 V`
    pub(super) fn describe(&self, cx: &Ctx) -> String {
        let b = cx.board();
        let rail = &b.net(self.rail).name;
        let volts = format_si(self.volts, Unit::Volt);
        match &self.diode {
            Some(d) => format!(
                "{rail} through {}, which leaves {volts}",
                b.part(d.part).designator
            ),
            None if self.stated.moves => format!("{rail}, which goes down to {volts}"),
            None => format!("{rail} at {volts}"),
        }
    }

    /// Adds what the low end rests on to a finding: its facts and its part of the verdict's inputs
    pub(super) fn state<'c, 'a>(
        &self,
        cx: &Ctx,
        f: FindingBuilder<'c, 'a>,
    ) -> FindingBuilder<'c, 'a> {
        let b = cx.board();
        let f = f
            .related_nets([self.rail])
            .fact(
                format!("{} lowest voltage", b.net(self.rail).name),
                format_si(self.stated.volts, Unit::Volt),
                self.stated.source.clone(),
            )
            .input("input.min", self.volts);
        match &self.diode {
            Some(d) => f.related_parts([d.part]).fact(
                format!("{} drop", b.part(d.part).designator),
                format_si(d.volts, Unit::Volt),
                d.source.clone(),
            ),
            None => f,
        }
    }
}
