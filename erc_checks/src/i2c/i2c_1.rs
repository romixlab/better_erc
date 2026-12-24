//! `I2C-1` No pull-ups on an I2C bus

use super::{MAX_INTERNAL_PULL_UP, held_inside, lines, names};
use crate::meta::*;
use crate::text::{and_list, designators};
use crate::{Ctx, Finding};
use erc_analysis::graph::{net_pins, part_nets};
use erc_analysis::i2c::BusIdx;
use erc_model::{NetId, PartId};
use std::collections::{BTreeMap, BTreeSet};

pub struct I2c1;

static META: CheckMeta = CheckMeta {
    id: "I2C-1",
    category: "I2C",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &[],
    params: &[
        Param {
            name: "pull_min",
            default: 1000.0,
            unit: "ohm",
            doc: "the smallest resistor from a line to a net that is no rail named as a pull-up: a smaller one is in series",
            choices: &[],
        },
        MAX_INTERNAL_PULL_UP,
    ],
};

/// The fitted resistors from the nets of one line up to another net: to a rail, else to any net that is no ground
/// and no bus line, from `pull_min` on (an enable GPIO)
fn pull_ups(cx: &Ctx, line: &BTreeSet<NetId>) -> BTreeMap<PartId, NetId> {
    let b = cx.board();
    let power = cx.power();
    let bus_line = |n: NetId| cx.i2c().buses.iter().any(|bus| lines(bus).contains(&n));
    let min = cx.param(&META, "pull_min");
    let far: BTreeMap<PartId, NetId> = line
        .iter()
        .flat_map(|net| net_pins(b, *net))
        .map(|pin| b.pin(pin).part)
        .filter(|part| cx.fitted(*part) && cx.classes().get(*part).is_resistor())
        .filter_map(|part| {
            let mut others = part_nets(b, part).into_iter().filter(|n| !line.contains(n));
            let far = others.next()?;
            let single = others.next().is_none();
            (single && !power.is_ground(far) && !bus_line(far)).then_some((part, far))
        })
        .collect();
    let mut rails = far.clone();
    rails.retain(|_, net| power.is_rail(*net));
    if !rails.is_empty() {
        return rails;
    }
    far.into_iter()
        .filter(|(part, _)| cx.values().get(*part).value.is_some_and(|v| v >= min))
        .collect()
}

/// `SCL by R1 to +3V3`
fn shown(cx: &Ctx, line: &str, pulls: &BTreeMap<PartId, NetId>) -> String {
    let nets: BTreeSet<NetId> = pulls.values().copied().collect();
    let nets: Vec<&str> = nets
        .iter()
        .map(|n| cx.board().net(*n).name.as_str())
        .collect();
    format!(
        "{line} by {} to {}",
        designators(cx, pulls.keys().copied()),
        and_list(&nets)
    )
}

/// The finding on a direct segment without a pull-up pair, with the resistors that pull up one line alone or the
/// two lines to different nets
fn finding(cx: &Ctx, segment: &BTreeSet<BusIdx>) -> Finding {
    let buses = &cx.i2c().buses;
    let [scl, sda] = cx
        .i2c()
        .segment_nets(segment)
        .map(|line| pull_ups(cx, &line));
    let what = match (scl.is_empty(), sda.is_empty()) {
        (true, true) => "no pull-ups on SCL and SDA".to_owned(),
        (false, true) => format!("no pull-up on SDA, only {}", shown(cx, "SCL", &scl)),
        (true, false) => format!("no pull-up on SCL, only {}", shown(cx, "SDA", &sda)),
        (false, false) => format!(
            "the pull-ups go to different nets: {}, {}",
            shown(cx, "SCL", &scl),
            shown(cx, "SDA", &sda)
        ),
    };
    let pulls = || scl.iter().chain(&sda);
    cx.finding(&META)
        .nets(segment.iter().flat_map(|i| lines(&buses[*i])))
        .related_parts(pulls().map(|(part, _)| *part))
        .related_nets(pulls().map(|(_, net)| *net))
        .message(format!("I2C bus {}: {what}", names(cx, segment)))
        .fix("one pull-up pair per bus segment, to the IO rail of the devices on it")
        .build()
}

impl Check for I2c1 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A direct segment (buses joined by ties) none of whose buses has a pull-up pair, fitted or inside a part
    /// ([`held_inside`])
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let max = cx.param(&META, MAX_INTERNAL_PULL_UP.name);
        i2c.direct_segments
            .iter()
            .filter(|s| s.iter().all(|i| i2c.buses[*i].pull_up.is_none()))
            .filter(|s| !held_inside(cx, s, max))
            .map(|s| finding(cx, s))
            .collect()
    }
}

inventory::submit!(Registered(&I2c1));

#[cfg(test)]
mod tests {
    #[test]
    fn bus_without_pull_ups() {
        // /I2C2 and /I2C3 have pull-ups that go nowhere (I2C-3), /I2C1 none at all
        assert_eq!(
            crate::testing::fingerprints(&super::I2c1, "i2c-1_no_pull_ups"),
            ["I2C-1:net /SCL1|net /SDA1"]
        );
    }

    /// U1 is a TPD12S016, which pulls up the DDC lines of both its sides; nothing is known of the translator U4
    #[test]
    fn pulled_up_by_the_translator() {
        assert_eq!(
            crate::testing::fingerprints(&super::I2c1, "i2c-18_internal_pull_ups"),
            ["I2C-1:net /SCL_T|net /SDA_T"]
        );
    }

    /// Each way to recognise a bus: `scl` in lower case, `I2C2_CLK`, the pins of U5, and the pins of U9 with the MCU's
    /// data. The bus with pull-ups, the SPI lines and the pairs that stay open are quiet.
    #[test]
    fn buses_by_other_names() {
        let report = crate::testing::report_with(
            &super::I2c1,
            "i2c-1_bus_names",
            &crate::RunOptions::default(),
        );
        let mut found: Vec<&str> = report
            .findings
            .iter()
            .map(|f| f.fingerprint_names())
            .collect();
        found.sort_unstable();
        assert_eq!(
            found,
            [
                "I2C-1:net /GYRO_C|net /GYRO_D",
                "I2C-1:net /I2C2_CLK|net /I2C2_DAT",
                "I2C-1:net /THERMO_C|net /THERMO_D",
                "I2C-1:net /scl|net /sda",
            ]
        );
        let not_judged: Vec<&str> = report
            .notes
            .iter()
            .map(|n| n.message.as_str())
            .filter(|m| m.contains("not judged as an I2C bus"))
            .collect();
        assert_eq!(
            not_judged,
            [
                "Nets /MOTION_C and /MOTION_D are not judged as an I2C bus: U8 can use its pins on them for I2C or SPI",
                "Nets /SMB_CLK and /SMB_DAT are not judged as an I2C bus: the pins of U10 on them are named for SMBus",
            ]
        );
    }

    #[test]
    fn pull_ups_to_different_nets() {
        let report = crate::testing::report_with(
            &super::I2c1,
            "i2c-1_split_pull_ups",
            &crate::RunOptions::default(),
        );
        let mut messages: Vec<&str> = report.findings.iter().map(|f| f.message.as_str()).collect();
        messages.sort_unstable();
        assert_eq!(
            messages,
            [
                "I2C bus /I2C1_I2C: the pull-ups go to different nets: SCL by R1 to +3V3, SDA by R2 to /BUS_ON",
                "I2C bus /I2C2_I2C: no pull-up on SDA, only SCL by R3 to +3V3",
            ]
        );
    }
}
