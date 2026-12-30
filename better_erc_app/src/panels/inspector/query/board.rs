//! What a board was read from.

use better_erc::model::Subject;
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::Selected;

#[derive(Debug)]
pub(crate) struct BoardFacts {
    pub item: Option<ItemRef>,
    pub name: String,
    pub project: String,
    /// Not the project's own, but one linked to it
    pub is_linked: bool,
    pub tool: String,
    pub version: Option<String>,
    pub files: Vec<String>,
    pub revision: Option<String>,
    pub sheets: usize,
    pub parts: usize,
    pub nets: usize,
}

pub(super) fn board_facts(selected: &Selected, subject: Subject) -> BoardFacts {
    let snapshot = &selected.snapshot;
    let id = subject.board();
    let board = snapshot.design.board(id);
    BoardFacts {
        item: snapshot.item(Subject::Board(id)),
        name: board.name.clone(),
        project: snapshot.project.to_string(),
        is_linked: id.index() >= snapshot.own_boards,
        tool: board.source.tool.clone(),
        version: board.source.version.clone(),
        files: board.source.files.clone(),
        revision: board.sheets.first().and_then(|s| s.rev.clone()),
        sheets: board.sheets.len(),
        parts: board.view(None).components().count(),
        nets: board.nets.len(),
    }
}
