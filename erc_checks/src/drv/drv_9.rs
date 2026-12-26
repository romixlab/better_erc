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
    /// A diode inside a chip to a rail, and the supply of the coil, where it is not known whether the rail is the lower
    unclear: Option<((&'c Edge, &'c InnerEdge), NetId)>,
    /// The other end of the coil is on ground, so the kick goes below ground
    is_high_side: bool,
    /// The diode of a driver array on it, where that does not take the kick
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

/// Whether a way inside a chip takes the kick of a coil
#[derive(Clone, Copy, PartialEq, Eq)]
enum Takes {
    Yes,
    No,
    /// Not known: it leads to a rail, and the voltage of that or of this supply of the coil is not known
    NotKnown(NetId),
}

/// The voltage of a rail: what the board says, else what feeds it
fn volts(cx: &Ctx, net: NetId) -> Option<f64> {
    let stated = cx.power().volts(net);
    stated.or_else(|| cx.power_tree().volts(net))
}

/// The other ends of the coil at `net` that are no ground. None: the coil is switched on its high side.
fn supply_ends(cx: &Ctx, net: NetId, coil: &BTreeSet<NetId>) -> Vec<NetId> {
    let ends = coil.iter().copied().filter(|end| *end != net);
    ends.filter(|end| !cx.power().is_ground(*end)).collect()
}

/// Whether a diode in a chip from the switched net to the rail `far` takes the kick of a coil with these other ends
fn rail_takes(cx: &Ctx, far: NetId, ends: &[NetId]) -> Takes {
    let power = cx.power();
    let is_rail = |end: &NetId| power.is_rail(*end);
    let own = volts(cx, far);
    let rails = || ends.iter().copied().filter(is_rail);
    if rails().next().is_none() {
        // A bridge: a diode of the chip holds the other end at the same rail
        let is_held = |end: NetId| {
            inner_at(cx, end).iter().any(|(edge, inner)| {
                let is_out = edge.a == end && edge.b == far;
                is_out && inner.kind == Kind::Diode && inner.when == When::Always
            })
        };
        let loose = ends.iter().copied().find(|end| !is_held(*end));
        return loose.map_or(Takes::Yes, Takes::NotKnown);
    }
    // A rail below the coil's supply would keep the coil on through the diode
    let is_low = |end| own.zip(volts(cx, end)).is_some_and(|(own, end)| own < end);
    if rails().any(is_low) {
        return Takes::No;
    }
    let mut unknown = rails().filter(|end| own.is_none() || volts(cx, *end).is_none());
    unknown.next().map_or(Takes::Yes, Takes::NotKnown)
}

/// Whether a way inside a chip at the switched net takes the kick of the coil on the nets `coil`: a diode to the coil's
/// other end or to a rail no lower than that, straight or over a clamp on the board, a diode from the other end of a
/// coil that is switched on its high side, or a clamp to ground. The kick of such a coil goes below ground, where no
/// diode to a rail conducts.
fn takes_kick(
    cx: &Ctx,
    net: NetId,
    (coil, is_known): (&BTreeSet<NetId>, bool),
    (edge, inner): (&Edge, &InnerEdge),
) -> Takes {
    if inner.when != When::Always {
        return Takes::No;
    }
    let far = edge.far(net);
    let is_end = coil.contains(&far);
    let is_out = edge.a == net;
    let takes = match inner.kind {
        Kind::Clamp => !is_out && (is_end || cx.power().is_ground(far)),
        Kind::Diode if is_out => {
            let ends = supply_ends(cx, net, coil);
            let is_clamped = |end: &NetId| !suppressors(cx, far, *end).is_empty();
            let is_taken = is_end || ends.iter().any(is_clamped);
            if !is_taken && !ends.is_empty() && cx.power().is_rail(far) {
                return rail_takes(cx, far, &ends);
            }
            is_taken
        }
        // From a contact on ground it would be the parasitic diode of the driver
        Kind::Diode => is_end && is_known,
        _ => false,
    };
    if takes { Takes::Yes } else { Takes::No }
}

/// The nets of [`unclamped`] whose kick no diode or clamp inside a chip surely takes either
fn switched<'c>(cx: &'c Ctx, relay: PartId) -> Vec<Switched<'c>> {
    let coil = coil_nets(cx, relay);
    let is_known = relay_coil::coil_pins(cx, relay).is_some();
    let has_ground = coil.iter().any(|net| cx.power().is_ground(*net));
    let mut out = Vec::new();
    for (net, by) in unclamped(cx, relay, true) {
        let ways = inner_at(cx, net);
        let mut unclear = None;
        let mut is_taken = false;
        for way in &ways {
            match takes_kick(cx, net, (&coil, is_known), *way) {
                Takes::Yes => is_taken = true,
                Takes::NotKnown(supply) => unclear = unclear.or(Some((*way, supply))),
                Takes::No => {}
            }
        }
        if is_taken {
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
            unclear,
            is_high_side: has_ground && supply_ends(cx, net, &coil).is_empty(),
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
    let diode = on.unclear.map(|(diode, _)| diode).or(on.astray);
    if let Some((edge, inner)) = diode {
        // Said although the part may have more that is not followed: the diode is there, and does not surely help
        let far = &b.net(edge.b).name;
        let chip = &b.part(edge.part).designator;
        more = if let Some((_, supply)) = on.unclear {
            let supply_name = &b.net(supply).name;
            f = f.severity(Severity::Warning).related_nets([supply]);
            format!(
                " on the board, and whether the diode inside {chip} to {far} takes the kick is not known, as the \
                 voltage of {far} or of the coil's supply {supply_name} is not"
            )
        } else if on.is_high_side {
            format!(
                " (the diode inside {chip} to {far} does not conduct while the coil pulls the output below ground)"
            )
        } else {
            format!(" (the diode inside {chip} goes to {far}, which is not the supply of the coil)")
        };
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

    /// The diode of an output of OWNDRV to the common cathode
    const DIODE: &str = "[[part.circuit.diode]]\nfrom = \"OUT1\"\nto = \"K\"\ndoc = \"D p. 3\"\n";

    /// A relay from +12V whose coil the driver OWNDRV switches to ground, with the common cathode of its diodes on `com`;
    /// `more` goes on with the driver's circuit
    fn driven_by_an_array(com: &str, more: &str) -> Vec<(Severity, String)> {
        let switch = "[[part.circuit.switch]]\nbetween = [\"OUT1\", \"GND\"]\non = { high = [\"IN1\"] }\n\
                      off = \"blocks\"\ndoc = \"D p. 2\"\n";
        driven(["+12V", "/COIL"], com, &format!("{switch}{more}"))
    }

    /// A relay with its coil between two nets and OWNDRV with this circuit, whose outputs are on /COIL and /COIL2
    fn driven(coil: [&str; 2], com: &str, circuit: &str) -> Vec<(Severity, String)> {
        const P: &str = "passive";
        let own = format!(
            r#"
[docs]
D = "Test part, Rev. A"
[[part]]
name = "OWNDRV"
match = ["OWNDRV*"]
[[part.pin]]
names = ["IN1", "OUT1", "OUT2", "K", "GND"]
doc = "D p. 1"
[part.circuit]
{circuit}
"#
        );
        let design = crate::testing::netlist(&[
            (
                "K1",
                "Relay:OWNRELAY",
                "OWNRELAY",
                &[("A1", P, coil[0]), ("A2", P, coil[1])],
            ),
            (
                "U1",
                "Transistor_Array:OWNDRV",
                "OWNDRV",
                &[
                    ("IN1", "input", "/ON"),
                    ("OUT1", "open_collector", "/COIL"),
                    ("OUT2", "open_collector", "/COIL2"),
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
            ("C1", "Device:C", "100n", &[("1", P, com), ("2", P, "GND")]),
        ]);
        let mut opts = RunOptions::default();
        opts.config.part_files = [("own.toml".to_owned(), own)].into();
        let report = run_with(&[&super::Drv9], &design, &opts).unwrap();
        let found = report.findings.into_iter();
        found.map(|f| (f.severity, f.message)).collect()
    }

    #[test]
    fn the_diodes_of_a_driver_array_take_the_kick() {
        assert!(driven_by_an_array("+12V", DIODE).is_empty());
        // At 5 V they do not take the kick of a coil at 12 V, and without them nothing does
        for (more, says) in [(DIODE, "the diode inside U1 goes to +5V"), ("", "or RC: ")] {
            let found = driven_by_an_array("+5V", more);
            let [(severity, message)] = &found[..] else {
                panic!("one finding: {found:?}");
            };
            assert_eq!(*severity, Severity::Error, "{message}");
            assert!(message.contains(says), "{message}");
        }
    }

    #[test]
    fn a_diode_to_a_rail_does_not_take_the_kick_of_a_high_side_coil() {
        // The coil from /COIL to ground pulls /COIL below ground, where a diode from it to +12V blocks
        let found = driven(["/COIL", "GND"], "+12V", DIODE);
        let [(severity, message)] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert_eq!(*severity, Severity::Error, "{message}");
        assert!(message.contains("below ground"), "{message}");
        // The one from ground conducts then
        let from_ground =
            "[[part.circuit.diode]]\nfrom = \"GND\"\nto = \"OUT1\"\ndoc = \"D p. 3\"\n";
        let found = driven(["/COIL", "GND"], "+12V", from_ground);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_coil_supply_of_no_known_voltage_makes_a_warning() {
        let found = driven(["/VRELAY", "/COIL"], "+5V", DIODE);
        let [(severity, message)] = &found[..] else {
            panic!("one finding: {found:?}");
        };
        assert_eq!(*severity, Severity::Warning, "{message}");
        let has_both = message.contains("+5V") && message.contains("/VRELAY");
        assert!(has_both, "{message}");
    }

    #[test]
    fn a_bridge_takes_the_kick_at_both_ends_of_the_coil() {
        let bridge = format!("{DIODE}{}", DIODE.replace("OUT1", "OUT2"));
        let found = driven(["/COIL2", "/COIL"], "+12V", &bridge);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_contact_on_ground_does_not_hide_an_unknown_coil() {
        // The outputs of a ULN2003A have a parasitic diode from ground, and a contact of the relay is on ground too
        const P: &str = "passive";
        let nets = ["+5V", "/COIL", "GND", "/LOAD"];
        let pins: Vec<_> = nets.iter().map(|net| ("~", P, *net)).collect();
        let design = crate::testing::netlist(&[
            ("K1", "Relay:OWN", "OWNRELAY", &pins),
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
        assert_eq!(found.fingerprint, "DRV-9:part K1");
        assert_eq!(found.severity, Severity::Warning);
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
