//! The board of a job: the files of its step read in turn and put together to a layout of the model.
//!
//! What the job states is kept strictly apart from what it leaves open. A layer with a feature that cannot be read is
//! not stated whole, so no check takes its silence for "none there".

mod negative;
mod texts;

use super::components::{self, Component, Toeprint};
use super::eda::{self, Eda, Mounting, Part, Subnet};
use super::features::{self, Drawn, Feature, Features, Hole, Limits, Marks, Usage};
use super::geometry::{Arc, Ring};
use super::job::{Job, JobError};
use super::matrix::{Kind, Matrix};
use super::pads::{Bore, Look, Places, Toe};
use super::stackup::{self, Writer};
use super::step;
use super::symbols::{Piece, Symbol, Symbols, Turn, lines};
use super::text::{Structured, Units, number};
use crate::notes::Notes;
use erc_model::footprint::deg360;
use erc_model::layer::kicad;
use erc_model::layout::{
    BoardData, BoardText, Footprint, FootprintAttrs, Geom, Layer, LayerDef, LayerKind, LayerRole,
    LayerSet, Layout, PadId, Pt, Shape, Side, StackupLayer, StackupRole, Track, Via, ViaCover,
    Zone, ZoneFill,
};
use erc_model::{Design, Fact, Field, Files, ImportError, Imported, NoteKind, Provenance};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The most comparisons of corners of openings with pads and vias
const MATCHES_MAX: usize = 2_000_000_000;
/// How far the pin of a pad may be from an opening of the stencil on it, nm
const PAD_REACH_MAX: i64 = 10_000_000;
/// How many comparisons it counts as to look at all shapes of a pad
const PAD_COST: usize = 64;

/// The name KiCad gives the zones of its teardrops, by which the checks tell them from pours
const TEARDROP: &str = "$teardrop";

/// The features of a layer with the symbols they are drawn with
struct Sheet {
    features: Features,
    symbols: BTreeMap<u32, Rc<Symbol>>,
}

impl Sheet {
    fn symbol(&self, number: u32) -> Rc<Symbol> {
        let known = self.symbols.get(&number).cloned();
        known.unwrap_or_else(|| Rc::new(Symbol::Unknown))
    }

    fn width(&self, number: u32) -> Option<i64> {
        self.symbol(number).line_width()
    }
}

/// A pad on copper that belongs to no pin: that of a via, or copper of any use
struct Spot {
    look: Look,
    net: Option<String>,
    /// Whether the job puts it on a net, or says nothing on nets
    is_wired: bool,
    marks: Marks,
    is_used: bool,
}

/// What `eda/data` says of a feature on copper
struct Wired {
    link: Option<Subnet>,
    pin: Option<usize>,
    net: Option<String>,
    /// On a net or on purpose on none, or the job does not say of any feature
    is_on_net: bool,
}

/// A hole that belongs to no pin
struct LooseBore {
    at: Pt,
    bore: Bore,
    /// What the job says it is; `None` where it does not
    hole: Option<Hole>,
    net: Option<String>,
    /// The outer rows of the copper it goes through
    span: [usize; 2],
    marks: Marks,
}

/// What was read of the job so far
struct Reader<'j, 'f> {
    job: &'j Job<'f>,
    file: &'j str,
    /// The name of the board
    name: String,
    matrix: Matrix,
    step: String,
    writer: Writer,
    eda: Eda,
    notes: Notes,
    limits: Limits,
    symbols: Symbols<'j, 'f>,
    toes: Vec<Toe>,
    /// The pins by where they are
    places: Places,
    /// By side and component, the number of its first pin among [`Reader::toes`] and how many it has
    pins: [Vec<(usize, usize)>; 2],
    spots: Vec<Spot>,
    bores: Vec<LooseBore>,
    /// The edge of the board and its cutouts
    profile: Vec<Ring>,
    /// The number of a footprint by its designator in capitals
    named: BTreeMap<String, usize>,
    /// The silkscreen has texts as characters
    has_silk_texts: bool,
    /// Each layer of the silkscreen: its side, and whether all of it is read
    silk: Vec<(Option<Side>, bool)>,
    layout: Layout,
    matches: usize,
}

/// Reads the job whose directory is `root` among `files`. `file` names it in the board and the notes.
pub(super) fn read(files: &dyn Files, root: &str, file: &str) -> Result<Imported, ImportError> {
    let job = Job::new(files, root);
    let invalid = |message: String| ImportError::Invalid {
        file: file.to_owned(),
        message,
    };
    let text = |path: &[&str]| {
        let read = job.text(path);
        read.map_err(|e| invalid(format!("{}: {e}", path.join("/"))))
    };
    let matrix = text(&["matrix", "matrix"])?;
    let matrix = matrix.ok_or_else(|| invalid("no matrix/matrix, so no ODB++ job".into()))?;
    let matrix = Matrix::parse(&matrix).map_err(|e| invalid(e.to_string()))?;
    let info = Structured::parse(&text(&["misc", "info"])?.unwrap_or_default()).fields;
    let version = info.get("ODB_VERSION_MAJOR").and_then(number);
    let source = info.get("ODB_SOURCE").unwrap_or_default();
    let writer = Writer {
        // The unit of a job that states none is the inch
        units: info.units().unwrap_or(Units::Inch),
        is_kicad: source.to_lowercase().contains("kicad"),
        is_version_7: version.is_some_and(|v| v < 8.0),
    };
    let mut notes = Notes::default();
    let step = step::board(&job, &matrix, file, &mut notes).map_err(|e| invalid(e.to_string()))?;
    let step = step.ok_or_else(|| invalid("the matrix lists no step".into()))?;
    let layout = Layout {
        file: file.to_owned(),
        ..Layout::default()
    };
    let mut reader = Reader {
        job: &job,
        file,
        name: board_name(file, info.get("JOB_NAME")),
        matrix,
        step,
        writer,
        eda: Eda::default(),
        notes,
        limits: Limits::new(),
        symbols: Symbols::new(&job, writer.units),
        toes: Vec::new(),
        places: Places::of(std::iter::empty()),
        pins: [Vec::new(), Vec::new()],
        spots: Vec::new(),
        bores: Vec::new(),
        profile: Vec::new(),
        named: BTreeMap::new(),
        has_silk_texts: false,
        silk: Vec::new(),
        layout,
        matches: MATCHES_MAX,
    };
    reader.layers();
    reader.nets()?;
    reader.parts()?;
    reader.name_parts();
    reader.drills()?;
    reader.outline()?;
    reader.copper()?;
    reader.openings()?;
    reader.drawings()?;
    reader.stackup()?;
    Ok(reader.finish())
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Front => 0,
        Side::Back => 1,
    }
}

impl Reader<'_, '_> {
    fn invalid(&self, path: &[&str], message: impl std::fmt::Display) -> ImportError {
        ImportError::Invalid {
            file: self.file.to_owned(),
            message: format!("{}: {message}", path.join("/")),
        }
    }

    fn text(&self, path: &[&str]) -> Result<Option<String>, ImportError> {
        let read = self.job.text(path);
        read.map_err(|e: JobError| self.invalid(path, e))
    }

    /// A note on a layer
    fn note(&mut self, row: usize, kind: NoteKind, message: impl Into<String>) {
        let at = format!("layer {}", self.matrix.rows[row].layer.name);
        self.notes.add(self.file, &at, kind, message);
    }

    fn state(&mut self, data: BoardData) {
        self.layout.states.insert(data);
    }

    /// The layers of the matrix that the model has
    fn layers(&mut self) {
        for row in &self.matrix.rows {
            if matches!(
                row.kind,
                Kind::Component | Kind::Dielectric | Kind::Drill | Kind::Rout
            ) {
                continue;
            }
            self.layout.layers.push(LayerDef {
                ordinal: self.layout.layers.len() as i32,
                layer: row.layer.clone(),
                kind: row.kind.word().into(),
                user_name: None,
            });
        }
    }

    /// The features of a layer; `None` where the step has no such file
    fn sheet(&mut self, row: usize) -> Result<Option<Sheet>, ImportError> {
        let step = self.step.clone();
        let name = self.matrix.rows[row].name.clone();
        let path = ["steps", &step, "layers", &name, "features"];
        let Some(text) = self.text(&path)? else {
            return Ok(None);
        };
        let features = features::read(&text, self.writer.units, &mut self.limits);
        if features.is_cut {
            return Err(self.invalid(&path, Limits::told()));
        }
        if let Some(line) = features.first_unread {
            let count = features.unread;
            let message = format!("{count} features not read, the first on line {line}");
            self.note(row, NoteKind::Invalid, message);
        }
        let mut symbols = BTreeMap::new();
        for (number, name, units) in features.symbols() {
            symbols.insert(number, self.symbols.get(name, units, &mut self.limits));
        }
        Ok(Some(Sheet { features, symbols }))
    }

    /// The nets, from `eda/data`
    fn nets(&mut self) -> Result<(), ImportError> {
        let step = self.step.clone();
        let path = ["steps", &step, "eda", "data"];
        let Some(text) = self.text(&path)? else {
            self.notes.missing(
                self.file,
                &path.join("/"),
                "the step has no nets and no packages",
            );
            return Ok(());
        };
        self.eda = eda::read(&text);
        if self.eda.is_cut {
            return Err(self.invalid(&path, "too many records"));
        }
        if let Some(line) = self.eda.first_unread {
            let message = format!(
                "{} records not read, the first on line {line}",
                self.eda.unread
            );
            self.notes.invalid(self.file, &path.join("/"), message);
        } else if !self.eda.nets.is_empty() {
            self.state(BoardData::Nets);
        }
        let named = self.eda.nets.iter().filter(|n| !n.is_empty()).cloned();
        self.layout.net_names = named.collect();
        self.layout.net_names.sort();
        self.layout.net_names.dedup();
        Ok(())
    }

    /// The components and their pins
    fn parts(&mut self) -> Result<(), ImportError> {
        let rows: Vec<usize> = (0..self.matrix.rows.len())
            .filter(|i| self.matrix.rows[*i].kind == Kind::Component)
            .collect();
        let mut is_whole = true;
        let mut has_any = false;
        for row in rows {
            let step = self.step.clone();
            let name = self.matrix.rows[row].name.clone();
            let path = ["steps", &step, "layers", &name, "components"];
            // A side without parts may be left out
            let Some(text) = self.text(&path)? else {
                continue;
            };
            has_any = true;
            let side = self.matrix.component_side(row);
            let read = components::read(&text, self.writer.units);
            if read.is_cut {
                return Err(self.invalid(&path, "too many components or pins"));
            }
            if let Some(line) = read.first_unread {
                is_whole = false;
                let message = format!("{} records not read, the first on line {line}", read.unread);
                self.note(row, NoteKind::Invalid, message);
            }
            if read.has_bom {
                self.note(row, NoteKind::Ignored, "its parts list is not read");
            }
            for component in read.all {
                let first = self.toes.len();
                let count = match component {
                    Some(component) => self.part(component, side),
                    None => 0,
                };
                self.pins[side_index(side)].push((first, count));
            }
        }
        self.places = Places::of(self.toes.iter().map(|t| t.at));
        if has_any && is_whole {
            self.state(BoardData::Positions);
            self.state(BoardData::Pads);
        } else if !has_any {
            self.notes.missing(
                self.file,
                &format!("step {}", self.step.to_lowercase()),
                "no component layer, so no parts",
            );
        }
        Ok(())
    }

    /// Adds a component, and gives the count of its pins
    fn part(&mut self, component: Component, side: Side) -> usize {
        let Component {
            package,
            at,
            clockwise,
            reference,
            part,
            is_left_out,
            mounting,
            properties,
            pins,
        } = component;
        // KiCad states the angle of its footprint. By the format the package is turned and then mirrored left to
        // right, which is the model's mirror top to bottom and a half turn.
        let rotation = match side {
            Side::Back if !self.writer.is_kicad => clockwise + 180.0,
            _ => -clockwise,
        };
        let package = package.and_then(|p| self.eda.packages.get(p));
        let source = Provenance::Board {
            file: self.file.to_owned(),
        };
        let stated = |name: &str, text: String| Field::new(name, Fact::new(text, source.clone()));
        let mut value = String::new();
        let mut fields = Vec::new();
        for (name, text) in properties.into_iter().filter(|(_, text)| !text.is_empty()) {
            if name.eq_ignore_ascii_case("value") && value.is_empty() {
                value = text;
            } else {
                fields.push(stated(&name, text));
            }
        }
        // KiCad has no part name of its own and writes the footprint there
        if !self.writer.is_kicad && !part.is_empty() {
            fields.push(stated("Part Name", part.clone()));
        }
        let footprint = self.layout.footprints.len();
        let count = pins.len();
        for (i, pin) in pins.into_iter().enumerate() {
            let own = package.and_then(|p| p.pins.get(i)).copied();
            let toe = self.toe(pin, footprint, side, own.unwrap_or(mounting));
            self.toes.push(toe);
        }
        self.layout.footprints.push(Footprint {
            reference: self.given(reference, "UNNAMED"),
            part: None,
            schematic_path: None,
            lib_id: package.map_or(part, |p| p.name.clone()),
            value,
            side,
            at,
            rotation: deg360(rotation),
            attrs: FootprintAttrs {
                mount: match mounting {
                    Mounting::Surface => Some("smd".into()),
                    Mounting::Through => Some("through_hole".into()),
                    Mounting::Unknown => None,
                },
                dnp: is_left_out,
                ..FootprintAttrs::default()
            },
            fields,
            pads: Vec::new(),
            graphics: Vec::new(),
            texts: Vec::new(),
            net_tie_pad_groups: Vec::new(),
            models: Vec::new(),
            settings: Default::default(),
            zones: Vec::new(),
        });
        count
    }

    /// A name from the board: KiCad makes one up, a word with a number, for a part or a hole that has none
    fn given(&self, name: String, made_up: &str) -> String {
        let digits = name.strip_prefix(made_up).unwrap_or_default();
        let is_number = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
        match self.writer.is_kicad && is_number {
            true => String::new(),
            false => name,
        }
    }

    fn toe(&self, pin: Toeprint, footprint: usize, side: Side, mounting: Mounting) -> Toe {
        let net = pin.net.and_then(|n| self.eda.net(n)).map(str::to_owned);
        Toe {
            footprint,
            side,
            at: pin.at,
            number: self.given(pin.name, "NPTH"),
            net,
            mounting,
            bore: None,
            copper: Vec::new(),
            mask: Vec::new(),
            paste: Vec::new(),
            open: Vec::new(),
            property: None,
        }
    }

    /// The pin that `eda/data` names, by its place among [`Reader::toes`]
    fn pin_of(&self, part: Part) -> Option<usize> {
        let Part::Toeprint {
            side,
            component,
            pin,
        } = part
        else {
            return None;
        };
        let (first, count) = self.pins[side_index(side)].get(component as usize)?;
        ((pin as usize) < *count).then(|| first + pin as usize)
    }

    /// The holes of every drill layer, and those of rout layers that are at a pin
    fn drills(&mut self) -> Result<(), ImportError> {
        let (mut has_any, mut is_whole) = (false, true);
        for row in 0..self.matrix.rows.len() {
            let kind = self.matrix.rows[row].kind;
            if !self.matrix.rows[row].is_board || !matches!(kind, Kind::Drill | Kind::Rout) {
                continue;
            }
            let subtype = self.matrix.rows[row].subtype.clone();
            let subtype = subtype.unwrap_or_default().to_ascii_uppercase();
            // Both are drilled again around a hole that another layer has
            if matches!(subtype.as_str(), "BACKDRILL" | "DUAL_DIAMETER") {
                self.note(
                    row,
                    NoteKind::Ignored,
                    "the board model has no second drills",
                );
                continue;
            }
            let Some(sheet) = self.sheet(row)? else {
                continue;
            };
            let Some(span) = self.matrix.rows[row].span else {
                is_whole = false;
                let told = "it goes from or to a layer that the matrix does not have; not read";
                self.note(row, NoteKind::Invalid, told);
                continue;
            };
            has_any |= kind == Kind::Drill;
            let left = self.drill_layer(row, &sheet, span);
            if kind == Kind::Rout {
                if left > 0 {
                    let told = format!("{left} features away from any pin are not read");
                    self.note(row, NoteKind::Ignored, told);
                }
            } else if left > 0 || sheet.features.unread > 0 {
                is_whole = false;
                if left > 0 {
                    let told = format!("{left} holes of a shape that is not known");
                    self.note(row, NoteKind::Unknown, told);
                }
            }
        }
        if has_any && is_whole {
            self.state(BoardData::Drills);
        }
        Ok(())
    }

    /// The holes of one layer; how many features were left out
    fn drill_layer(&mut self, row: usize, sheet: &Sheet, span: [usize; 2]) -> usize {
        let is_rout = self.matrix.rows[row].kind == Kind::Rout;
        let name = self.matrix.rows[row].name.clone();
        let mut left = 0;
        for (i, feature) in sheet.features.features.iter().enumerate() {
            let Some((at, mut bore)) = bore(feature, sheet) else {
                left += usize::from(!matches!(feature.drawn, Drawn::Unread));
                continue;
            };
            let link = self.eda.links(&name).of(i);
            let hole = feature.marks.hole;
            let pin = match link {
                Some(link) => self.pin_of(link.part),
                None if hole == Some(Hole::Via) => None,
                // Without a word on it a hole in the pad of a surface part is a via
                None => self
                    .places
                    .at(at)
                    .find(|t| self.toes[*t].mounting != Mounting::Surface),
            };
            bore.is_plated = hole != Some(Hole::NonPlated);
            if let Some(pin) = pin {
                self.toes[pin].bore = Some(bore);
            } else if is_rout {
                left += 1;
            } else {
                let is_via = link.is_some_and(|l| l.part == Part::Via);
                let net = link.and_then(|l| self.eda.net(l.net)).map(str::to_owned);
                self.bores.push(LooseBore {
                    at,
                    bore,
                    hole: hole.or(is_via.then_some(Hole::Via)),
                    net,
                    span,
                    marks: feature.marks,
                });
            }
        }
        left
    }

    /// Every copper layer: pads to their pins, tracks, areas, then the vias, and the negative layers, whose nets are
    /// those of the vias and pins in them
    fn copper(&mut self) -> Result<(), ImportError> {
        let (mut is_whole, mut has_fills) = (true, true);
        let mut negative = Vec::new();
        for row in self.matrix.copper.clone() {
            let Some(sheet) = self.sheet(row)? else {
                (is_whole, has_fills) = (false, false);
                self.note(
                    row,
                    NoteKind::Missing,
                    "the step has no file of its features",
                );
                continue;
            };
            if self.matrix.rows[row].is_negative {
                negative.push((row, sheet));
                continue;
            }
            let left = self.copper_layer(row, &sheet);
            self.texts(row, &sheet);
            if left.cut > 0 {
                let told = format!(
                    "{} pads or tracks are partly taken away again; read as they were drawn",
                    left.cut
                );
                self.note(row, NoteKind::Ignored, told);
            }
            if left.cut + left.unclear + left.broken + sheet.features.unread > 0 {
                is_whole = false;
                has_fills = false;
            }
            if left.unclear > 0 {
                let told = format!("{} features with a symbol that is not known", left.unclear);
                self.note(row, NoteKind::Unknown, told);
            }
            if left.broken > 0 {
                let told = format!("{} areas whose outline is broken, not read", left.broken);
                self.note(row, NoteKind::Invalid, told);
            }
        }
        self.holes();
        for (row, sheet) in negative {
            if let Err(why) = self.negative_layer(row, &sheet) {
                has_fills = false;
                let told = format!("a negative layer whose copper is not known: {why}");
                self.note(row, NoteKind::Unknown, told);
            }
        }
        if is_whole {
            self.state(BoardData::Copper);
        }
        if is_whole && has_fills {
            self.state(BoardData::Fills);
        }
        Ok(())
    }

    fn copper_layer(&mut self, row: usize, sheet: &Sheet) -> Left {
        let name = self.matrix.rows[row].name.clone();
        let layer = self.matrix.rows[row].layer.clone();
        let says_nets = self.eda.has_links();
        let mut left = Left::default();
        // The feature of each zone
        let mut areas = Vec::new();
        for (i, feature) in sheet.features.features.iter().enumerate() {
            if feature.is_negative {
                continue;
            }
            let link = self.eda.links(&name).of(i);
            let wired = Wired {
                pin: link.and_then(|l| self.pin_of(l.part)),
                net: link.and_then(|l| self.eda.net(l.net)).map(str::to_owned),
                is_on_net: link.is_some() || !says_nets,
                link,
            };
            match &feature.drawn {
                Drawn::Pad { .. } => left.unclear += self.copper_pad(row, sheet, feature, wired),
                Drawn::Line { .. } | Drawn::Arc { .. } => {
                    let Some((chain, width)) = stroke(&feature.drawn, sheet) else {
                        left.unclear += 1;
                        continue;
                    };
                    if let Some(pin) = wired.pin {
                        let pieces = lines(chain.ends[0], &chain.chords(), width);
                        let toe = &mut self.toes[pin];
                        toe.copper.push(Look::drawn(row, toe.at, &pieces));
                    } else if wired.is_on_net {
                        let tracks = chain.tracks(&layer, width, wired.net.as_deref());
                        self.layout.tracks.extend(tracks);
                    } else {
                        let shapes = chain.shapes(&layer, width);
                        self.layout.graphics.extend(shapes);
                    }
                }
                Drawn::Surface(rings) => {
                    let rings = &sheet.features.rings[rings.clone()];
                    match features::islands(rings, &mut self.limits.joining) {
                        Ok(islands) => {
                            let before = self.layout.zones.len();
                            self.copper_area(row, islands, feature.marks, wired);
                            areas.extend((before..self.layout.zones.len()).map(|_| i));
                        }
                        Err(_) => left.broken += 1,
                    }
                }
                Drawn::Text(text) => self.layout.texts.push(lettering(&layer, text)),
                Drawn::Unread => {}
            }
        }
        self.take_away(row, sheet, &areas, &mut left);
        left
    }

    /// Takes a pad on copper: to its pin, or aside for the holes. 1 when it is at no pin and its symbol is not known.
    fn copper_pad(&mut self, row: usize, sheet: &Sheet, feature: &Feature, wired: Wired) -> usize {
        let Drawn::Pad {
            at,
            symbol,
            resize,
            turn,
        } = feature.drawn
        else {
            return 0;
        };
        let look = self.look(row, sheet, at, (symbol, resize), turn);
        let pin = match wired.link {
            Some(_) => wired.pin,
            None if feature.marks.usage == Some(Usage::Via) => None,
            None => self.pin_at(at, self.matrix.rows[row].layer.role),
        };
        if let Some(pin) = pin {
            let toe = &mut self.toes[pin];
            toe.copper.push(look);
            toe.property = toe.property.or(property(feature.marks));
            return 0;
        }
        let is_unclear = *look.symbol == Symbol::Unknown;
        self.spots.push(Spot {
            look,
            net: wired.net,
            is_wired: wired.is_on_net,
            marks: feature.marks,
            is_used: false,
        });
        usize::from(is_unclear)
    }

    /// Takes the islands of a surface on copper: to their pin, or as areas
    fn copper_area(&mut self, row: usize, islands: Vec<Vec<Pt>>, marks: Marks, wired: Wired) {
        let layer = self.matrix.rows[row].layer.clone();
        let is_pad = wired.link.is_none() && marks.usage == Some(Usage::Toeprint);
        let pin = match is_pad {
            true => self.pin_in(&islands, layer.role),
            false => wired.pin,
        };
        if let Some(pin) = pin {
            let pieces: Vec<Piece> = islands.into_iter().map(polygon).collect();
            let toe = &mut self.toes[pin];
            toe.copper.push(Look::drawn(row, toe.at, &pieces));
        } else if wired.is_on_net {
            for island in islands {
                self.area(&layer, island, wired.net.clone(), marks.is_teardrop);
            }
        } else {
            let shapes = islands.into_iter().map(|i| shape(&layer, &polygon(i)));
            self.layout.graphics.extend(shapes);
        }
    }

    fn look(
        &self,
        row: usize,
        sheet: &Sheet,
        at: Pt,
        (symbol, resize): (u32, i64),
        turn: Turn,
    ) -> Look {
        let symbol = sheet.symbol(symbol);
        Look {
            row,
            symbol: match resize {
                0 => symbol,
                by => Rc::new(symbol.resized(by)),
            },
            at,
            turn,
        }
    }

    /// The pin at a place that has something on a layer of this role
    fn pin_at(&self, at: Pt, role: LayerRole) -> Option<usize> {
        self.places.at(at).find(|t| self.toes[*t].reaches(role))
    }

    /// The pin inside one of some areas
    fn pin_in(&mut self, areas: &[Vec<Pt>], role: LayerRole) -> Option<usize> {
        areas.iter().find_map(|area| {
            let (low, high) = bounds(area.iter().copied())?;
            let cost = self.places.cost(low, high).saturating_mul(area.len());
            self.matches = self.matches.checked_sub(cost)?;
            let mut near = self.places.within(low, high);
            near.find(|t| {
                self.toes[*t].reaches(role) && super::geometry::is_inside(self.toes[*t].at, area)
            })
        })
    }

    /// Copper that fills an area
    fn area(&mut self, layer: &Layer, corners: Vec<Pt>, net: Option<String>, is_teardrop: bool) {
        // The reach of a place is less than what a fill can hold
        let fill = ZoneFill::new(layer.clone(), &corners);
        self.layout.zones.push(Zone {
            name: is_teardrop.then(|| TEARDROP.to_owned()),
            net_name: net,
            layers: vec![LayerSet::from(layer.clone())],
            outline: corners,
            priority: 0,
            connect_pads: String::new(),
            clearance: None,
            min_thickness: None,
            thermal_gap: None,
            thermal_bridge_width: None,
            keepout: Vec::new(),
            filled: fill.is_some(),
            fills: fill.into_iter().collect(),
        });
    }

    /// The holes at no pin: vias, and holes of the board itself. Then the copper that is around none.
    fn holes(&mut self) {
        let spots = Places::of(self.spots.iter().map(|s| s.look.at));
        let outer = [self.matrix.copper.first(), self.matrix.copper.last()].map(|o| o.copied());
        let mut without_pad = 0;
        for bore in std::mem::take(&mut self.bores) {
            let round = bore.bore.size.x == bore.bore.size.y;
            let drill = bore.bore.size.x.min(bore.bore.size.y);
            let around: Vec<usize> = spots
                .at(bore.at)
                .filter(|s| (bore.span[0]..=bore.span[1]).contains(&self.spots[*s].look.row))
                .collect();
            let widths = around.iter().filter_map(|s| self.spots[*s].look.width());
            let width = widths.max().unwrap_or(0);
            // Without a word on it a hole is plated where it has copper around it
            let is_plated = match bore.hole {
                Some(hole) => hole != Hole::NonPlated,
                None => width > drill,
            };
            let of_pads = around.iter().find_map(|s| self.spots[*s].net.clone());
            let net = bore.net.clone().or(of_pads);
            around.iter().for_each(|s| self.spots[*s].is_used = true);
            if !is_plated || !round {
                self.loose_hole(&bore, is_plated, net, &around);
                continue;
            }
            without_pad += usize::from(width <= drill);
            let [a, b] = bore.span;
            let ends = [Some(a) == outer[0], Some(b) == outer[1]];
            let kind = match ends {
                _ if bore.marks.is_laser => "micro",
                [true, true] => "through",
                [false, false] => "buried",
                _ => "blind",
            };
            let layers = [a, b].map(|r| self.matrix.rows[r].layer.clone());
            self.layout.vias.push(Via {
                at: bore.at,
                size: width.max(drill),
                drill,
                layers: layers.into(),
                kind: kind.into(),
                net_name: net,
                cover: protection(bore.marks, &around, &self.spots),
            });
        }
        if without_pad > 0 {
            self.notes.add(
                self.file,
                "drills",
                NoteKind::Missing,
                format!("{without_pad} plated holes without a pad on any layer, kept as vias"),
            );
        }
        self.loose_copper();
    }

    /// The pads on copper that are at no pin and around no hole, by what they are made of
    fn loose_copper(&mut self) {
        let spots = std::mem::take(&mut self.spots);
        for spot in spots.into_iter().filter(|s| !s.is_used) {
            let Some(pieces) = spot.look.pieces() else {
                continue;
            };
            let layer = self.matrix.rows[spot.look.row].layer.clone();
            for piece in &pieces {
                match (&piece.geom, spot.is_wired) {
                    (Geom::Poly(corners), true) => {
                        self.area(&layer, corners.clone(), spot.net.clone(), false);
                    }
                    // A dot is a track that starts and ends at one place
                    (Geom::Circle { center, radius }, true) => self.layout.tracks.push(Track {
                        layer: layer.clone(),
                        start: *center,
                        mid: None,
                        end: *center,
                        width: 2 * radius,
                        net_name: spot.net.clone(),
                    }),
                    (Geom::Line(a, b), true) => self.layout.tracks.push(Track {
                        layer: layer.clone(),
                        start: *a,
                        mid: None,
                        end: *b,
                        width: piece.width,
                        net_name: spot.net.clone(),
                    }),
                    _ => self.layout.graphics.push(shape(&layer, piece)),
                }
            }
        }
    }

    /// A hole of the board itself, as a footprint without a name that has only this pad
    fn loose_hole(
        &mut self,
        bore: &LooseBore,
        is_plated: bool,
        net: Option<String>,
        around: &[usize],
    ) {
        let footprint = self.layout.footprints.len();
        self.toes.push(Toe {
            footprint,
            side: Side::Front,
            at: bore.at,
            number: String::new(),
            net,
            mounting: Mounting::Through,
            bore: Some(Bore {
                is_plated,
                ..bore.bore
            }),
            copper: around.iter().map(|s| self.spots[*s].look.clone()).collect(),
            mask: Vec::new(),
            paste: Vec::new(),
            open: Vec::new(),
            property: None,
        });
        self.layout.footprints.push(Footprint {
            reference: String::new(),
            part: None,
            schematic_path: None,
            lib_id: String::new(),
            value: String::new(),
            side: Side::Front,
            at: bore.at,
            rotation: 0.0,
            attrs: FootprintAttrs {
                board_only: true,
                exclude_from_pos_files: true,
                exclude_from_bom: true,
                ..FootprintAttrs::default()
            },
            fields: Vec::new(),
            pads: Vec::new(),
            graphics: Vec::new(),
            texts: Vec::new(),
            net_tie_pad_groups: Vec::new(),
            models: Vec::new(),
            settings: Default::default(),
            zones: Vec::new(),
        });
    }

    /// The openings of the solder masks and the paste stencils, each at its pin; the rest stays a drawing
    fn openings(&mut self) -> Result<(), ImportError> {
        self.places = Places::of(self.toes.iter().map(|t| t.at));
        let vias = Places::of(self.layout.vias.iter().map(|v| v.at));
        let mut whole: Vec<LayerRole> = Vec::new();
        for row in 0..self.matrix.rows.len() {
            let role = self.matrix.rows[row].layer.role;
            if !matches!(role, LayerRole::Mask(_) | LayerRole::Paste(_))
                || self.matrix.rows[row].kind == Kind::Document
            {
                continue;
            }
            if self.matrix.rows[row].is_negative {
                let told = "a negative layer: its features are not openings; not read";
                self.note(row, NoteKind::Ignored, told);
                continue;
            }
            let Some(sheet) = self.sheet(row)? else {
                continue;
            };
            let (is_read, open_vias) = self.opening_layer(row, &sheet, &vias);
            self.texts(row, &sheet);
            if is_read && sheet.features.unread == 0 {
                whole.push(role);
                if let LayerRole::Mask(side) = role {
                    for (via, is_open) in self.layout.vias.iter_mut().zip(open_vias) {
                        let tented = match side {
                            Side::Front => &mut via.cover.tented_front,
                            Side::Back => &mut via.cover.tented_back,
                        };
                        *tented = Some(!is_open);
                    }
                }
            } else {
                let told = "not all of its openings are known";
                self.note(row, NoteKind::Unknown, told);
            }
        }
        let sides: &[Side] = match self.matrix.copper.len() {
            1 => &[Side::Front],
            _ => &Side::BOTH,
        };
        if sides.iter().all(|s| whole.contains(&LayerRole::Mask(*s))) {
            self.state(BoardData::Mask);
        }
        // A side without surface parts needs no stencil
        let needs_paste = |side: Side| {
            let mut toes = self.toes.iter();
            toes.any(|t| t.side == side && t.bore.is_none() && !t.copper.is_empty())
        };
        let is_pasted = |s: &Side| whole.contains(&LayerRole::Paste(*s)) || !needs_paste(*s);
        let has_paste = whole.iter().any(|r| matches!(r, LayerRole::Paste(_)));
        if has_paste && Side::BOTH.iter().all(is_pasted) {
            self.state(BoardData::Paste);
        }
        Ok(())
    }

    /// Puts the openings of one layer to the pins and the vias under them: whether all of them are known, and which
    /// vias are open
    fn opening_layer(&mut self, row: usize, sheet: &Sheet, vias: &Places) -> (bool, Vec<bool>) {
        let name = self.matrix.rows[row].name.clone();
        let layer = self.matrix.rows[row].layer.clone();
        let is_mask = matches!(layer.role, LayerRole::Mask(_));
        let mut open_vias = vec![false; self.layout.vias.len()];
        let mut is_whole = true;
        for (i, feature) in sheet.features.features.iter().enumerate() {
            if feature.is_negative {
                is_whole = false;
                continue;
            }
            if let Drawn::Text(text) = &feature.drawn {
                self.layout.texts.push(lettering(&layer, text));
                continue;
            }
            let Some(pieces) = self.pieces(feature, sheet) else {
                is_whole = false;
                continue;
            };
            let link = self.eda.links(&name).of(i);
            let own = match (&feature.drawn, link.and_then(|l| self.pin_of(l.part))) {
                (_, Some(pin)) => Some(pin),
                (Drawn::Pad { at, .. }, None) => self.pin_at(*at, layer.role),
                _ => None,
            };
            if let Some(pin) = own {
                let look = match feature.drawn {
                    Drawn::Pad {
                        at,
                        symbol,
                        resize,
                        turn,
                    } => self.look(row, sheet, at, (symbol, resize), turn),
                    _ => Look::drawn(row, self.toes[pin].at, &pieces),
                };
                let toe = &mut self.toes[pin];
                let openings = if is_mask {
                    &mut toe.mask
                } else {
                    &mut toe.paste
                };
                openings.push(look);
            }
            // An opening may reach over more than one pad, and a stencil has several for a large pad
            let covered = match is_mask {
                true => self.covered(row, &pieces, vias, &mut open_vias),
                false if own.is_none() => self.pasted(row, &pieces),
                false => Some(true),
            };
            match covered {
                None => is_whole = false,
                Some(false) if own.is_none() => {
                    let shapes = pieces.iter().map(|p| shape(&layer, p));
                    self.layout.graphics.extend(shapes);
                }
                Some(_) => {}
            }
        }
        (is_whole, open_vias)
    }

    /// A feature as pieces on the board; `None` where its shape is not known
    fn pieces(&mut self, feature: &Feature, sheet: &Sheet) -> Option<Vec<Piece>> {
        match &feature.drawn {
            Drawn::Pad {
                at,
                symbol,
                resize,
                turn,
            } => self.look(0, sheet, *at, (*symbol, *resize), *turn).pieces(),
            Drawn::Line { .. } | Drawn::Arc { .. } => {
                let (chain, width) = stroke(&feature.drawn, sheet)?;
                let start = chain.ends[0];
                Some(lines(start, &chain.chords(), width))
            }
            Drawn::Surface(rings) => {
                let rings = &sheet.features.rings[rings.clone()];
                let islands = features::islands(rings, &mut self.limits.joining).ok()?;
                Some(islands.into_iter().map(polygon).collect())
            }
            Drawn::Text(_) | Drawn::Unread => None,
        }
    }

    /// Marks the pins and vias whose middle an opening of the mask has: whether it was only for them. `None` when that
    /// was too much work.
    fn covered(
        &mut self,
        row: usize,
        pieces: &[Piece],
        vias: &Places,
        open_vias: &mut [bool],
    ) -> Option<bool> {
        let role = self.matrix.rows[row].layer.role;
        let mut is_one_via = false;
        for piece in pieces {
            let Some((low, high)) = piece_bounds(piece) else {
                continue;
            };
            let cost = self.places.cost(low, high) + vias.cost(low, high);
            let corners = match &piece.geom {
                Geom::Poly(corners) => corners.len(),
                _ => 1,
            };
            self.matches = self.matches.checked_sub(cost.saturating_mul(corners))?;
            for pin in self.places.within(low, high) {
                let toe = &mut self.toes[pin];
                if toe.reaches(role) && piece.depth_of(toe.at) > 0.0 && !toe.open.contains(&row) {
                    toe.open.push(row);
                }
            }
            for via in vias.within(low, high) {
                let at = self.layout.vias[via].at;
                if piece.depth_of(at) > 0.0 {
                    open_vias[via] = true;
                    is_one_via |= match &piece.geom {
                        Geom::Circle { center, .. } => {
                            let off = (center.x - at.x).abs().max((center.y - at.y).abs());
                            off <= super::pads::SAME_PLACE_NM
                        }
                        _ => false,
                    };
                }
            }
        }
        Some(is_one_via)
    }

    /// Puts an opening of a stencil that is at no pin to the pad it lies on: whether there is one. `None` when that
    /// was too much work.
    fn pasted(&mut self, row: usize, pieces: &[Piece]) -> Option<bool> {
        let role = self.matrix.rows[row].layer.role;
        let Some((low, high)) = pieces
            .iter()
            .filter_map(piece_bounds)
            .reduce(|(a, b), (c, d)| (min(a, c), max(b, d)))
        else {
            return Some(false);
        };
        let middle = Pt::new((low.x + high.x) / 2, (low.y + high.y) / 2);
        let low = Pt::new(middle.x - PAD_REACH_MAX, middle.y - PAD_REACH_MAX);
        let high = Pt::new(middle.x + PAD_REACH_MAX, middle.y + PAD_REACH_MAX);
        let cost = self.places.cost(low, high) * PAD_COST;
        self.matches = self.matches.checked_sub(cost)?;
        let under = self.places.within(low, high).find(|t| {
            let toe = &self.toes[*t];
            let own = toe.copper.iter().filter(|look| {
                let copper = self.matrix.rows[look.row].layer.role;
                copper.depth().is_some() && copper.side() == role.side()
            });
            let mut on_side = own.filter_map(Look::pieces).flatten();
            on_side.any(|piece| piece.depth_of(middle) > 0.0)
        });
        let Some(pin) = under else {
            return Some(false);
        };
        self.toes[pin].paste.push(Look::drawn(row, middle, pieces));
        Some(true)
    }

    /// Silk and drawings, as shapes of the board: the format does not say which part one belongs to
    fn drawings(&mut self) -> Result<(), ImportError> {
        for row in 0..self.matrix.rows.len() {
            let kind = self.matrix.rows[row].kind;
            let layer = self.matrix.rows[row].layer.clone();
            // The profile is the edge of the board
            if !matches!(kind, Kind::Silk | Kind::Document) || layer.role == LayerRole::Outline {
                continue;
            }
            let is_silk = layer.kind() == LayerKind::Silk;
            let sheet = match self.matrix.rows[row].is_negative {
                true => None,
                false => self.sheet(row)?,
            };
            let Some(sheet) = sheet else {
                if is_silk {
                    self.silk.push((layer.side(), false));
                }
                continue;
            };
            if self.writer.is_kicad && self.via_layer(row, &sheet) {
                continue;
            }
            let left = self.drawing(&layer, &sheet);
            self.texts(row, &sheet);
            if is_silk {
                let is_read = left == 0 && sheet.features.first_unread.is_none();
                self.silk.push((layer.side(), is_read));
            }
            self.has_silk_texts |= is_silk
                && sheet
                    .features
                    .features
                    .iter()
                    .any(|f| matches!(f.drawn, Drawn::Text(_)));
            if left > 0 {
                let told =
                    format!("{left} features of a shape that is not known, or that take away");
                self.note(row, NoteKind::Ignored, told);
            }
        }
        Ok(())
    }

    /// The features of a layer as shapes and texts; how many were left out
    fn drawing(&mut self, layer: &Layer, sheet: &Sheet) -> usize {
        let mut left = 0;
        for feature in &sheet.features.features {
            match &feature.drawn {
                _ if feature.is_negative => left += 1,
                Drawn::Text(text) => self.layout.texts.push(lettering(layer, text)),
                Drawn::Line { .. } | Drawn::Arc { .. } => match stroke(&feature.drawn, sheet) {
                    Some((chain, width)) => {
                        self.layout.graphics.extend(chain.shapes(layer, width));
                    }
                    None => left += 1,
                },
                _ => match self.pieces(feature, sheet) {
                    Some(pieces) => {
                        let shapes = pieces.iter().map(|p| shape(layer, p));
                        self.layout.graphics.extend(shapes);
                    }
                    None => left += 1,
                },
            }
        }
        left
    }

    /// Takes one of the layers on which KiCad draws the vias that are filled, capped, plugged or covered with mask;
    /// whether it is one
    fn via_layer(&mut self, row: usize, sheet: &Sheet) -> bool {
        let name = self.matrix.rows[row].name.to_ascii_lowercase();
        let what = name.split('_').next().unwrap_or_default();
        if !matches!(
            what,
            "filling" | "capping" | "plugging" | "tenting" | "covering"
        ) {
            return false;
        }
        let vias = Places::of(self.layout.vias.iter().map(|v| v.at));
        for feature in &sheet.features.features {
            let Drawn::Pad { at, .. } = feature.drawn else {
                continue;
            };
            for via in vias.at(at) {
                let cover = &mut self.layout.vias[via].cover;
                match what {
                    "filling" => cover.filled = Some(true),
                    "capping" => cover.capped = Some(true),
                    "plugging" => cover.plugged = Some(true),
                    "tenting" if name.ends_with("front") => cover.tented_front = Some(true),
                    "tenting" if name.ends_with("back") => cover.tented_back = Some(true),
                    _ => {}
                }
            }
        }
        true
    }

    /// The edge of the board and its cutouts: the profile of the step, else a layer with KiCad's name for it
    fn outline(&mut self) -> Result<(), ImportError> {
        let step = self.step.clone();
        let path = ["steps", &step, "profile"];
        let own = (0..self.matrix.rows.len())
            .find(|i| self.matrix.rows[*i].layer.role == LayerRole::Outline);
        let layer = match own {
            Some(row) => self.matrix.rows[row].layer.clone(),
            None => kicad::named(LayerRole::Outline),
        };
        if let Some(text) = self.text(&path)? {
            let read = features::read(&text, self.writer.units, &mut self.limits);
            if read.is_cut {
                return Err(self.invalid(&path, Limits::told()));
            }
            let edges = read.rings.iter().flat_map(|ring| edges(ring, &layer));
            let edges: Vec<Shape> = edges.collect();
            if !edges.is_empty() && read.unread == 0 {
                self.layout.graphics.extend(edges);
                self.profile = read.rings;
                self.state(BoardData::Outline);
                return Ok(());
            }
        }
        let told = "no outline of the board in it";
        self.notes.missing(self.file, &path.join("/"), told);
        let Some(row) = own else {
            return Ok(());
        };
        if let Some(sheet) = self.sheet(row)?
            && self.drawing(&layer, &sheet) == 0
            && !sheet.features.features.is_empty()
        {
            self.state(BoardData::Outline);
        }
        Ok(())
    }

    fn stackup(&mut self) -> Result<(), ImportError> {
        let step = self.step.clone();
        let read = stackup::read(self.job, &step, &self.matrix, self.writer);
        let stackup = read.map_err(|e| self.invalid(&["steps", &step, "layers"], e))?;
        let thickness = stackup::thickness(
            self.job,
            &step,
            &stackup,
            self.writer,
            self.file,
            &mut self.notes,
        );
        self.layout.thickness = thickness.map_err(|e| self.invalid(&["attrlist"], e))?;
        let is_stated =
            |l: &StackupLayer| l.role == StackupRole::Dielectric && l.thickness.is_some();
        if stackup.iter().any(is_stated) {
            self.state(BoardData::Stackup);
        }
        self.layout.stackup = stackup;
        Ok(())
    }

    /// Whether the silkscreen is in the job, on each side that has parts
    fn tells_silk(&self) -> bool {
        let is_used = |side: Side| self.layout.footprints.iter().any(|f| f.side == side);
        let has = |side: Side| self.silk.iter().any(|(s, _)| *s == Some(side));
        !self.silk.is_empty()
            && self.silk.iter().all(|(_, is_read)| *is_read)
            && Side::BOTH.iter().all(|s| has(*s) || !is_used(*s))
    }

    /// The pads put together, and what the job states
    fn finish(mut self) -> Imported {
        let rows = &self.matrix.rows;
        let layer = |row: usize| rows[row].layer.clone();
        let mut unclear = 0;
        for toe in &self.toes {
            unclear += usize::from(toe.is_unclear());
            let id = PadId::from_index(self.layout.pads.len());
            self.layout.footprints[toe.footprint].pads.push(id);
            self.layout.pads.push(toe.pad(&layer));
        }
        if unclear > 0 {
            self.layout.states.remove(BoardData::Pads);
            let told = format!("{unclear} pads with a symbol that is not known, without a shape");
            self.notes.add(self.file, "pads", NoteKind::Unknown, told);
        }
        if self.tells_silk() {
            self.layout.states.insert(BoardData::Silk);
        }
        if self.has_silk_texts {
            self.layout.states.insert(BoardData::Texts);
        }
        for (name, why) in &self.symbols.unknown {
            let at = format!("symbol {name}");
            self.notes.add(self.file, &at, NoteKind::Unknown, why);
        }
        let mut vias = self.layout.vias.iter();
        if !self.layout.vias.is_empty() && vias.all(|v| v.cover.filled.is_some()) {
            self.layout.states.insert(BoardData::ViaFill);
        }
        let source = Provenance::Board {
            file: self.file.to_owned(),
        };
        let notes = &mut self.notes;
        let board = crate::board_parts::board(&self.name, "odb", self.layout, &source, notes);
        Imported {
            design: Design::single(board),
            notes: self.notes.into_vec(),
        }
    }
}

/// What the board is called: as its archive, and a job in a directory as it calls itself
fn board_name(file: &str, job_name: Option<&str>) -> String {
    let file = crate::file_name(file);
    let of_archive = [".zip", ".tgz", ".tar.gz", ".tar"]
        .iter()
        .find_map(|end| file.strip_suffix(end));
    of_archive.or(job_name).unwrap_or(file).to_owned()
}

/// What of a copper layer is not in the board
#[derive(Default)]
struct Left {
    /// Pads and tracks that a later feature takes a part of away
    cut: usize,
    /// Features whose symbol is not known
    unclear: usize,
    /// Areas whose holes do not fit them
    broken: usize,
}

/// The line of a track or a drawing
struct Chain {
    ends: [Pt; 2],
    arc: Option<Arc>,
}

impl Chain {
    /// Its corners after the start
    fn chords(&self) -> Vec<Pt> {
        self.arc.map_or_else(|| vec![self.ends[1]], Arc::chords)
    }

    /// Its parts with a point between the ends of an arc; a full circle is two halves
    fn parts(&self) -> Vec<(Pt, Option<Pt>, Pt)> {
        let [start, end] = self.ends;
        let Some(arc) = self.arc else {
            return vec![(start, None, end)];
        };
        let chords = arc.chords();
        let at = |share: usize| {
            chords
                .get((chords.len() * share / 4).saturating_sub(1))
                .copied()
        };
        match start == end {
            true => vec![
                (start, at(1), at(2).unwrap_or(end)),
                (at(2).unwrap_or(start), at(3), end),
            ],
            false => vec![(start, at(2), end)],
        }
    }

    fn tracks(&self, layer: &Layer, width: i64, net: Option<&str>) -> Vec<Track> {
        let track = |(start, mid, end)| Track {
            layer: layer.clone(),
            start,
            mid,
            end,
            width,
            net_name: net.map(str::to_owned),
        };
        self.parts().into_iter().map(track).collect()
    }

    fn shapes(&self, layer: &Layer, width: i64) -> Vec<Shape> {
        let shape = |(start, mid, end)| Shape {
            layer: layer.clone(),
            geom: match mid {
                Some(mid) => Geom::Arc { start, mid, end },
                None => Geom::Line(start, end),
            },
            width,
            filled: false,
        };
        self.parts().into_iter().map(shape).collect()
    }
}

/// A line or an arc with its width; `None` for other features and for one drawn with a symbol that has no width
fn stroke(drawn: &Drawn, sheet: &Sheet) -> Option<(Chain, i64)> {
    let (chain, symbol) = match drawn {
        Drawn::Line { ends, symbol } => {
            let chain = Chain {
                ends: *ends,
                arc: None,
            };
            (chain, *symbol)
        }
        Drawn::Arc { arc, symbol } => {
            let chain = Chain {
                ends: [arc.start, arc.end],
                arc: Some(*arc),
            };
            (chain, *symbol)
        }
        _ => return None,
    };
    Some((chain, sheet.width(symbol)?))
}

/// The hole a feature of a drill layer stands for: its middle, and its size before it is turned
fn bore(feature: &Feature, sheet: &Sheet) -> Option<(Pt, Bore)> {
    if feature.is_negative {
        return None;
    }
    let hole = |size: Pt, degrees: f64| Bore {
        size,
        degrees: deg360(degrees),
        is_plated: true,
    };
    let (at, bore) = match &feature.drawn {
        Drawn::Pad {
            at,
            symbol,
            resize,
            turn,
        } => {
            let degrees = turn.degrees;
            let bore = match sheet.symbol(*symbol).resized(*resize) {
                Symbol::Round(d) => hole(Pt::new(d, d), 0.0),
                Symbol::Oval(size) => hole(size, degrees),
                // Rounded to half a circle at both ends it is an oval
                Symbol::Rounded {
                    size,
                    radius,
                    corners: [true, true, true, true],
                } if 2 * radius >= size.x.min(size.y) - 1 => hole(size, degrees),
                _ => return None,
            };
            (*at, bore)
        }
        Drawn::Line { ends, symbol } => {
            let Symbol::Round(d) = *sheet.symbol(*symbol) else {
                return None;
            };
            let [a, b] = ends;
            let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
            let size = Pt::new(d + dx.hypot(dy).round() as i64, d);
            // Counter-clockwise to the eye is against y
            let degrees = (-dy).atan2(dx).to_degrees();
            let middle = Pt::new((a.x + b.x) / 2, (a.y + b.y) / 2);
            (middle, hole(size, degrees))
        }
        _ => return None,
    };
    (bore.size.x > 0 && bore.size.y > 0).then_some((at, bore))
}

/// What a pad is for beside its pin, in KiCad's words
fn property(marks: Marks) -> Option<&'static str> {
    match marks.usage {
        Some(Usage::GlobalFiducial) => Some("pad_prop_fiducial_glob"),
        Some(Usage::LocalFiducial) => Some("pad_prop_fiducial_loc"),
        _ if marks.is_test_point => Some("pad_prop_testpoint"),
        _ => None,
    }
}

/// How a via is closed by its type after IPC-4761, which its hole or a pad of it may state
fn protection(own: Marks, around: &[usize], spots: &[Spot]) -> ViaCover {
    let pads = around.iter().map(|s| spots[*s].marks);
    let all: Vec<Marks> = std::iter::once(own).chain(pads).collect();
    let of = |side| all.iter().find_map(|m| m.protection(side));
    let (front, back) = (of(Side::Front), of(Side::Back));
    let either = |types: std::ops::RangeInclusive<u8>| {
        let mut stated = [front, back].into_iter().flatten().peekable();
        stated.peek()?;
        Some(stated.any(|t| types.contains(&t)))
    };
    // Types 1 and 2 are covered with solder mask; a later reading of the mask itself goes before this
    let tented = |stated: Option<u8>| stated.filter(|t| *t <= 2).map(|_| true);
    ViaCover {
        tented_front: tented(front),
        tented_back: tented(back),
        plugged: either(3..=4),
        filled: either(5..=7),
        capped: either(7..=7),
    }
}

fn polygon(corners: Vec<Pt>) -> Piece {
    Piece {
        geom: Geom::Poly(corners),
        width: 0,
    }
}

fn shape(layer: &Layer, piece: &Piece) -> Shape {
    Shape {
        layer: layer.clone(),
        geom: piece.geom.clone(),
        width: piece.width,
        filled: !matches!(piece.geom, Geom::Line(..)),
    }
}

fn lettering(layer: &Layer, text: &features::Lettering) -> BoardText {
    BoardText {
        layer: layer.clone(),
        text: text.text.clone(),
        at: text.at,
        size: text.height,
        hidden: false,
        mirrored: text.turn.is_mirrored,
        stroke: None,
    }
}

/// The edges of a ring as lines and arcs without a width
fn edges(ring: &Ring, layer: &Layer) -> Vec<Shape> {
    let corner = |i: usize| ring.corners[i % ring.corners.len()];
    let shape = |geom| Shape {
        layer: layer.clone(),
        geom,
        width: 0,
        filled: false,
    };
    let mut out = Vec::new();
    let mut arcs = ring.arcs.iter().peekable();
    let mut at = 0;
    while at < ring.corners.len() {
        let Some([first, last]) = arcs.next_if(|[first, _]| *first == at) else {
            out.push(shape(Geom::Line(corner(at), corner(at + 1))));
            at += 1;
            continue;
        };
        let half = first + (last - first) / 2;
        let arc = |a: usize, mid: usize, b: usize| {
            shape(Geom::Arc {
                start: corner(a),
                mid: corner(mid),
                end: corner(b),
            })
        };
        if corner(*first) == corner(*last) {
            // A full circle is two halves, as three points that are not apart give no arc
            out.push(arc(*first, (first + half) / 2, half));
            out.push(arc(half, (half + last) / 2, *last));
        } else {
            out.push(arc(*first, half, *last));
        }
        at = *last;
    }
    out
}

fn min(a: Pt, b: Pt) -> Pt {
    Pt::new(a.x.min(b.x), a.y.min(b.y))
}

fn max(a: Pt, b: Pt) -> Pt {
    Pt::new(a.x.max(b.x), a.y.max(b.y))
}

/// The box around some points
fn bounds(points: impl Iterator<Item = Pt>) -> Option<(Pt, Pt)> {
    points
        .map(|p| (p, p))
        .reduce(|(low, high), (p, _)| (min(low, p), max(high, p)))
}

fn piece_bounds(piece: &Piece) -> Option<(Pt, Pt)> {
    let (around, half) = match &piece.geom {
        Geom::Circle { center, radius } => (vec![*center], radius + piece.width / 2),
        Geom::Line(a, b) => (vec![*a, *b], piece.width / 2),
        Geom::Poly(corners) => (corners.clone(), piece.width / 2),
        _ => return None,
    };
    let (low, high) = bounds(around.into_iter())?;
    Some((
        Pt::new(low.x - half, low.y - half),
        Pt::new(high.x + half, high.y + half),
    ))
}

#[cfg(test)]
mod tests;
