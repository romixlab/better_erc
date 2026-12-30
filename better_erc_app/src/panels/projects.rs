//! The open projects as tabs in the top bar. The views show the project of the tab in front, with the boards linked to
//! it.

use crate::draw::BoardInks;
use crate::session::{Request, Session};
use better_erc::workspace::{LoadState, ProjectInfo, ProjectName, Scope};
use ve_theme::topbar::{DocMenuEntry, DocTab, DocTabs, DocTabsOutput};

/// What the `+` does
const OPEN: &str = "Open a design";

/// The tab menu's entry that reads a project again
const RELOAD: &str = "reload";

/// The tab menu's entry that opens the dialog of the facts about the board
const FACTS: &str = "facts";

/// What the tabs of one frame say
pub(crate) struct ProjectTabs {
    tabs: Vec<Shown>,
    focused: Option<String>,
}

struct Shown {
    name: ProjectName,
    id: String,
    path: String,
    /// The state of a project that does not show as it is on disk, and why
    tag: Option<(&'static str, String)>,
    /// Nothing of it was read yet
    is_unread: bool,
}

impl ProjectTabs {
    pub(crate) fn of(session: &Session) -> ProjectTabs {
        let projects = session.workspace().projects();
        ProjectTabs {
            focused: session.focus().scope.project().map(ToString::to_string),
            tabs: projects
                .iter()
                .map(|project| Shown {
                    name: project.name.clone(),
                    id: project.name.to_string(),
                    path: project.path.display().to_string(),
                    tag: tag(project),
                    is_unread: project.generation.is_none(),
                })
                .collect(),
        }
    }

    /// The tabs for the top bar, each in the colour of the project's first board
    pub(crate) fn strip(&self, inks: &BoardInks) -> DocTabs<'_> {
        let mut strip = DocTabs::new()
            .kind("projects")
            .new_button(OPEN)
            .menu(DocMenuEntry::new(RELOAD, "Reload").tooltip("Read the project's files again"))
            .menu(DocMenuEntry::new(FACTS, "Board facts…").tooltip(
                "What kind of board it is: its stage, host, power, leakage and mounting. The checks follow it.",
            ));
        for shown in &self.tabs {
            let mut tab = DocTab::new(&shown.id, &shown.id).path(&shown.path);
            if let Some(color) = inks.project(&shown.name) {
                tab = tab.color(color);
            }
            if let Some((text, why)) = &shown.tag {
                tab = tab.tag(text, why);
            }
            if shown.is_unread {
                tab = tab.menu_off(
                    FACTS,
                    "The design is not read: wait for it, or correct what failed",
                );
            }
            strip = strip.tab(tab);
        }
        match &self.focused {
            Some(id) => strip.focused(id),
            None => strip,
        }
    }

    /// The project whose facts the person wants to see
    pub(crate) fn facts_asked(&self, did: &DocTabsOutput) -> Option<ProjectName> {
        let picked = did.menu.as_ref().filter(|m| m.entry == FACTS)?;
        let shown = self.tabs.iter().find(|t| t.id == picked.document)?;
        Some(shown.name.clone())
    }

    /// What the person did with the tabs
    pub(crate) fn requests(&self, did: &DocTabsOutput) -> Vec<Request> {
        let name = |id: &String| {
            self.tabs
                .iter()
                .find(|t| t.id == *id)
                .map(|t| t.name.clone())
        };
        let picked = did.picked.as_ref().and_then(name);
        let closed = did.close.as_ref().and_then(name);
        let menu = did.menu.as_ref().filter(|m| m.entry == RELOAD);
        let reload = menu.and_then(|m| name(&m.document));
        [
            picked.map(|p| Request::Scope(Scope::System(p))),
            closed.map(Request::Close),
            reload.map(Request::Reload),
            did.new.then_some(Request::OpenFiles),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

fn tag(project: &ProjectInfo) -> Option<(&'static str, String)> {
    match project.state {
        LoadState::Loading => Some(("loading", "The design's files are being read".to_owned())),
        LoadState::Checking => Some(("checking", "The checks are running".to_owned())),
        LoadState::Failed => {
            let why = project.error.as_ref().map(ToString::to_string);
            Some((
                "failed",
                why.unwrap_or_else(|| "The design did not load".to_owned()),
            ))
        }
        LoadState::Ready => None,
    }
}
