//! The nets with power on the shown sheet (VIEW-66): what the glow and the moving charge are drawn from, the two
//! switches in the settings that turn them off, and what a tooltip says of a net.

use crate::session::{Query, Session};
use better_erc::workspace::query::{PoweredWires, SheetPower};
use better_erc::workspace::{Item, ItemRef, Scope, Selection};
use egui::{Context, Id};
use std::sync::Arc;
use ve_theme::UiExt;
use ve_theme::settings::{Setting, SettingsUi};

/// Where the settings are kept, and their keys in the Settings window
const GLOW: &str = "sheets.glow";
const FLOW: &str = "sheets.flow";

const SPEED: &str = "Their speed says nothing about the current.";

/// The nets with power on one sheet and the ways through their wires, worked out once for a sheet and a state
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct SheetPowerQuery(ItemRef);

impl Query for SheetPowerQuery {
    type Answer = SheetPower;

    fn run(&self, on: &Selection) -> SheetPower {
        // A sheet that is gone or has no drawing shows nothing that could glow
        on.sheet_power(&self.0).unwrap_or_default()
    }
}

/// What is shown of the nets with power
#[derive(Clone, Debug, Default)]
pub(in crate::views::sheets) struct Powered {
    /// `None` with both settings off, before the first answer and after an error
    pub(super) power: Option<Arc<SheetPower>>,
    pub(super) glows: bool,
    pub(super) moves: bool,
    /// Why it is not known which nets have power
    pub(in crate::views::sheets) failure: Option<String>,
}

/// Whether a setting is on, as it is until the person turns it off
fn is_on(ctx: &Context, key: &str) -> bool {
    let kept = ctx.data_mut(|d| d.get_persisted::<bool>(Id::unique(key)));
    kept.unwrap_or(true)
}

impl Powered {
    /// Asks in every frame; the answer is kept until the design or the state changes
    pub(in crate::views::sheets) fn of(
        ctx: &Context,
        (session, scope): (&Session, &Scope),
        sheet: &ItemRef,
    ) -> Powered {
        let (glows, moves) = (is_on(ctx, GLOW), is_on(ctx, FLOW));
        if !glows && !moves {
            return Powered::default();
        }
        let reply = session.ask(scope, &SheetPowerQuery(sheet.clone()));
        let failure = reply.error;
        Powered {
            power: reply.value.filter(|_| failure.is_none()),
            glows,
            moves,
            failure: failure
                .map(|why| format!("It is not known which nets have power on this sheet. {why}")),
        }
    }

    /// The joined wires with power
    pub(super) fn wires(&self) -> &[PoweredWires] {
        self.power.as_ref().map_or(&[], |p| &p.wires)
    }

    /// What the glow and the dots of a net say, for a tooltip; `None` for another item and for a net without power
    pub(in crate::views::sheets) fn words(&self, items: &[ItemRef]) -> Option<String> {
        let is_one = |w: &&PoweredWires| {
            let mut nets = w.net.iter().filter(|i| matches!(i.item, Item::Net(_)));
            nets.any(|net| items.contains(net))
        };
        let mut own = self.wires().iter().filter(is_one).peekable();
        let is_on = own.peek()?.is_on;
        if !is_on {
            return Some("berc cannot tell whether it is on".to_owned());
        }
        if !self.moves {
            return Some("On".to_owned());
        }
        Some(match own.any(|w| !w.runs.is_empty()) {
            true => format!("On. The dots go from the source to the loads. {SPEED}"),
            false => {
                "On. No way from a source to a load is known here, so nothing moves.".to_owned()
            }
        })
    }
}

/// The page of the Settings window with a switch for the glow and one for the movement
pub(in crate::views::sheets) fn settings(s: &mut SettingsUi<'_>, ctx: &Context) {
    let about = "How the Sheets page shows which nets have power";
    s.category("sheet-power", "Power on the sheets", about, |s| {
        let glow = Setting::new(GLOW, "Glow of nets with power")
            .description(
                "Nets that are on in the state chosen in the bottom bar glow. Those berc cannot tell about have a \
                 dashed line.",
            )
            .keywords(&["power", "glow", "net", "rail", "state", "on", "off"]);
        switch(s, ctx, (GLOW, glow), "Light the nets that are on");
        let flow = Setting::new(FLOW, "Moving charge")
            .description(format!(
                "Dots move along the wires from the source of a net to its loads. {SPEED} Without movement the page \
                 is drawn only when something changes."
            ))
            .keywords(&["power", "charge", "current", "flow", "animation", "movement"]);
        switch(s, ctx, (FLOW, flow), "Move dots along the wires");
    });
}

fn switch(
    s: &mut SettingsUi<'_>,
    ctx: &Context,
    (key, setting): (&str, Setting),
    label: &'static str,
) {
    let was = is_on(ctx, key);
    let mut on = was;
    let setting = setting.default_text("On");
    s.value(setting, &mut on, &true, |ui, on| ui.switch(on, label));
    if on != was {
        ctx.data_mut(|d| d.insert_persisted(Id::unique(key), on));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::model::Pt;
    use better_erc::model::geometry::Segment;
    use better_erc::workspace::query::Run;

    fn wires(net: &str, is_on: bool, runs: usize) -> PoweredWires {
        let line = Segment::new(Pt::new(0, 0), Pt::new(1, 0));
        PoweredWires {
            net: Arc::new([net.parse().unwrap()]),
            is_on,
            lines: vec![line],
            runs: vec![Run { line, before: 0 }; runs],
        }
    }

    fn says(moves: bool, item: &str) -> Option<String> {
        let wires = vec![
            wires("p:b/net:VIN", true, 0),
            wires("p:b/net:VIN", true, 1),
            wires("p:b/net:VLOOP", true, 0),
            wires("p:b/net:VX", false, 0),
        ];
        let powered = Powered {
            power: Some(Arc::new(SheetPower { wires })),
            glows: true,
            moves,
            failure: None,
        };
        powered.words(&[item.parse().unwrap()])
    }

    #[test]
    fn a_moving_net_says_that_the_speed_means_nothing() {
        let said = says(true, "p:b/net:VIN").unwrap();
        assert!(said.contains("from the source to the loads"), "{said}");
        assert!(said.ends_with(SPEED), "{said}");
        assert_eq!(says(false, "p:b/net:VIN").as_deref(), Some("On"));
    }

    #[test]
    fn a_still_net_a_net_in_doubt_and_one_without_power_differ() {
        let still = says(true, "p:b/net:VLOOP").unwrap();
        assert!(still.ends_with("so nothing moves."), "{still}");
        let doubt = says(true, "p:b/net:VX").unwrap();
        assert_eq!(doubt, "berc cannot tell whether it is on");
        assert_eq!(says(true, "p:b/net:SDA"), None);
        assert_eq!(says(true, "p:b/R1"), None);
    }
}
