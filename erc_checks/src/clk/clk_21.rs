//! `CLK-21` FPGA clock on a pin that is not clock capable

use crate::meta::*;
use crate::rate::rate_11_supply::database;
use crate::text::pin_list;
use crate::{Ctx, Finding};
use erc_analysis::conduction::{Limits, Mode};
use erc_analysis::graph::net_pins;
use erc_analysis::pins::{Drive, PinUse, named_pins};
use erc_model::part_data::{ClockInputs, PartEntry};
use erc_model::{NetId, PartClass, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

pub struct Clk21;

static META: CheckMeta = CheckMeta {
    id: "CLK-21",
    category: "CLK",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::Conduction,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

/// Most series parts between a clock source and the FPGA: a resistor and a coupling capacitor
const PARTS_MAX: usize = 2;

/// The names of the receive clock of an Ethernet PHY's RGMII, GMII or MII port, which the PHY drives
const RECEIVE_CLOCKS: &[&str] = &["RX_CLK", "RXC", "RXCLK"];

/// What a user I/O pin takes, by the words of its name
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Takes {
    /// A clock for the fabric
    Clock,
    /// The complement of a clock pair only
    Complement,
    /// A clock for another use
    Other,
    /// No clock
    Plain,
}

impl Check for Clk21 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The outputs of oscillators, clock generators and Ethernet receive clocks that lead to the user I/O of an FPGA
    /// whose part data gives the words of its clock pins. A clock on a pin without such a word is reported, and a
    /// single-ended one on the complement line of a pair. Where the tools can also route a clock from a plain pin, the
    /// pin is a candidate. An FPGA whose symbol names no clock pin is not judged.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for (fpga, entry) in &cx.part_data().entries {
            let Some(inputs) = &entry.data.clock_inputs else {
                continue;
            };
            if cx.fitted(*fpga) && names_clock_pins(cx, *fpga, inputs) {
                out.extend(judge(cx, *fpga, entry, inputs));
            }
        }
        out
    }
}

/// Whether a word of a pin name fits a pattern, whose `#` stands for a number
fn fits(word: &str, pattern: &str) -> bool {
    let Some((head, tail)) = pattern.split_once('#') else {
        return word.eq_ignore_ascii_case(pattern);
    };
    let word = word.to_ascii_uppercase();
    word.strip_prefix(head)
        .and_then(|rest| rest.strip_suffix(tail))
        .is_some_and(|number| {
            !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
        })
}

/// What a pin takes by its name; `None` for a pin that is no user I/O
fn takes(name: &str, inputs: &ClockInputs) -> Option<Takes> {
    let upper = name.to_ascii_uppercase();
    if !inputs.io.iter().any(|io| upper.starts_with(io.as_str())) {
        return None;
    }
    let has = |patterns: &[String]| {
        upper
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| patterns.iter().any(|p| fits(word, p)))
    };
    Some(if has(&inputs.marks) {
        if has(&inputs.complement) {
            Takes::Complement
        } else {
            Takes::Clock
        }
    } else if has(&inputs.other) {
        Takes::Other
    } else {
        Takes::Plain
    })
}

/// Whether the symbol names at least one clock pin, so that a pin without the word is known to be a plain one
fn names_clock_pins(cx: &Ctx, fpga: PartId, inputs: &ClockInputs) -> bool {
    let b = cx.board();
    b.part(fpga).pins.iter().any(|p| {
        matches!(
            takes(&b.pin(*p).name, inputs),
            Some(Takes::Clock | Takes::Complement)
        )
    })
}

/// The pins that drive a clock on `net`
fn sources(cx: &Ctx, net: NetId, fpga: PartId) -> Vec<PinId> {
    let b = cx.board();
    net_pins(b, net)
        .filter(|p| {
            let part = b.pin(*p).part;
            part != fpga && cx.fitted(part) && is_source(cx, *p)
        })
        .collect()
}

/// Whether a pin drives a clock: the output of an oscillator, a clock output of another IC that no firmware chooses,
/// or the receive clock of an Ethernet PHY
fn is_source(cx: &Ctx, pin: PinId) -> bool {
    let part = cx.board().pin(pin).part;
    let class = cx.classes().get(part);
    let pins = cx.pins();
    let drives = matches!(pins.drive(pin), Some(Drive::PushPull | Drive::Tristate));
    if class == PartClass::Oscillator {
        return pins.what(pin) == Some(PinUse::ClockOut) || (drives && pins.what(pin).is_none());
    }
    if !class.is_ic() || class.is_programmable() {
        return false;
    }
    // A pin of several functions (`LED2/CLKOUT`) may do another job
    if pins.what(pin) == Some(PinUse::ClockOut) && !cx.board().pin(pin).name.contains('/') {
        return true;
    }
    let Some(entry) = cx.part_data().get(part) else {
        return false;
    };
    let named = |name: &String| {
        named_pins(cx.view(), part, std::slice::from_ref(name)).contains(&pin)
    };
    let data = &entry.data;
    data.clock_outputs
        .iter()
        .flat_map(|outputs| &outputs.pins)
        .chain(data.spread_spectrum.iter().flat_map(|s| &s.outputs))
        .any(named)
        || (data.ethernet_phy.is_some()
            && RECEIVE_CLOCKS.iter().any(|name| named(&(*name).to_owned())))
}

/// The findings on one FPGA, one for each part that clocks it at a wrong pin
fn judge(cx: &Ctx, fpga: PartId, entry: &PartEntry, inputs: &ClockInputs) -> Vec<Finding> {
    let b = cx.board();
    let limits = Limits {
        parts_max: PARTS_MAX,
        stop_at_power: true,
    };
    // The FPGA's pins that each source part clocks, with what they take, and the outputs that do
    let mut clocked: BTreeMap<PartId, BTreeMap<PinId, (Takes, BTreeSet<PinId>)>> = BTreeMap::new();
    for pin in &b.part(fpga).pins {
        let Some(takes) = takes(&b.pin(*pin).name, inputs) else {
            continue;
        };
        let Some(net) = b.pin(*pin).net.filter(|n| !cx.power().is_power_net(*n)) else {
            continue;
        };
        let nets = cx
            .conduction()
            .reach(cx.power(), net, Mode::Ac, limits)
            .into_iter()
            .map(|path| path.end)
            .filter(|n| !cx.power().is_power_net(*n))
            .chain([net]);
        for source in nets.flat_map(|n| sources(cx, n, fpga)) {
            let pins = clocked.entry(b.pin(source).part).or_default();
            let (_, outputs) = pins.entry(*pin).or_insert_with(|| (takes, BTreeSet::new()));
            outputs.insert(source);
        }
    }
    clocked
        .into_values()
        .filter_map(|pins| {
            let of = |kind: Takes| -> Vec<PinId> {
                pins.iter()
                    .filter(|(_, (t, _))| *t == kind)
                    .map(|(p, _)| *p)
                    .collect()
            };
            let outputs_at = |at: &[PinId]| -> BTreeSet<PinId> {
                at.iter()
                    .filter_map(|p| pins.get(p))
                    .flat_map(|(_, outputs)| outputs.iter().copied())
                    .collect()
            };
            // An output that also reaches a clock input clocks the FPGA there, and the plain pin only samples it
            let served = outputs_at(&of(Takes::Clock));
            let mut plain = of(Takes::Plain);
            plain.retain(|p| outputs_at(&[*p]).is_disjoint(&served));
            if !plain.is_empty() {
                let outputs: Vec<PinId> = outputs_at(&plain).into_iter().collect();
                return Some(misplaced(cx, entry, inputs, &plain, &outputs));
            }
            // With the true line of a pair clocked too, the clock is differential
            let complement = of(Takes::Complement);
            let single = !complement.is_empty() && of(Takes::Clock).is_empty();
            single.then(|| {
                let outputs: Vec<PinId> = outputs_at(&complement).into_iter().collect();
                on_complement(cx, entry, inputs, &complement, &outputs)
            })
        })
        .collect()
}

/// A clock on pins without the word of a clock input
fn misplaced(
    cx: &Ctx,
    entry: &PartEntry,
    inputs: &ClockInputs,
    pins: &[PinId],
    outputs: &[PinId],
) -> Finding {
    let one = pins.len() == 1;
    let f = cx
        .finding(&META)
        .pins(pins.iter().copied())
        .related_pins(outputs.iter().copied())
        .message(format!(
            "{} {} a clock from {}, but {} marked as a clock input: {}",
            pin_list(cx, pins),
            if one { "takes" } else { "take" },
            pin_list(cx, outputs),
            if one { "it is not" } else { "they are not" },
            if inputs.required {
                "the tools refuse the route, or need an override that gives poor timing"
            } else {
                "the clock reaches the global network over general routing, with more delay and skew"
            }
        ))
        .fact(
            "names of clock inputs",
            format!("{} ({})", inputs.marks.join(", "), inputs.doc),
            database(entry),
        )
        .fix("move the clock to a clock input of the bank");
    if inputs.required {
        f.build()
    } else {
        f.candidate().build()
    }
}

/// A single-ended clock on the complement line of a clock pair
fn on_complement(
    cx: &Ctx,
    entry: &PartEntry,
    inputs: &ClockInputs,
    pins: &[PinId],
    outputs: &[PinId],
) -> Finding {
    cx.finding(&META)
        .pins(pins.iter().copied())
        .related_pins(outputs.iter().copied())
        .message(format!(
            "{} takes the single-ended clock of {}, but it is the N side of a clock pair: only the P side has the direct connection",
            pin_list(cx, pins),
            pin_list(cx, outputs)
        ))
        .fact(
            "side for a single-ended clock",
            format!("the P side ({})", inputs.doc),
            database(entry),
        )
        .fix("swap the two lines of the pair, or use the P side of another clock pair")
        .build()
}

inventory::submit!(Registered(&Clk21));

#[cfg(test)]
mod tests {
    use super::{Takes, fits, takes};
    use erc_model::part_data::ClockInputs;

    fn amd() -> ClockInputs {
        let words = |list: &[&str]| list.iter().map(|w| (*w).to_owned()).collect();
        ClockInputs {
            marks: words(&["MRCC", "SRCC"]),
            io: words(&["IO_"]),
            other: words(&["EMCCLK"]),
            complement: words(&["L#N"]),
            required: true,
            doc: String::new(),
        }
    }

    #[test]
    fn words_with_a_number() {
        assert!(fits("PCLKT0", "PCLKT#"));
        assert!(fits("L12N", "L#N"));
        assert!(fits("mrcc", "MRCC"));
        assert!(!fits("PCLKT", "PCLKT#"));
        assert!(!fits("LN", "L#N"));
        assert!(!fits("GR0", "G#"));
    }

    #[test]
    fn names_of_user_pins() {
        for (name, expected) in [
            ("IO_L12P_T1_MRCC_35", Some(Takes::Clock)),
            ("IO_L12N_T1_MRCC_35", Some(Takes::Complement)),
            ("IO_L3N_T0_DQS_EMCCLK_14", Some(Takes::Other)),
            ("IO_L1P_T0_35", Some(Takes::Plain)),
            ("IO_25_35", Some(Takes::Plain)),
            ("MGTREFCLK0P_216", None),
            ("CCLK_0", None),
        ] {
            assert_eq!(takes(name, &amd()), expected, "{name}");
        }
    }

    #[test]
    fn a_clock_that_also_reaches_a_clock_input() {
        // X1 on a clock input and on a plain pin: only the output of X2 is at a wrong pin, and is the one named
        let clock = |net| [("OUT", "output", net), ("GND", "power_in", "GND")];
        let found = |second: &str| {
            let design = crate::testing::netlist(&[
                ("X1", "Oscillator:ASE-xxxMHz", "50MHz", &clock("/CLK_A")),
                ("X2", "Oscillator:ASE-xxxMHz", "25MHz", &clock("/CLK_B")),
                (
                    "U1",
                    "FPGA_Xilinx_Artix7:XC7A35T-CSG324",
                    "XC7A35T-CSG324",
                    &[
                        ("IO_L12P_T1_MRCC_35", "bidirectional", "/CLK_A"),
                        ("IO_L1P_T0_35", "bidirectional", "/CLK_A"),
                        ("IO_L13P_T2_MRCC_35", "bidirectional", "/SPARE"),
                        ("IO_L2P_T0_35", "bidirectional", second),
                        ("GND", "power_in", "GND"),
                    ],
                ),
            ]);
            let options = crate::RunOptions::default();
            let report = crate::run_with(&[&super::Clk21], &design, &options).unwrap();
            assert!(report.not_run.is_empty(), "{:?}", report.not_run);
            let findings = report.findings.into_iter();
            findings.map(|f| f.message).collect::<Vec<_>>()
        };
        assert!(found("/OTHER").is_empty(), "{:?}", found("/OTHER"));
        let wrong = found("/CLK_B");
        assert_eq!(wrong.len(), 1, "{wrong:?}");
        assert!(wrong[0].contains("U1.4"), "{wrong:?}");
        assert!(!wrong[0].contains("U1.2"), "{wrong:?}");
        assert!(!wrong[0].contains("X1"), "{wrong:?}");
    }

    #[test]
    fn clocks_of_fpgas() {
        // X1 on a plain pin of U1 and X2 on the N side of its MRCC pair. The receive clock of the PHY U5 on a plain
        // pin of U2. X4 on a plain pin of U4, an iCE40, as a candidate. Right: X3 behind R1 on PCLKT of U2, the
        // differential X5 over capacitors on both lines of an SRCC pair of U1, X6 on EMCCLK of U1, X7 on a global
        // pin of U4, X8 on U3, whose symbol names no clock pin
        let found = crate::testing::fingerprints(&super::Clk21, "clk-21_fpga_clock_pins");
        assert_eq!(
            found,
            [
                "CLK-21:pin U1.E1",
                "CLK-21:pin U1.E2",
                "CLK-21:pin U2.K2",
                "CLK-21:pin U4.36",
            ],
            "{found:?}"
        );
    }
}
