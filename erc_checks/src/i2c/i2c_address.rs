//! What `I2C-5`, `I2C-15` and `I2C-16` share: the addressed parts by the buses they answer on
//! ([`erc_analysis::i2c_address`]), those that answer at the same address, and how findings write an address. `I2C-13`
//! and `I2C-15` share the segments behind a multiplexer's channels.

use super::lines;
use crate::Ctx;
use crate::finding::FindingBuilder;
use crate::text::and_list;
use erc_analysis::i2c::BusIdx;
use erc_analysis::i2c_address::{AddressInputs, I2cDevice};
use erc_model::{NetId, PartId, PinId};
use std::collections::{BTreeMap, BTreeSet};

/// The highest 7-bit address
const ADDRESS_MAX: u8 = 0x7F;

/// The reader of the board's addresses
pub(super) fn inputs<'a>(cx: &'a Ctx) -> AddressInputs<'a> {
    AddressInputs {
        view: cx.view(),
        classes: cx.classes(),
        values: cx.values(),
        power: cx.power(),
        pins: cx.pins(),
        data: &cx.part_data().entries,
        i2c: cx.i2c(),
    }
}

/// The direct segment with the bus whose lines are `lines`, by its position in
/// [`I2cBuses::direct_segments`](erc_analysis::i2c::I2cBuses::direct_segments)
pub(super) fn segment_of(cx: &Ctx, lines: [NetId; 2]) -> Option<usize> {
    let i2c = cx.i2c();
    let bus = i2c.buses.iter().position(|b| super::lines(b) == lines)?;
    i2c.direct_segments.iter().position(|s| s.contains(&bus))
}

/// The direct segments behind the channels of the multiplexer `part`, by the part database; none for any other part
pub(super) fn channel_segments(cx: &Ctx, part: PartId) -> BTreeSet<usize> {
    let inputs = inputs(cx);
    let data = cx.part_data().get(part);
    data.and_then(|entry| entry.data.i2c.as_ref()?.channels.as_ref())
        .into_iter()
        .flat_map(|channels| &channels.pins)
        .filter_map(|[scl, sda]| {
            segment_of(cx, [inputs.net_of(part, scl)?, inputs.net_of(part, sda)?])
        })
        .collect()
}

/// The addressed parts and the sets of buses that are one to every address
pub(super) struct Addressed {
    pub devices: Vec<I2cDevice>,
    pub joined: Vec<BTreeSet<BusIdx>>,
}

impl Addressed {
    pub fn of(cx: &Ctx) -> Addressed {
        let inputs = inputs(cx);
        Addressed {
            devices: inputs.devices(),
            joined: inputs.joined_buses(),
        }
    }

    /// The devices with both lines on a bus of `buses`
    pub fn on(&self, cx: &Ctx, buses: &BTreeSet<BusIdx>) -> Vec<&I2cDevice> {
        self.devices
            .iter()
            .filter(|d| {
                buses
                    .iter()
                    .any(|i| lines(&cx.i2c().buses[*i]) == [d.scl, d.sda])
            })
            .collect()
    }

    /// The index in [`Addressed::joined`] of the bus with these lines
    pub fn joined_with(&self, cx: &Ctx, scl: NetId, sda: NetId) -> Option<usize> {
        let bus = cx
            .i2c()
            .buses
            .iter()
            .position(|bus| lines(bus) == [scl, sda])?;
        self.joined.iter().position(|set| set.contains(&bus))
    }
}

/// Parts that answer at the same addresses
pub(super) struct Clash<'a> {
    pub devices: Vec<&'a I2cDevice>,
    pub addresses: Vec<u8>,
}

impl Clash<'_> {
    pub fn parts(&self) -> impl Iterator<Item = PartId> + '_ {
        self.devices.iter().map(|d| d.part)
    }

    pub fn has(&self, part: PartId) -> bool {
        self.parts().any(|p| p == part)
    }

    /// Whether at each address at most one of them has its own: the others answer there by an address their type
    /// shares, which firmware can usually turn off
    pub fn is_by_shared_address(&self) -> bool {
        self.addresses
            .iter()
            .all(|a| self.devices.iter().filter(|d| d.owns(*a)).count() < 2)
    }
}

/// The sets of `devices` that answer at one address, which at least one of them has as its own: parts of one type
/// share a group address on purpose
pub(super) fn clashes<'a>(devices: &[&'a I2cDevice]) -> Vec<Clash<'a>> {
    let mut found: BTreeMap<Vec<PartId>, Clash<'a>> = BTreeMap::new();
    for address in 0..=ADDRESS_MAX {
        let at: Vec<&'a I2cDevice> = devices
            .iter()
            .copied()
            .filter(|d| d.answers(address))
            .collect();
        if at.len() < 2 || !at.iter().any(|d| d.owns(address)) {
            continue;
        }
        found
            .entry(at.iter().map(|d| d.part).collect())
            .or_insert_with(|| Clash {
                devices: at,
                addresses: Vec::new(),
            })
            .addresses
            .push(address);
    }
    found.into_values().collect()
}

/// Parts that meet at one address however the straps that the design leaves open are set
pub(super) enum OpenClash<'a> {
    /// Every address that the straps of `device` can give belongs to one of `others`
    Cornered {
        device: &'a I2cDevice,
        others: Vec<&'a I2cDevice>,
    },
    /// Parts of one type with every open strap on the same net
    Twins(Vec<&'a I2cDevice>),
}

/// The clashes among `devices` that no setting of a strap on a jumper or a controller pin avoids
pub(super) fn open_clashes<'a>(cx: &Ctx, devices: &[&'a I2cDevice]) -> Vec<OpenClash<'a>> {
    let mut out = Vec::new();
    let mut twins: Vec<Vec<&'a I2cDevice>> = Vec::new();
    for device in devices.iter().copied().filter(|d| d.address().is_none()) {
        let mut others: Vec<&'a I2cDevice> = Vec::new();
        let taken = device.possible.iter().all(|address| {
            let owner = devices
                .iter()
                .copied()
                .find(|d| d.part != device.part && d.owns(*address));
            if let Some(owner) = owner
                && others.iter().all(|o| o.part != owner.part)
            {
                others.push(owner);
            }
            owner.is_some()
        });
        if taken && !others.is_empty() {
            out.push(OpenClash::Cornered { device, others });
            continue;
        }
        match twins
            .iter_mut()
            .find(|group| are_twins(cx, group[0], device))
        {
            Some(group) => group.push(device),
            None => twins.push(vec![device]),
        }
    }
    let twins = twins.into_iter().filter(|group| group.len() > 1);
    out.extend(twins.map(OpenClash::Twins));
    out
}

/// Whether two parts have the same address at any time: one entry of the part database, with each strap at the same
/// level or on the same net
fn are_twins(cx: &Ctx, a: &I2cDevice, b: &I2cDevice) -> bool {
    let net = |pin: PinId| cx.board().pin(pin).net;
    a.source == b.source
        && a.possible == b.possible
        && a.straps.len() == b.straps.len()
        && a.straps.iter().zip(&b.straps).all(|(x, y)| {
            let same_net = net(x.pin).is_some() && net(x.pin) == net(y.pin);
            same_net || x.connection.is_some() && x.connection == y.connection
        })
}

/// `0x40` or `0x50 to 0x57`: addresses in ascending order
pub(super) fn shown(addresses: &[u8]) -> String {
    match addresses {
        [first, .., last]
            if addresses.len() > 2 && usize::from(last - first) + 1 == addresses.len() =>
        {
            format!("0x{first:02X} to 0x{last:02X}")
        }
        _ => {
            let each: Vec<String> = addresses.iter().map(|a| format!("0x{a:02X}")).collect();
            and_list(&each)
        }
    }
}

/// `U1 (INA226) and U2 (INA226)`: parts with their values
pub(super) fn with_values(cx: &Ctx, parts: impl IntoIterator<Item = PartId>) -> String {
    let named: Vec<String> = parts
        .into_iter()
        .map(|p| {
            let designator = &cx.board().part(p).designator;
            match cx.view().value_text(p) {
                Some(value) => format!("{designator} ({value})"),
                None => designator.clone(),
            }
        })
        .collect();
    and_list(&named)
}

/// Adds a device's strap pins as related and its address with what sets it as a fact
pub(super) fn address_fact<'f, 'a>(
    f: FindingBuilder<'f, 'a>,
    cx: &Ctx,
    device: &I2cDevice,
) -> FindingBuilder<'f, 'a> {
    let b = cx.board();
    let possible: Vec<u8> = device.possible.iter().copied().collect();
    let mut terms: Vec<String> = device
        .straps
        .iter()
        .map(|s| {
            let name = &b.pin(s.pin).name;
            match s.connection {
                Some(connection) => format!("{name} {connection}"),
                None => format!("{name} not known"),
            }
        })
        .collect();
    if !device.shared.is_empty() {
        terms.push(format!("also {} by default", shown(&device.shared)));
    }
    terms.push(device.doc.clone());
    f.related_pins(device.straps.iter().map(|s| s.pin)).fact(
        format!("{} address", b.part(device.part).designator),
        format!("{} ({})", shown(&possible), terms.join(", ")),
        device.source.clone(),
    )
}
