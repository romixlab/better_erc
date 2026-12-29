//! Where the person was: the steps that *Go back* and *Go forward* take.
//!
//! The app records the [`Place`] at the end of each frame, so all that changed in one frame is one step. What the
//! views do by themselves after a step, such as the sheet that opens for a selection, belongs to that step: it changes
//! the step in place. A step that the history itself makes changes nothing in the list.

use super::{PageFilters, Session, lock};
use crate::pages::Page;
use better_erc::workspace::{Item, ItemRef, ProjectInfo, ProjectName, Scope};
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

/// The most steps kept; the oldest goes first
const STEPS_MAX: usize = 100;

const NO_EARLIER: &str =
    "There is no earlier place: it works once you go to another page, project, sheet or selection";
const EARLIER_GONE: &str =
    "The places before this one are gone: their projects are closed, or their items are no longer in the design";
const NO_LATER: &str = "There is no later place: it works after a step back";
const LATER_GONE: &str =
    "The places after this one are gone: their projects are closed, or their items are no longer in the design";

/// A direction through the steps
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    Back,
    Forward,
}

/// What the person navigated to; two equal places are no step
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    page: Page,
    scope: Scope,
    selection: Arc<BTreeSet<ItemRef>>,
    /// Those of the project in front; the open sheet is one of them
    filters: PageFilters,
    /// Where the trace starts
    trace: Option<ItemRef>,
}

/// Where the Sheets page looked at a sheet
#[derive(Clone, Debug)]
struct Sight {
    sheet: ItemRef,
    canvas: paint_canvas::Canvas,
}

#[derive(Clone, Debug)]
struct Step {
    place: Place,
    /// Follows pan and zoom, which are no steps
    sight: Option<Sight>,
}

/// The steps, and what the frame under way adds to them
#[derive(Debug, Default)]
pub(super) struct State {
    steps: VecDeque<Step>,
    /// The step the app shows
    at: usize,
    /// The person navigated in this frame
    is_step: bool,
    /// What the Sheets page looked at in this frame
    seen: Option<Sight>,
    /// Where the Sheets page has to look after a step of the history
    wanted: Option<Sight>,
}

impl State {
    /// Ends a frame that left the app at `now`
    fn record(&mut self, now: Place) {
        let is_step = std::mem::take(&mut self.is_step);
        let seen = self.seen.take();
        if let Some(step) = self.steps.get_mut(self.at) {
            let is_same_page = step.place.page == now.page;
            // On another page it is not known which of the two the sheet was drawn on
            if is_same_page && seen.is_some() {
                step.sight = seen;
            }
            if step.place == now {
                return;
            }
            if is_same_page && !is_step {
                step.place = now;
                return;
            }
            self.steps.truncate(self.at + 1);
        }
        if self.steps.len() == STEPS_MAX {
            self.steps.pop_front();
        }
        self.steps.push_back(Step {
            place: now,
            sight: None,
        });
        self.at = self.steps.len() - 1;
        self.wanted = None;
    }

    /// The nearest step that shows something else than now, with what is left of its place. `left` gives `None` for a
    /// place to skip.
    fn find(&self, way: Way, left: impl Fn(&Place) -> Option<Place>) -> Option<(usize, Place)> {
        let now = &self.steps.get(self.at)?.place;
        let look = |at: usize| {
            let place = left(&self.steps[at].place)?;
            (place != *now).then_some((at, place))
        };
        match way {
            Way::Back => (0..self.at).rev().find_map(look),
            Way::Forward => (self.at + 1..self.steps.len()).find_map(look),
        }
    }

    /// Takes a step; the place to show then
    fn go(&mut self, way: Way, left: impl Fn(&Place) -> Option<Place>) -> Option<Place> {
        let (at, place) = self.find(way, left)?;
        self.at = at;
        self.wanted = self.steps[at].sight.clone();
        Some(place)
    }

    /// Whether there is a step that way, or why not
    fn can_go(
        &self,
        way: Way,
        left: impl Fn(&Place) -> Option<Place>,
    ) -> Result<(), &'static str> {
        if self.find(way, left).is_some() {
            return Ok(());
        }
        Err(match way {
            Way::Back if self.at == 0 => NO_EARLIER,
            Way::Back => EARLIER_GONE,
            Way::Forward if self.at + 1 >= self.steps.len() => NO_LATER,
            Way::Forward => LATER_GONE,
        })
    }

    /// Where to look at `sheet`, once after a step to it
    fn take_wanted(&mut self, sheet: &ItemRef) -> Option<paint_canvas::Canvas> {
        let wanted = self.wanted.take_if(|w| w.sheet == *sheet)?;
        Some(wanted.canvas)
    }
}

impl Session {
    /// The person navigated in this frame: what changed in it is a step, not what a view does by itself
    pub(crate) fn note_step(&self) {
        lock(&self.0.history).is_step = true;
    }

    /// Ends a frame of the history, with the page that shows
    pub(crate) fn record(&self, page: Page) {
        let now = self.place(page);
        lock(&self.0.history).record(now);
    }

    /// Whether there is a step that way, or why not
    pub(crate) fn can_go(&self, way: Way) -> Result<(), &'static str> {
        let projects = self.workspace().projects();
        lock(&self.0.history).can_go(way, |place| self.left_of(place, &projects))
    }

    /// Takes a step from `page`; the page to show then. `None` when there is no step that way.
    pub(crate) fn go(&self, way: Way, page: Page) -> Option<Page> {
        // What the person did earlier in this frame is a step of its own
        self.record(page);
        let projects = self.workspace().projects();
        let place = lock(&self.0.history).go(way, |place| self.left_of(place, &projects))?;
        let page = place.page;
        self.show(place);
        Some(page)
    }

    /// The Sheets page looks at `sheet` like this in this frame
    pub(crate) fn see_sheet(&self, sheet: &ItemRef, canvas: &paint_canvas::Canvas) {
        lock(&self.0.history).seen = Some(Sight {
            sheet: sheet.clone(),
            canvas: canvas.clone(),
        });
    }

    /// Where the Sheets page has to look at `sheet`, once after a step of the history to it
    pub(crate) fn take_sight(&self, sheet: &ItemRef) -> Option<paint_canvas::Canvas> {
        lock(&self.0.history).take_wanted(sheet)
    }

    fn place(&self, page: Page) -> Place {
        let focus = self.focus();
        Place {
            page,
            filters: self.filters(&focus.scope),
            scope: focus.scope,
            selection: focus.selection,
            trace: self.trace_start(),
        }
    }

    /// Brings back everything of a place but its page
    fn show(&self, place: Place) {
        if let Some(project) = place.scope.project()
            && let Some(opened) = lock(&self.0.opened).get_mut(project)
        {
            opened.filters = place.filters;
        }
        lock(&self.0.focus).go_back_to(place.scope, place.selection);
        if let Some(start) = place.trace
            && self.trace_start().as_ref() != Some(&start)
        {
            self.ask_trace(start);
        }
    }

    /// What is left of a place; `None` when its project is closed, or what it was about is gone
    fn left_of(&self, place: &Place, projects: &[ProjectInfo]) -> Option<Place> {
        let is_open = |name: &ProjectName| projects.iter().any(|p| p.name == *name);
        if place.scope.project().is_some_and(|p| !is_open(p)) {
            return None;
        }
        let is_left = |item: &ItemRef| is_open(&item.project) && self.has(item);
        let sheet = place.filters.sheets.as_ref();
        if place.page == Page::Sheets && sheet.is_some_and(|s| !is_left(&s.0)) {
            return None;
        }
        let mut left = place.clone();
        if !place.selection.iter().all(is_left) {
            Arc::make_mut(&mut left.selection).retain(is_left);
            // The selection of another project that is closed only leaves the place
            let mut gone = place.selection.iter();
            if left.selection.is_empty() && gone.any(|i| is_open(&i.project)) {
                return None;
            }
        }
        if place.trace.as_ref().is_some_and(|start| !is_left(start)) {
            if place.page == Page::Trace {
                return None;
            }
            left.trace = None;
        }
        Some(left)
    }

    /// Whether an open project still has an item; one that is not loaded yet may have it. Of a drawn thing only the
    /// sheet is looked for.
    fn has(&self, item: &ItemRef) -> bool {
        let Some(snapshot) = self.workspace().snapshot(&item.project) else {
            return true;
        };
        match item.item {
            Item::Drawn { .. } => snapshot.sheet_of_drawn(item).is_some(),
            _ => snapshot.resolve(item).is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> ItemRef {
        format!("p:b/{name}").parse().unwrap()
    }

    fn place(page: Page, selected: &str) -> Place {
        Place {
            page,
            scope: Scope::default(),
            selection: Arc::new([item(selected)].into()),
            filters: PageFilters::default(),
            trace: None,
        }
    }

    /// Nothing is gone
    fn all(place: &Place) -> Option<Place> {
        Some(place.clone())
    }

    /// A frame in which the person navigated to `now`
    fn step(state: &mut State, now: Place) {
        state.is_step = true;
        state.record(now);
    }

    /// The part names, one place each on the Parts page
    fn walked(names: &[&str]) -> State {
        let mut state = State::default();
        for name in names {
            step(&mut state, place(Page::Parts, name));
        }
        state
    }

    /// Takes a step and ends its frame, as the app does
    fn go(state: &mut State, way: Way) -> Option<Place> {
        let to = state.go(way, all)?;
        state.record(to.clone());
        Some(to)
    }

    fn sight(sheet: &str, zoom: f64) -> Sight {
        let mut canvas = paint_canvas::Canvas::new(1.0, 0.1..=10.0);
        let bounds = paint_list::kurbo::Rect::new(0.0, 0.0, 100.0, 100.0);
        canvas.read(zoom, bounds, egui::vec2(100.0, 100.0));
        Sight {
            sheet: item(sheet),
            canvas,
        }
    }

    #[test]
    fn steps_go_back_and_forward_and_record_none_of_their_own() {
        let mut state = walked(&["U1", "U2", "U3"]);
        assert_eq!(state.can_go(Way::Forward, all), Err(NO_LATER));
        assert_eq!(go(&mut state, Way::Back), Some(place(Page::Parts, "U2")));
        assert_eq!(go(&mut state, Way::Back), Some(place(Page::Parts, "U1")));
        assert_eq!(state.can_go(Way::Back, all), Err(NO_EARLIER));
        assert_eq!(go(&mut state, Way::Back), None);
        assert_eq!(state.steps.len(), 3);
        assert_eq!(go(&mut state, Way::Forward), Some(place(Page::Parts, "U2")));
        assert_eq!(go(&mut state, Way::Forward), Some(place(Page::Parts, "U3")));
        assert_eq!(go(&mut state, Way::Forward), None);
    }

    #[test]
    fn a_new_step_drops_those_after_it() {
        let mut state = walked(&["U1", "U2", "U3"]);
        go(&mut state, Way::Back);
        go(&mut state, Way::Back);
        step(&mut state, place(Page::Nets, "U1"));
        assert_eq!(state.can_go(Way::Forward, all), Err(NO_LATER));
        assert_eq!(go(&mut state, Way::Back), Some(place(Page::Parts, "U1")));
        assert_eq!(go(&mut state, Way::Back), None);
    }

    #[test]
    fn what_a_view_does_by_itself_belongs_to_the_step() {
        let mut state = walked(&["U1", "U2"]);
        // Same page, and the person did nothing
        let followed = Place {
            trace: Some(item("U2")),
            ..place(Page::Parts, "U2")
        };
        state.record(followed.clone());
        assert_eq!(state.steps.len(), 2);
        assert_eq!(go(&mut state, Way::Back), Some(place(Page::Parts, "U1")));
        assert_eq!(go(&mut state, Way::Forward), Some(followed));
    }

    #[test]
    fn another_page_is_always_a_step_and_the_same_place_never() {
        let mut state = walked(&["U1"]);
        state.record(place(Page::Nets, "U1"));
        assert_eq!(state.steps.len(), 2);
        step(&mut state, place(Page::Nets, "U1"));
        assert_eq!(state.steps.len(), 2);
        // The click that changed nothing is over: a change after it is no step
        state.record(place(Page::Nets, "U2"));
        assert_eq!(state.steps.len(), 2);
    }

    #[test]
    fn a_place_that_is_gone_or_looks_the_same_is_skipped() {
        let mut state = walked(&["U1", "U2", "U1", "U3"]);
        let without = |gone: &'static str| {
            move |p: &Place| (!p.selection.contains(&item(gone))).then(|| p.clone())
        };
        assert_eq!(state.can_go(Way::Back, |_| None), Err(EARLIER_GONE));
        assert_eq!(
            state.go(Way::Back, without("U1")),
            Some(place(Page::Parts, "U2"))
        );
        assert_eq!(state.can_go(Way::Forward, |_| None), Err(LATER_GONE));
        assert_eq!(
            state.go(Way::Forward, without("U1")),
            Some(place(Page::Parts, "U3"))
        );

        // Of a place with two items one is left, which shows already
        let mut state = walked(&["U1"]);
        let mut both = place(Page::Parts, "U1");
        Arc::make_mut(&mut both.selection).insert(item("U2"));
        step(&mut state, both);
        step(&mut state, place(Page::Parts, "U1"));
        let one = |_: &Place| Some(place(Page::Parts, "U1"));
        assert_eq!(state.can_go(Way::Back, one), Err(EARLIER_GONE));
    }

    #[test]
    fn the_oldest_step_goes_when_the_list_is_full() {
        let mut state = State::default();
        for n in 0..STEPS_MAX + 5 {
            step(&mut state, place(Page::Parts, &format!("U{n}")));
        }
        assert_eq!(state.steps.len(), STEPS_MAX);
        let mut last = None;
        while let Some(to) = go(&mut state, Way::Back) {
            last = Some(to);
        }
        assert_eq!(last, Some(place(Page::Parts, "U5")));
    }

    #[test]
    fn a_step_back_looks_at_the_sheet_as_it_was_left() {
        let mut state = walked(&["U1"]);
        // Zooming is no step, and the last look counts
        for zoom in [2.0, 3.0] {
            state.seen = Some(sight("sheet:/", zoom));
            state.record(place(Page::Parts, "U1"));
        }
        assert_eq!(state.steps.len(), 1);
        step(&mut state, place(Page::Parts, "U2"));
        state.seen = Some(sight("sheet:/A/", 4.0));
        state.record(place(Page::Parts, "U2"));

        go(&mut state, Way::Back);
        assert!(state.take_wanted(&item("sheet:/A/")).is_none());
        let canvas = state.take_wanted(&item("sheet:/")).unwrap();
        assert_eq!(canvas.zoom(), 3.0);
        assert!(state.take_wanted(&item("sheet:/")).is_none(), "once only");
    }
}
