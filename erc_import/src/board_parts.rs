//! The parts, pins and nets of a board that comes without its schematic, from what the board file itself states

use crate::build::{Builder, net_kind};
use crate::notes::Notes;
use erc_model::layout::{Footprint, Layout};
use erc_model::{Board, Fact, Provenance};

/// A board of this name with the layout and a part for each footprint: its value and package as fields, a pin for
/// each numbered pad, on the net of the pad. Pads of one number are one pin. Two footprints of one designator are one
/// part.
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
    if f.reference.is_empty() {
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
    let pads = f.pads.iter().map(|id| layout.pad(*id));
    for pad in pads.filter(|p| !p.number.is_empty()) {
        let pin = b.pin(part, &pad.number);
        if let Some(net) = pad.net_name.as_deref().filter(|n| !n.is_empty()) {
            let net = b.net(net, net_kind(net));
            b.connect(pin, net, file, notes);
        }
    }
}
