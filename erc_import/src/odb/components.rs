//! The components of one side of the board, from its component layer

use super::eda::Mounting;
use super::text::{Attributes, Units, number, quoted, split_attributes};
use erc_model::layout::Pt;

/// The most components and the most pins of one side
const COMPONENTS_MAX: usize = 500_000;
const PINS_MAX: usize = 4_000_000;

/// The pin of a component on the board
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Toeprint {
    pub at: Pt,
    /// The net by its number in `eda/data`
    pub net: Option<u32>,
    pub name: String,
}

#[derive(Clone, Debug)]
pub(super) struct Component {
    /// Its package by number in `eda/data`
    pub package: Option<usize>,
    pub at: Pt,
    /// Degrees, clockwise to the eye before it is mirrored
    pub clockwise: f64,
    pub reference: String,
    pub part: String,
    /// Not fitted
    pub is_left_out: bool,
    pub mounting: Mounting,
    pub properties: Vec<(String, String)>,
    pub pins: Vec<Toeprint>,
}

#[derive(Debug, Default)]
pub(super) struct Components {
    /// A component that could not be read keeps its place as `None`
    pub all: Vec<Option<Component>>,
    pub unread: usize,
    pub first_unread: Option<usize>,
    /// It has a parts list, which is not read
    pub has_bom: bool,
    pub is_cut: bool,
}

/// The file, in the units it states or else in `units`
pub(super) fn read(text: &str, units: Units) -> Components {
    let mut out = Components::default();
    let mut units = units;
    let mut attributes = Attributes::default();
    let mut pins = 0;
    for (at, line) in text.lines().map(str::trim).enumerate() {
        if attributes.take(line) || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let word = line.split_ascii_whitespace().next().unwrap_or_default();
        let is_read = match word {
            "CMP" => {
                let component = component(line, units, &attributes);
                let is_read = component.is_some();
                out.all.push(component);
                is_read
            }
            "TOP" | "PRP" => match out.all.last_mut() {
                Some(Some(c)) if word == "TOP" => {
                    pins += 1;
                    let pin = toeprint(line, units);
                    let is_read = pin.is_some();
                    // Its place is its number for the nets
                    c.pins.push(pin.unwrap_or_else(|| Toeprint {
                        at: c.at,
                        net: None,
                        name: String::new(),
                    }));
                    is_read
                }
                Some(Some(c)) => property(line).map(|p| c.properties.push(p)).is_some(),
                // What belongs to a component that could not be read
                _ => true,
            },
            "CPN" | "IPN" | "MPN" | "VND" | "DSC" => {
                out.has_bom = true;
                true
            }
            _ => {
                let stated = line.strip_prefix("UNITS=").or(line.strip_prefix("U "));
                units = stated.and_then(Units::parse).unwrap_or(units);
                true
            }
        };
        if !is_read {
            out.unread += 1;
            out.first_unread.get_or_insert(at + 1);
        }
        if out.all.len() > COMPONENTS_MAX || pins > PINS_MAX {
            out.is_cut = true;
            break;
        }
    }
    out
}

/// `CMP package x y rotation mirror reference part;attributes`
fn component(line: &str, units: Units, attributes: &Attributes) -> Option<Component> {
    let (record, list) = split_attributes(line);
    let mut words = record.split_ascii_whitespace().skip(1);
    let package = words.next()?.parse().ok();
    let at = units.point(words.next()?, words.next()?)?;
    let clockwise = number(words.next()?)?;
    let _is_mirrored = words.next()?;
    let reference = words.next()?.to_owned();
    let part = words.collect::<Vec<_>>().join(" ");
    let mut out = Component {
        package,
        at,
        clockwise,
        reference,
        part,
        is_left_out: false,
        mounting: Mounting::Unknown,
        properties: Vec::new(),
        pins: Vec::new(),
    };
    for (name, value) in attributes.of(list) {
        match (name, value) {
            (".no_pop", _) => out.is_left_out = true,
            (".comp_mount_type", Some("1")) => out.mounting = Mounting::Surface,
            (".comp_mount_type", Some("2" | "3")) => out.mounting = Mounting::Through,
            _ => {}
        }
    }
    Some(out)
}

/// `TOP pin x y rotation mirror net subnet name`
fn toeprint(line: &str, units: Units) -> Option<Toeprint> {
    let (record, _) = split_attributes(line);
    let mut words = record.split_ascii_whitespace().skip(2);
    let at = units.point(words.next()?, words.next()?)?;
    let net = words.nth(2)?.parse().ok();
    let name = words.nth(1).unwrap_or_default().to_owned();
    Some(Toeprint { at, net, name })
}

/// `PRP name 'value' numbers`
fn property(line: &str) -> Option<(String, String)> {
    let (name, value, _) = quoted(line)?;
    let name = name.strip_prefix("PRP")?.trim();
    (!name.is_empty()).then(|| (name.to_owned(), value.trim().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_component_with_its_pins() {
        let text = "UNITS=MM\n@0 .comp_mount_type\n@1 .no_pop\n\
            CMP 3 110.0 -114.85 90 M X1 ASE-25.000MHZ;0=1,1;ID=7\nPRP Value '25 MHz, it's'\nPRP Description ''\n\
            TOP 0 108.9 -115.7 0.0 N 2 0 1\nTOP 1 1 1 0 N -1 0 2\n# CMP 1\nCPN any\n";
        let read = read(text, Units::Inch);
        assert_eq!((read.unread, read.has_bom), (0, true));
        let x1 = read.all[0].as_ref().unwrap();
        assert_eq!(x1.at, Pt::new(110_000_000, 114_850_000));
        assert_eq!((x1.package, x1.clockwise), (Some(3), 90.0));
        assert_eq!(
            (x1.reference.as_str(), x1.part.as_str()),
            ("X1", "ASE-25.000MHZ")
        );
        assert!(x1.is_left_out && x1.mounting == Mounting::Surface);
        assert_eq!(x1.properties[0].1, "25 MHz, it's");
        assert_eq!(x1.pins[0].net, Some(2));
        assert_eq!(x1.pins[0].name, "1");
        assert_eq!((x1.pins[1].net, x1.pins[1].name.as_str()), (None, "2"));
    }

    #[test]
    fn what_cannot_be_read_keeps_its_place() {
        let text = "TOP 0 1 1 0 N 0 0 1\nCMP 0 x 1 0 N R1 1k\nTOP 0 1 1 0 N 0 0 1\nCMP 0 1 1 0 N R2 1k\nTOP 0 1\nTOP 1 1 1 0 N 5 0 2\n";
        let read = read(text, Units::Mm);
        assert!(read.all[0].is_none());
        let r2 = read.all[1].as_ref().unwrap();
        assert_eq!((r2.pins.len(), r2.pins[1].net), (2, Some(5)));
        assert_eq!((read.unread, read.first_unread), (2, Some(2)));
    }
}
