//! The dialog that writes a named state to the project file: its name and description, the boards that are detached,
//! the sources that are absent, the rails that are off, and the voltages.

use super::query::ProjectStates;
use super::words;
use crate::draw;
use crate::session::Request;
use better_erc::checks::project_file::StateDef;
use better_erc::checks::project_file::edit::Edit;
use better_erc::checks::project_file::nets::NetVoltage;
use better_erc::workspace::ProjectName;
use better_erc::workspace::states::{ALL_ON, OFF, SwitchKey, SwitchKind};
use egui::{Context, Grid, Id, Key, Modifiers, ScrollArea, Ui, WidgetText};
use std::collections::BTreeSet;
use ve_theme::props::{TextField, TextFieldResponse};
use ve_theme::{ActionButton, ConfirmButton, Dialog, DialogOutcome, Tone, UiExt};

/// What a state says of the switches it does not name
const OTHERS_USUAL: &str =
    "What the state does not name is as in All on, unless what it names takes it down.";

const WIDTH: f32 = 460.0;
const LIST_HEIGHT_MAX: f32 = 360.0;
const VOLTS_WIDTH: f32 = 140.0;

/// A named state as a person writes it, before it is saved
#[derive(Clone, Debug)]
pub(super) struct Draft {
    project: ProjectName,
    name: String,
    description: String,
    /// What the project file said of it when the dialog opened; `None` for a new state
    given: Option<StateDef>,
    /// The boards and sources, each with whether the state changes it
    switches: Vec<(SwitchKey, bool)>,
    rows: Vec<Row>,
    /// Why the net typed last was not taken
    refused: Option<String>,
    /// Tells the fields of this dialog apart from those of the dialogs before it, which may keep a refused text
    opening: Id,
}

/// What the state says of a net: nothing, that it is off, or its voltage
#[derive(Clone, Debug)]
struct Row {
    net: String,
    is_off: bool,
    volts: Option<NetVoltage>,
    /// Why the text in the voltage's field was not taken
    refused: Option<String>,
}

#[derive(Clone, Copy)]
enum Answer {
    Cancel,
    Save,
}

impl Draft {
    /// A state without a name, which begins with what `def` says
    pub(super) fn new(known: &ProjectStates, def: &StateDef) -> Draft {
        let mut draft = Draft::of(known, "", def);
        draft.given = None;
        draft
    }

    /// A state of the project file, to change it
    pub(super) fn of(known: &ProjectStates, name: &str, def: &StateDef) -> Draft {
        let mut nets: Vec<&String> = known.stated.iter().collect();
        for net in def.off.iter().chain(def.voltages.keys()) {
            if !nets.contains(&net) {
                nets.push(net);
            }
        }
        let rows = nets.into_iter().map(|net| Row {
            net: net.clone(),
            is_off: def.off.contains(net),
            volts: def.voltages.get(net).copied(),
            refused: None,
        });
        Draft {
            project: known.project.clone(),
            name: name.to_owned(),
            description: def.description.clone().unwrap_or_default(),
            given: Some(def.clone()),
            switches: switches(known, def),
            rows: rows.collect(),
            refused: None,
            opening: Id::NULL,
        }
    }

    /// As the dialog of the view `id` opened the `opening`th time
    pub(super) fn opened(self, id: Id, opening: u64) -> Draft {
        Draft {
            opening: id.with(opening),
            ..self
        }
    }

    pub(super) fn project(&self) -> &ProjectName {
        &self.project
    }

    /// Draws the dialog over the window; `None` once it is answered. `is_pending`: `known` is of the project before
    /// its last reload.
    pub(super) fn show(
        mut self,
        ctx: &Context,
        (known, is_pending): (&ProjectStates, bool),
        out: &mut Vec<Request>,
    ) -> Option<Draft> {
        let title = if self.given.is_some() {
            format!("State {} of {}", self.name, self.project)
        } else {
            format!("New state of {}", self.project)
        };
        let mut is_removed = false;
        let stale = self.stale(known).or_else(|| {
            is_pending.then(|| "The project is being read again: wait for it to end".to_owned())
        });
        let dialog = Dialog::new(("state", self.opening), title).width(WIDTH);
        let asked = dialog.show(ctx, |ui, answers| {
            let mut is_taken_back = self.name_field(ui, known);
            is_taken_back |= self.description_field(ui);
            ui.add_space(8.0);
            ui.muted_label(OTHERS_USUAL);
            ui.add_space(8.0);
            self.switch_checks(ui, known);
            is_taken_back |= self.list(ui, known);
            ui.add_space(8.0);
            is_taken_back |= self.net_field(ui, known);
            if is_taken_back {
                // The dialog would close on the Escape that took a text back
                ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            }
            for why in self.refusals() {
                ui.badge(
                    "not taken",
                    Tone::Warn,
                    "The text in the field is not in the state",
                );
                ui.label(why);
            }
            if let Some(why) = self.stale(known) {
                ui.badge(
                    "changed",
                    Tone::Warn,
                    "The project file was read again meanwhile",
                );
                ui.label(why);
            }
            if self.given.is_some() {
                ui.add_space(8.0);
                is_removed = self.remove_button(ui, stale.as_deref());
            }
            let cancel = ActionButton::new("Cancel", "Leaves the project file as it is");
            answers.button(cancel, Answer::Cancel);
            let save = ActionButton::new("Save", "Writes the state to the project file");
            // Not primary: Enter sets a field, and would save with it, also without a voltage it just refused
            let save = save.disabled_because(stale.or_else(|| self.problem(known)));
            answers.button(save, Answer::Save);
        });
        let state = match asked {
            _ if is_removed => None,
            None => return Some(self),
            Some(DialogOutcome::Answer(Answer::Save)) => Some(self.def()),
            Some(DialogOutcome::Answer(Answer::Cancel) | DialogOutcome::Dismissed) => return None,
        };
        let edit = Edit::State {
            name: self.name,
            state,
        };
        out.push(Request::Edit(self.project, vec![edit]));
        None
    }

    /// What the project file says of the state now, where that is not what the dialog began with
    fn stale(&self, known: &ProjectStates) -> Option<String> {
        let given = self.given.as_ref()?;
        let again = "cancel, and edit it again";
        match known.named.iter().find(|n| n.name == self.name) {
            Some(now) if now.def == *given => None,
            Some(_) => Some(format!(
                "The project file says something else of {} now: {again}",
                self.name
            )),
            None => Some(format!("The project file has no state {} now", self.name)),
        }
    }

    /// Why each text that still shows in a field was not taken
    fn refusals(&self) -> impl Iterator<Item = &String> {
        let rows = self.rows.iter().filter_map(|r| r.refused.as_ref());
        rows.chain(&self.refused)
    }

    /// Draws the field of the name; whether Escape took its text back
    fn name_field(&mut self, ui: &mut Ui, known: &ProjectStates) -> bool {
        let fixed = "A state keeps its name: remove it and name a new one";
        let field = TextField::new(&self.name)
            .id_salt("state name")
            .label("Name of the state")
            .hint("sleep")
            .tooltip("What the bottom bar calls the state")
            .disabled_because(self.given.is_some().then_some(fixed))
            .trim()
            .show(ui);
        if let Some(name) = field.committed {
            self.name = name;
        }
        if self.given.is_none()
            && !self.name.is_empty()
            && let Some(why) = name_problem(&self.name, known)
        {
            ui.label(why);
        }
        field.taken_back
    }

    /// Draws the field of the description; whether Escape took its text back
    fn description_field(&mut self, ui: &mut Ui) -> bool {
        let field = TextField::new(&self.description)
            .id_salt("state description")
            .label("Description of the state")
            .hint("what the product does in it")
            .tooltip("Optional: shown beside the state's name")
            .trim()
            .show(ui);
        if let Some(text) = field.committed {
            self.description = text;
        }
        field.taken_back
    }

    /// The boards and the sources, each to change in the state
    fn switch_checks(&mut self, ui: &mut Ui, known: &ProjectStates) {
        if self.switches.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (key, is_changed) in &mut self.switches {
                let check = ui.check(is_changed, words::changed(key));
                if !known.switches.iter().any(|r| r.key == *key) {
                    check.on_hover_text("The project has no such board or source now");
                }
            }
        });
        ui.add_space(8.0);
    }

    /// Every rail, with what the state says of it; whether Escape took a text back
    fn list(&mut self, ui: &mut Ui, known: &ProjectStates) -> bool {
        if self.rows.is_empty() {
            ui.muted_label("The design has no rail: name a net below.");
            return false;
        }
        let mut is_taken_back = false;
        let scroll = ScrollArea::vertical().max_height(LIST_HEIGHT_MAX);
        scroll.show(ui, |ui| {
            Grid::new("state rails").num_columns(3).show(ui, |ui| {
                for row in &mut self.rows {
                    is_taken_back |= row.show(ui, known);
                    ui.end_row();
                }
            });
        });
        is_taken_back
    }

    /// Takes a net that is no rail into the list; whether Escape took the text back
    fn net_field(&mut self, ui: &mut Ui, known: &ProjectStates) -> bool {
        let field = TextField::new("")
            .id_salt("state net")
            .label("Another net for the state")
            .hint("another net")
            .tooltip(
                "The name of a net that is not in the list, with its sheets where others share it",
            )
            .trim()
            .show(ui);
        if is_touched(&field) {
            self.refused = None;
        }
        let Some(typed) = &field.committed else {
            return field.taken_back;
        };
        let net = net_of(known, typed);
        self.refused = match net {
            Err(why) => Some(why),
            Ok(net) if self.rows.iter().any(|r| r.net == net) => {
                Some(format!("{typed} is in the list already"))
            }
            Ok(net) => {
                self.rows.push(Row {
                    net,
                    is_off: false,
                    volts: None,
                    refused: None,
                });
                None
            }
        };
        if self.refused.is_some() {
            field.refuse(ui.ctx());
        }
        false
    }

    /// Whether the person confirmed to remove the state; `why_off` tells why it cannot be removed now
    fn remove_button(&self, ui: &mut Ui, why_off: Option<&str>) -> bool {
        let tooltip = "Takes the state out of the project file";
        let question = format!("Remove {}? The project file loses what it says.", self.name);
        let button = ConfirmButton::new("remove state", "Remove…", tooltip);
        let button = button.question(question).confirm("Remove state", tooltip);
        let button = button.disabled_because(why_off);
        ui.horizontal(|ui| button.show(ui).confirmed).inner
    }

    /// Why the state cannot be saved as it is
    fn problem(&self, known: &ProjectStates) -> Option<String> {
        let name = match self.given {
            Some(_) => None,
            None => name_problem(&self.name, known),
        };
        let is_switched = self.switches.iter().any(|(_, is_changed)| *is_changed);
        let says_nothing = !is_switched && self.rows.iter().all(|r| !r.is_off && r.volts.is_none());
        name.or_else(|| self.refusals().next().cloned())
            .or_else(|| {
                says_nothing
                    .then(|| "Change one switch at least, or give a rail its voltage".to_owned())
            })
    }

    fn def(&self) -> StateDef {
        let changed = |kind: SwitchKind| {
            let keys = self
                .switches
                .iter()
                .filter(move |(key, is)| *is && key.kind == kind);
            keys.map(|(key, _)| key.name.clone()).collect()
        };
        let off = self.rows.iter().filter(|r| r.is_off);
        let on = self.rows.iter().filter(|r| !r.is_off);
        StateDef {
            description: (!self.description.is_empty()).then(|| self.description.clone()),
            detached: changed(SwitchKind::Board),
            absent: changed(SwitchKind::Source),
            off: off.map(|r| r.net.clone()).collect(),
            voltages: on.filter_map(|r| Some((r.net.clone(), r.volts?))).collect(),
        }
    }
}

/// Why a new state cannot have this name
fn name_problem(name: &str, known: &ProjectStates) -> Option<String> {
    if name.is_empty() {
        return Some("The state needs a name".to_owned());
    }
    if let Some(given) = [OFF, ALL_ON]
        .into_iter()
        .find(|g| name.eq_ignore_ascii_case(g))
    {
        return Some(format!("{given} is a state every project has"));
    }
    let is_taken = known.named.iter().any(|n| n.name == name);
    is_taken.then(|| format!("The project file has a state {name} already"))
}

/// The boards and sources of the project and those `def` names, with whether `def` changes them
fn switches(known: &ProjectStates, def: &StateDef) -> Vec<(SwitchKey, bool)> {
    let detached = def.detached.iter().map(SwitchKey::board);
    let absent = def.absent.iter().map(SwitchKey::source);
    let changed: BTreeSet<SwitchKey> = detached.chain(absent).collect();
    let rows = known.switches.iter().map(|r| &r.key);
    let rows = rows.filter(|k| k.kind != SwitchKind::Supply);
    let mut keys: Vec<SwitchKey> = rows.cloned().collect();
    let gone = changed.iter().filter(|k| !keys.contains(k));
    let gone: Vec<SwitchKey> = gone.cloned().collect();
    keys.extend(gone);
    keys.into_iter()
        .map(|key| {
            let is_changed = changed.contains(&key);
            (key, is_changed)
        })
        .collect()
}

/// The net a person means by its name in the project file or as the app shows it; why not when it is none, or several
fn net_of(known: &ProjectStates, typed: &str) -> Result<String, String> {
    if known.nets.contains(typed) {
        return Ok(typed.to_owned());
    }
    let is_meant = |net: &&String| words::plain(net) == typed || words::rail(net) == typed;
    let mut meant = known.nets.iter().filter(is_meant);
    match (meant.next(), meant.next()) {
        (Some(net), None) => Ok(net.clone()),
        (Some(one), Some(other)) => Err(format!(
            "Several nets are called {typed}: say which, such as {} or {}",
            words::plain(one),
            words::plain(other)
        )),
        (None, _) => Err(format!("The project's boards have no net {typed}")),
    }
}

/// Whether a refused text is no longer what the field shows
fn is_touched(field: &TextFieldResponse) -> bool {
    field.response.changed() || field.taken_back || field.committed.is_some()
}

impl Row {
    /// Draws the net, and what the state says of it; whether Escape took the voltage's text back
    fn show(&mut self, ui: &mut Ui, known: &ProjectStates) -> bool {
        let name = known.names.short(&self.net);
        let foreign = known.foreign.get(&self.net).map(|board| {
            format!("{board}, a linked board, has the rail: its own project file states it")
        });
        if known.stated.contains(&self.net) || known.nets.contains(&self.net) {
            let coloured = draw::board_text(ui, &known.project, &name, None, |text| text);
            let text = coloured.map_or_else(|| WidgetText::from(&name), WidgetText::from);
            ui.label(text).on_hover_text(words::plain(&self.net));
        } else {
            let why = "The project's boards have no net of this name";
            ui.muted_label(&name).on_hover_text(why);
        }
        let check = ui
            .add_enabled_ui(foreign.is_none(), |ui| ui.check(&mut self.is_off, "Off"))
            .inner
            .on_hover_text("The rail has no power in this state");
        ui.ctx().accesskit_node_builder(check.id, |node| {
            node.set_label(format!("{name} is off"));
        });
        if let Some(why) = &foreign {
            check.on_disabled_hover_text(why.as_str());
        }
        if self.is_off {
            self.volts = None;
            self.refused = None;
        }
        let off = || {
            self.is_off
                .then(|| "The rail is off in this state".to_owned())
        };
        let text = self.volts.map(|v| v.to_string()).unwrap_or_default();
        let field = TextField::new(&text)
            .id_salt(("state volts", &self.net))
            .label(format!("Voltage of {name}"))
            .hint("not stated")
            .tooltip(
                "The rail is on, at this voltage: 1.8, 3 to 4.2, or 3.7 (3 to 4.2). An empty text takes it back.",
            )
            .disabled_because(foreign.or_else(off))
            .width(VOLTS_WIDTH)
            .trim()
            .show(ui);
        if is_touched(&field) {
            self.refused = None;
        }
        match field.committed.as_deref() {
            None => {}
            Some("") => self.volts = None,
            Some(typed) => match typed.parse::<NetVoltage>() {
                Ok(volts) => self.volts = Some(volts),
                Err(e) => {
                    field.refuse(ui.ctx());
                    self.refused = Some(format!("Voltage of {name}: {e}"));
                }
            },
        }
        field.taken_back
    }
}
