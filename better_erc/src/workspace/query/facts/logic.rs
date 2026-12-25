//! The levels of the logic families at a part's own supply, from the signal level database.

use crate::workspace::query::On;
use erc_levels::{Corner, Database, Env, Family, Level};
use erc_model::class::LogicFamily;
use erc_model::{NetId, PartClass, PartId};

/// How far a supply may be from the one a family's levels are given at, as a share of it
const SUPPLY_APART_MAX: f64 = 0.1;

/// What a logic part guarantees at its outputs and asks for at its inputs
#[derive(Clone, Debug, PartialEq)]
pub struct LogicLevels {
    /// `74LVC at 3.3 V`
    pub family: String,
    /// The document the levels are from
    pub doc: String,
    /// The lowest voltage an input takes as high, V
    pub vih: Option<f64>,
    /// The highest voltage an input takes as low, V
    pub vil: Option<f64>,
    /// The lowest high level of an output, by load
    pub voh: Vec<OutputLevel>,
    /// The highest low level of an output, by load
    pub vol: Vec<OutputLevel>,
}

/// The level of an output at a load
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputLevel {
    pub volts: f64,
    /// The load current as a magnitude, A
    pub amps: Option<f64>,
}

impl On<'_> {
    /// The levels of a logic part on `supply`; `None` for a part of no known logic family, else why they are not known
    pub(super) fn logic_levels(
        &self,
        part: PartId,
        supply: Option<NetId>,
    ) -> Option<Result<LogicLevels, String>> {
        let class = self.circuit.analyses.classes.get(part);
        let PartClass::Logic {
            family: Some(family),
        } = class
        else {
            return None;
        };
        let volts = supply.and_then(|net| Some(self.voltage(net)?.0.nominal));
        Some(match volts {
            None => Err("The voltage of its supply is not known, and the levels go with it".into()),
            Some(volts) => levels_at(family, volts),
        })
    }
}

/// The name of the family in the signal level database
fn group(family: LogicFamily) -> &'static str {
    match family {
        LogicFamily::Hc => "74HC",
        LogicFamily::Hct => "74HCT",
        LogicFamily::Ahc => "74AHC",
        LogicFamily::Ahct => "74AHCT",
        LogicFamily::Lvc => "74LVC",
        LogicFamily::Lv => "74LV",
        LogicFamily::Avc => "74AVC",
        LogicFamily::Auc => "74AUC",
        LogicFamily::Ac => "74AC",
        LogicFamily::Act => "74ACT",
    }
}

fn levels_at(family: LogicFamily, volts: f64) -> Result<LogicLevels, String> {
    let group = group(family);
    let mut families = Database::builtin().group(group).peekable();
    if families.peek().is_none() {
        return Err(format!("The signal level database has no {group}"));
    }
    let fits = families.find_map(|(_, f)| Some((f, vcc_of(f, volts)?)));
    let (found, vcc) = fits.ok_or_else(|| {
        format!("The signal level database has no levels of {group} at {volts} V")
    })?;
    let mut env = found.env(Corner::Typ)?;
    let supply = env.get_mut(vcc).ok_or("the family names no supply")?;
    *supply = exact_volts(volts)?;
    let limits = |param: &'static str| limits(found, param, volts, &env);
    let outputs = |param: &'static str, limit: usize| -> Result<Vec<OutputLevel>, String> {
        let rows = limits(param)?.into_iter();
        let rows = rows.filter_map(|(level, limits)| {
            Some(OutputLevel {
                volts: limits[limit]?,
                amps: level.iout_ma.map(|i| (i.get() * 1e-3).abs()),
            })
        });
        Ok(rows.collect())
    };
    let input = |param: &'static str, limit: usize| -> Result<Option<f64>, String> {
        Ok(limits(param)?.into_iter().find_map(|(_, l)| l[limit]))
    };
    Ok(LogicLevels {
        family: found.name.clone(),
        doc: found
            .standard
            .clone()
            .unwrap_or_else(|| found.source.doc.clone()),
        vih: input("VIH", 0)?,
        vil: input("VIL", 2)?,
        voh: outputs("VOH", 0)?,
        vol: outputs("VOL", 2)?,
    })
}

/// A level of the database with its least, typical and highest value at the supply
type InRange<'f> = (&'f Level, [Option<f64>; 3]);

/// The rows of a parameter at a supply of `volts`, each with its least, typical and greatest level
fn limits<'f>(
    family: &'f Family,
    param: &'f str,
    volts: f64,
    env: &Env,
) -> Result<Vec<InRange<'f>>, String> {
    let is_here = |l: &&Level| {
        let at = l.vsupply.map(|v| v.get());
        let at_supply = at.is_none_or(|at| (at - volts).abs() <= SUPPLY_APART_MAX * volts);
        // Rows of another temperature range than the family's stand beside those of the family
        l.temp_c.is_none() && l.t_c.is_none() && at_supply
    };
    let mut out = Vec::new();
    for level in family.levels(param).filter(is_here) {
        if let Some(limits) = level.volts(env)? {
            out.push((level, limits.map(|v| v.map(|v| v.get()))));
        }
    }
    Ok(out)
}

fn exact_volts(volts: f64) -> Result<erc_levels::Volts, String> {
    erc_levels::Volts::try_new(volts).map_err(|e| e.to_string())
}

/// The name of the family's supply when `volts` is within its range, or near the one voltage it is given at
fn vcc_of(family: &Family, volts: f64) -> Option<&str> {
    let supply = family.supply.first()?;
    let at = |corner| {
        let env = family.env(corner).ok()?;
        env.get(&supply.name).map(|v| v.get())
    };
    let (min, max) = (at(Corner::Min)?, at(Corner::Max)?);
    let is_in = if min < max {
        (min..=max).contains(&volts)
    } else {
        (volts - min).abs() <= SUPPLY_APART_MAX * min
    };
    is_in.then_some(supply.name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_has_its_levels_at_the_supply_of_the_part() {
        let lvc = levels_at(LogicFamily::Lvc, 3.3).unwrap();
        assert_eq!((lvc.vih, lvc.vil), (Some(2.0), Some(0.8)));
        // VCC - 0.2 V at the supply of the part, with next to no load
        let light = lvc.voh[0];
        assert!((light.volts - 3.1).abs() < 1e-9, "{light:?}");
        assert!(
            light.amps.is_some_and(|a| (a - 1e-4).abs() < 1e-12),
            "{light:?}"
        );
    }

    #[test]
    fn what_the_database_lacks_is_said() {
        let none = levels_at(LogicFamily::Ahc, 3.3).unwrap_err();
        assert_eq!(none, "The signal level database has no 74AHC");
        let other = levels_at(LogicFamily::Hct, 3.3).unwrap_err();
        assert_eq!(
            other,
            "The signal level database has no levels of 74HCT at 3.3 V"
        );
    }
}
