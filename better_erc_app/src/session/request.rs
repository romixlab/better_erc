//! What a drawing function asks for: it changes nothing itself, its view hands the requests to [`Session::apply`].

use super::{CalcEntry, FilteredPage, PageFilter, Session, StateChange, lock};
use crate::pages::Page;
use better_erc::checks::project_file::edit::Edit;
use better_erc::diff::revision::Revision;
use better_erc::review::ReviewEdit;
use better_erc::workspace::{ItemRef, ProjectName, Scope};
use ve_dash::Message;
use ve_theme::Tone;

/// Something the person asked for in a view
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// Select these items and nothing else; a net with all its members, no items to clear the selection
    Select(Vec<ItemRef>),
    /// Add these items to the selection, or take them out when they are in it
    Toggle(Vec<ItemRef>),
    /// Start the trace at this net or pin, and select these items with it
    Trace {
        start: ItemRef,
        select: Vec<ItemRef>,
    },
    /// Show an entry of the Calculations page
    OpenCalc(CalcEntry),
    /// Open the datasheet of these order codes from the library
    OpenDatasheet(Vec<String>),
    /// The pointer is on these items in this frame
    Hover(Vec<ItemRef>),
    /// The scope of every view that has none of its own
    Scope(Scope),
    /// Change the state of the product a project is shown in; every view follows it
    State(ProjectName, StateChange),
    /// Filter a page for the project this scope is about
    Filter(Scope, PageFilter),
    /// Show everything on a page again
    ClearFilter(Scope, FilteredPage),
    /// Compare a project with an older revision of it, or with none; it is kept with the project's tab
    CompareWith(ProjectName, Option<Revision>),
    /// Show the panel of a page beside the rail, or the list of the pages with their names
    ShowPagePanel(bool),
    /// Change the project file of a project, all the edits or none. What is on screen changes when the file is written
    /// and read again; a refusal is a message with its reason.
    Edit(ProjectName, Vec<Edit>),
    /// Give verdicts on nets and parts of a project, or take them back, as one change of its review file
    Review(ProjectName, Vec<ReviewEdit>),
    /// Tell the person why what they typed was not taken
    Refuse(String),
    /// Show a page
    ShowPage(Page),
    /// Show the circuit inside this chip in a tile of its own
    OpenCircuit(ItemRef),
    /// Show the dialog that opens design files
    OpenFiles,
    /// Read a project again
    Reload(ProjectName),
    /// Open the boards that a design links and that are not open, each as a project of its own
    OpenLinked(ProjectName),
    /// Close a project, after a question when its program on the Agent page works
    Close(ProjectName),
    /// What a view asks for by itself after a change elsewhere, such as the sheet of a new selection. It belongs to the
    /// step of the history that led to it.
    Follow(Box<Request>),
}

impl Request {
    /// Whether it changes the selection
    pub(crate) fn selects(&self) -> bool {
        match self {
            Request::Select(_) | Request::Toggle(_) | Request::Trace { .. } => true,
            Request::Follow(request) => request.selects(),
            _ => false,
        }
    }

    /// Whether the person navigates with it, so that *Go back* leads to the place before it
    fn is_step(&self) -> bool {
        matches!(
            self,
            Request::Select(_)
                | Request::Toggle(_)
                | Request::Trace { .. }
                | Request::OpenCalc(_)
                | Request::Scope(_)
                | Request::Filter(..)
                | Request::ClearFilter(..)
                | Request::ShowPage(_)
        )
    }
}

impl Session {
    /// Does what a view's drawing asked for
    pub fn apply(&self, requests: impl IntoIterator<Item = Request>) {
        for request in requests {
            if request.is_step() {
                self.note_step();
            }
            self.apply_one(request);
        }
    }

    fn apply_one(&self, request: Request) {
        match request {
            Request::Select(items) => lock(&self.0.focus).select(items),
            Request::Toggle(items) => lock(&self.0.focus).toggle(items),
            Request::Trace { start, select } => {
                lock(&self.0.focus).select(select);
                self.ask_trace(start);
            }
            Request::OpenCalc(entry) => {
                self.ask_calc(entry);
                *lock(&self.0.page) = Some(Page::Calc);
            }
            Request::OpenDatasheet(codes) => self.open_datasheet(&codes),
            Request::Hover(items) => lock(&self.0.focus).hover(items),
            Request::Scope(scope) => lock(&self.0.focus).set_scope(scope),
            Request::State(project, change) => self.change_state(&project, change),
            Request::Filter(scope, filter) => self.set_filter(&scope, filter),
            Request::ClearFilter(scope, page) => self.clear_filter(&scope, page),
            Request::CompareWith(project, older) => self.compare_with(&project, older),
            Request::ShowPagePanel(show) => self.show_page_panel(show),
            Request::Edit(project, edits) => self.edit(&project, edits),
            Request::Review(project, edits) => self.review(&project, edits),
            Request::Refuse(why) => self.say(Message::new(Tone::Warn, why)),
            Request::ShowPage(page) => *lock(&self.0.page) = Some(page),
            Request::OpenCircuit(chip) => *lock(&self.0.circuit) = Some(chip),
            Request::OpenFiles => *lock(&self.0.open_files) = true,
            Request::Reload(project) => {
                self.workspace().reload(&project);
            }
            Request::OpenLinked(design) => self.open_linked(&design),
            Request::Close(project) if self.agents().works(&project) => {
                self.agents().question(|question| question.add(project));
            }
            Request::Close(project) => self.close(&project),
            Request::Follow(request) => self.apply_one(*request),
        }
    }

    /// Whether a view asked for the dialog that opens files since the last call
    pub(crate) fn take_open_files(&self) -> bool {
        std::mem::take(&mut *lock(&self.0.open_files))
    }

    /// The chip whose circuit was asked for in a tile since the last call
    pub(crate) fn take_circuit(&self) -> Option<ItemRef> {
        lock(&self.0.circuit).take()
    }

    /// The page that was asked for since the last call
    pub(crate) fn take_page(&self) -> Option<Page> {
        lock(&self.0.page).take()
    }
}
