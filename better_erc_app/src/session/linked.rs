//! The boards a design links, opened as projects of their own behind it (APP-14).
//!
//! A design that the person opened offers the file of each board it links once: it opens as a project unless one shows
//! it already. What was offered is saved with the design, so a tab that the person closes stays closed. A project
//! opened this way offers nothing itself, so two designs that link each other open no more than each other.

use super::{SavedProject, Session, lock};
use better_erc::model::BoardId;
use better_erc::workspace::{ProjectName, Scope, Snapshot, design_file};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What a project has to do with the boards that designs link
#[derive(Clone, Debug, Default)]
pub(super) struct Links {
    /// The file that stands for its design, as [`Snapshot::board_source`] gives it; `None` when there is no such file
    file: Option<PathBuf>,
    /// The files of linked boards that it offered to open
    pub(super) offered: BTreeSet<PathBuf>,
    /// The design whose link opened it; `None` for one that the person opened
    pub(super) opened_by: Option<ProjectName>,
    /// The generation whose boards were looked at, and whether the setting was on then
    looked_at: Option<(u64, bool)>,
}

impl Links {
    pub(super) fn new(
        path: &Path,
        offered: BTreeSet<PathBuf>,
        opened_by: Option<ProjectName>,
    ) -> Links {
        Links {
            file: design_file(path),
            offered,
            opened_by,
            looked_at: None,
        }
    }
}

/// Whether the boards that a design links have projects of their own
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LinkedTabs {
    /// The design was not read yet
    Unread,
    /// It links no board
    NoLinks,
    /// Each of them is open
    AllOpen,
    /// One of them or more is not open
    SomeClosed,
}

/// The files of the boards that a design links, straight or through another one, each once
fn linked_files(snapshot: &Snapshot) -> Vec<PathBuf> {
    let own = snapshot.board_source(BoardId::from_index(0));
    let boards = (0..snapshot.design.boards.len()).map(BoardId::from_index);
    let linked = boards.filter(|board| !snapshot.is_own(*board));
    let mut files: Vec<PathBuf> = Vec::new();
    for file in linked.filter_map(|board| snapshot.board_source(board)) {
        if Some(file) != own && !files.iter().any(|known| known == file) {
            files.push(file.to_path_buf());
        }
    }
    files
}

impl Session {
    /// Opens the boards that a design links and has not offered yet, once each load of it is there. The app calls it
    /// every frame.
    pub(crate) fn offer_linked(&self) {
        let opens = self.opens_linked();
        for project in self.workspace().projects() {
            let Some(generation) = project.generation else {
                continue;
            };
            let is_known = lock(&self.0.opened)
                .get(&project.name)
                .is_none_or(|o| o.links.looked_at == Some((generation, opens)));
            if is_known {
                continue;
            }
            let Some(snapshot) = self.workspace().snapshot(&project.name) else {
                continue;
            };
            let mut new = linked_files(&snapshot);
            if let Some(opened) = lock(&self.0.opened).get_mut(&project.name) {
                let links = &mut opened.links;
                links.looked_at = Some((snapshot.generation, opens));
                if let Some(file) = snapshot.board_source(BoardId::from_index(0)) {
                    links.file = Some(file.to_path_buf());
                }
                if !opens || links.opened_by.is_some() {
                    continue;
                }
                new.retain(|file| links.offered.insert(file.clone()));
            } else {
                continue;
            }
            self.open_behind(&project.name, new);
        }
    }

    /// Opens every board that a design links and that is not open, also those whose tabs were closed
    pub(super) fn open_linked(&self, design: &ProjectName) {
        let Some(snapshot) = self.workspace().snapshot(design) else {
            return;
        };
        let files = linked_files(&snapshot);
        if let Some(opened) = lock(&self.0.opened).get_mut(design) {
            opened.links.offered.extend(files.iter().cloned());
        }
        self.open_behind(design, files);
    }

    /// Opens those of `files` that no project shows; what is in front stays there
    fn open_behind(&self, design: &ProjectName, files: Vec<PathBuf>) {
        for file in files {
            if self.is_file_open(&file) {
                continue;
            }
            let project = SavedProject {
                path: file,
                opened_by: Some(design.clone()),
                ..SavedProject::default()
            };
            self.add(project, false);
        }
    }

    fn is_file_open(&self, file: &Path) -> bool {
        let opened = lock(&self.0.opened);
        opened
            .values()
            .any(|o| o.links.file.as_deref() == Some(file))
    }

    /// Whether the boards that a design links are open
    pub(crate) fn linked_tabs(&self, design: &ProjectName) -> LinkedTabs {
        let Some(snapshot) = self.workspace().snapshot(design) else {
            return LinkedTabs::Unread;
        };
        let files = linked_files(&snapshot);
        if files.is_empty() {
            LinkedTabs::NoLinks
        } else if files.iter().all(|file| self.is_file_open(file)) {
            LinkedTabs::AllOpen
        } else {
            LinkedTabs::SomeClosed
        }
    }

    /// The design whose link opened a project; `None` for one that the person opened
    pub fn opened_by(&self, project: &ProjectName) -> Option<ProjectName> {
        lock(&self.0.opened).get(project)?.links.opened_by.clone()
    }

    /// Brings the project of a linked board to the front when the person opens the design at `path` by hand and that
    /// project shows it. It counts as opened by the person from then on, so it offers its own boards.
    pub(super) fn take_over(&self, path: &Path) -> Option<ProjectName> {
        let file = design_file(path)?;
        let mut opened = lock(&self.0.opened);
        let (name, project) = opened
            .iter_mut()
            .find(|(_, o)| o.links.opened_by.is_some() && o.links.file.as_ref() == Some(&file))?;
        project.links.opened_by = None;
        project.links.looked_at = None;
        let name = name.clone();
        drop(opened);
        lock(&self.0.focus).set_scope(Scope::System(name.clone()));
        Some(name)
    }

    /// Whether the boards that a design links open as projects
    pub fn opens_linked(&self) -> bool {
        *lock(&self.0.open_linked)
    }

    /// Sets whether they open. Turned on, it opens those of the designs that are open too.
    pub fn set_opens_linked(&self, opens: bool) {
        *lock(&self.0.open_linked) = opens;
    }
}
