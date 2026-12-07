//! Position links (NET-13): the pogo needles of a fixture's breakout matched to the pads of the board they press on.
//!
//! `[links.NAME]` in the host's project file places one board (the board under test) on another (the breakout)
//! by position: where the board's origin lands on the breakout, its rotation and which side faces the needles.
//! [`table`] reads both boards' layouts and matches each needle pad to the board pad under it, within the
//! tolerance. [`apply`] adds a [`BoardLink`] for each needle that lands on a pad with a net, so the flattened
//! system joins the needle's net and the pad's net like any connector pin pair. The checks `TEST-8` to `TEST-11`
//! report the needles that miss, land near an edge, share a pad or land on a pad without a net; the report shows
//! the whole table ([`NeedleTable`]).

#[cfg(test)]
mod tests;

use crate::ctx::Config;
use erc_model::footprint::rotate;
use erc_model::layout::{Layout, Pad, PadId, Pt, Side};
use erc_model::{Board, BoardId, BoardLink, Design, LinkMap, PartId, Provenance};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// The needle tolerance when a link sets none: how far a needle may land from where the breakout places it
pub const TOLERANCE_MM_DEFAULT: f64 = 0.3;

/// The designators of the breakout's needle footprints when a link names none
pub const NEEDLES_DEFAULT: &str = "TP*";

/// The most needles one link matches; a breakout with more is not linked
pub const NEEDLES_MAX: usize = 10_000;

/// Where both boards' coordinates are measured from
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// The board file's own origin (the page corner)
    #[default]
    Page,
    /// Each board file's auxiliary axis origin, the one drill and placement files use
    Aux,
}

/// `[links.NAME]`: a board placed on a breakout's needles by position
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PositionDef {
    /// The board that carries the needles: a linked board's instance name or the host's name
    pub breakout: String,
    /// The board the needles press on: a linked board's instance or `[internals]` name, or the host's name
    pub board: String,
    /// Where the board's origin lands in the breakout's coordinates, millimetres
    pub at_mm: (f64, f64),
    /// Degrees, counter-clockwise as KiCad shows it
    pub rotation_deg: f64,
    /// The side of the board that faces the needles
    pub side: Side,
    pub tolerance_mm: f64,
    pub origin: Origin,
    /// Designator patterns of the needle footprints on the breakout (`*` any run of characters, `?` one)
    pub needles: Vec<String>,
}

/// Where one needle landed
#[derive(Clone, Debug, PartialEq)]
pub struct Needle {
    /// The needle's pad on the breakout
    pub needle: PadId,
    /// The needle's part on the breakout, when its footprint belongs to a schematic part
    pub part: Option<PartId>,
    /// The needle's position in the board's own coordinates
    pub at: Pt,
    /// The board pad the needle lands on, or the nearest one within the tolerance
    pub pad: Option<PadId>,
    /// How far inside the pad's edge the needle lands, nanometres; negative outside it
    pub margin_nm: i64,
    /// Another board pad within the tolerance of the needle
    pub near: Option<PadId>,
}

impl Needle {
    /// The board pad the needle contacts: one it lands on, not one it only comes near
    pub fn contact(&self) -> Option<PadId> {
        self.pad.filter(|_| self.margin_nm >= 0)
    }
}

/// The needles of one position link as matched
#[derive(Clone, Debug)]
pub struct Matched {
    pub name: String,
    pub breakout: BoardId,
    pub board: BoardId,
    pub tolerance_nm: i64,
    pub needles: Vec<Needle>,
}

impl Matched {
    /// The needles that contact `pad`
    pub fn on_pad(&self, pad: PadId) -> impl Iterator<Item = &Needle> {
        self.needles
            .iter()
            .filter(move |n| n.contact() == Some(pad))
    }
}

/// What became of a needle, for the table
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NeedleState {
    /// On its pad, the tolerance inside the edge
    Ok,
    /// On its pad, within the tolerance of its edge or of another pad (TEST-9)
    Edge,
    /// On no pad (TEST-8)
    Miss,
    /// On a pad another needle is on too (TEST-10)
    Shared,
    /// On a pad without a net (TEST-11)
    NoNet,
}

/// One row of [`NeedleTable`]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NeedleRow {
    /// The needle's pad on the breakout (`TP3.1`)
    pub needle: String,
    /// The breakout net the needle is on
    pub needle_net: Option<String>,
    /// The board pad it lands on (`J701.3`), or the nearest one for a needle that misses
    pub pad: Option<String>,
    pub pad_net: Option<String>,
    /// How far inside the pad's edge it lands, millimetres; negative outside it
    pub margin_mm: Option<f64>,
    pub state: NeedleState,
}

/// The needles of one position link, for the report
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NeedleTable {
    /// The link's name in the project file (`head`)
    pub link: String,
    pub breakout: String,
    pub board: String,
    pub rows: Vec<NeedleRow>,
}

/// The design with the boards the position links name placed and a link for each needle on a pad with a net;
/// notes on links that could not be made. The design is copied only when there is a position link.
pub fn apply<'d>(design: &'d Design, config: &Config) -> (Cow<'d, Design>, Vec<String>) {
    let mut notes = Vec::new();
    if config.positions.is_empty() || design.boards.is_empty() {
        return (Cow::Borrowed(design), notes);
    }
    let mut out = design.clone();
    for (name, def) in &config.positions {
        let origin = format!("links.{name}");
        let (Some(breakout), Some(board)) = (
            place(&mut out, config, &def.breakout, &origin, &mut notes),
            place(&mut out, config, &def.board, &origin, &mut notes),
        ) else {
            continue;
        };
        let m = match matched(&out, name, def, breakout, board) {
            Ok(m) => m,
            Err(e) => {
                notes.push(format!("{origin}: {e}, not linked"));
                continue;
            }
        };
        let links = links(&out, &m, config, &origin, &mut notes);
        out.links.extend(links);
    }
    (Cow::Owned(out), notes)
}

/// The board a position link names: one of the design, else a new instance of the `[internals]` entry
fn place(
    design: &mut Design,
    config: &Config,
    name: &str,
    origin: &str,
    notes: &mut Vec<String>,
) -> Option<BoardId> {
    if let Some(i) = design.boards.iter().position(|b| b.name == name) {
        return Some(BoardId::from_index(i));
    }
    let Some(def) = config.linked.get(name) else {
        notes.push(format!(
            "{origin}: no board {name}: name the host, a linked board's instance or an [internals] entry with project or schematic, not linked"
        ));
        return None;
    };
    let Some(board) = &def.board else {
        notes.push(format!(
            "{origin}: the board of {name} was not read, not linked"
        ));
        return None;
    };
    let mut b = Board::clone(board);
    name.clone_into(&mut b.name);
    design.boards.push(b);
    Some(BoardId::from_index(design.boards.len() - 1))
}

/// A link for each needle that contacts a pad with a net: the needle's part to the pad's part, pad number to pad
/// number
fn links(
    design: &Design,
    m: &Matched,
    config: &Config,
    origin: &str,
    notes: &mut Vec<String>,
) -> Vec<BoardLink> {
    let (bo, bd) = (design.board(m.breakout), design.board(m.board));
    let (lo, ld) = (layout(bo), layout(bd));
    let mut out = Vec::new();
    for n in &m.needles {
        let Some(pad) = n.contact() else { continue };
        let needle = lo.pad(n.needle);
        let Some(needle_part) = n.part else {
            notes.push(format!(
                "{origin}: needle {} belongs to no schematic part, not linked",
                pad_name(lo, n.needle)
            ));
            continue;
        };
        let target = ld.pad(pad);
        let (Some(part), Some(_)) = (ld.footprint(target.footprint).part, target.net) else {
            continue;
        };
        out.push(BoardLink {
            a: (m.breakout, needle_part),
            b: (m.board, part),
            map: LinkMap::Table(vec![(needle.number.clone(), target.number.clone())]),
            source: Provenance::ProjectFile {
                file: config.file.clone().unwrap_or_default(),
                key: origin.to_owned(),
            },
        });
    }
    out
}

/// The position links whose breakout is `breakout`, matched; a link that cannot be matched is left out (its note
/// comes from [`apply`])
pub fn on_breakout(design: &Design, config: &Config, breakout: BoardId) -> Vec<Matched> {
    let by_name = |n: &str| {
        design
            .boards
            .iter()
            .position(|b| b.name == n)
            .map(BoardId::from_index)
    };
    config
        .positions
        .iter()
        .filter(|(_, d)| by_name(&d.breakout) == Some(breakout))
        .filter_map(|(name, d)| matched(design, name, d, breakout, by_name(&d.board)?).ok())
        .collect()
}

/// The needle tables of every position link of the design (after [`apply`])
pub fn tables(design: &Design, config: &Config) -> Vec<NeedleTable> {
    (0..design.boards.len())
        .flat_map(|i| on_breakout(design, config, BoardId::from_index(i)))
        .map(|m| table(design, &m))
        .collect()
}

/// The board's layout; [`matched`] only returns links between boards that have one
fn layout(b: &Board) -> &Layout {
    b.layout
        .as_ref()
        .expect("a matched link's boards have layouts")
}

/// `TP3.1`, or `H1` for a pad without a number
pub fn pad_name(l: &Layout, id: PadId) -> String {
    let p = l.pad(id);
    let reference = &l.footprint(p.footprint).reference;
    if p.number.is_empty() {
        reference.clone()
    } else {
        format!("{reference}.{}", p.number)
    }
}

/// The net a pad is on, by the schematic's name or else the board's
fn pad_net(b: &Board, id: PadId) -> Option<String> {
    let p = layout(b).pad(id);
    p.net
        .map(|n| b.net(n).name.clone())
        .or_else(|| p.net_name.clone().filter(|n| !n.is_empty()))
}

/// The table of one matched link
pub fn table(design: &Design, m: &Matched) -> NeedleTable {
    let (bo, bd) = (design.board(m.breakout), design.board(m.board));
    let (lo, ld) = (layout(bo), layout(bd));
    let rows = m
        .needles
        .iter()
        .map(|n| NeedleRow {
            needle: pad_name(lo, n.needle),
            needle_net: pad_net(bo, n.needle),
            pad: n.pad.map(|p| pad_name(ld, p)),
            pad_net: n.pad.and_then(|p| pad_net(bd, p)),
            margin_mm: n.pad.map(|_| n.margin_nm as f64 / 1e6),
            state: state(m, ld, n),
        })
        .collect();
    NeedleTable {
        link: m.name.clone(),
        breakout: bo.name.clone(),
        board: bd.name.clone(),
        rows,
    }
}

/// What became of `n`: a miss first, then a pad without a net, a shared pad, an edge
pub fn state(m: &Matched, board: &Layout, n: &Needle) -> NeedleState {
    let Some(pad) = n.contact() else {
        return NeedleState::Miss;
    };
    if board.pad(pad).net.is_none() {
        NeedleState::NoNet
    } else if m.on_pad(pad).count() > 1 {
        NeedleState::Shared
    } else if n.margin_nm < m.tolerance_nm || n.near.is_some() {
        NeedleState::Edge
    } else {
        NeedleState::Ok
    }
}

/// The needles of `def` matched to the pads of `board`
fn matched(
    design: &Design,
    name: &str,
    def: &PositionDef,
    breakout: BoardId,
    board: BoardId,
) -> Result<Matched, String> {
    let (bo, bd) = (design.board(breakout), design.board(board));
    let lo = bo
        .layout
        .as_ref()
        .ok_or_else(|| format!("{} has no board file", bo.name))?;
    let ld = bd
        .layout
        .as_ref()
        .ok_or_else(|| format!("{} has no board file", bd.name))?;
    let place = Placement::new(def, lo, ld)?;
    let tolerance_nm = erc_model::layout::mm_to_nm(def.tolerance_mm);
    let facing: Vec<PadId> = (0..ld.pads.len())
        .map(PadId::from_index)
        .filter(|p| faces(ld.pad(*p), def.side))
        .collect();
    let mut needles = Vec::new();
    for f in lo
        .footprints
        .iter()
        .filter(|f| def.needles.iter().any(|p| glob(p, &f.reference)))
    {
        let mirror = f.side == def.side;
        for id in &f.pads {
            let pad = lo.pad(*id);
            if pad.kind == "np_thru_hole" {
                continue;
            }
            if needles.len() == NEEDLES_MAX {
                return Err(format!("more than {NEEDLES_MAX} needles"));
            }
            let at = place.to_board(pad.at, mirror);
            needles.push(land(*id, f.part, at, ld, &facing, tolerance_nm));
        }
    }
    Ok(Matched {
        name: name.to_owned(),
        breakout,
        board,
        tolerance_nm,
        needles,
    })
}

/// Where a needle at `at` lands among the `facing` pads
fn land(
    needle: PadId,
    part: Option<PartId>,
    at: Pt,
    board: &Layout,
    facing: &[PadId],
    tolerance_nm: i64,
) -> Needle {
    let mut near: Vec<(i64, PadId)> = facing
        .iter()
        .map(|p| (margin_nm(board.pad(*p), at), *p))
        .filter(|(m, _)| *m > -tolerance_nm)
        .collect();
    // The pad it lands deepest in first; a tie by pad order
    near.sort_by_key(|(m, p)| (-m, *p));
    let (pad, margin_nm) = near.first().map_or((None, 0), |(m, p)| (Some(*p), *m));
    Needle {
        needle,
        part,
        at,
        pad,
        margin_nm,
        near: near.get(1).map(|(_, p)| *p),
    }
}

/// Whether a pad has copper on the side that faces the needles (a hole without copper counts: a needle in it
/// touches no net)
fn faces(pad: &Pad, side: Side) -> bool {
    let own = match side {
        Side::Front => "F.Cu",
        Side::Back => "B.Cu",
    };
    pad.kind == "np_thru_hole"
        || pad
            .layers
            .iter()
            .any(|l| l == own || l == "*.Cu" || l == "F&B.Cu")
}

/// How the breakout's coordinates map to the board's
struct Placement {
    /// The board's origin in its own file
    board_origin: Pt,
    /// Where the board's origin lands in the breakout's file
    at: Pt,
    rotation_deg: f64,
}

impl Placement {
    fn new(def: &PositionDef, breakout: &Layout, board: &Layout) -> Result<Placement, String> {
        let origin = |l: &Layout, which: &str| match def.origin {
            Origin::Page => Ok(Pt::default()),
            Origin::Aux => aux_origin(l).ok_or_else(|| format!("the {which} sets no aux origin")),
        };
        let (bo, ob) = (origin(breakout, "breakout")?, origin(board, "board")?);
        let at = Pt::from_mm(def.at_mm.0, def.at_mm.1);
        Ok(Placement {
            board_origin: ob,
            at: Pt::new(bo.x + at.x, bo.y + at.y),
            rotation_deg: def.rotation_deg,
        })
    }

    /// A breakout point in the board's coordinates: moved to the board's origin, turned back, mirrored left to
    /// right when the board shows the needles the side its own drawing hides
    fn to_board(&self, p: Pt, mirror: bool) -> Pt {
        let q = rotate(
            Pt::new(p.x - self.at.x, p.y - self.at.y),
            -self.rotation_deg,
        );
        let x = if mirror { -q.x } else { q.x };
        Pt::new(x + self.board_origin.x, q.y + self.board_origin.y)
    }
}

/// The board file's auxiliary axis origin (`(aux_axis_origin X Y)` in its setup)
fn aux_origin(l: &Layout) -> Option<Pt> {
    let (_, v) = l.setup.iter().find(|(k, _)| k == "aux_axis_origin")?;
    let mut it = v.split_whitespace().map(str::parse::<f64>);
    match (it.next(), it.next()) {
        (Some(Ok(x)), Some(Ok(y))) => Some(Pt::from_mm(x, y)),
        _ => None,
    }
}

/// How far inside `pad`'s edge `p` lies, nanometres; negative outside. A rounded or chamfered corner counts as
/// square, a custom pad as its anchor.
pub fn margin_nm(pad: &Pad, p: Pt) -> i64 {
    let l = rotate(Pt::new(p.x - pad.at.x, p.y - pad.at.y), -pad.rotation);
    let (x, y) = ((l.x as f64).abs(), (l.y as f64).abs());
    let (hx, hy) = (pad.size.x as f64 / 2.0, pad.size.y as f64 / 2.0);
    let m = match pad.shape.as_str() {
        "circle" => hx - x.hypot(y),
        "oval" if hx >= hy => hy - (x - (hx - hy)).max(0.0).hypot(y),
        "oval" => hx - x.hypot((y - (hy - hx)).max(0.0)),
        _ => {
            let (dx, dy) = (x - hx, y - hy);
            let outside = dx.max(0.0).hypot(dy.max(0.0));
            -(outside + dx.max(dy).min(0.0))
        }
    };
    m.round() as i64
}

/// Whether `text` matches `pattern`: `*` any run of characters, `?` one
pub fn glob(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut i, mut j) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while j < t.len() {
        if i < p.len() && (p[i] == '?' || p[i] == t[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some((i, j));
            i += 1;
        } else if let Some((si, sj)) = star {
            i = si + 1;
            j = sj + 1;
            star = Some((si, sj + 1));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}
