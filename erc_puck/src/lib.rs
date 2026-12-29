//! The 3D mouse of the better_erc apps (VIEW-20, VIEW-67): spacenavd's client of `ve_spacemouse`, started with the first
//! frame, and the deflection of its puck.
//!
//! spacenavd sends to the window in front only, so a client can still hold a deflection that the hand let go of over
//! another window. [`Device`] counts the puck as at rest from the moment its window loses the focus until the puck
//! reports again.

use std::path::PathBuf;
use ve_spacemouse::{Axes, Event};

/// Where spacenavd listens; `None` on a system without it
pub fn default_socket() -> Option<PathBuf> {
    #[cfg(unix)]
    {
        Some(PathBuf::from(ve_spacemouse::DEFAULT_SOCKET))
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// The 3D mouse behind a socket of spacenavd
#[derive(Default)]
pub struct Device {
    /// `None`: no 3D mouse
    socket: Option<PathBuf>,
    #[cfg(unix)]
    mouse: Option<ve_spacemouse::SpaceMouse>,
    /// Events that a test took from the client as it waited for them: the next frame sees them first
    #[cfg(all(feature = "test-support", unix))]
    arrived: Vec<Event>,
    axes: Axes,
    /// The window lost the focus since the puck reported last
    is_stale: bool,
}

impl Device {
    /// The 3D mouse that spacenavd serves at `socket`; without one there is none, and nothing is started
    pub fn new(socket: Option<PathBuf>) -> Device {
        Device {
            socket,
            ..Device::default()
        }
    }

    /// The events since the last frame. The first call starts the client.
    pub fn poll(&mut self, ctx: &egui::Context) -> Vec<Event> {
        #[cfg(unix)]
        {
            if self.mouse.is_none()
                && let Some(socket) = &self.socket
            {
                let mouse = ve_spacemouse::SpaceMouse::start(ve_spacemouse::Options {
                    socket: socket.clone(),
                    ..Default::default()
                });
                self.mouse = Some(mouse.with_repaint(ctx));
            }
            if let Some((events, axes)) = self.mouse.as_ref().map(|m| (m.poll(), m.axes())) {
                #[cfg(feature = "test-support")]
                let events = [std::mem::take(&mut self.arrived), events].concat();
                self.see_focus(ctx, &events);
                self.axes = if self.is_stale { Axes::default() } else { axes };
                return events;
            }
        }
        let _ = ctx;
        Vec::new()
    }

    /// The deflection in this frame
    pub fn axes(&self) -> Axes {
        self.axes
    }

    /// The focus in this frame: lost or not there, the deflection held is stale; a motion reported with the focus there
    /// is fresh again
    #[cfg(unix)]
    fn see_focus(&mut self, ctx: &egui::Context, events: &[Event]) {
        let (lost, focused) = ctx.input(|i| {
            let mut events = i.raw.events.iter();
            let lost = events.any(|e| matches!(e, egui::Event::WindowFocused(false)));
            (lost, i.focused)
        });
        if lost || !focused {
            self.is_stale = true;
        } else if events.iter().any(|e| matches!(e, Event::Motion { .. })) {
            self.is_stale = false;
        }
    }

    /// One line on the connection with what to do about it, and whether spacenavd is there
    pub fn status(&self) -> (String, bool) {
        #[cfg(unix)]
        if let Some(mouse) = &self.mouse {
            let status = mouse.status();
            return (status.line(), status == ve_spacemouse::Status::Connected);
        }
        ("no SpaceMouse in this build".into(), false)
    }

    /// The socket the client reads, for the tooltip of the status
    pub fn socket_line(&self) -> String {
        let socket = self.socket.as_ref();
        socket.map_or("none".into(), |s| s.display().to_string())
    }

    /// Waits until `event` has come out of the client, whose thread reads the socket: the next [`Device::poll`] then
    /// has it, whatever the load of the computer. `false` when it did not come within `patience` or no client runs.
    ///
    /// The client's axes change before their event is handed out, so a wait for those could end with the event still
    /// to come in some later frame.
    #[cfg(all(feature = "test-support", unix))]
    pub fn wait_for(&mut self, event: &Event, patience: std::time::Duration) -> bool {
        let Some(mouse) = &self.mouse else {
            return false;
        };
        let deadline = std::time::Instant::now() + patience;
        loop {
            let events = mouse.poll();
            let is_there = events.contains(event);
            self.arrived.extend(events);
            if is_there {
                return true;
            }
            if std::time::Instant::now() >= deadline {
                return false;
            }
            std::thread::yield_now();
        }
    }
}
