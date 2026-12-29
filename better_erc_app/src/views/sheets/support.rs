//! Scenes of the test schematics, for the tests of this page.

use super::inks::Inks;
use super::scene::SheetScene;
use better_erc::workspace::query::Selection;
use better_erc::workspace::{ItemRef, OpenSpec, Scope, Workspace, WorkspaceOptions};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use ve_theme::Tokens;

/// Only a hang takes this long
const HANG: Duration = Duration::from_secs(120);

/// A root with six sheets, `Clamp A` and `Clamp B` of one file
pub(super) const REPEATED: &str = "draw-57_repeated_circuit/draw-57_repeated_circuit";

/// One sheet with parts of many shapes: chips, resistors, power symbols; the root has the same name
pub(super) const PARTS: &str = "i2c-2_multiple_pull_ups";

/// A port with a regulator behind it, a second supply, a rail in doubt and a sheet with a loop, all with wires; from the
/// folder of this crate
pub(super) const CHARGE: &str = "../better_erc/tests/fixtures/charge/charge.kicad_sch";

/// The colours of a theme
pub(super) fn inks(theme: egui::Theme) -> Inks {
    Inks::from_tokens(&Tokens::for_theme(theme), theme == egui::Theme::Dark)
}

/// What `ask` answers for a sheet of a test schematic, by its name in its parent, the root by its board's name
pub(super) fn of_sheet<T>(
    design: &str,
    sheet: &str,
    ask: impl FnOnce(&Selection, &ItemRef) -> T,
) -> T {
    let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    of_file(&sources.join(format!("{design}.kicad_sch")), sheet, ask)
}

/// What `ask` answers for a sheet of a schematic or project file
pub(super) fn of_file<T>(
    file: &Path,
    sheet: &str,
    ask: impl FnOnce(&Selection, &ItemRef) -> T,
) -> T {
    let (workspace, _events) = Workspace::new(WorkspaceOptions {
        watch: false,
        ..WorkspaceOptions::default()
    });
    workspace.open(OpenSpec::new(file));
    assert!(workspace.wait_idle(HANG), "a load hangs");
    let on = workspace.select(&Scope::default());
    let trees = on.sheets();
    let rows = trees.iter().flat_map(|t| &t.sheets);
    let row = rows.clone().find(|r| r.sheet.name == sheet);
    let row = row.unwrap_or_else(|| panic!("no {sheet} in {:?}", rows.collect::<Vec<_>>()));
    ask(&on, &row.sheet.item)
}

/// A sheet of a test schematic as [`of_sheet`] finds it
pub(super) fn scene(design: &str, sheet: &str, theme: egui::Theme) -> Arc<SheetScene> {
    let drawing = of_sheet(design, sheet, |on, item| on.sheet(item));
    let drawing = drawing.expect("the sheet has a drawing");
    Arc::new(SheetScene::new(drawing, inks(theme)))
}
