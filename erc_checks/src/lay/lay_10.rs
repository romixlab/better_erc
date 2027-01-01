//! `LAY-10` Large pad with a full paste aperture

use super::NM_PER_MM;
use crate::meta::*;
use crate::text::{and_list, designators, first_of};
use crate::{Ctx, Finding};
use erc_analysis::board::solder::{Aperture, merged_openings};
use erc_analysis::package::{inside, peg_name};
use erc_model::layout::{BoardData, Footprint, LayerKind, Layout, Pad, PadId, Side};
use erc_model::paste::{PasteDefaults, paste_margin};
use erc_model::{PartClass, PartId, Provenance, Subject, natural_cmp};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_4;

pub struct Lay10;

static META: CheckMeta = CheckMeta {
    id: "LAY-10",
    category: "LAY",
    severity: Severity::Suggestion,
    tier: Tier::Mid,
    scope: Scope::Board,
    needs: &[
        Need::Graph,
        Need::PartClasses,
        Need::Layout,
        Need::Board(BoardData::Pads),
        Need::Board(BoardData::Paste),
    ],
    overlaps: &[],
    params: &[
        Param {
            name: "area",
            default: 4.0,
            unit: "mm²",
            doc: "pad area from which a pad counts as large",
            choices: &[],
        },
        Param {
            name: "coverage",
            default: 0.8,
            unit: "",
            doc: "share of the pad one paste opening may cover",
            choices: &[],
        },
        Param {
            name: "stencil",
            default: 0.1,
            unit: "mm",
            doc: "thickness of the stencil that small openings are judged for",
            choices: &[],
        },
        Param {
            name: "area_ratio",
            default: 0.5,
            unit: "",
            doc: "least area of an opening over the area of its walls: 0.5 for a stencil with smooth walls, 0.66 by the classic rule",
            choices: &[],
        },
        Param {
            name: "aspect_ratio",
            default: 1.5,
            unit: "",
            doc: "least width of an opening over the thickness of the stencil",
            choices: &[],
        },
    ],
};

fn mm(nm: i64) -> f64 {
    nm as f64 / NM_PER_MM
}

/// The area of a pad shape `w` by `h` mm; the corners of a rounded or chamfered rectangle are not taken off
fn area(shape: &str, w: f64, h: f64) -> f64 {
    let (w, h) = (w.max(0.0), h.max(0.0));
    let round = w.min(h).powi(2);
    match shape {
        "circle" | "oval" => w * h - round + round * FRAC_PI_4,
        _ => w * h,
    }
}

/// The share of a pad's copper its one paste opening covers on a side: the pad's own opening, else the only
/// paste-only pad inside it. `None` without paste, with several openings (a window pane), or where a custom shape
/// leaves the area unknown.
fn single_opening(layout: &Layout, f: &Footprint, pad: &Pad, side: Side) -> Option<f64> {
    let copper = area(&pad.shape, mm(pad.size.x), mm(pad.size.y));
    if pad.on_side(LayerKind::Paste, side) {
        let board = PasteDefaults::of_setup(&layout.setup);
        let [x, y] = paste_margin(pad, &f.settings, board);
        let (w, h) = (mm(pad.size.x) + 2.0 * x, mm(pad.size.y) + 2.0 * y);
        return Some(area(&pad.shape, w, h) / copper);
    }
    let openings: Vec<&Pad> = f
        .pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| {
            p.on_side(LayerKind::Paste, side)
                && !Side::BOTH.iter().any(|s| p.on_side(LayerKind::Copper, *s))
                && inside(pad, p.at)
        })
        .collect();
    match openings.as_slice() {
        [one] if one.shape != "custom" && pad.shape != "custom" => {
            Some(area(&one.shape, mm(one.size.x), mm(one.size.y)) / copper)
        }
        _ => None,
    }
}

/// Whether the footprint has two pads of one size: the solder pulls both ends of a chip part or diode alike, and
/// full openings are the norm
fn two_equal_terminals(layout: &Layout, f: &Footprint) -> bool {
    let copper: Vec<&Pad> = f
        .pads
        .iter()
        .map(|id| layout.pad(*id))
        .filter(|p| Side::BOTH.iter().any(|s| p.on_side(LayerKind::Copper, *s)))
        .collect();
    matches!(copper.as_slice(), [a, b] if a.number != b.number && a.size == b.size)
}

/// Whether another pad of the footprint has the same size and a different number: the long contacts of an SMD connector
/// or button, which leads press into the solder
fn has_twin(layout: &Layout, f: &Footprint, pad: &Pad) -> bool {
    !pad.number.is_empty()
        && f.pads.iter().map(|id| layout.pad(*id)).any(|p| {
            !p.number.is_empty()
                && p.number != pad.number
                && p.shape == pad.shape
                && p.size == pad.size
        })
}

/// The footprints of one library name with the same large pads
#[derive(Default)]
struct Group {
    parts: Vec<PartId>,
    /// The first large pad of each footprint that belongs to no schematic part (a screw pad on the board only)
    loose: Vec<PadId>,
}

/// The most pads a message names
const NAMED_MAX: usize = 6;

/// The most footprints a message names
const FOOTPRINTS_MAX: usize = 6;

/// Rounding noise of a length, mm
const NOISE: f64 = 1e-6;

/// What the stencil must keep to, mm and ratios
struct Stencil {
    thickness: f64,
    area_ratio: f64,
    aspect_ratio: f64,
}

/// What makes footprints one line of the finding: the library name, the pads, and the part where there is no name
type Alike<'a> = (&'a str, Vec<String>, Option<PartId>);

/// The paste openings of a footprint that are too small for the stencil
struct Small {
    /// The pads they are over, each once
    pads: Vec<String>,
    /// The one that needs the thinnest stencil, and that stencil in mm
    worst: Aperture,
    thickest: f64,
}

/// The number of the pad an opening is for: its own, else that of the copper pad it lies in
fn opening_name(layout: &Layout, f: &Footprint, pad: &Pad) -> Option<String> {
    let numbered = |p: &Pad| (!p.number.is_empty()).then(|| p.number.clone());
    numbered(pad).or_else(|| {
        let mut below = layout
            .pads_of(f)
            .filter(|p| p.has(LayerKind::Copper) && inside(p, pad.at));
        below.find_map(numbered)
    })
}

impl Stencil {
    fn of(cx: &Ctx) -> Stencil {
        Stencil {
            thickness: cx.param(&META, "stencil"),
            area_ratio: cx.param(&META, "area_ratio"),
            aspect_ratio: cx.param(&META, "aspect_ratio"),
        }
    }

    /// The openings of a footprint that this stencil does not print well. Openings that touch each other are left
    /// out, and so are custom shapes: their size is not known.
    fn too_small(&self, layout: &Layout, f: &Footprint) -> Option<Small> {
        let mut pads: Vec<String> = Vec::new();
        let mut worst: Option<(f64, Aperture)> = None;
        for side in Side::BOTH {
            let small: Vec<(PadId, f64, Aperture)> = f
                .pads
                .iter()
                .filter(|id| layout.pad(**id).on_side(LayerKind::Paste, side))
                .filter_map(|id| {
                    let opening = Aperture::of(layout, layout.pad(*id))?;
                    let thickest = opening.thickest(self.area_ratio, self.aspect_ratio);
                    (thickest < self.thickness - NOISE).then_some((*id, thickest, opening))
                })
                .collect();
            if small.is_empty() {
                continue;
            }
            let merged = merged_openings(layout, f, side);
            for (id, thickest, opening) in small {
                if merged.contains(&id) {
                    continue;
                }
                let name = opening_name(layout, f, layout.pad(id));
                let name = name.unwrap_or_else(|| "without a number".to_owned());
                if !pads.contains(&name) {
                    pads.push(name);
                }
                if worst.is_none_or(|(least, _)| thickest < least) {
                    worst = Some((thickest, opening));
                }
            }
        }
        pads.sort_by(|a, b| natural_cmp(a, b));
        let (thickest, worst) = worst?;
        Some(Small {
            pads,
            worst,
            thickest,
        })
    }

    /// One finding per board with openings that are too small, over the library footprints of all fitted parts
    fn finding(&self, cx: &Ctx, layout: &Layout) -> Option<Finding> {
        let mut groups: BTreeMap<Alike<'_>, (Small, Vec<PartId>)> = BTreeMap::new();
        for f in &layout.footprints {
            let Some(part) = f.part.filter(|p| cx.fitted(*p)) else {
                continue;
            };
            let Some(small) = self.too_small(layout, f) else {
                continue;
            };
            // Without a library name two footprints are not known to be one
            let alone = f.lib_id.is_empty().then_some(part);
            let key = (f.lib_id.as_str(), small.pads.clone(), alone);
            let group = groups.entry(key).or_insert_with(|| (small, Vec::new()));
            group.1.push(part);
        }
        let mut found: Vec<(&str, Small, Vec<PartId>)> = groups
            .into_iter()
            .map(|((lib_id, ..), (small, parts))| (lib_id, small, parts))
            .collect();
        // Those of one thickness stay in the order of their names
        found.sort_by(|a, b| a.1.thickest.total_cmp(&b.1.thickest));
        let worst = found.first()?.1.worst;
        let length = |mm: f64| cx.units().len((mm * NM_PER_MM).round() as i64);
        let listed: Vec<String> = found
            .iter()
            .take(FOOTPRINTS_MAX)
            .map(|(lib_id, small, parts)| {
                let names = designators(cx, parts.iter().copied());
                let who = if lib_id.is_empty() {
                    names
                } else {
                    format!("{lib_id} ({names})")
                };
                let pads = if small.pads.len() == 1 { "pad" } else { "pads" };
                // Rounded down: a stencil of the thickness that is named prints the opening
                let thickest = (small.thickest * 100.0 + NOISE).floor() / 100.0;
                format!(
                    "{who} {pads} {}, at most {}",
                    first_of(&small.pads, NAMED_MAX),
                    length(thickest)
                )
            })
            .collect();
        let more = match found.len() - listed.len() {
            0 => String::new(),
            1 => "; and 1 more footprint".to_owned(),
            n => format!("; and {n} more footprints"),
        };
        let parts = found.iter().flat_map(|(_, _, parts)| parts).copied();
        let built = cx
            .finding(&META)
            .parts(parts)
            .key("small opening")
            .message(format!(
                "paste openings too small for a stencil of {}: {}{more}",
                length(self.thickness),
                listed.join("; ")
            ))
            .fact(
                "width",
                length(worst.width),
                Provenance::Board {
                    file: layout.file.clone(),
                },
            )
            .fact(
                "area ratio",
                format!(
                    "{:.2}, at least {:.2}",
                    worst.area_ratio(self.thickness),
                    self.area_ratio
                ),
                cx.param_source(&META, "area_ratio"),
            )
            .fact(
                "aspect ratio",
                format!(
                    "{:.2}, at least {:.2}",
                    worst.width / self.thickness,
                    self.aspect_ratio
                ),
                cx.param_source(&META, "aspect_ratio"),
            )
            .fact(
                "stencil",
                length(self.thickness),
                cx.param_source(&META, "stencil"),
            )
            .fix(
                "make the openings larger where the neighbouring pads leave room, or agree on a thinner or a stepped \
                 stencil with the assembler",
            )
            .build();
        Some(built)
    }
}

impl Check for Lay10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// Each library footprint with a copper pad of at least `area` whose one paste opening covers more than
    /// `coverage` of it, over all its placements. Two-terminal parts with equal pads and connectors' mounting and
    /// shield tabs (`MP`, `MP1`, `SH1`) are left out, and so are the equal contacts of a connector or a switch. Then
    /// one finding over all footprints with openings too small for a stencil of `stencil` by `area_ratio` or
    /// `aspect_ratio`, the worst first.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let Some(layout) = b.layout.as_ref() else {
            return Vec::new();
        };
        let (large, most) = (cx.param(&META, "area"), cx.param(&META, "coverage"));
        let mut groups: BTreeMap<(String, BTreeSet<String>), Group> = BTreeMap::new();
        for f in &layout.footprints {
            if f.part.is_some_and(|p| !cx.fitted(p)) || two_equal_terminals(layout, f) {
                continue;
            }
            let class = f.part.map(|p| cx.classes().get(p));
            let connector = class.is_some_and(PartClass::is_connector);
            let contacts = connector || matches!(class, Some(PartClass::Switch { .. }));
            let mut found = BTreeSet::new();
            let mut first = None;
            for id in &f.pads {
                let pad = layout.pad(*id);
                let size = area(&pad.shape, mm(pad.size.x), mm(pad.size.y));
                if size < large || (contacts && (peg_name(&pad.number) || has_twin(layout, f, pad)))
                {
                    continue;
                }
                let share = Side::BOTH
                    .into_iter()
                    .filter(|side| pad.on_side(LayerKind::Copper, *side))
                    .filter_map(|side| single_opening(layout, f, pad, side))
                    .fold(0.0, f64::max);
                if share <= most {
                    continue;
                }
                let name = if pad.number.is_empty() {
                    "an unnumbered pad".to_owned()
                } else {
                    format!("pad {}", pad.number)
                };
                found.insert(format!("{:.0} % of {name} ({size:.1} mm²)", share * 100.0));
                first.get_or_insert(*id);
            }
            let Some(first) = first else {
                continue;
            };
            let group = groups.entry((f.lib_id.clone(), found)).or_default();
            match f.part {
                Some(p) => group.parts.push(p),
                None => group.loose.push(first),
            }
        }
        let mut out: Vec<Finding> = groups
            .into_iter()
            .map(|((lib_id, found), g)| {
                let found: Vec<String> = found.into_iter().collect();
                let covered = and_list(&found);
                let placed = if g.parts.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", designators(cx, g.parts.iter().copied()))
                };
                let mut finding = cx.finding(&META).parts(g.parts);
                if !g.loose.is_empty() {
                    // Board-only footprints often share a designator: the library name tells their findings apart
                    finding = finding.key(format!("{lib_id} {covered}"));
                }
                for pad in g.loose {
                    finding = finding.subject(Subject::Pad(cx.board_id, pad));
                }
                finding
                    .message(format!(
                        "{lib_id}{placed}: one paste opening covers {covered}"
                    ))
                    .fact(
                        "paste",
                        covered,
                        Provenance::Board {
                            file: layout.file.clone(),
                        },
                    )
                    .fact(
                        "coverage",
                        format!("at most {:.0} %", most * 100.0),
                        cx.param_source(&META, "coverage"),
                    )
                    .fix(
                        "split the opening into window panes over 50 to 70 % of the pad, or as the part's \
                         datasheet says",
                    )
                    .build()
            })
            .collect();
        out.extend(Stencil::of(cx).finding(cx, layout));
        out
    }
}

inventory::submit!(Registered(&Lay10));

#[cfg(test)]
mod tests {
    use super::area;

    // U1, U5: QFN with full paste on the exposed pad. U2: four panes (right). U3: the pad's paste ratio takes it to
    // half (right). U4: one paste-only opening over most of the pad. H1: a screw pad with full paste; H9: another,
    // on the board only. D1: a diode with two equal large pads (right). J1: a connector's mounting tabs `MP`
    // (right); J2: numbered tabs `MP1`, `MP2` and `SH1` (right). J3, SW1: long equal contacts (right); J4: one large
    // contact plate on its own.
    #[test]
    fn full_paste_openings() {
        let found = crate::testing::fingerprints(&super::Lay10, "lay-10_large_pad_paste");
        assert_eq!(
            found,
            [
                "LAY-10:pad H9.1",
                "LAY-10:part H1",
                "LAY-10:part J4",
                "LAY-10:part U1|part U5",
                "LAY-10:part U4"
            ],
            "{found:?}"
        );
    }

    // U1: round openings of 0.15 mm. U2: openings of 2 by 0.12 mm, too narrow alone. Right: U3 (0.25 mm, which only the
    // classic rule calls too small), U4 (small openings that touch and print as one), U5 (a custom shape), U6 (U1's
    // footprint, not fitted).
    #[test]
    fn small_openings() {
        const SCHEMATIC: &str = "lay-10_small_openings";
        let found = |settings: &[(&str, &str)]| {
            let mut opts = crate::RunOptions::default();
            for (key, value) in settings {
                opts.config.set_text(key, value).unwrap();
            }
            crate::testing::report_with(&super::Lay10, SCHEMATIC, &opts).findings
        };
        let names = |settings: &[(&str, &str)]| {
            let of = |f: &crate::Finding| f.fingerprint_names().to_owned();
            found(settings).iter().map(of).collect::<Vec<_>>()
        };
        assert_eq!(names(&[]), ["LAY-10:part U1|part U2"]);
        // The worst first
        let message = found(&[]).remove(0).message;
        let at = |name| message.find(name).unwrap();
        assert!(at("(U1)") < at("(U2)"), "{message}");
        // A thinner stencil prints both, a thicker one not even the openings of 0.25 mm, nor does the classic rule
        assert!(names(&[("LAY-10.stencil", "0.07")]).is_empty());
        for setting in [("LAY-10.stencil", "0.15"), ("LAY-10.area_ratio", "0.66")] {
            assert_eq!(names(&[setting]), ["LAY-10:part U1|part U2|part U3"]);
        }
    }

    #[test]
    fn areas() {
        assert!((area("rect", 2.0, 3.0) - 6.0).abs() < 1e-9);
        assert!((area("circle", 2.0, 2.0) - std::f64::consts::PI).abs() < 1e-9);
        assert!((area("oval", 2.0, 3.0) - (2.0 + std::f64::consts::PI)).abs() < 1e-9);
        assert!(area("rect", -1.0, 3.0).abs() < 1e-9);
    }
}
