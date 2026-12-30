//! The list of open projects as the app keeps it between two runs.

use super::PageFilters;
use better_erc::diff::revision::Revision;
use better_erc::workspace::ProjectName;
use better_erc::workspace::states::ProjectState;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Where the list is in the app's storage
const KEY: &str = "open_projects";
/// Where it is whether the pages show their panels
const PAGE_PANEL_KEY: &str = "page_panel";
/// Where it is whether the boards that a design links open as projects
const OPEN_LINKED_KEY: &str = "open_linked_boards";

/// An open project as the next session opens it again
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedProject {
    pub path: PathBuf,
    /// The other files of a design whose files were picked one by one
    #[serde(default)]
    pub others: Vec<PathBuf>,
    /// The name it went by, so that saved items still name it
    #[serde(default)]
    pub name: Option<ProjectName>,
    /// The state of the product it is shown in
    #[serde(default)]
    pub state: ProjectState,
    /// Its tab was in front
    #[serde(default)]
    pub in_front: bool,
    /// What its pages are filtered by; a filter of another version of the app is dropped
    #[serde(default, deserialize_with = "readable")]
    pub filters: PageFilters,
    /// What the Compare page compares it with
    #[serde(default)]
    pub older: Option<Revision>,
    /// The files of linked boards that it offered to open: one whose tab was closed stays closed
    #[serde(default)]
    pub offered: BTreeSet<PathBuf>,
    /// The design whose link opened it; `None` for one that the person opened
    #[serde(default)]
    pub opened_by: Option<ProjectName>,
}

/// The filters, or none when they do not read: the project opens all the same
fn readable<'de, D: serde::Deserializer<'de>>(from: D) -> Result<PageFilters, D::Error> {
    let value = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value(value).unwrap_or_else(|e| {
        log::warn!("the filters of a project's pages do not read, starting without: {e}");
        PageFilters::default()
    }))
}

/// Whether the pages show their panels; `true` when nothing is saved
pub(crate) fn load_page_panel(storage: &dyn eframe::Storage) -> bool {
    storage.get_string(PAGE_PANEL_KEY).as_deref() != Some("false")
}

/// Writes whether the pages show their panels into `storage`
pub(crate) fn save_page_panel(storage: &mut dyn eframe::Storage, shows: bool) {
    storage.set_string(PAGE_PANEL_KEY, shows.to_string());
}

/// Whether the boards that a design links open as projects; `None` when nothing is saved
pub(crate) fn load_open_linked(storage: &dyn eframe::Storage) -> Option<bool> {
    storage.get_string(OPEN_LINKED_KEY)?.parse().ok()
}

/// Writes whether the boards that a design links open as projects into `storage`
pub(crate) fn save_open_linked(storage: &mut dyn eframe::Storage, opens: bool) {
    storage.set_string(OPEN_LINKED_KEY, opens.to_string());
}

/// The projects saved in `storage`; none when nothing is saved or it does not read (logged)
pub(crate) fn load(storage: &dyn eframe::Storage) -> Vec<SavedProject> {
    let Some(text) = storage.get_string(KEY) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        log::warn!("the list of open projects does not read, starting without: {e}");
        Vec::new()
    })
}

/// Writes the projects into `storage`
pub(crate) fn save(storage: &mut dyn eframe::Storage, projects: &[SavedProject]) {
    match serde_json::to_string(projects) {
        Ok(text) => storage.set_string(KEY, text),
        Err(e) => log::error!("the list of open projects is not saved: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::Storage;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Kept(BTreeMap<String, String>);

    impl Storage for Kept {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }

        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }

        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }

        fn flush(&mut self) {}
    }

    #[test]
    fn the_setting_for_linked_boards_is_kept() {
        let mut storage = Kept::default();
        assert_eq!(load_open_linked(&storage), None);
        for opens in [false, true] {
            save_open_linked(&mut storage, opens);
            assert_eq!(load_open_linked(&storage), Some(opens));
        }
    }

    #[test]
    fn a_list_of_an_older_version_offered_nothing() {
        let mut storage = Kept::default();
        storage.set_string(KEY, r#"[{"path": "hw/board.kicad_pro"}]"#.to_owned());
        let board = SavedProject {
            path: PathBuf::from("hw/board.kicad_pro"),
            ..SavedProject::default()
        };
        assert_eq!(load(&storage), [board]);
    }
}
