//! The block diagram of a design (TOOL-31), the library side of `berc blocks`: the diagram of the Blocks page of the
//! app, as text and JSON.

use crate::states::snapshot;
use crate::workspace::Selection;
use crate::workspace::query::{Block, BlockDiagram, BlockId, BlockOptions};
use crate::workspace::states::ProjectState;
use erc_checks::{CheckError, Project};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::path::Path;

mod text;

/// The version of the JSON shape; a reader tolerates fields it does not know
pub const SCHEMA_VERSION: u32 = 1;

/// An opened design to draw as blocks, with its linked boards
#[derive(Debug)]
pub struct Blocks(Selection);

/// What `berc blocks` shows
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlocksReport {
    pub schema: u32,
    #[serde(flatten)]
    pub diagram: BlockDiagram,
}

/// No block of the diagram has this id or title, or several have the title
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoSuchBlock {
    pub name: String,
    /// The titles there are, or the ids to choose from
    pub known: Vec<String>,
}

impl fmt::Display for NoSuchBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let known = self.known.join(", ");
        write!(f, "{} names no single block; there are: {known}", self.name)
    }
}

impl std::error::Error for NoSuchBlock {}

impl Blocks {
    /// Opens the design at `path`, with the parts that `variant` fits
    ///
    /// # Errors
    ///
    /// The design does not open, or has no such variant.
    pub fn open(path: &Path, variant: Option<&str>) -> Result<Self, CheckError> {
        Self::of(Project::open(path)?, variant)
    }

    /// The blocks of an opened design, with the parts that `variant` fits
    ///
    /// # Errors
    ///
    /// The design has no such variant.
    pub fn of(project: Project, variant: Option<&str>) -> Result<Self, CheckError> {
        let snapshot = snapshot(project, variant)?;
        Ok(Self(Selection::of_product(
            snapshot,
            ProjectState::default(),
        )))
    }

    /// `options` with the blocks opened that `names` say by id or title, each in the diagram the earlier ones give
    ///
    /// # Errors
    ///
    /// A name fits no block, or more than one.
    pub fn opened(
        &self,
        mut options: BlockOptions,
        names: &[String],
    ) -> Result<BlockOptions, NoSuchBlock> {
        for name in names {
            let diagram = self.diagram(&options);
            let fits = |b: &&Block| b.id.as_str() == name || b.title == *name;
            let ids: Vec<&BlockId> = { &diagram.blocks }
                .iter()
                .filter(fits)
                .map(|b| &b.id)
                .collect();
            match ids.as_slice() {
                [id] => options.open.insert(BlockId::clone(id)),
                [] => {
                    let known = diagram.blocks.iter().map(|b| b.title.clone());
                    return Err(NoSuchBlock {
                        name: name.clone(),
                        known: known.collect(),
                    });
                }
                several => {
                    return Err(NoSuchBlock {
                        name: name.clone(),
                        known: several.iter().map(ToString::to_string).collect(),
                    });
                }
            };
        }
        Ok(options)
    }

    /// The diagram
    pub fn report(&self, options: &BlockOptions) -> BlocksReport {
        BlocksReport {
            schema: SCHEMA_VERSION,
            diagram: self.diagram(options),
        }
    }

    fn diagram(&self, options: &BlockOptions) -> BlockDiagram {
        let mut diagrams = self.0.blocks(options);
        diagrams.pop().expect("one design is one diagram")
    }
}
