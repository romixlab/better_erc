//! What the Blocks page asks for. The answer is the library's own, the same that `berc blocks` prints.

use crate::session::Query;
use better_erc::workspace::Selection;
use better_erc::workspace::query::{BlockDiagram, BlockOptions};

/// The block diagram of each project in scope, with these blocks open
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlocksQuery(pub BlockOptions);

impl Query for BlocksQuery {
    type Answer = Vec<BlockDiagram>;

    fn run(&self, on: &Selection) -> Vec<BlockDiagram> {
        on.blocks(&self.0)
    }
}
