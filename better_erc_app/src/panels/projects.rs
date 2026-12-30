//! The open projects as tabs in the top bar. The views show the project of the tab in front, with the boards linked to
//! it. A board that a design links can have a tab of its own ([`crate::session`], APP-14).

use crate::draw::BoardInks;
use crate::session::{LinkedTabs, Request, Session};
use better_erc::workspace::{LoadState, ProjectInfo, ProjectName, Scope};
use ve_theme::UiExt;
use ve_theme::settings::{Setting, SettingsUi};
use ve_theme::topbar::{DocMenuEntry, DocTab, DocTabs, DocTabsOutput};

/// What the `+` does
const OPEN: &str = "Open a design";

/// The tab menu's entry that reads a project again
const RELOAD: &str = "reload";

/// The tab menu's entry that opens the dialog of the facts about the board
const FACTS: &str = "facts";

/// The tab menu's entry that opens the boards a design links
const LINKED: &str = "linked";

const UNREAD: &str = "The design is not read: wait for it, or correct what failed";

/// The page of the Settings window about the projects
pub(crate) fn settings(s: &mut SettingsUi<'_>, session: &Session) {
    let about = "What opens with a design";
    s.category("projects", "Projects", about, |s| {
        let setting = Setting::new("projects.open_linked", "Open linked boards as projects")
            .description(
                "Each board that a design links gets a tab of its own behind the design, once. A tab that you close \
                 stays closed; \"Open linked boards\" in the menu of the design's tab opens it again.",
            )
            .keywords(&["link", "board", "tab", "project", "open"])
            .default_text("On");
        let was = session.opens_linked();
        let mut on = was;
        s.value(setting, &mut on, &true, |ui, on| {
            ui.switch(on, "Open a tab for each linked board")
        });
        if on != was {
            session.set_opens_linked(on);
        }
    });
}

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
    linked: LinkedTabs,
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
                    path: match session.opened_by(&project.name) {
                        Some(design) => format!(
                            "{}\nOpened by {design}, which links this board",
                            project.path.display()
                        ),
                        None => project.path.display().to_string(),
                    },
                    tag: tag(project),
                    linked: session.linked_tabs(&project.name),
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
            .menu(
                DocMenuEntry::new(LINKED, "Open linked boards")
                    .tooltip("Open each board that the design links as a project of its own"),
            )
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
            tab = match shown.linked {
                LinkedTabs::Unread => tab.menu_off(FACTS, UNREAD).menu_off(LINKED, UNREAD),
                LinkedTabs::NoLinks => tab.menu_off(
                    LINKED,
                    "The design links no other board: the panel of the Boards page links one",
                ),
                LinkedTabs::AllOpen => tab.menu_off(LINKED, "Every linked board has a tab already"),
                LinkedTabs::SomeClosed => tab,
            };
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
        let asked = |entry: &str| {
            let menu = did.menu.as_ref().filter(|m| m.entry == entry);
            menu.and_then(|m| name(&m.document))
        };
        [
            picked.map(|p| Request::Scope(Scope::System(p))),
            closed.map(Request::Close),
            asked(RELOAD).map(Request::Reload),
            asked(LINKED).map(Request::OpenLinked),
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
