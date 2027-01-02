//! Copper that a job draws by what is not there: layers of negative polarity, and features that clear what was drawn
//! before them

use super::{Left, Reader, Sheet, piece_bounds, polygon};
use crate::odb::features::{self, Drawn};
use crate::odb::geometry;
use crate::odb::paint::{Stroke, painted};
use crate::odb::symbols::Piece;
use erc_model::layout::Pt;
use std::collections::BTreeSet;

/// The corners of the box around some pieces
fn around(pieces: &[Piece]) -> Option<(Pt, Pt)> {
    let boxes = pieces.iter().filter_map(piece_bounds);
    boxes.reduce(|(a, b), (c, d)| (super::min(a, c), super::max(b, d)))
}

fn meet((a, b): (Pt, Pt), (c, d): (Pt, Pt)) -> bool {
    a.x <= d.x && c.x <= b.x && a.y <= d.y && c.y <= b.y
}

impl Reader<'_, '_> {
    /// Takes the clearing features of a positive layer away from the areas drawn before them. `areas` names the
    /// feature of each of the last zones of the board, those of this layer.
    pub(super) fn take_away(
        &mut self,
        row: usize,
        sheet: &Sheet,
        areas: &[usize],
        left: &mut Left,
    ) {
        let mut cleared: Vec<(usize, Vec<Piece>, (Pt, Pt))> = Vec::new();
        for (i, feature) in sheet.features.features.iter().enumerate() {
            if !feature.is_negative {
                continue;
            }
            match self.pieces(feature, sheet) {
                Some(pieces) => {
                    if let Some(around) = around(&pieces) {
                        cleared.push((i, pieces, around));
                    }
                }
                None => left.unclear += 1,
            }
        }
        if cleared.is_empty() {
            return;
        }
        let layer = self.matrix.rows[row].layer.clone();
        let own = self.layout.zones.len().saturating_sub(areas.len());
        let zones = self.layout.zones.split_off(own);
        for (zone, feature) in zones.into_iter().zip(areas) {
            let Some(rest) = self.matches.checked_sub(cleared.len()) else {
                left.broken += 1;
                continue;
            };
            self.matches = rest;
            let plane = vec![polygon(zone.outline.clone())];
            let Some(of_plane) = around(&plane) else {
                continue;
            };
            let later = cleared
                .iter()
                .filter(|(i, _, of_piece)| i > feature && meet(of_plane, *of_piece));
            let mut strokes = vec![Stroke {
                pieces: plane,
                is_taken: false,
            }];
            strokes.extend(later.map(|(_, pieces, _)| Stroke {
                pieces: pieces.clone(),
                is_taken: true,
            }));
            if strokes.len() == 1 {
                self.layout.zones.push(zone);
                continue;
            }
            let Ok(islands) = painted(&strokes, &mut self.limits.joining) else {
                left.broken += 1;
                continue;
            };
            let is_teardrop = zone.name.is_some();
            for island in islands {
                self.area(&layer, island, zone.net_name.clone(), is_teardrop);
            }
        }
        // A pad or a track is a shape as a whole in the model, and cannot be cut
        for (i, feature) in sheet.features.features.iter().enumerate() {
            let is_area = areas.binary_search(&i).is_ok();
            let behind = cleared.partition_point(|(k, _, _)| *k < i);
            if feature.is_negative || is_area || behind == cleared.len() {
                continue;
            }
            let Some(rest) = self.matches.checked_sub(cleared.len() - behind) else {
                left.cut += 1;
                return;
            };
            self.matches = rest;
            let own = self.pieces(feature, sheet).and_then(|p| around(&p));
            let is_cut = |own| cleared[behind..].iter().any(|(_, _, c)| meet(own, *c));
            left.cut += usize::from(own.is_some_and(is_cut));
        }
    }

    /// The copper of a layer whose features are where there is none: the board inside its edge, less the features. An
    /// error says why it is not known.
    pub(super) fn negative_layer(&mut self, row: usize, sheet: &Sheet) -> Result<(), String> {
        let edge = features::islands(&self.profile, &mut self.limits.joining);
        let edge = edge.map_err(|e| e.to_string())?;
        if edge.is_empty() {
            return Err("the step has no outline to take its features from".into());
        }
        let mut strokes = vec![Stroke {
            pieces: edge.into_iter().map(polygon).collect(),
            is_taken: false,
        }];
        if sheet.features.unread > 0 {
            return Err("not all of its features are read".into());
        }
        for feature in &sheet.features.features {
            let pieces = self.pieces(feature, sheet);
            let pieces = pieces.ok_or(match feature.drawn {
                Drawn::Text(_) => "a text is cut out of it",
                _ => "a feature has a symbol that is not known",
            })?;
            strokes.push(Stroke {
                pieces,
                is_taken: !feature.is_negative,
            });
        }
        let islands = painted(&strokes, &mut self.limits.joining).map_err(|e| e.to_string())?;
        let layer = self.matrix.rows[row].layer.clone();
        // The layer does not say its net. What is joined to it has copper around its middle, and what passes through
        // it has none.
        let plated = self
            .toes
            .iter()
            .filter(|t| t.bore.is_some_and(|b| b.is_plated));
        let pins = plated.map(|t| (t.at, t.net.as_deref()));
        let vias = self.layout.vias.iter().filter(|v| v.on(layer.role));
        let joined: Vec<(Pt, &str)> = pins
            .chain(vias.map(|v| (v.at, v.net_name.as_deref())))
            .filter_map(|(at, net)| Some((at, net?)))
            .collect();
        let points: Vec<Pt> = joined.iter().map(|(at, _)| *at).collect();
        let mut areas = Vec::new();
        for island in islands {
            let inside = geometry::all_inside(&points, &island, &mut self.limits.joining);
            let inside = inside.map_err(|e| e.to_string())?;
            let nets: BTreeSet<&str> = joined
                .iter()
                .zip(inside)
                .filter_map(|((_, net), is_inside)| is_inside.then_some(*net))
                .collect();
            if nets.len() > 1 {
                let nets: Vec<&str> = nets.into_iter().collect();
                let nets = nets.join(", ");
                return Err(format!(
                    "one piece of its copper joins several nets ({nets})"
                ));
            }
            areas.push((island, nets.first().map(|n| (*n).to_owned())));
        }
        for (island, net) in areas {
            self.area(&layer, island, net, false);
        }
        Ok(())
    }
}
