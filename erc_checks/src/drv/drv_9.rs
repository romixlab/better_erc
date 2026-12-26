//! `DRV-9` Relay without a flyback diode

use super::{designators, relay_coil, suppressors, unclamped};
use crate::conn::circuit_protect::{inner_at, stopped_at};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::conduction::Edge;
use erc_analysis::conduction::inner::{InnerEdge, Kind, Stopped, When};
use erc_analysis::graph::net_pins;
use erc_model::{NetId, PartClass, PartId, Provenance};
use std::collections::BTreeSet;

pub struct Drv9;

static META: CheckMeta = CheckMeta {
    id: "DRV-9",
    category: "DRV",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Rails,
        Need::Conduction,
    ],
    overlaps: &[],
    params: &[],
};

/// A switched net of a coil that nothing outside the switching chip protects
struct Switched<'c> {
    net: NetId,
    by: BTreeSet<PartId>,
    /// The diode of a driver array on it, where that leads to no net of the coil
    astray: Option<(&'c Edge, &'c InnerEdge)>,
    /// An element inside the chip that is not followed and may take the kick
    unsure: Option<&'c Stopped>,
}

/// The nets of the relay's coil, of all its pins where the coil is not known
fn coil_nets(cx: &Ctx, relay: PartId) -> BTreeSet<NetId> {
    let b = cx.board();
    let coil = relay_coil::coil_pins(cx, relay);
    let pins = b.part(relay).pins.iter();
    pins.filter(|pin| coil.as_ref().is_none_or(|coil| coil.contains(pin)))
        .filter_map(|pin| b.pin(*pin).net)
        .collect()
}

/// Whether a way inside a chip at the switched net takes the kick of the coil on the nets `coil`: a diode to the coil's
/// other end or to a rail no lower than that, straight or over a clamp on the board, a diode from the other end of a
/// coil that is switched on its high side, or a clamp to ground
fn takes_kick(cx: &Ctx, net: NetId, coil: &BTreeSet<NetId>, way: (&Edge, &InnerEdge)) -> bool {
    let (edge, inner) = way;
    let power = cx.power();
    if inner.when != When::Always {
        return false;
    }
    let far = edge.far(net);
    let is_end = coil.contains(&far);
    let is_out = edge.a == net;
    match inner.kind {
        Kind::Clamp => !is_out && (is_end || power.is_ground(far)),
        Kind::Diode if is_out => {
            let others = move || coil.iter().filter(move |end| **end != net);
            let supply = others().filter_map(|end| power.volts(*end));
            let supply = supply.reduce(f64::max);
            // A rail below the coil's supply would keep the coil on through the diode
            let is_low = power.volts(far).zip(supply).is_some_and(|(a, b)| a < b);
            is_end
                || (power.is_rail(far) && !is_low)
                || others().any(|end| !suppressors(cx, far, *end).is_empty())
        }
        Kind::Diode => is_end,
        _ => false,
    }
}

/// The nets of [`unclamped`] whose kick no diode or clamp inside a chip takes either
fn switched<'c>(cx: &'c Ctx, relay: PartId) -> Vec<Switched<'c>> {
    let coil = coil_nets(cx, relay);
    let mut out = Vec::new();
    for (net, by) in unclamped(cx, relay, true) {
        let ways = inner_at(cx, net);
        if ways.iter().any(|way| takes_kick(cx, net, &coil, *way)) {
            continue;
        }
        let is_open = |net: NetId| net_pins(cx.board(), net).count() < 2;
        let mut diodes = ways.into_iter();
        let astray = diodes.find(|(edge, inner)| {
            inner.kind == Kind::Diode
                && edge.a == net
                && by.contains(&edge.part)
                && !is_open(edge.b)
        });
        let unsure = by.iter().find_map(|part| stopped_at(cx, *part, net).next());
        out.push(Switched {
            net,
            by,
            astray,
            unsure,
        });
    }
    out
}

/// The finding on a switched net of a known coil
fn bare_coil(cx: &Ctx, relay: PartId, on: Switched) -> Finding {
    let b = cx.board();
    let mut f = cx
        .finding(&META)
        .part(relay)
        .net(on.net)
        .related_parts(on.by.iter().copied());
    let mut more = String::new();
    if let Some((edge, inner)) = on.astray {
        // Said although the part may have more that is not followed: the diode is there, and does not help
        let far = &b.net(edge.b).name;
        let chip = &b.part(edge.part).designator;
        more = format!(
            " (the diode inside {chip} goes to {far}, which is not the supply of the coil)"
        );
        f = f.related_nets([edge.b]).fact(
            format!("way from {} to {far}", b.pin_name(edge.pins.0)),
            inner.words(&|pin| b.pin_name(pin)),
            inner.source(),
        );
    } else if let Some(stopped) = on.unsure {
        let chip = &b.part(stopped.part).designator;
        more = format!(" on the board, and whether {chip} takes the kick inside is not known");
        f = f.severity(Severity::Warning).fact(
            format!("{} of {chip}", stopped.element.name),
            format!("not followed: {}", stopped.why),
            Provenance::Datasheet {
                doc: stopped.element.doc.clone(),
            },
        );
    }
    f.message(format!(
        "relay {} is switched on {} by {} with no flyback diode, TVS or RC{more}: the coil's kick takes the switch into avalanche",
        b.part(relay).designator,
        b.net(on.net).name,
        designators(cx, on.by.iter().copied())
    ))
    .fix("a diode across the coil (cathode to the supply side), with a Zener in series for fast release; or a TVS where the driver has the headroom")
    .build()
}

impl Check for Drv9 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A fitted electromechanical relay with a pin switched by a transistor or an IC output and no diode, TVS or
    /// RC across the coil or the switch. The coil's pins are read from the part data, the symbol's drawing or their
    /// names. Where none tells them from the contacts, one warning per relay says so. A relay no switch drives is
    /// not judged. The diodes and clamps in the circuit of the switching chip count where they lead the kick away.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for k in cx.view().fitted_components() {
            if cx.classes().get(k) != PartClass::Relay {
                continue;
            }
            let switched = switched(cx, k);
            if switched.is_empty() {
                continue;
            }
            if relay_coil::coil_pins(cx, k).is_none() {
                out.push(unknown_coil(cx, k, &switched));
                continue;
            }
            out.extend(switched.into_iter().map(|on| bare_coil(cx, k, on)));
        }
        out
    }
}

/// The one finding on a relay whose coil is not known, with the switched nets that may be the coil's
fn unknown_coil(cx: &Ctx, relay: PartId, switched: &[Switched]) -> Finding {
    let b = cx.board();
    let nets: Vec<&str> = switched
        .iter()
        .map(|on| b.net(on.net).name.as_str())
        .collect();
    let switches = switched.iter().flat_map(|on| &on.by).copied();
    let switches: BTreeSet<PartId> = switches.collect();
    cx.finding(&META)
        .severity(Severity::Warning)
        .part(relay)
        .related_nets(switched.iter().map(|on| on.net))
        .related_parts(switches.iter().copied())
        .message(format!(
            "which pins of relay {} are its coil is not known, and {} switched with no flyback diode, TVS or RC: {}",
            b.part(relay).designator,
            if nets.len() == 1 { "a pin of it is" } else { "pins of it are" },
            nets.join(", ")
        ))
        .fix("the coil's pads in the part data ([[part.coil]]), or a symbol with the coil's pins named A1 and A2; and a diode across the coil where it has none")
        .build()
}

inventory::submit!(Registered(&Drv9));

#[cfg(test)]
mod tests {
    use crate::{RunOptions, Severity, run_with};

    #[test]
    fn relay_without_flyback() {
        let found = crate::testing::fingerprints(&super::Drv9, "drv-9_relay_flyback");
        assert_eq!(found, ["DRV-9:net /K1_COIL|part K1"], "{found:?}");
    }

    #[test]
    fn contacts_are_no_coil() {
        // K1's set coil has a diode and its reset coil none; its contacts carry a transceiver's CAN lines and a load
        // transistor. K2 has its coil on A1 and A2 with a diode, and a transistor on contact 14.
        let found = crate::testing::fingerprints(&super::Drv9, "drv-9_relay_contacts");
        assert_eq!(found, ["DRV-9:net /K1_RESET|part K1"], "{found:?}");
    }

    #[test]
    fn a_linked_board_keeps_its_drawn_coils() {
        let (host, relays) = ("drv-9_relay_flyback", "drv-9_relay_contacts");
        let design = crate::testing::linked(host, relays);
        let report = run_with(&[&super::Drv9], &design, &RunOptions::default()).unwrap();
        let mut found: Vec<&str> = report.findings.iter().map(|f| &*f.fingerprint).collect();
        found.sort_unstable();
        let on_linked = format!("DRV-9:net {relays}/K1_RESET|part {relays}/K1");
        assert_eq!(found, ["DRV-9:net /K1_COIL|part K1", &on_linked]);
    }

    #[test]
    fn an_unknown_coil_is_one_warning_for_the_relay() {
        // Relays with unnamed pins and nothing drawn, some of them with two pins on switched lines
        let report = crate::testing::report_with(
            &super::Drv9,
            "ser-25_termination_without_power",
            &RunOptions::default(),
        );
        assert!(!report.findings.is_empty());
        for f in &report.findings {
            assert_eq!(f.severity, Severity::Warning, "{}", f.message);
            let kinds: Vec<&str> = f.subjects.iter().map(|s| s.kind.as_str()).collect();
            assert_eq!(kinds, ["part"], "{}", f.message);
        }
        let mut relays: Vec<&str> = report.findings.iter().map(|f| &*f.fingerprint).collect();
        relays.dedup();
        assert_eq!(relays.len(), report.findings.len());
    }

    #[test]
    fn the_part_data_tells_the_coil() {
        // The pins 1 and 12 of the coil are in the part data, the symbol names and draws nothing. Without them the
        // finding would be a warning. The common pin of the driver's clamp diodes is open.
        const P: &str = "passive";
        let nets = [
            "+5V", "/NC2", "/A", "/B", "/C", "/NC6", "/NC7", "/D", "/E", "/F", "/NC11",
        ];
        let mut pins: Vec<_> = nets.iter().map(|net| ("~", P, *net)).collect();
        pins.push(("~", P, "/COIL"));
        let design = crate::testing::netlist(&[
            ("K1", "Relay:OWN", "EE2-5NU-L", &pins),
            (
                "U1",
                "Transistor_Array:ULN2003A",
                "ULN2003A",
                &[
                    ("1B", "input", "/ON"),
                    ("1C", "open_collector", "/COIL"),
                    ("COM", P, "/OPEN"),
                    ("E", "power_in", "GND"),
                ],
            ),
        ]);
        let report = run_with(&[&super::Drv9], &design, &RunOptions::default()).unwrap();
        let [found] = &report.findings[..] else {
            panic!("one finding: {:#?}", report.findings);
        };
        assert_eq!(found.fingerprint, "DRV-9:net /COIL|part K1");
        assert_eq!(found.severity, Severity::Error);
    }

    /// A relay from +12V whose coil the driver OWNDRV switches to ground, with the common cathode of its diodes on `com`;
    /// `more` goes on with the driver's circuit
    fn driven_by_an_array(com: &str, more: &str) -> Vec<(Severity, String)> {
        const P: &str = "passive";
        let own = format!(
            r#"
[docs]
D = "Test part, Rev. A"
[[part]]
name = "OWNDRV"
match = ["OWNDRV*"]
[[part.pin]]
names = ["IN1", "OUT1", "K", "GND"]
doc = "D p. 1"
[part.circuit]
[[part.circuit.switch]]
between = ["OUT1", "GND"]
on = {{ high = ["IN1"] }}
off = "blocks"
doc = "D p. 2"
{more}
"#
        );
        let design = crate::testing::netlist(&[
            (
                "K1",
                "Relay:OWNRELAY",
                "OWNRELAY",
                &[("A1", P, "+12V"), ("A2", P, "/COIL")],
            ),
            (
                "U1",
                "Transistor_Array:OWNDRV",
                "OWNDRV",
                &[
                    ("IN1", "input", "/ON"),
                    ("OUT1", "open_collector", "/COIL"),
                    ("K", P, com),
                    ("GND", "power_in", "GND"),
                ],
            ),
            (
                "U2",
                "Interface:OTHER",
                "OTHER",
                &[
                    ("VDD", "power_in", "+5V"),
                    ("OUT", "output", "/ON"),
                    ("GND", "power_in", "GND"),
                ],
            ),
        ]);
        let mut opts = RunOptions::default();
        opts.config.part_files = [("own.toml".to_owned(), own)].into();
        let report = run_with(&[&super::Drv9], &design, &opts).unwrap();
        let found = report.findings.into_iter();
        found.map(|f| (f.severity, f.message)).collect()
    }

    #[test]
    fn the_diodes_of_a_driver_array_take_the_kick() {
        let diode = "[[part.circuit.diode]]\nfrom = \"OUT1\"\nto = \"K\"\ndoc = \"D p. 3\"\n";
        assert!(driven_by_an_array("+12V", diode).is_empty());
        // At 5 V they do not take the kick of a coil at 12 V, and without them nothing does
        for (more, says) in [(diode, "the diode inside U1 goes to +5V"), ("", "or RC: ")] {
            let found = driven_by_an_array("+5V", more);
            let [(severity, message)] = &found[..] else {
                panic!("one finding: {found:?}");
            };
            assert_eq!(*severity, Severity::Error, "{message}");
            assert!(message.contains(says), "{message}");
        }
    }

    #[test]
    fn a_clamp_to_ground_inside_the_driver_takes_the_kick() {
        let clamp = "[[part.circuit.clamp]]\nfrom = \"GND\"\nto = \"OUT1\"\nvolts = { min = 40.0 }\ndoc = \"D p. 3\"\n";
        assert!(driven_by_an_array("+5V", clamp).is_empty());
    }

    #[test]
    fn what_is_not_followed_inside_the_driver_makes_a_warning() {
        let source = "[[part.circuit.capacitor]]\nbetween = [\"OUT1\", \"GND\"]\nfarads = 1e-9\ndoc = \"D p. 3\"\n";
        let found = driven_by_an_array("+5V", source);
        let [(severity, message)] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert_eq!(*severity, Severity::Warning, "{message}");
        assert!(
            message.contains("whether U1 takes the kick inside is not known"),
            "{message}"
        );
    }
}
