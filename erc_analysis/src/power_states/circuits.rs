//! The switches that the circuits of parts describe (VIEW-15), as passages of supply power, and the levels of the pins
//! that decide them.

use super::network::{Passage, Way, follows_itself};
use super::{Bias, Control, Sources};
use crate::conduction::inner::{InnerEdge, Kind, When};
use crate::power_tree::ConverterKind;
use erc_model::{Fact, PartId, PinId, Provenance};
use std::collections::{BTreeMap, BTreeSet};

/// The levels of the pins that conditions of circuits name: when each is high, or low
pub(super) type Lines = BTreeMap<(PinId, bool), Fact<Control>>;

impl Sources<'_> {
    /// The contacts of circuits that join two supplies. A load switch counts whatever its nets are called.
    pub(super) fn circuits(self) -> Vec<Passage> {
        let mut out = Vec::new();
        for (i, inner) in &self.conduction.inner.edges {
            let edge = &self.conduction.edges[*i];
            let is_supply = (self.power.is_rail(edge.a) && self.power.is_rail(edge.b))
                || self.is_load_switch(edge.part);
            if inner.kind != Kind::Contact
                || !is_supply
                || !self.carries(edge.a)
                || !self.carries(edge.b)
            {
                continue;
            }
            // The diode that is left while the contact is open
            let beside = self.conduction.inner.edges.iter();
            let diodes = beside.filter_map(|(j, inner)| {
                let diode = &self.conduction.edges[*j];
                let is_beside = diode.part == edge.part
                    && inner.kind == Kind::Diode
                    && [(edge.a, edge.b), (edge.b, edge.a)].contains(&(diode.a, diode.b));
                is_beside.then_some((diode.a, inner))
            });
            let diodes: Vec<_> = diodes.collect();
            let way = match diodes.as_slice() {
                [] => Way::Both,
                [(anode, inner)] if inner.when == When::Always => Way::Body(*anode),
                _ => Way::Open,
            };
            let mut terms = Terms::default();
            terms.take(&inner.when);
            let mut control = self.decided(&terms, inner);
            if diodes.iter().any(|(_, inner)| inner.is_from_figure()) {
                control.source = Provenance::Assumed {
                    rule: "a block diagram shows the body diode".to_owned(),
                };
            }
            let net = |pin: &PinId| self.view.board.pin(*pin).net;
            out.push(Passage {
                part: edge.part,
                a: edge.a,
                b: edge.b,
                enable: terms.levels.first().map(|(pin, _)| *pin),
                bias: Some(Bias {
                    rails: terms.powered.iter().filter_map(net).collect(),
                    is_required: true,
                }),
                control,
                way,
            });
        }
        out
    }

    fn is_load_switch(self, part: PartId) -> bool {
        let mut own = self.tree.of_part(part);
        own.any(|c| c.kind == ConverterKind::LoadSwitch)
    }

    /// The control of the terms beside the supplies: a single level, or none
    fn decided(self, terms: &Terms, inner: &InnerEdge) -> Fact<Control> {
        if let Some(why) = &terms.unclear {
            return self.unknown(why.clone());
        }
        match terms.levels.as_slice() {
            [] => Fact::new(
                Control::Always,
                Provenance::Derived {
                    rule: "on whenever the part has its supply".to_owned(),
                },
            ),
            [(pin, high)] => self.line_high(*pin, *high),
            _ => self.unknown(format!("several pins decide the {}", inner.names())),
        }
    }

    /// The levels of every pin that a condition of a circuit names
    pub(super) fn lines(self) -> Lines {
        let mut wanted: BTreeSet<(PinId, bool)> = BTreeSet::new();
        for inner in self.conduction.inner.edges.values() {
            inner.when.each(&mut |term| match term {
                When::High(pin) => {
                    wanted.insert((*pin, true));
                }
                When::Low(pin) => {
                    wanted.insert((*pin, false));
                }
                _ => {}
            });
        }
        let line = |(pin, high)| ((pin, high), self.line_high(pin, high));
        wanted.into_iter().map(line).collect()
    }
}

/// A condition taken apart for a passage
#[derive(Default)]
struct Terms {
    levels: Vec<(PinId, bool)>,
    /// The supplies that all have to be there
    powered: Vec<PinId>,
    unclear: Option<String>,
}

impl Terms {
    fn take(&mut self, when: &When) {
        match when {
            When::Always => {}
            When::High(pin) => self.levels.push((*pin, true)),
            When::Low(pin) => self.levels.push((*pin, false)),
            When::Powered(pin) => self.powered.push(*pin),
            When::All(terms) => terms.iter().for_each(|term| self.take(term)),
            // Power goes in at one of these pins, so one has its supply. A supply of its own beside the ends of the
            // switch is not told apart here.
            When::Any(terms) if terms.iter().all(|t| matches!(t, When::Powered(_))) => {}
            When::Any(_) => self.stop("one of several conditions switches it"),
            When::Unpowered(_) | When::Joined(_) => self.stop("no level of a pin switches it"),
            When::NotKnown(why) => self.stop(why),
        }
    }

    fn stop(&mut self, why: &str) {
        self.unclear.get_or_insert_with(|| why.to_owned());
    }
}

/// A supply that a passage takes power on from is there; the passage alone may bring up another one
pub(super) fn from_end(bias: Option<Bias>, from: erc_model::NetId) -> Option<Bias> {
    let mut bias = bias?;
    bias.rails.remove(&from);
    (!bias.rails.is_empty()).then_some(bias)
}

/// An enable tied to the end that power comes from switches nothing; one tied to the other end waits for itself
pub(super) fn control_from(control: Fact<Control>, from: erc_model::NetId) -> Fact<Control> {
    follows_itself(control, from)
}
