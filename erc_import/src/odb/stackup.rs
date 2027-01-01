//! The stackup of a board, from the rows of the matrix and the attributes of each layer

use super::job::{Job, JobError};
use super::matrix::{Kind, Matrix, Row};
use super::text::{Fields, Structured, Units, number};
use crate::notes::Notes;
use erc_model::NoteKind;
use erc_model::layout::{LayerRole, Side, StackupLayer, StackupRole};

/// The thickness of a dielectric goes up to half an inch in the format, nm
const THICKNESS_MAX: i64 = 12_700_000;
/// What the format takes for the thickness of a dielectric that no one stated, nm (0.0001 inch)
const DEFAULT_MAX: i64 = 2_540;
/// The thickness that goes by the name of 1 ounce per square foot, nm: 1.37 mil
const OUNCE_NM: f64 = 34_800.0;
/// From here on a copper weight in a metric file is µm; below it may as well be ounces
const MICRONS_MIN: f64 = 5.0;
/// The heaviest copper, ounces per square foot
const OUNCES_MAX: f64 = 30.0;

/// The attributes of a layer with their units
struct Attributes {
    fields: Fields,
    units: Units,
}

impl Attributes {
    fn read(job: &Job, step: &str, row: &Row, units: Units) -> Result<Attributes, JobError> {
        let text = job.text(&["steps", step, "layers", &row.name, "attrlist"])?;
        let fields = Structured::parse(&text.unwrap_or_default()).fields;
        Ok(Attributes {
            units: fields.units().unwrap_or(units),
            fields,
        })
    }

    fn thickness(&self) -> Option<i64> {
        let stated = self.units.length(self.fields.get(".layer_dielectric")?)?;
        (stated > 0 && stated <= THICKNESS_MAX).then_some(stated)
    }

    /// By weight: ounces per square foot in an inch file and in all of version 7, µm in a metric one
    fn copper(&self, is_version_7: bool) -> Option<i64> {
        let weight = number(self.fields.get(".copper_weight")?)?;
        let is_ounces = self.units == Units::Inch || (is_version_7 && weight < MICRONS_MIN);
        let nm = match is_ounces {
            true if weight <= OUNCES_MAX => weight * OUNCE_NM,
            false if weight >= MICRONS_MIN => weight * 1e3,
            _ => return None,
        };
        let nm = nm.round() as i64;
        (nm > 0 && nm <= THICKNESS_MAX).then_some(nm)
    }

    fn epsilon_r(&self) -> Option<f64> {
        number(self.fields.get(".dielectric_constant")?).filter(|e| *e >= 1.0)
    }

    fn material(&self, row: &Row) -> Option<String> {
        let named = row.material.as_deref().or(self.fields.get(".material"));
        named
            .filter(|m| !m.eq_ignore_ascii_case("not_specified"))
            .map(str::to_owned)
    }
}

/// What tool and version wrote a job, as far as it decides what an attribute means
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Writer {
    pub units: Units,
    pub is_kicad: bool,
    pub is_version_7: bool,
}

/// Solder masks, copper and dielectrics from the top to the bottom. Without rows for the dielectrics, a copper layer
/// states the one below it.
pub(super) fn read(
    job: &Job,
    step: &str,
    matrix: &Matrix,
    writer: Writer,
) -> Result<Vec<StackupLayer>, JobError> {
    let mut out = Vec::new();
    let rows = matrix.rows.iter().filter(|r| r.is_board);
    let has_dielectrics = rows.clone().any(|r| r.kind == Kind::Dielectric);
    let bottom = matrix.copper.last().map(|i| matrix.rows[*i].number);
    for row in rows {
        let attributes = || Attributes::read(job, step, row, writer.units);
        let mut layer = StackupLayer {
            name: row.layer.name.to_string(),
            kind: String::new(),
            role: StackupRole::Layer(row.layer.role),
            thickness: None,
            material: None,
            epsilon_r: None,
        };
        match (row.kind, row.layer.role) {
            (kind, _) if kind.is_copper() => {
                let attributes = attributes()?;
                layer.kind = "copper".into();
                layer.thickness = attributes.copper(writer.is_version_7);
                let below = attributes.thickness();
                if layer.thickness.is_none() && writer.is_kicad {
                    layer.thickness = below;
                }
                let name = format!("below {}", layer.name);
                out.push(layer);
                if !has_dielectrics && Some(row.number) != bottom {
                    out.push(StackupLayer {
                        name,
                        kind: "dielectric".into(),
                        role: StackupRole::Dielectric,
                        thickness: below.filter(|t| *t > DEFAULT_MAX),
                        material: None,
                        epsilon_r: attributes.epsilon_r(),
                    });
                }
            }
            (Kind::Dielectric, _) | (Kind::Mask, LayerRole::Mask(_)) => {
                let attributes = attributes()?;
                layer.thickness = attributes.thickness();
                layer.epsilon_r = attributes.epsilon_r();
                layer.material = attributes.material(row);
                layer.kind = match row.layer.role {
                    LayerRole::Mask(Side::Front) => "Top Solder Mask".into(),
                    LayerRole::Mask(Side::Back) => "Bottom Solder Mask".into(),
                    _ => {
                        layer.role = StackupRole::Dielectric;
                        let stated = row.dielectric.as_deref().unwrap_or_default();
                        match stated.to_ascii_lowercase().as_str() {
                            "" | "none" => "dielectric".into(),
                            kind => kind.to_owned(),
                        }
                    }
                };
                out.push(layer);
            }
            _ => {}
        }
    }
    Ok(out)
}

/// The thickness of the board: the one a step or the job states, else the sum of a stackup that states the thickness
/// of every copper layer and dielectric
pub(super) fn thickness(
    job: &Job,
    step: &str,
    stackup: &[StackupLayer],
    writer: Writer,
    file: &str,
    notes: &mut Notes,
) -> Result<Option<i64>, JobError> {
    for path in [&["steps", step, "attrlist"][..], &["misc", "attrlist"]] {
        let Some(text) = job.text(path)? else {
            continue;
        };
        let fields = Structured::parse(&text).fields;
        let Some(stated) = fields.get(".board_thickness") else {
            continue;
        };
        let units = fields.units().unwrap_or(writer.units);
        match units.length(stated) {
            Some(0) => {}
            Some(t) if t > 0 && t <= THICKNESS_MAX => return Ok(Some(t)),
            _ => notes.once(
                file,
                &path.join("/"),
                NoteKind::Invalid,
                format!("a board `{stated}` thick, not kept"),
            ),
        }
    }
    let is_mask = |l: &StackupLayer| matches!(l.role, StackupRole::Layer(LayerRole::Mask(_)));
    let (masks, others): (Vec<_>, Vec<_>) = stackup.iter().partition(|l| is_mask(l));
    let whole: Option<i64> = others.iter().map(|l| l.thickness).sum();
    let masks: i64 = masks.iter().filter_map(|l| l.thickness).sum();
    Ok(whole.filter(|t| *t > 0).map(|t| t + masks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::MemFiles;

    fn layer(row: usize, kind: &str, name: &str) -> String {
        format!("LAYER {{\nROW={row}\nCONTEXT=BOARD\nTYPE={kind}\nNAME={name}\n}}\n")
    }

    fn files(attributes: &[(&str, &str)]) -> MemFiles {
        attributes
            .iter()
            .fold(MemFiles::default(), |files, (layer, text)| {
                files.with(format!("steps/pcb/layers/{layer}/attrlist"), *text)
            })
    }

    const WRITER: Writer = Writer {
        units: Units::Inch,
        is_kicad: false,
        is_version_7: true,
    };

    fn thicknesses(stackup: &[StackupLayer]) -> Vec<Option<i64>> {
        stackup.iter().map(|l| l.thickness).collect()
    }

    /// Version 7 has no rows for dielectrics: a copper layer states the one below it, and copper goes by its weight
    #[test]
    fn a_stackup_without_dielectric_rows() {
        let matrix = [layer(1, "SIGNAL", "TOP"), layer(2, "SIGNAL", "BOT")].concat();
        let matrix = Matrix::parse(&matrix).unwrap();
        let files = files(&[
            (
                "top",
                ".copper_weight=1\n.layer_dielectric=0.06\n.dielectric_constant=4.2\n",
            ),
            ("bot", ".copper_weight=0.5\n.layer_dielectric=0.0001\n"),
        ]);
        let job = Job::new(&files, "");
        let stackup = read(&job, "PCB", &matrix, WRITER).unwrap();
        assert_eq!(
            thicknesses(&stackup),
            [Some(34_800), Some(1_524_000), Some(17_400)]
        );
        assert_eq!(stackup[1].role, StackupRole::Dielectric);
        assert_eq!(stackup[1].epsilon_r, Some(4.2));
        let mut notes = Notes::default();
        let whole = thickness(&job, "PCB", &stackup, WRITER, "job", &mut notes).unwrap();
        assert_eq!(whole, Some(1_576_200));
    }

    #[test]
    fn a_metric_stackup() {
        let matrix = [
            layer(1, "SOLDER_MASK", "SMT"),
            layer(2, "SIGNAL", "TOP"),
            layer(3, "DIELECTRIC", "D1"),
            layer(4, "SIGNAL", "BOT"),
        ]
        .concat();
        let matrix = Matrix::parse(&matrix).unwrap();
        // 1 in a metric file of version 8 may be µm or ounces: it is neither then
        let files = files(&[
            ("smt", "UNITS=MM\n.layer_dielectric=0.01\n"),
            ("top", "UNITS=MM\n.copper_weight=35\n"),
            (
                "d1",
                "UNITS=MM\n.layer_dielectric=1.5\n.material=not_specified\n",
            ),
            ("bot", "UNITS=MM\n.copper_weight=1\n"),
        ])
        .with("misc/attrlist", "UNITS=MM\n.board_thickness=1.6\n");
        let job = Job::new(&files, "");
        let writer = Writer {
            is_version_7: false,
            ..WRITER
        };
        let stackup = read(&job, "PCB", &matrix, writer).unwrap();
        let wanted = [Some(10_000), Some(35_000), Some(1_500_000), None];
        assert_eq!(thicknesses(&stackup), wanted);
        assert_eq!(stackup[2].material, None);
        let mut notes = Notes::default();
        let whole = thickness(&job, "PCB", &stackup, writer, "job", &mut notes).unwrap();
        assert_eq!(whole, Some(1_600_000));
        // Without the statement a layer is missing in the sum
        let bare = MemFiles::default();
        let bare = Job::new(&bare, "");
        let whole = thickness(&bare, "PCB", &stackup, writer, "job", &mut notes).unwrap();
        assert_eq!(whole, None);
    }
}
