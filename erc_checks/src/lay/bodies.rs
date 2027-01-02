//! The bodies of the parts of a board, for a file that states no pads

use crate::Ctx;
use erc_analysis::board::body::Body;
use erc_model::PartId;
use erc_model::layout::{Footprint, Layout};

/// The body of a part: its size from the part data, else from its package name ([`Body::of`])
pub(super) fn body(cx: &Ctx, layout: &Layout, part: PartId, f: &Footprint) -> Option<Body> {
    let figures = cx.part_data().get(part).map(|e| &e.data.figures);
    let figures = figures.and_then(|f| Some([f.get("body_length")?, f.get("body_width")?]));
    Body::of(layout, f, figures)
}
