//! KiCad's own rule reports: what its ERC and DRC found on the design, read from the JSON files `kicad-cli` writes
//! (`sch erc --format json`, `pcb drc --format json`; schemas `erc.v1` and `drc.v1`). [`find`] says which files
//! belong to a design, and runs `kicad-cli` where the settings ask for it.

#[cfg(feature = "import")]
pub mod find;

use serde::Deserialize;
use std::fmt;

/// Which of KiCad's two rule checkers made a report
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Checker {
    /// The electrical rules check, on the sheets
    Erc,
    /// The design rules check, on the board
    Drc,
}

impl Checker {
    pub fn name(self) -> &'static str {
        match self {
            Checker::Erc => "ERC",
            Checker::Drc => "DRC",
        }
    }
}

impl fmt::Display for Checker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The reports of a design, and why others could not be had
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KicadReports {
    pub reports: Vec<RuleReport>,
    /// One sentence for each report that is there and not used, or that `kicad-cli` did not make
    pub gaps: Vec<String>,
}

/// One report of KiCad's ERC or DRC
#[derive(Clone, Debug, PartialEq)]
pub struct RuleReport {
    /// The report file as the settings name it, or `kicad-cli` for one made in this run
    pub file: String,
    pub checker: Checker,
    pub kicad_version: Option<String>,
    /// When it was made, as KiCad writes it: local time, without a zone in KiCad 10
    pub date: Option<String>,
    /// The sheet or board file it is about, when it says so
    pub source: Option<String>,
    /// The severities it lists; `None`: it does not say (KiCad 8)
    pub severities: Option<Vec<String>>,
    pub violations: Vec<Violation>,
    /// The design files that were saved after it
    pub newer: Vec<String>,
}

/// One violation of a rule
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// The rule's key (`unconnected_items`)
    pub rule: String,
    /// `error`, `warning`
    pub severity: String,
    pub description: String,
    /// Excluded in KiCad
    pub excluded: bool,
    pub items: Vec<ViolationItem>,
}

/// What a violation is about
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct ViolationItem {
    /// In the words of KiCad (`Pad 1 [/IN] of R1 on F.Cu`, `Symbol U1 Pin 6 [IO5, Passive, Line]`)
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub uuid: String,
}

/// The file as KiCad writes it: an ERC report has its violations by sheet, a DRC report in three lists
#[derive(Deserialize)]
struct Raw {
    #[serde(rename = "$schema")]
    schema: Option<String>,
    date: Option<String>,
    kicad_version: Option<String>,
    source: Option<String>,
    included_severities: Option<Vec<String>>,
    #[serde(default)]
    sheets: Vec<RawSheet>,
    #[serde(default)]
    violations: Vec<RawViolation>,
    #[serde(default)]
    unconnected_items: Vec<RawViolation>,
    #[serde(default)]
    schematic_parity: Vec<RawViolation>,
}

#[derive(Deserialize)]
struct RawSheet {
    #[serde(default)]
    violations: Vec<RawViolation>,
}

#[derive(Deserialize)]
struct RawViolation {
    #[serde(rename = "type")]
    rule: String,
    severity: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    excluded: bool,
    #[serde(default)]
    items: Vec<ViolationItem>,
}

/// Reads a report from its JSON text
///
/// # Errors
///
/// The text is no JSON report of KiCad's ERC or DRC; the message starts with `file`.
pub fn parse(file: &str, text: &str) -> Result<RuleReport, String> {
    let raw: Raw = serde_json::from_str(text)
        .map_err(|e| format!("{file} is no JSON report of KiCad's ERC or DRC: {e}"))?;
    let schema = raw.schema.as_deref().unwrap_or_default();
    let checker = if schema.contains("/erc.") {
        Checker::Erc
    } else if schema.contains("/drc.") {
        Checker::Drc
    } else {
        return Err(format!(
            "{file} does not name the schema of KiCad's ERC or DRC report"
        ));
    };
    let by_sheet = raw.sheets.into_iter().flat_map(|s| s.violations);
    let violations = by_sheet
        .chain(raw.violations)
        .chain(raw.unconnected_items)
        .chain(raw.schematic_parity)
        .map(|v| Violation {
            rule: v.rule,
            severity: v.severity,
            description: v.description,
            excluded: v.excluded,
            items: v.items,
        })
        .collect();
    Ok(RuleReport {
        file: file.to_owned(),
        checker,
        kicad_version: raw.kicad_version,
        date: raw.date,
        source: raw.source,
        severities: raw.included_severities,
        violations,
        newer: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRC: &str = r#"{
        "$schema": "https://schemas.kicad.org/drc.v1.json",
        "date": "2027-01-01T08:47:00", "kicad_version": "10.0.9", "source": "a.kicad_pcb",
        "included_severities": ["error", "warning", "exclusion"],
        "violations": [{"type": "clearance", "severity": "error", "excluded": true, "items": []}],
        "unconnected_items": [{"type": "unconnected_items", "severity": "error",
            "description": "Missing connection between items",
            "items": [{"description": "Pad 1 [/IN] of R1 on F.Cu", "pos": {"x": 1.0, "y": 2.0}, "uuid": "u1"}]}],
        "schematic_parity": [{"type": "net_conflict", "severity": "warning", "description": "d"}]
    }"#;

    #[test]
    fn a_drc_report_joins_its_three_lists() {
        let r = parse("a-drc.json", DRC).unwrap();
        assert_eq!(r.checker, Checker::Drc);
        assert_eq!(r.source.as_deref(), Some("a.kicad_pcb"));
        let rules: Vec<(&str, bool)> = r
            .violations
            .iter()
            .map(|v| (v.rule.as_str(), v.excluded))
            .collect();
        assert_eq!(
            rules,
            [
                ("clearance", true),
                ("unconnected_items", false),
                ("net_conflict", false)
            ]
        );
        assert_eq!(r.violations[1].items[0].uuid, "u1");
    }

    /// KiCad 8 names no severities
    #[test]
    fn an_erc_report_joins_its_sheets() {
        let text = r#"{"$schema": "https://schemas.kicad.org/erc.v1.json", "sheets": [
            {"path": "/", "violations": [{"type": "a", "severity": "error"}]},
            {"path": "/b/", "violations": [{"type": "b", "severity": "warning"}]}]}"#;
        let r = parse("a-erc.json", text).unwrap();
        assert_eq!((r.checker, r.violations.len()), (Checker::Erc, 2));
        assert_eq!(r.severities, None);
    }

    #[test]
    fn other_files_are_refused() {
        for text in ["", "{}", "[1]", r#"{"$schema": "https://example.com/x"}"#] {
            let e = parse("x.json", text).unwrap_err();
            assert!(e.starts_with("x.json"), "{e}");
        }
    }
}
