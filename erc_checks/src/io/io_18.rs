//! `IO-18` Button without a debounce capacitor

use super::{button_sides, net_pulls, switches};
use crate::meta::*;
use crate::project_file::intent::Debounce;
use crate::text::{designators, pin_list};
use crate::{Ctx, Finding};
use erc_analysis::access::series_neighbours;
use erc_analysis::conduction::Element;
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::pin_name::{PinFunction, functions};
use erc_analysis::value::format_si;
use erc_model::class::SwitchKind;
use erc_model::{EcadPinType, NetId, PartClass, PartId, PinId, Provenance, Unit};
use std::collections::BTreeSet;

pub struct Io18;

static META: CheckMeta = CheckMeta {
    id: "IO-18",
    category: "IO",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
        Need::Project("intent.debounce"),
    ],
    overlaps: &[],
    params: &[],
};

/// The nets that a line of a controller reaches a contact through: one series part or a diode away
fn line(cx: &Ctx, net: NetId) -> BTreeSet<NetId> {
    let mut nets = BTreeSet::from([net]);
    nets.extend(
        series_neighbours(cx.view(), cx.classes(), cx.power(), net)
            .into_iter()
            .map(|(_, far)| far),
    );
    let diodes = cx.conduction().edges_at(net);
    let behind = diodes
        .filter(|edge| edge.element == Element::Diode)
        .map(|edge| edge.far(net));
    nets.extend(behind.filter(|far| !cx.power().is_power_net(*far)));
    nets
}

/// The buttons of a matrix, or of several that share a line, that no capacitor filters
struct Matrix {
    buttons: BTreeSet<PartId>,
    /// The nets of the lines, with those behind their series parts and diodes
    nets: BTreeSet<NetId>,
}

/// The matrices with buttons between two lines of a controller and no capacitor on either: the rows it drives and the
/// columns it reads look the same, so one on either side counts
fn matrices(cx: &Ctx) -> Vec<Matrix> {
    let mut out: Vec<Matrix> = Vec::new();
    for switch in switches(cx).into_iter().filter(|s| !set_once(cx, *s)) {
        let nets = part_nets(cx.board(), switch);
        let mut sides = nets.iter();
        let (Some(a), Some(c), None) = (sides.next(), sides.next(), sides.next()) else {
            continue;
        };
        if cx.power().is_power_net(*a) || cx.power().is_power_net(*c) {
            continue;
        }
        let lines = [line(cx, *a), line(cx, *c)];
        let is_loose = |nets: &BTreeSet<NetId>| io_pins(cx, nets).is_empty() || filtered(cx, nets);
        if lines.iter().any(is_loose) {
            continue;
        }
        let mut found = Matrix {
            buttons: BTreeSet::from([switch]),
            nets: lines.into_iter().flatten().collect(),
        };
        let (joined, apart): (Vec<Matrix>, Vec<Matrix>) = out
            .into_iter()
            .partition(|m| !m.nets.is_disjoint(&found.nets));
        for matrix in joined {
            found.buttons.extend(matrix.buttons);
            found.nets.extend(matrix.nets);
        }
        out = apart;
        out.push(found);
    }
    out
}

/// Whether a switch is set by hand once and not pressed: a DIP switch
fn set_once(cx: &Ctx, switch: PartId) -> bool {
    let dip = PartClass::Switch {
        kind: Some(SwitchKind::Dip),
    };
    cx.classes().get(switch) == dip
}

/// The finding on the buttons of one matrix
fn in_matrix(cx: &Ctx, matrix: &Matrix) -> Finding {
    let pins = io_pins(cx, &matrix.nets);
    let have = if matrix.buttons.len() == 1 {
        "has"
    } else {
        "have"
    };
    cx.finding(&META)
        .parts(matrix.buttons.iter().copied())
        .related_pins(pins.iter().copied())
        .message(format!(
            "{} between lines of the controller {have} no capacitor on a line, and the firmware expects the hardware to filter the bounce at {}",
            designators(cx, matrix.buttons.iter().copied()),
            pin_list(cx, &pins)
        ))
        .fact("debounce", "hardware", stated(cx))
        .fix("10-100 nF to ground on each line that the controller reads, with a scan slow enough for it, or debounce in the firmware")
        .build()
}

/// Where the project says who filters the contacts
fn stated(cx: &Ctx) -> Provenance {
    Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: "intent.debounce".to_owned(),
    }
}

/// The IO pins of controllers on the nets, resets and enables left out
fn io_pins(cx: &Ctx, nets: &BTreeSet<NetId>) -> Vec<PinId> {
    let b = cx.board();
    nets.iter()
        .flat_map(|n| net_pins(b, *n))
        .filter(|pin| {
            let p = b.pin(*pin);
            let input = matches!(
                p.etype.get(),
                Some(EcadPinType::Bidirectional | EcadPinType::Input | EcadPinType::TriState)
            );
            let control = functions(p.function_text())
                .iter()
                .any(|f| matches!(f.function, PinFunction::Reset | PinFunction::Enable));
            cx.fitted(p.part) && cx.classes().get(p.part).is_programmable() && input && !control
        })
        .collect()
}

/// Whether a fitted capacitor joins one of the nets to a rail or ground
fn filtered(cx: &Ctx, nets: &BTreeSet<NetId>) -> bool {
    let b = cx.board();
    nets.iter().flat_map(|n| net_pins(b, *n)).any(|pin| {
        let part = b.pin(pin).part;
        cx.fitted(part)
            && cx.classes().get(part).is_capacitor()
            && part_nets(b, part)
                .iter()
                .any(|n| cx.power().is_power_net(*n))
    })
}

/// The capacitor that filters the bounce with the pull on the net, as far as its value is known
fn fix(cx: &Ctx, net: NetId) -> String {
    let pulls = net_pulls(cx, net);
    let ohms = pulls
        .up
        .iter()
        .chain(&pulls.down)
        .find_map(|p| p.ohms(cx.classes(), cx.values()));
    let with = ohms.map_or_else(
        || " with a pull resistor of about 10 kΩ".to_owned(),
        |ohms| format!(" with the pull of {}", format_si(ohms, Unit::Ohm)),
    );
    format!("10-100 nF to ground at the pin{with}, or debounce in the firmware")
}

impl Check for Io18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Where the project says `debounce = "hardware"`: the buttons and other switches between a rail or ground and a
    /// net with an IO pin of a controller, on it or behind one series part, without a capacitor on either net; and the buttons of a matrix, between two lines of
    /// controllers, one finding for each matrix
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        if cx.config().intent.debounce != Some(Debounce::Hardware) {
            return Vec::new();
        }
        let b = cx.board();
        let mut out = Vec::new();
        for switch in switches(cx) {
            if set_once(cx, switch) {
                continue;
            }
            let Some((_, signals)) = button_sides(cx, switch) else {
                continue;
            };
            for net in signals {
                let mut nets = BTreeSet::from([net]);
                nets.extend(
                    series_neighbours(cx.view(), cx.classes(), cx.power(), net)
                        .into_iter()
                        .map(|(_, far)| far),
                );
                let pins = io_pins(cx, &nets);
                if pins.is_empty() || filtered(cx, &nets) {
                    continue;
                }
                out.push(
                    cx.finding(&META)
                        .part(switch)
                        .net(net)
                        .related_pins(pins.iter().copied())
                        .message(format!(
                            "{} has no capacitor on {}, and the firmware expects the hardware to filter its bounce at {}",
                            b.part(switch).designator,
                            b.net(net).name,
                            pin_list(cx, &pins)
                        ))
                        .fact("debounce", "hardware", stated(cx))
                        .fix(fix(cx, net))
                        .build(),
                );
            }
        }
        out.extend(matrices(cx).iter().map(|matrix| in_matrix(cx, matrix)));
        out
    }
}

inventory::submit!(Registered(&Io18));

#[cfg(test)]
mod tests {
    use super::Io18;
    use crate::project_file::intent::Debounce;
    use crate::testing::{fingerprints, fingerprints_with, with_project};

    const SHEET: &str = "io-18_button_debounce";

    #[test]
    fn buttons_without_a_filter() {
        let found = fingerprints(&Io18, SHEET);
        assert_eq!(
            found,
            ["IO-18:net /BTN_A|part SW1", "IO-18:net /BTN_D|part SW4"],
            "{found:?}"
        );
    }

    #[test]
    fn firmware_that_debounces_needs_no_filter() {
        let mut opts = with_project(SHEET);
        opts.config.intent.debounce = Some(Debounce::Software);
        assert!(fingerprints_with(&Io18, SHEET, &opts).is_empty());
    }

    #[test]
    fn a_matrix_without_a_filter_is_one_finding() {
        // SW1 to SW4 on two rows and two columns, each behind a diode. Right: SW5, whose column has a capacitor
        let found = fingerprints(&Io18, "io-18_button_matrix");
        assert_eq!(
            found,
            ["IO-18:part SW1|part SW2|part SW3|part SW4"],
            "{found:?}"
        );
    }
}
