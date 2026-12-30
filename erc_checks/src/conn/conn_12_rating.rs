//! What a connector is rated for: its voltage, for `CONN-12` and `RATE-19`, and the current of one contact, for
//! `CONN-6` and `CONN-11`

use crate::Ctx;
use crate::project_file::nets::toml_key;
use crate::rate::rate_17_capacitors::{RatedVoltage, listed_voltage};
use erc_model::{PartId, Provenance};

/// The rated voltage of a connector: `connectors.REF.rated_voltage` of the project file, else the lowest the parts
/// snapshot has for its MPNs
pub(crate) fn connector_voltage(cx: &Ctx, part: PartId) -> Option<RatedVoltage> {
    let reference = &cx.board().part(part).designator;
    let stated = cx
        .config()
        .connectors
        .get(reference)
        .and_then(|facts| facts.rated_voltage);
    match stated {
        Some(volts) => Some(RatedVoltage {
            volts,
            name: "rated_voltage".to_owned(),
            source: connector_fact(cx, part, "rated_voltage"),
        }),
        None => listed_voltage(cx, part),
    }
}

/// Where the project file states the fact `key` of a connector
pub(crate) fn connector_fact(cx: &Ctx, part: PartId, key: &str) -> Provenance {
    Provenance::ProjectFile {
        file: cx.config().file.clone().unwrap_or_default(),
        key: format!(
            "connectors.{}.{key}",
            toml_key(&cx.board().part(part).designator)
        ),
    }
}

/// The part data figure for the current of one contact
const CONTACT_CURRENT: &str = "contact_current";

/// The current one contact of a connector is rated for
pub(crate) struct ContactRating {
    pub amperes: f64,
    pub source: Provenance,
}

/// The rating of a contact: `connectors.REF.contact_current` of the project file, else the figure in the part data
pub(crate) fn contact_rating(cx: &Ctx, part: PartId) -> Option<ContactRating> {
    let reference = &cx.board().part(part).designator;
    let stated = cx
        .config()
        .connectors
        .get(reference)
        .and_then(|facts| facts.contact_current);
    if let Some(amperes) = stated {
        return Some(ContactRating {
            amperes,
            source: connector_fact(cx, part, CONTACT_CURRENT),
        });
    }
    let entry = cx.part_data().get(part)?;
    Some(ContactRating {
        amperes: entry.data.figures.get(CONTACT_CURRENT)?.max?,
        source: Provenance::PartDb {
            file: entry.file.clone(),
            entry: entry.entry.clone(),
        },
    })
}
