//! Which drawing the 3D mouse moves. Every canvas on the screen tells in each frame that it is there, with
//! [`move_canvas`] or [`move_diagram`], and is moved when it is the one.
//!
//! The puck drives one drawing at a time: the one under the pointer as it leaves rest, else the last one the pointer
//! was on, else the largest. It stays with that one until it is at rest again, wherever the pointer goes.

use egui::{Context, Id, Pos2, Response, Ui, Vec2};
use paint_canvas::Canvas;
use paint_list::kurbo::Rect;
use ve_diagram::DiagramView;

/// What the puck does to a drawing in one frame
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Step {
    /// Screen points
    pub pan: Vec2,
    /// How much larger it gets
    pub factor: f32,
}

/// What a slot of a pie menu wants of a drawing
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Wish {
    /// All of it on its canvas
    Fit,
    /// The control of its page with this name
    Offer(String),
}

/// A control of a page that a slot of the pie menu does too
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Offer {
    pub name: String,
    pub icon: &'static str,
    /// Why it cannot be used now
    pub off: Option<String>,
}

/// The drawing that the pie menu is about, and what its page offers
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Aimed {
    /// `None`: no drawing is on the screen
    pub on: Option<Id>,
    pub offers: Vec<Offer>,
}

/// A canvas in a frame
#[derive(Clone, Debug)]
struct Shown {
    id: Id,
    area: f32,
    is_under_pointer: bool,
    offers: Vec<Offer>,
}

/// What the canvases and the device tell each other, kept in the context
#[derive(Clone, Debug, Default)]
struct Hand {
    /// The canvases drawn so far in this frame
    shown: Vec<Shown>,
    step: Option<Step>,
    /// The canvas that the puck moves since it left rest
    target: Option<Id>,
    /// The last canvas that the pointer was on
    last: Option<Id>,
    /// What a pie menu asked for in the frame before
    picked: Option<(Id, Wish)>,
}

impl Hand {
    /// Starts a frame, in which the canvases of the one before are the ones there are
    fn begin(&mut self, step: Option<Step>) {
        let aimed = self.aim().map(|s| s.id);
        let target = self
            .target
            .filter(|t| self.shown.iter().any(|s| s.id == *t));
        self.last = aimed.or(self.last);
        self.target = step.and(target.or(aimed));
        self.step = step;
        self.shown.clear();
    }

    /// The canvas under the pointer, else the last one it was on, else the largest
    fn aim(&self) -> Option<&Shown> {
        let find = |is: &dyn Fn(&Shown) -> bool| self.shown.iter().find(|s| is(s));
        let largest = || self.shown.iter().max_by(|a, b| a.area.total_cmp(&b.area));
        find(&|s| s.is_under_pointer)
            .or_else(|| find(&|s| Some(s.id) == self.last))
            .or_else(largest)
    }

    /// Notes that a canvas is there; the motion when the puck moves this one
    fn see(&mut self, shown: Shown) -> Option<Step> {
        let step = self.step.filter(|_| self.target == Some(shown.id));
        self.shown.push(shown);
        step
    }

    fn is_picked(&self, on: Id, wish: &Wish) -> bool {
        let picked = self.picked.as_ref();
        picked.is_some_and(|(id, w)| *id == on && w == wish)
    }

    /// Notes a control of the canvas drawn last; whether the pie menu picked it
    fn offer(&mut self, offer: Offer) -> bool {
        let Some(on) = self.shown.last().map(|s| s.id) else {
            return false;
        };
        let is_picked = offer.off.is_none() && self.is_picked(on, &Wish::Offer(offer.name.clone()));
        if let Some(shown) = self.shown.last_mut() {
            shown.offers.push(offer);
        }
        is_picked
    }
}

fn with<T>(ctx: &Context, does: impl FnOnce(&mut Hand) -> T) -> T {
    let place = Id::unique("3D mouse");
    ctx.data_mut(|d| does(d.get_temp_mut_or_default::<Hand>(place)))
}

pub(super) fn begin(ctx: &Context, step: Option<Step>) {
    with(ctx, |hand| hand.begin(step));
}

/// Ends a frame with what a pie menu asked of a drawing, which gets it in the next one
pub(super) fn end(ctx: &Context, picked: Option<(Id, Wish)>) {
    with(ctx, |hand| hand.picked = picked);
}

/// The drawing of this frame that a pie menu is about
pub(super) fn aimed(ctx: &Context) -> Aimed {
    with(ctx, |hand| match hand.aim() {
        Some(shown) => Aimed {
            on: Some(shown.id),
            offers: shown.offers.clone(),
        },
        None => Aimed::default(),
    })
}

/// What the canvas has to do in this frame
struct Asked {
    step: Option<Step>,
    /// Where a zoom keeps the drawing: at the pointer over the canvas, else in the middle
    at: Pos2,
    is_fit: bool,
}

fn see(ui: &Ui, canvas: &Response) -> Asked {
    let (id, rect) = (canvas.id, canvas.rect);
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let pointer = pointer.filter(|_| ui.rect_contains_pointer(rect));
    let shown = Shown {
        id,
        area: rect.area(),
        is_under_pointer: pointer.is_some(),
        offers: Vec::new(),
    };
    with(ui.ctx(), |hand| Asked {
        step: hand.see(shown),
        at: pointer.unwrap_or(rect.center()),
        is_fit: hand.is_picked(id, &Wish::Fit),
    })
}

/// Lets the 3D mouse move a canvas. Call it in every frame before [`Canvas::look`], with the canvas's own response and
/// the bounds of the whole drawing.
pub(crate) fn move_canvas(ui: &Ui, response: &Response, canvas: &mut Canvas, bounds: Rect) {
    let asked = see(ui, response);
    if asked.is_fit {
        canvas.fit();
    }
    if let Some(step) = asked.step {
        let zoom = (f64::from(step.factor), asked.at);
        canvas.steer(step.pan, zoom, (bounds, response.rect));
    }
}

/// Lets the 3D mouse move a diagram. Call it in every frame after [`DiagramView::show`], with the canvas's own response,
/// and after what is painted over the diagram: the next frame shows the motion.
pub(crate) fn move_diagram(ui: &Ui, response: &Response, view: &mut DiagramView) {
    let asked = see(ui, response);
    if asked.is_fit {
        view.fit();
        ui.ctx().request_repaint();
    }
    if let Some(step) = asked.step {
        let mut camera = view.camera();
        camera.center -= step.pan / camera.zoom;
        camera.zoom_at(response.rect, asked.at, step.factor);
        view.set_camera(camera);
        ui.ctx().request_repaint();
    }
}

/// Puts a control of the page into the pie menu, for the canvas drawn last: call it in every frame after
/// [`move_canvas`] or [`move_diagram`]. `off` is why the control cannot be used now. Whether the person picked it.
pub(crate) fn offer(ui: &Ui, (name, icon): (&str, &'static str), off: Option<&str>) -> bool {
    let offer = Offer {
        name: name.to_owned(),
        icon,
        off: off.map(str::to_owned),
    };
    let is_picked = with(ui.ctx(), |hand| hand.offer(offer));
    if is_picked {
        // What it changes shows in the frame after it
        ui.ctx().request_repaint();
    }
    is_picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    const PUSH: Step = Step {
        pan: vec2(3.0, 0.0),
        factor: 1.0,
    };

    fn shown(name: &str, area: f32, is_under_pointer: bool) -> Shown {
        Shown {
            id: Id::unique(name),
            area,
            is_under_pointer,
            offers: Vec::new(),
        }
    }

    /// A frame with a small canvas and a large one; which of the two the puck moved
    fn frame(hand: &mut Hand, step: Option<Step>, pointer: &str) -> Vec<&'static str> {
        hand.begin(step);
        let mut moved = Vec::new();
        for (name, area) in [("small", 10.0), ("large", 90.0)] {
            if hand.see(shown(name, area, name == pointer)).is_some() {
                moved.push(name);
            }
        }
        moved
    }

    #[test]
    fn the_puck_moves_the_canvas_under_the_pointer_and_then_the_last_one() {
        let mut hand = Hand::default();
        frame(&mut hand, None, "small");
        assert_eq!(frame(&mut hand, Some(PUSH), "small"), ["small"]);
        // The pointer leaves both, and the puck rests in between
        assert_eq!(frame(&mut hand, None, "").len(), 0);
        assert_eq!(frame(&mut hand, Some(PUSH), ""), ["small"]);
    }

    #[test]
    fn a_pointer_that_was_on_no_canvas_leaves_the_largest() {
        let mut hand = Hand::default();
        frame(&mut hand, None, "");
        assert_eq!(frame(&mut hand, Some(PUSH), ""), ["large"]);
    }

    #[test]
    fn a_push_stays_with_its_canvas_until_the_puck_rests() {
        let mut hand = Hand::default();
        frame(&mut hand, None, "small");
        assert_eq!(frame(&mut hand, Some(PUSH), "large"), ["small"]);
        assert_eq!(frame(&mut hand, Some(PUSH), "large"), ["small"]);
        frame(&mut hand, None, "large");
        assert_eq!(frame(&mut hand, Some(PUSH), "large"), ["large"]);
    }

    #[test]
    fn a_push_goes_on_with_another_canvas_when_its_own_is_closed() {
        let mut hand = Hand::default();
        frame(&mut hand, None, "small");
        frame(&mut hand, Some(PUSH), "small");
        hand.begin(Some(PUSH));
        assert!(hand.see(shown("large", 90.0, false)).is_none());
        hand.begin(Some(PUSH));
        assert!(hand.see(shown("large", 90.0, false)).is_some());
    }

    #[test]
    fn a_picked_control_is_one_of_the_canvas_the_menu_was_about() {
        let undo = |off: Option<&str>| Offer {
            name: "Undo".to_owned(),
            icon: "",
            off: off.map(str::to_owned),
        };
        let mut hand = Hand::default();
        assert!(!hand.offer(undo(None)), "no canvas is there");
        hand.picked = Some((Id::unique("small"), Wish::Offer("Undo".to_owned())));
        hand.see(shown("small", 10.0, false));
        assert!(!hand.offer(undo(Some("nothing to undo"))));
        assert!(hand.offer(undo(None)));
        hand.see(shown("large", 90.0, false));
        assert!(!hand.offer(undo(None)), "another canvas");
    }
}
