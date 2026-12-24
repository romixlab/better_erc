//! The placeholder values of a board, in the groups that `BOM-5` and `BOM-6` report: both make the same groups, so a
//! finding of one folds into the other's

use super::order_codes;
use crate::Ctx;
use crate::meta::Severity;
use crate::placeholder::placeholder;
use erc_analysis::value::value_text;
use erc_model::{PartId, Provenance, VariantId, natural_cmp};
use std::collections::BTreeMap;

/// What is done with a part whose value is open
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Use {
    /// Fitted, and nothing says what to fit
    Unknown,
    /// Fitted by its order code, which says what is bought while the value does not
    Ordered,
    /// Not fitted in the variant checked, but in another one
    Elsewhere,
    /// Fitted in no variant
    Never,
}

impl Use {
    fn of(cx: &Ctx, part: PartId) -> Self {
        let board = cx.board();
        if cx.fitted(part) {
            return if order_codes(cx.view(), part).is_empty() {
                Self::Unknown
            } else {
                Self::Ordered
            };
        }
        let elsewhere = board.fitted(part, None)
            || (0..board.variants.len())
                .any(|v| board.fitted(part, Some(VariantId::from_index(v))));
        if elsewhere {
            Self::Elsewhere
        } else {
            Self::Never
        }
    }

    pub fn fitted(self) -> bool {
        matches!(self, Self::Unknown | Self::Ordered)
    }

    /// A board stops at a part that nothing says what to fit for; an order code still gets it built
    pub fn severity(self) -> Severity {
        match self {
            Self::Unknown | Self::Elsewhere => Severity::Error,
            Self::Ordered => Severity::Warning,
            Self::Never => Severity::Suggestion,
        }
    }
}

/// The parts with one placeholder text and one use
pub(super) struct Group {
    pub text: String,
    pub used: Use,
    /// In natural order of their designators
    pub parts: Vec<PartId>,
    /// Per part, in the same order: what the value is called and where it stands
    pub sources: Vec<(String, Provenance)>,
}

/// A part with what its value is called and where that stands
type Placed = (PartId, String, Provenance);

/// Every part with a placeholder value, grouped
pub(super) fn groups(cx: &Ctx) -> Vec<Group> {
    let board = cx.board();
    let mut found: BTreeMap<(Use, String), Vec<Placed>> = BTreeMap::new();
    for part in cx.components() {
        let Some(value) = value_text(cx.view(), part) else {
            continue;
        };
        if placeholder(&value.fact.value) {
            found
                .entry((Use::of(cx, part), value.fact.value.trim().to_owned()))
                .or_default()
                .push((part, value.label(), value.fact.source.clone()));
        }
    }
    found
        .into_iter()
        .map(|((used, text), mut parts)| {
            parts.sort_by(|a, b| {
                natural_cmp(&board.part(a.0).designator, &board.part(b.0).designator)
            });
            Group {
                text,
                used,
                parts: parts.iter().map(|p| p.0).collect(),
                sources: parts.into_iter().map(|p| (p.1, p.2)).collect(),
            }
        })
        .collect()
}
