//! `BOM` - BOM hygiene

mod bom_1;
mod bom_10;
mod bom_11;
mod bom_12;
mod bom_13;
mod bom_14;
mod bom_15;
mod bom_16;
mod bom_17;
mod bom_18;
mod bom_19;
mod bom_2;
mod bom_20;
mod bom_21;
mod bom_22;
mod bom_23;
mod bom_24;
pub(crate) mod bom_3;
mod bom_4;
mod bom_5;
mod bom_6;
mod bom_7;
mod bom_8;
mod bom_9;
mod bom_precision;
mod open_value;
mod written_value;

pub(crate) use bom_12::rounding_max_pct;
pub(crate) use erc_parts::mpn::mpns;

/// The MPNs of a part that name something to buy: a placeholder (`TBD`) does not
fn order_codes<'a>(view: erc_model::View<'a>, part: erc_model::PartId) -> Vec<&'a str> {
    mpns(view, part)
        .into_iter()
        .map(|(_, mpn)| mpn)
        .filter(|mpn| !crate::placeholder::placeholder(mpn))
        .collect()
}

/// What `check` finds on a test schematic: the fingerprints with their severity, sorted
#[cfg(test)]
fn judged(
    check: &'static dyn crate::Check,
    schematic: &str,
) -> Vec<(String, crate::meta::Severity)> {
    let report = crate::testing::report_with(check, schematic, &crate::RunOptions::default());
    let mut out: Vec<_> = report
        .findings
        .iter()
        .map(|f| (f.fingerprint.clone(), f.severity()))
        .collect();
    out.sort();
    out
}
