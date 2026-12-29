//! The 3D mouse (VIEW-67): its puck moves and zooms the drawing under the pointer, its two buttons open pie menus.
//!
//! | What | File |
//! |---|---|
//! | The device, its page in the Settings window, the order of a frame | this one |
//! | Which drawing the puck moves, and what a view calls to be moved | `hand.rs` |
//! | The slots of the pie menus | `pie.rs` |
//!
//! The mapping of the axes and the buttons is `ve_spacemouse`'s, shared by every app on it in `spacemouse.toml`. Without
//! spacenavd nothing moves, and the Settings window says why.

mod hand;
mod pie;

pub(crate) use hand::{move_canvas, move_diagram, offer};

use egui::Context;
use erc_puck::Device;
use hand::Step;
use std::path::PathBuf;
use ve_basics::actions::{Actions, Source};
use ve_spacemouse::{CalibrateSteps, Config, Event, Nav, PieState, SettingsPanel};
use ve_theme::props::notice;
use ve_theme::settings::SettingsUi;
use ve_theme::{Tone, UiExt};

/// The longest time that one frame moves a drawing for, seconds: after a stall it does not jump
const STEP_MAX: f32 = 0.1;

/// Where the 3D mouse is, and the files with its mapping
pub struct PuckOptions {
    /// spacenavd's socket; `None`: no 3D mouse
    pub socket: Option<PathBuf>,
    /// The mapping and the files it is saved in
    pub config: Config,
}

impl Default for PuckOptions {
    /// This computer's spacenavd, and the files of the current folder and of the person
    fn default() -> PuckOptions {
        PuckOptions {
            socket: erc_puck::default_socket(),
            config: Config::load(),
        }
    }
}

impl PuckOptions {
    /// No 3D mouse and no files, for tests
    pub fn none() -> PuckOptions {
        PuckOptions {
            socket: None,
            config: Config::none(),
        }
    }
}

/// The 3D mouse of the window
pub struct Puck {
    device: Device,
    /// The events of this frame, for the pie menus at its end
    events: Vec<Event>,
    pie: PieState,
    settings: SettingsPanel,
}

impl Puck {
    pub(crate) fn new(options: PuckOptions) -> Puck {
        Puck {
            device: Device::new(options.socket),
            events: Vec::new(),
            pie: PieState::default(),
            settings: SettingsPanel::new(options.config, CalibrateSteps::TwoD),
        }
    }

    /// spacenavd's client, for a test that waits for an event
    pub fn device_mut(&mut self) -> &mut Device {
        &mut self.device
    }

    /// Whether the device is there, or why not, as the Settings window says it
    pub fn status(&self) -> String {
        self.device.status().0
    }

    /// Before the views draw: reads the device, and gives its motion to one drawing
    pub(crate) fn begin(&mut self, ctx: &Context) {
        self.events = self.device.poll(ctx);
        let (now, dt) = ctx.input(|i| (i.time, i.stable_dt));
        self.settings.feed(&self.events, now);
        // The calibrate step measures the motions: they are not for the drawings
        let step = match self.settings.calibrating() {
            true => None,
            false => step(&self.settings.mapping().apply(&self.device.axes()), dt),
        };
        hand::begin(ctx, step);
        if step.is_some() {
            ctx.request_repaint();
        }
    }

    /// After the views: the pie menus over them, whose actions run in the next frame, and the calibrate step
    pub(crate) fn end(&mut self, ctx: &Context, actions: &mut Actions) {
        let events = std::mem::take(&mut self.events);
        let mut picked = None;
        if !self.settings.calibrating() {
            let buttons = ve_spacemouse::buttons(&events, self.settings.mapping());
            if !buttons.is_empty() || self.pie.is_open() {
                let menu = pie::menu(ctx, actions, &hand::aimed(ctx));
                for fired in menu.show(ctx, &mut self.pie, &buttons) {
                    match fired.action {
                        pie::Act::Shell(id) => {
                            if let Err(why) = actions.trigger(id, Source::Code) {
                                log::error!("a slot of the pie menu does nothing: {why}");
                            }
                        }
                        pie::Act::Drawing(on, wish) => picked = Some((on, wish)),
                    }
                    ctx.request_repaint();
                }
            }
        }
        hand::end(ctx, picked);
        self.settings.calibration_window(ctx);
        self.settings.leave_guard(ctx);
    }

    /// The page of the Settings window: whether the device is there or why not, the mapping and Calibrate
    pub(crate) fn settings(&mut self, s: &mut SettingsUi<'_>) {
        let about = "Moves and zooms the sheets and the diagrams";
        s.category("spacemouse", "3D mouse", about, |s| {
            let words = [
                "spacemouse",
                "3dconnexion",
                "puck",
                "spacenavd",
                "calibrate",
                "pie menu",
                "pan",
                "zoom",
            ];
            s.custom("spacemouse.device", &words, |ui| {
                let (line, is_connected) = self.device.status();
                let tone = match is_connected {
                    true => Tone::Good,
                    false => Tone::Warn,
                };
                let socket = format!("spacenavd's socket: {}", self.device.socket_line());
                notice(ui, tone, line).on_hover_text(socket);
                ui.muted_label(
                    "The app reads a 3Dconnexion device through spacenavd, the free driver. The puck moves the drawing \
                     under the pointer, or the last one the pointer was on. Hold a button of the device for a menu.",
                );
                let gap = ui.tokens().space.s;
                ui.add_space(gap);
                let live = self.device.axes();
                self.settings.ui(ui, Some(&live));
            });
        });
    }
}

/// What the puck does to a drawing in a frame of `dt` seconds; `None` at rest. A sheet does not turn, so a twist, a tilt
/// and a roll do nothing.
fn step(nav: &Nav, dt: f32) -> Option<Step> {
    if nav.pan == egui::Vec2::ZERO && nav.zoom == 0.0 {
        return None;
    }
    let dt = dt.min(STEP_MAX);
    Some(Step {
        pan: nav.pan_screen() * dt,
        factor: (nav.zoom * dt).exp(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn a_twist_does_nothing_and_a_stall_does_not_jump() {
        let twist = Nav {
            rotate: [1.0, 2.0, 3.0],
            ..Nav::default()
        };
        assert_eq!(step(&twist, 0.1), None);
        let push = Nav {
            pan: vec2(100.0, 50.0),
            ..twist
        };
        let moved = step(&push, 0.0625).expect("a motion");
        assert_eq!((moved.pan, moved.factor), (vec2(6.25, -3.125), 1.0));
        assert_eq!(step(&push, 3.0), step(&push, STEP_MAX));
    }
}
