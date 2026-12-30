//! `I2C-5` I2C address collision

use super::i2c_address::{
    Addressed, OpenClash, address_fact, clashes, open_clashes, shown, with_values,
};
use super::{lines, names};
use crate::meta::*;
use crate::{Ctx, Finding};
use erc_analysis::i2c::BusIdx;
use erc_analysis::i2c_address::I2cDevice;
use std::collections::BTreeSet;

pub struct I2c5;

static META: CheckMeta = CheckMeta {
    id: "I2C-5",
    category: "I2C",
    severity: Severity::Error,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Values,
        Need::Rails,
        Need::PinRoles,
        Need::PartDb,
    ],
    overlaps: &[],
    params: &[],
};

impl Check for I2c5 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// The parts of one bus, with what ties and always-on translators join to it, that answer at the same address. A
    /// part whose strap pins the design does not settle is left out, unless no setting of them gives it an address of
    /// its own.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let addressed = Addressed::of(cx);
        let mut out = Vec::new();
        for buses in &addressed.joined {
            for clash in clashes(&addressed.on(cx, buses)) {
                let mut f = cx
                    .finding(&META)
                    .parts(clash.parts())
                    .related_nets(buses.iter().flat_map(|i| lines(&i2c.buses[*i])))
                    .message(format!(
                        "{} answer at the same address {} on I2C bus {}",
                        with_values(cx, clash.parts()),
                        shown(&clash.addresses),
                        names(cx, buses)
                    ));
                if clash.is_by_shared_address() {
                    f = f.severity(Severity::Warning).fix(
                        "another strap setting, or firmware that turns the shared address off before it uses the other part",
                    );
                } else {
                    f = f.fix("another strap setting, a part with another address, a multiplexer or a second bus");
                }
                for device in &clash.devices {
                    f = address_fact(f, cx, device);
                }
                out.push(f.build());
            }
            for clash in open_clashes(cx, &addressed.on(cx, buses)) {
                out.push(open_finding(cx, buses, &clash));
            }
        }
        out
    }
}

/// The finding on parts whose straps the design leaves open and that share an address at any setting
fn open_finding(cx: &Ctx, buses: &BTreeSet<BusIdx>, clash: &OpenClash) -> Finding {
    let (devices, message) = match clash {
        OpenClash::Cornered { device, others } => {
            let possible: Vec<u8> = device.possible.iter().copied().collect();
            let devices: Vec<&I2cDevice> = std::iter::once(*device)
                .chain(others.iter().copied())
                .collect();
            let taken = with_values(cx, others.iter().map(|d| d.part));
            let message = format!(
                "{} can only answer at {} on I2C bus {}, whatever its strap, and {taken} already {} there",
                with_values(cx, [device.part]),
                shown(&possible),
                names(cx, buses),
                if others.len() == 1 {
                    "answers"
                } else {
                    "answer"
                }
            );
            (devices, message)
        }
        OpenClash::Twins(twins) => {
            let message = format!(
                "{} have their address pins on the same net, so they answer at the same address on I2C bus {} at any level of it",
                with_values(cx, twins.iter().map(|d| d.part)),
                names(cx, buses)
            );
            (twins.clone(), message)
        }
    };
    let f = cx
        .finding(&META)
        .parts(devices.iter().map(|d| d.part))
        .related_nets(buses.iter().flat_map(|i| lines(&cx.i2c().buses[*i])))
        .message(message)
        .fix("an address pin of its own for each part, a part with another address, a multiplexer or a second bus");
    devices
        .into_iter()
        .fold(f, |f, device| address_fact(f, cx, device))
        .build()
}

inventory::submit!(Registered(&I2c5));

#[cfg(test)]
mod tests {
    use crate::meta::Severity;
    use crate::testing::{fingerprints, report_with, with_project};

    #[test]
    fn collisions() {
        // U1 and U2 have the same straps, U3 is at the next address and U4's strap goes to a controller. U5 and U6
        // sit on both sides of a translator that is always on. U8 is at U7's group address.
        let case = "i2c-5_address_collision";
        let found = fingerprints(&super::I2c5, case);
        assert_eq!(
            found,
            [
                "I2C-5:part U1|part U2",
                "I2C-5:part U5|part U6",
                "I2C-5:part U7|part U8"
            ],
            "{found:?}"
        );
        let report = report_with(&super::I2c5, case, &with_project(case));
        let warnings: Vec<&str> = report
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Warning)
            .map(|f| f.fingerprint_names())
            .collect();
        assert_eq!(warnings, ["I2C-5:part U7|part U8"]);
    }

    #[test]
    fn straps_that_no_setting_helps() {
        // The address pins of U3 and U11 go to one jumper, and U1 and U2 have both of their addresses: one finding
        // each, none on the two of one type. U4 and U5 have theirs on
        // one controller pin. Right: U7, whose controller can give it the address that U6 leaves free, and U8 and U9
        // with a controller pin each
        let found = fingerprints(&super::I2c5, "i2c-5_open_straps");
        assert_eq!(
            found,
            [
                "I2C-5:part U1|part U11|part U2",
                "I2C-5:part U1|part U2|part U3",
                "I2C-5:part U4|part U5",
            ],
            "{found:?}"
        );
    }
}
