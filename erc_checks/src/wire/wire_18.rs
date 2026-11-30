//! `WIRE-18` Wire joining two different net names: one of the names silently vanishes

use crate::meta::*;
use crate::{Ctx, Finding, Location};
use erc_analysis::scene::{Item, ItemKind, Scene};
use erc_model::Subject;
use erc_model::design::{EcadPinType, LabelKind};
use erc_model::geometry::DrawnSymbol;

pub struct Wire18;

static META: CheckMeta = CheckMeta {
    id: "WIRE-18",
    category: "WIRE",
    severity: Severity::Warning,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[Need::Geometry],
    overlaps: &[],
    params: &[],
};

/// A name on a tie: a signal label or a power symbol, with its item
struct Name<'s> {
    text: &'s str,
    item: &'s Item,
}

/// Whether a power symbol names its net: a global power pin does, a `PWR_FLAG` (a power output) does not
fn names_net(s: &DrawnSymbol) -> bool {
    s.pins.iter().any(|p| p.etype == EcadPinType::PowerIn)
}

/// The names given on each tie of a sheet: local and global labels and power symbols. A hierarchical label names
/// the sheet's port, not the net: a reused sheet's port keeps one name while its nets are named per instance.
fn names<'s>(scene: &'s Scene) -> Vec<Vec<Name<'s>>> {
    let g = scene.geometry;
    let mut out: Vec<Vec<Name>> = scene.ties.iter().map(|_| Vec::new()).collect();
    for item in &scene.items {
        let Some(tie) = item.tie else { continue };
        let text = match item.kind {
            ItemKind::Label => {
                let l = g.labels.iter().find(|l| l.uuid == item.uuid);
                match l {
                    Some(l) if matches!(l.kind, LabelKind::Local | LabelKind::Global) => {
                        l.text.text.as_str()
                    }
                    _ => continue,
                }
            }
            ItemKind::Power => match item.owner.map(|s| &g.symbols[s]) {
                Some(s) if names_net(s) => s.value.as_str(),
                _ => continue,
            },
            _ => continue,
        };
        out[tie].push(Name { text, item });
    }
    out
}

fn location(scene: &Scene, item: &Item) -> Location {
    let c = item.rect.center();
    Location {
        file: scene.geometry.file.clone(),
        what: item.name.clone(),
        line: item.line,
        at: Some((c.x as f64 / 1e6, c.y as f64 / 1e6)),
        related: None,
    }
}

impl Check for Wire18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Per sheet, wires (with their pins and labels) that carry two or more different names: labels of different
    /// text, a label and a power symbol of another rail, two power symbols. The netlist keeps one name and drops the
    /// rest, so a reader who follows the other name finds a net that does not exist under it.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let mut out = Vec::new();
        for scene in cx.scenes() {
            let sheet = scene.sheet.map_or(Subject::Board(cx.board_id), |s| {
                Subject::Sheet(cx.board_id, s)
            });
            for on_tie in names(scene) {
                let mut texts: Vec<&str> = on_tie.iter().map(|n| n.text).collect();
                texts.sort_by(|a, b| erc_model::natural_cmp(a, b));
                texts.dedup();
                if texts.len() < 2 {
                    continue;
                }
                let mut f = cx.finding(&META).subject(sheet);
                for t in &texts {
                    let first = on_tie
                        .iter()
                        .find(|n| n.text == *t)
                        .expect("each text comes from a name");
                    f = f
                        .scene_item(sheet, first.item)
                        .location(location(scene, first.item));
                }
                let quoted: Vec<String> = texts.iter().map(|t| format!("`{t}`")).collect();
                out.push(
                    f.message(format!(
                        "one wire carries {}: the netlist keeps one name and drops the rest",
                        crate::text::and_list(&quoted)
                    ))
                    .fix("keep one name per net; where two nets are meant to join, join them through a part (a net tie, a 0 ohm resistor, a ferrite)")
                    .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&Wire18));

#[cfg(test)]
mod tests {
    #[test]
    fn two_names() {
        // R3's PWR_FLAG and its port name DIV_OUT beside DIV, and SIG_C twice on R4, stay quiet
        assert_eq!(
            crate::testing::fingerprints(&super::Wire18, "wire-18_two_names"),
            [
                "WIRE-18:item label +12V_F1|item power +12V|sheet /",
                "WIRE-18:item label SIG_A|item label SIG_B|sheet /",
            ]
        );
    }
}
