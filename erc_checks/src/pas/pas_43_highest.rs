//! What `PAS-43` holds a passive against: the most that makers offer in each chip case size. Each table is read from
//! the part numbers of whole catalogues, not from one series.

use erc_analysis::package::CaseSize;

/// The documents the capacitor tables are read from
pub(super) const CAPACITOR_DOC: &str =
    "Murata GRM catalogue C02E (2020), TDK C series catalogue (31 Aug 2026), KEMET high voltage C0G and X7R (C1025 in CC101, 7 Jul 2016, tables 1A and 1B)";

/// The documents the inductor table is read from
pub(super) const INDUCTOR_DOC: &str = "Murata chip coil catalogue O05E-20, Taiyo Yuden LB, LBMF and LK series (2019), TDK MLG series";

/// The documents the resistor tables are read from
pub(super) const RESISTOR_DOC: &str = "Vishay CRCW-HP e3 (20043), WSLF (30193), Yageo PA (V.11), Susumu KRL, ROHM LTR, KOA RK73B";

/// A case size, and the largest capacitance in farads from each rated voltage down, the highest voltage first
type Row = (&'static str, &'static [(f64, f64)]);

/// Class 1 ceramics (C0G, U2J)
const CLASS_1: &[Row] = &[
    (
        "01005",
        &[
            (50.0, 1e-10),
            (25.0, 2.2e-10),
        ],
    ),
    (
        "0201",
        &[
            (100.0, 1e-10),
            (50.0, 1e-9),
        ],
    ),
    (
        "0402",
        &[
            (200.0, 3.3e-11),
            (100.0, 1e-9),
            (50.0, 8.2e-9),
            (35.0, 1e-8),
        ],
    ),
    (
        "0603",
        &[
            (250.0, 1e-10),
            (100.0, 3.9e-9),
            (50.0, 1e-8),
            (35.0, 1.8e-8),
            (10.0, 3.3e-8),
        ],
    ),
    (
        "0805",
        &[
            (1000.0, 2.7e-10),
            (630.0, 2.2e-9),
            (250.0, 1e-8),
            (100.0, 2.2e-8),
            (50.0, 4.7e-8),
            (10.0, 1e-7),
        ],
    ),
    (
        "1206",
        &[
            (2000.0, 2.7e-10),
            (1500.0, 5.6e-10),
            (1000.0, 1e-9),
            (630.0, 1e-8),
            (250.0, 2.2e-8),
            (100.0, 1e-7),
            (50.0, 2.2e-7),
        ],
    ),
    (
        "1210",
        &[
            (2000.0, 6.8e-10),
            (1500.0, 1.2e-9),
            (1000.0, 2.7e-9),
            (630.0, 3.3e-8),
            (50.0, 1e-7),
        ],
    ),
    (
        "1812",
        &[
            (3000.0, 3.9e-10),
            (2500.0, 6.8e-10),
            (2000.0, 1.5e-9),
            (1500.0, 2.7e-9),
            (1000.0, 5.6e-9),
            (630.0, 2.2e-8),
            (50.0, 2.2e-7),
        ],
    ),
    (
        "2220",
        &[
            (3000.0, 1e-9),
            (2500.0, 1.8e-9),
            (2000.0, 3.9e-9),
            (1500.0, 6.8e-9),
            (1000.0, 1.2e-8),
            (630.0, 4.7e-8),
        ],
    ),
];

/// Class 2 ceramics for 125 °C and more (X7R, X7S, X7T)
const TO_125_C: &[Row] = &[
    (
        "01005",
        &[
            (16.0, 1e-9),
            (10.0, 1.5e-9),
            (2.5, 4.7e-7),
        ],
    ),
    (
        "0201",
        &[
            (50.0, 2.2e-8),
            (35.0, 4.7e-8),
            (25.0, 1e-7),
            (6.3, 1e-6),
            (4.0, 2.2e-6),
        ],
    ),
    (
        "0402",
        &[
            (100.0, 4.7e-9),
            (75.0, 2.2e-7),
            (50.0, 4.7e-7),
            (16.0, 2.2e-6),
        ],
    ),
    (
        "0603",
        &[
            (1000.0, 1e-9),
            (630.0, 1.5e-9),
            (500.0, 3.9e-9),
            (100.0, 1e-7),
            (75.0, 1e-6),
            (25.0, 2.2e-6),
            (16.0, 4.7e-6),
            (10.0, 1e-5),
        ],
    ),
    (
        "0805",
        &[
            (1000.0, 5.6e-9),
            (630.0, 1.2e-8),
            (500.0, 2.2e-8),
            (100.0, 1e-6),
            (50.0, 4.7e-6),
            (25.0, 1e-5),
            (10.0, 2.2e-5),
        ],
    ),
    (
        "1206",
        &[
            (2000.0, 2.2e-9),
            (1500.0, 1e-8),
            (1000.0, 2.2e-8),
            (630.0, 3.3e-8),
            (500.0, 6.8e-8),
            (100.0, 4.7e-6),
            (50.0, 1e-5),
            (25.0, 2.2e-5),
            (6.3, 4.7e-5),
            (4.0, 1e-4),
        ],
    ),
    (
        "1210",
        &[
            (2000.0, 6.8e-9),
            (1500.0, 3.9e-8),
            (1000.0, 6.8e-8),
            (630.0, 1e-7),
            (500.0, 1.5e-7),
            (100.0, 1e-5),
            (50.0, 2.2e-5),
            (25.0, 4.7e-5),
            (10.0, 1e-4),
            (2.5, 2.2e-4),
        ],
    ),
    (
        "1812",
        &[
            (3000.0, 1.2e-9),
            (2500.0, 4.7e-9),
            (2000.0, 1e-8),
            (1500.0, 3.3e-8),
            (1000.0, 1e-7),
            (630.0, 1.5e-7),
            (500.0, 3.3e-7),
            (250.0, 4.7e-7),
            (50.0, 6.8e-6),
            (25.0, 2.2e-5),
            (16.0, 3.3e-5),
        ],
    ),
    (
        "2220",
        &[
            (3000.0, 1.5e-8),
            (2000.0, 2.2e-8),
            (1500.0, 8.2e-8),
            (1000.0, 1.2e-7),
            (630.0, 3.3e-7),
            (500.0, 4.7e-7),
            (250.0, 1e-6),
            (50.0, 2.2e-5),
            (35.0, 4.7e-5),
        ],
    ),
];

/// Ceramics of any dielectric
const ANY_CERAMIC: &[Row] = &[
    (
        "01005",
        &[
            (50.0, 1e-10),
            (25.0, 2.2e-10),
            (16.0, 1e-8),
            (10.0, 1e-7),
            (6.3, 4.7e-7),
        ],
    ),
    (
        "0201",
        &[
            (100.0, 1e-10),
            (50.0, 2.2e-8),
            (35.0, 1e-7),
            (25.0, 2.2e-7),
            (16.0, 2.2e-6),
            (6.3, 4.7e-6),
        ],
    ),
    (
        "0402",
        &[
            (200.0, 3.3e-11),
            (100.0, 1e-7),
            (75.0, 2.2e-7),
            (50.0, 1e-6),
            (35.0, 2.2e-6),
            (10.0, 2.2e-5),
        ],
    ),
    (
        "0603",
        &[
            (1000.0, 1e-9),
            (630.0, 1.5e-9),
            (500.0, 3.9e-9),
            (100.0, 1e-7),
            (75.0, 1e-6),
            (50.0, 2.2e-6),
            (35.0, 1e-5),
            (10.0, 2.2e-5),
            (6.3, 4.7e-5),
        ],
    ),
    (
        "0805",
        &[
            (1000.0, 5.6e-9),
            (630.0, 1.2e-8),
            (500.0, 2.2e-8),
            (100.0, 1e-6),
            (50.0, 1e-5),
            (35.0, 2.2e-5),
            (10.0, 4.7e-5),
            (6.3, 1e-4),
        ],
    ),
    (
        "1206",
        &[
            (2000.0, 2.2e-9),
            (1500.0, 1e-8),
            (1000.0, 2.2e-8),
            (630.0, 3.3e-8),
            (500.0, 6.8e-8),
            (100.0, 4.7e-6),
            (50.0, 1e-5),
            (35.0, 2.2e-5),
            (25.0, 4.7e-5),
            (10.0, 1e-4),
            (6.3, 2.2e-4),
        ],
    ),
    (
        "1210",
        &[
            (2000.0, 6.8e-9),
            (1500.0, 3.9e-8),
            (1000.0, 6.8e-8),
            (630.0, 1e-7),
            (500.0, 1.5e-7),
            (100.0, 1e-5),
            (50.0, 2.2e-5),
            (25.0, 4.7e-5),
            (10.0, 1e-4),
            (6.3, 2.2e-4),
            (4.0, 3.3e-4),
        ],
    ),
    (
        "1812",
        &[
            (3000.0, 1.2e-9),
            (2500.0, 4.7e-9),
            (2000.0, 1e-8),
            (1500.0, 3.3e-8),
            (1000.0, 1e-7),
            (630.0, 1.5e-7),
            (500.0, 3.3e-7),
            (250.0, 4.7e-7),
            (50.0, 6.8e-6),
            (25.0, 2.2e-5),
            (16.0, 3.3e-5),
            (10.0, 1e-4),
        ],
    ),
    (
        "2220",
        &[
            (3000.0, 1.5e-8),
            (2000.0, 2.2e-8),
            (1500.0, 8.2e-8),
            (1000.0, 1.2e-7),
            (630.0, 3.3e-7),
            (500.0, 4.7e-7),
            (250.0, 1e-6),
            (50.0, 2.2e-5),
            (35.0, 4.7e-5),
            (10.0, 1e-4),
        ],
    ),
];

/// The largest inductance in henries of each case size: MLG0603, LK1005, LBMF1608, LB2012, LB2518 and LB3218, LQH43,
/// LQH55
const INDUCTORS: &[(&str, f64)] = &[
    ("0201", 180e-9),
    ("0402", 2.2e-6),
    ("0603", 47e-6),
    ("0805", 100e-6),
    ("1008", 1e-3),
    ("1812", 2.2e-3),
    ("2220", 10e-3),
];

/// The highest power rating in watts of each case size, for a shunt of up to [`SHUNT_OHMS_MAX`] and for any other
/// resistor. The ratings at a fixed temperature of the terminals count too.
const RESISTORS: &[(&str, f64, f64)] = &[
    ("01005", 0.0625, 0.03),
    ("0201", 0.2, 0.05),
    ("0402", 0.3333, 0.33),
    ("0603", 0.75, 0.75),
    ("0805", 1.5, 1.5),
    ("1206", 1.5, 1.5),
    ("1210", 2.5, 2.5),
    ("2010", 2.0, 2.0),
    ("2512", 10.0, 3.0),
];

/// The highest resistance of the metal shunts in [`RESISTORS`], ohms
const SHUNT_OHMS_MAX: f64 = 0.5;

/// The dielectrics a table holds
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ceramic {
    /// C0G, U2J
    Class1,
    /// X7R, X7S, X7T and those for more than 125 °C
    To125C,
    /// Any other, or not known
    Any,
}

/// Whether a table's row is for the case or a smaller one: what a small case holds, a larger one can too
fn fits(row: &str, case: CaseSize) -> bool {
    CaseSize::parse(row).is_some_and(|size| size <= case)
}

/// The largest capacitance of a ceramic capacitor in a case, in farads, at a rated voltage where it states one. `None`
/// for a case smaller than each in the table, and for a voltage above each: a series for higher voltages may exist.
pub(super) fn capacitor(case: CaseSize, ceramic: Ceramic, volts: Option<f64>) -> Option<f64> {
    let table = match ceramic {
        Ceramic::Class1 => CLASS_1,
        Ceramic::To125C => TO_125_C,
        Ceramic::Any => ANY_CERAMIC,
    };
    let wanted = volts.unwrap_or(0.0);
    table
        .iter()
        .filter(|(size, _)| fits(size, case))
        .flat_map(|(_, steps)| *steps)
        .filter(|(volts, _)| *volts >= wanted)
        .map(|(_, farads)| *farads)
        .reduce(f64::max)
}

/// The largest inductance in a case, henries
pub(super) fn inductor(case: CaseSize) -> Option<f64> {
    INDUCTORS
        .iter()
        .filter(|(size, _)| fits(size, case))
        .map(|(_, henries)| *henries)
        .reduce(f64::max)
}

/// The highest power rating of a resistor in a case, watts; the higher one where its resistance is not known
pub(super) fn resistor(case: CaseSize, ohms: Option<f64>) -> Option<f64> {
    let is_shunt = ohms.is_none_or(|ohms| ohms <= SHUNT_OHMS_MAX);
    RESISTORS
        .iter()
        .filter(|(size, _, _)| fits(size, case))
        .map(|(_, shunt, other)| if is_shunt { *shunt } else { *other })
        .reduce(f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case(code: &str) -> CaseSize {
        CaseSize::parse(code).unwrap()
    }

    #[test]
    fn every_row_is_a_case_in_order() {
        for table in [CLASS_1, TO_125_C, ANY_CERAMIC] {
            let sizes: Vec<CaseSize> = table.iter().map(|(size, _)| case(size)).collect();
            assert!(sizes.windows(2).all(|w| w[0] < w[1]));
            for (size, steps) in table {
                let falls = |w: &[(f64, f64)]| w[0].0 > w[1].0 && w[0].1 < w[1].1;
                assert!(steps.windows(2).all(falls), "{size}");
            }
        }
        assert!(INDUCTORS.iter().all(|(s, _)| CaseSize::parse(s).is_some()));
        assert!(RESISTORS.iter().all(|(s, ..)| CaseSize::parse(s).is_some()));
    }

    #[test]
    fn capacitors_by_voltage() {
        let most = |size, ceramic, volts| capacitor(case(size), ceramic, volts);
        assert_eq!(most("0402", Ceramic::To125C, Some(50.0)), Some(4.7e-7));
        // The next voltage above the one asked for
        assert_eq!(most("0402", Ceramic::To125C, Some(60.0)), Some(2.2e-7));
        assert_eq!(most("0402", Ceramic::Any, None), Some(2.2e-5));
        // High-voltage series: 1 nF at 2 kV in 1206 exists
        assert_eq!(most("1206", Ceramic::To125C, Some(2000.0)), Some(2.2e-9));
        // No statement above the highest voltage of the table
        assert_eq!(most("0402", Ceramic::Class1, Some(500.0)), None);
        // A case without a row of its own has what the next smaller one has
        assert_eq!(most("1008", Ceramic::Any, None), Some(1e-4));
    }

    #[test]
    fn resistors_and_inductors() {
        assert_eq!(resistor(case("2512"), Some(0.001)), Some(10.0));
        assert_eq!(resistor(case("2512"), Some(100.0)), Some(3.0));
        assert_eq!(inductor(case("1206")), Some(1e-3));
        assert_eq!(inductor(case("01005")), None);
    }
}
