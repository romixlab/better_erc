//! The state of the product each project is shown in: what changes it, and how it comes back with the project.

use super::{Session, lock};
use better_erc::workspace::ProjectName;
use better_erc::workspace::states::{ProjectState, StateError, SwitchKey, SwitchSet, describe};
use ve_dash::Message;
use ve_theme::Tone;

/// A change of the state a project is shown in
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateChange {
    /// Every switch back to its usual position
    EverythingOn,
    /// The state of this name in the project file
    Named(String),
    /// Turn one switch and keep the others
    Toggle(SwitchKey),
    /// These switches changed and no others
    Switches(SwitchSet),
}

/// Says which changed switches a state lost with the design
pub(super) fn lost_text(project: &ProjectName, lost: &SwitchSet) -> String {
    format!(
        "{project}: the state shown goes on without what the design no longer has: {}",
        describe(lost)
    )
}

impl Session {
    /// Changes the state a project is shown in; the state it is in then
    pub(crate) fn set_state(
        &self,
        project: &ProjectName,
        change: StateChange,
    ) -> Result<ProjectState, StateError> {
        let workspace = self.workspace();
        match change {
            StateChange::EverythingOn => workspace.clear_state(project),
            StateChange::Named(name) => workspace.choose_state(project, &name),
            StateChange::Toggle(key) => workspace.toggle_switch(project, &key),
            StateChange::Switches(switches) => workspace.set_state(project, switches),
        }
    }

    pub(super) fn change_state(&self, project: &ProjectName, change: StateChange) {
        if let Err(e) = self.set_state(project, change) {
            self.say(Message::new(Tone::Warn, format!("{project}: {e}")));
        }
    }

    /// Gives a project that is loaded now the state it had in the last session; what of it the project cannot have
    pub(super) fn restore_state(&self, project: &ProjectName) -> Result<(), String> {
        let state = lock(&self.0.opened)
            .get_mut(project)
            .map(|o| std::mem::take(&mut o.state));
        let Some(state) = state.filter(|s| !s.is_everything_on()) else {
            return Ok(());
        };
        let workspace = self.workspace();
        if let Some(name) = &state.name {
            let chosen = workspace.choose_state(project, name);
            return chosen.map(|_| ()).map_err(|e| format!("{project}: {e}"));
        }
        let Some(snapshot) = workspace.snapshot(project) else {
            return Ok(());
        };
        let has = |key: &SwitchKey| snapshot.switches().iter().any(|s| s.key == *key);
        let (kept, lost): (SwitchSet, SwitchSet) = state.changed.into_iter().partition(has);
        workspace
            .set_state(project, kept)
            .map_err(|e| format!("{project}: {e}"))?;
        if lost.is_empty() {
            Ok(())
        } else {
            Err(lost_text(project, &lost))
        }
    }
}
