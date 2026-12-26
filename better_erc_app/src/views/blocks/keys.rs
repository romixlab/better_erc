//! The keys of the canvas. They count while the pointer is on it and nothing else has the keyboard.

use egui::{Key, Modifiers, Pos2, Rect, Ui, Vec2};

/// What a key asks for
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    /// To the next box this way
    To(Vec2),
    Open,
    Close,
    Fit,
}

const KEYS: [(Key, Step); 7] = [
    (Key::ArrowLeft, Step::To(Vec2::LEFT)),
    (Key::ArrowRight, Step::To(Vec2::RIGHT)),
    (Key::ArrowUp, Step::To(Vec2::UP)),
    (Key::ArrowDown, Step::To(Vec2::DOWN)),
    (Key::Enter, Step::Open),
    (Key::Escape, Step::Close),
    (Key::F, Step::Fit),
];

/// The step asked for on a canvas at `area`; call it before the canvas is drawn, which has an Escape of its own
pub(super) fn pressed(ui: &Ui, area: Rect) -> Option<Step> {
    let is_elsewhere = ui.memory(|m| m.focused()).is_some();
    if is_elsewhere || !ui.rect_contains_pointer(area) {
        return None;
    }
    let is_pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
    let pressed = KEYS.iter().find(|(key, _)| is_pressed(*key));
    pressed.map(|(_, step)| *step)
}

/// The nearest of `boxes` from `at` toward a side; one far off that way does not go before one near it
pub(super) fn next<T>(boxes: impl Iterator<Item = (T, Rect)>, at: Pos2, toward: Vec2) -> Option<T> {
    let ahead = boxes.filter_map(|(of, rect)| {
        let way = rect.center() - at;
        let along = way.dot(toward);
        let across = way.dot(toward.rot90()).abs();
        (along > 1.0).then_some((of, along + 2.0 * across))
    });
    let nearest = ahead.min_by(|a, b| a.1.total_cmp(&b.1));
    nearest.map(|(of, _)| of)
}

/// The box nearest to `at`
pub(super) fn nearest<T>(boxes: impl Iterator<Item = (T, Rect)>, at: Pos2) -> Option<T> {
    let far = |rect: Rect| rect.distance_sq_to_pos(at);
    let nearest = boxes.min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
    nearest.map(|(of, _)| of)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn an_arrow_goes_to_the_near_box_on_its_side() {
        let place = |x, y| Rect::from_center_size(pos2(x, y), Vec2::splat(10.0));
        let boxes = [
            ("here", place(0.0, 0.0)),
            ("right", place(100.0, 10.0)),
            ("askew", place(60.0, 90.0)),
            ("below", place(0.0, 80.0)),
        ];
        let to = |toward| next(boxes.into_iter(), Pos2::ZERO, toward);
        assert_eq!(to(Vec2::RIGHT), Some("right"));
        assert_eq!(to(Vec2::DOWN), Some("below"));
        assert_eq!(to(Vec2::LEFT), None);
        assert_eq!(nearest(boxes.into_iter(), pos2(95.0, 0.0)), Some("right"));
    }
}
