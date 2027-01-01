//! The parts, pins and nets of a board that comes without its schematic, from what the board file itself states

use crate::build::{Builder, net_kind};
use crate::notes::Notes;
use erc_model::layout::{Footprint, Layout, Pad};
use erc_model::{Board, EcadPinType, Fact, NetKind, PartFlags, Provenance};

/// A board of this name with the layout and a part for each footprint: its value and package as fields, a pin for
/// each numbered pad, on the net of the pad, with the name and the type the pad states. Pads of one number are one pin.
/// Two footprints of one designator are one part. A footprint without a designator of its own (`REF**`) is a drawing.
pub(crate) fn board(
    name: &str,
    tool: &str,
    layout: Layout,
    source: &Provenance,
    notes: &mut Notes,
) -> Board {
    let mut b = Builder::new(name, tool);
    let file = layout.file.clone();
    b.b.source.files.push(file.clone());
    for f in &layout.footprints {
        part(&mut b, &layout, f, source, &file, notes);
    }
    b.b.layout = Some(layout);
    b.finish()
}

fn part(
    b: &mut Builder,
    layout: &Layout,
    f: &Footprint,
    source: &Provenance,
    file: &str,
    notes: &mut Notes,
) {
    if f.reference.is_empty() || f.reference.ends_with('*') {
        return;
    }
    let part = b.part(&f.reference);
    let stated = |text: &str| Fact::new(text.to_owned(), source.clone());
    if !f.value.is_empty() {
        b.field(part, "Value", stated(&f.value));
        b.value(part, &f.value, source, "Value");
    }
    if !f.lib_id.is_empty() {
        b.field(part, "Footprint", stated(&f.lib_id));
    }
    for field in &f.fields {
        if let Some(text) = field.value.get() {
            b.field(part, &field.name, stated(text));
        }
    }
    flags(&mut b.part_mut(part).flags, f, source);
    let pads: Vec<&Pad> = f
        .pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| !p.number.is_empty())
        .collect();
    let numbered = names_carry_numbers(&pads);
    for pad in pads {
        let pin = b.pin(part, &pad.number);
        if let Some(net) = pad.net_name.as_deref().filter(|n| !n.is_empty()) {
            let net = b.net(net, kind(net));
            b.connect(pin, net, file, notes);
        }
        let to = b.pin_mut(pin);
        if let Some(name) = pad.pin_function.as_deref() {
            let own = without_number(name, &pad.number).filter(|_| numbered);
            own.unwrap_or(name).clone_into(&mut to.name);
        }
        // `+no_connect` marks a pin KiCad found unconnected; the type is the part before it
        let stated = pad.pin_type.as_deref().and_then(|t| t.split('+').next());
        if let Some(etype) = stated.and_then(EcadPinType::from_name) {
            to.etype.set(Fact::new(etype, source.clone()));
        }
    }
}

/// The flags a footprint sets. One that is not set may be one the file's version does not have, so it is not stated.
fn flags(flags: &mut PartFlags, f: &Footprint, source: &Provenance) {
    let attrs = &f.attrs;
    if attrs.dnp || attrs.dnp_property {
        flags.dnp.set(Fact::new(true, source.clone()));
    }
    if attrs.exclude_from_bom {
        flags.in_bom.set(Fact::new(false, source.clone()));
    }
    if attrs.exclude_from_pos_files {
        flags.in_pos_files.set(Fact::new(false, source.clone()));
    }
}

/// The kind of a net by its name: KiCad's own names for unnamed nets stay in the files it exports
fn kind(name: &str) -> NetKind {
    if name.starts_with("unconnected-(") {
        NetKind::Unconnected
    } else if name.starts_with("Net-(") || name.contains("/Net-(") {
        NetKind::Auto
    } else {
        net_kind(name)
    }
}

/// The name of a pin as the symbol has it, from a board that adds the pad's number: `IN` of `IN_3`, nothing of `3`.
/// `None`: the name does not end with the number.
fn without_number<'a>(name: &'a str, number: &str) -> Option<&'a str> {
    let rest = name.strip_suffix(number)?;
    if rest.is_empty() {
        Some(rest)
    } else {
        rest.strip_suffix('_')
    }
}

/// Whether the pin names of a footprint carry the pad numbers that KiCad 10 adds. A connector of an older version has
/// names such as `Pin_1` and `Pin_2` in its symbol: all alike without the number.
fn names_carry_numbers(pads: &[&Pad]) -> bool {
    let names = pads
        .iter()
        .filter_map(|p| Some((p.pin_function.as_deref()?, p.number.as_str())));
    let Some(stems) = names
        .map(|(name, number)| without_number(name, number))
        .collect::<Option<Vec<&str>>>()
    else {
        return false;
    };
    stems.iter().any(|s| *s != stems[0]) || stems.first().is_some_and(|s| s.is_empty())
}
