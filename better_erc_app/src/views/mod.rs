//! The views, one module each. A view registers itself with the shell's menus.

mod agent;
pub(crate) mod blocks;
pub(crate) mod boards;
pub(crate) mod buses;
mod calc;
pub(crate) mod circuit;
pub(crate) mod compare;
pub(crate) mod findings;
pub(crate) mod mcu;
pub(crate) mod nets;
pub(crate) mod parts;
pub(crate) mod power;
pub(crate) mod review;
pub(crate) mod sheets;
pub(crate) mod states;
pub(crate) mod trace;

pub use agent::AgentView;
pub use blocks::{BlocksFilter, BlocksQuery, BlocksView};
pub use boards::{BoardsFilter, BoardsQuery, BoardsView};
pub use buses::{BusesFilter, BusesQuery, BusesView};
pub use calc::{CalcQuery, CalcView};
pub(crate) use calc::{Sections, members};
pub use circuit::CircuitView;
pub use compare::{
    CompareFilter, CompareFindingsQuery, CompareQuery, CompareView, FindingRows, RowChange,
};
pub use findings::{FindingsFilter, FindingsQuery, FindingsView};
pub(crate) use mcu::role_name;
pub use mcu::{McuFilter, McuQuery, McuView};
pub use nets::{NetsFilter, NetsQuery, NetsView};
pub(crate) use parts::sheet;
pub use parts::{PartsFilter, PartsQuery, PartsView};
pub use power::{PowerFilter, PowerView};
pub use review::{ReviewFilter, ReviewQuery, ReviewRow, ReviewView, Reviewed};
pub use sheets::{SheetsFilter, SheetsQuery, SheetsView};
pub use states::StatesView;
pub use trace::{TraceFilter, TraceQuery, TraceView};
