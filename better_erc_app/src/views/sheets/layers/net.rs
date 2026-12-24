//! The wires, labels and pins of the selected nets.

use super::{Overlay, Showing, lit};
use crate::views::sheets::scene::SheetScene;
use better_erc::analysis::scene::ItemKind;
use better_erc::workspace::query::SheetItem;
use better_erc::workspace::{Item as Of, ItemRef};
use paint_list::Item;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) struct SelectedNet;

/// The width of the outline, pixels
const PX: f64 = 2.0;

impl Overlay for SelectedNet {
    const NAME: &'static str = "net";
    type Key = Arc<BTreeSet<ItemRef>>;

    fn key(on: &Showing<'_>) -> Self::Key {
        Arc::clone(&on.focus.selection)
    }

    fn build(selected: &Self::Key, scene: &SheetScene) -> Vec<Item> {
        let items = on_nets(selected, scene.drawing.items()).into_iter();
        items.map(|i| lit(i, PX, scene.inks.selected)).collect()
    }
}

/// Those of a sheet's items that are on a selected net
fn on_nets<'a>(selected: &BTreeSet<ItemRef>, items: &'a [SheetItem]) -> Vec<&'a SheetItem> {
    let nets = selected.iter().filter(|i| matches!(i.item, Of::Net(_)));
    let nets: BTreeSet<&ItemRef> = nets.collect();
    if nets.is_empty() {
        return Vec::new();
    }
    // A pin is lit at its stub: a box around its name and its number would hide them
    let is_lit = |kind| {
        matches!(
            kind,
            ItemKind::Wire
                | ItemKind::Label
                | ItemKind::Power
                | ItemKind::SheetPin
                | ItemKind::Pin
        )
    };
    let on_one = |i: &&SheetItem| is_lit(i.kind) && i.net.iter().any(|n| nets.contains(n));
    items.iter().filter(on_one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::sheets::support::{REPEATED, scene};

    /// Two sheets joined by global labels at the pins, without wires
    const SENSORS: &str = "i2c-11_sensors_on_second_sheet/i2c-11_sensors_on_second_sheet";

    /// The name of a design's board, its project and its root sheet
    fn board(design: &str) -> &str {
        design.rsplit('/').next().unwrap()
    }

    /// The kinds of what is lit on a sheet while `item` (`net:/SCL`, `U1`) is selected, each once and sorted
    fn lit_kinds(design: &str, sheet: &str, item: &str) -> Vec<String> {
        let scene = scene(design, sheet, egui::Theme::Dark);
        let board = board(design);
        let item: ItemRef = format!("{board}:{board}/{item}").parse().unwrap();
        let selected = Arc::new(BTreeSet::from([item]));
        let on = on_nets(&selected, scene.drawing.items());
        assert_eq!(SelectedNet::build(&selected, &scene).len(), on.len());
        let kinds: BTreeSet<String> = on.iter().map(|i| format!("{:?}", i.kind)).collect();
        kinds.into_iter().collect()
    }

    #[test]
    fn a_net_through_a_sheet_pin_is_lit_on_both_sheets() {
        let kinds = |sheet| lit_kinds(REPEATED, sheet, "net:/CL_A_IN");
        assert_eq!(kinds(board(REPEATED)), ["Label", "SheetPin", "Wire"]);
        assert_eq!(kinds("Clamp A"), ["Label", "Pin", "Wire"]);
        // The other place of the same file has a net of its own
        assert!(kinds("Clamp B").is_empty());
    }

    #[test]
    fn a_net_joined_by_global_labels_is_lit_on_both_sheets() {
        let kinds = |sheet| lit_kinds(SENSORS, sheet, "net:A_SCL");
        assert_eq!(kinds(board(SENSORS)), ["Label", "Pin"]);
        assert_eq!(kinds("Sensors"), ["Label", "Pin"]);
    }

    #[test]
    fn a_selected_part_lights_no_net() {
        assert!(lit_kinds(REPEATED, "Clamp A", "R501").is_empty());
    }
}
