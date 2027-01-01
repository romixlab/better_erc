//! `LAY` - layout, placement and fabrication, on the board file as [`erc_model::layout::Layout`] keeps it

mod bodies;
mod lay_1;
mod lay_10;
mod lay_11;
mod lay_12;
mod lay_13;
mod lay_14;
mod lay_15;
mod lay_16;
mod lay_16_flow;
mod lay_17;
mod lay_18;
mod lay_19;
mod lay_1_listed;
mod lay_2;
mod lay_20;
mod lay_21;
mod lay_22;
mod lay_23;
mod lay_24;
pub(crate) mod lay_25;
mod lay_26;
mod lay_27;
mod lay_28;
mod lay_29;
mod lay_3;
mod lay_35;
mod lay_36;
mod lay_33;
mod lay_34;
mod lay_31;
mod lay_32;
mod lay_4;
mod lay_41;
pub(crate) mod lay_38;
mod lay_4;
mod lay_47;
mod lay_30;
mod lay_39;
mod lay_4;
mod lay_42;
mod lay_37;
mod lay_4;
mod lay_46;
mod lay_40;
mod lay_43;
mod lay_44;
mod lay_45;
mod lay_5;
mod lay_6;
pub(crate) mod lay_6_marks;
mod lay_7;
mod lay_8;
mod lay_9;

use erc_analysis::board::{NM_PER_MM, distance};
use erc_model::layout::Side;

/// How messages name a side
fn side_name(side: Side) -> &'static str {
    match side {
        Side::Front => "top",
        Side::Back => "bottom",
    }
}
