//! Undo and redo: the inverses of what was done.

use super::document::{Document, Refusal};
use super::operation::Operation;

/// How many steps can be taken back; the oldest goes first
pub const STEPS_MAX: usize = 1000;

/// What was done to a document, to take it back and do it again
#[derive(Clone, Debug, Default)]
pub struct History {
    /// The inverses of what was done, the last one at the end
    done: Vec<Step>,
    /// The inverses of what was taken back, the last one at the end
    undone: Vec<Step>,
}

#[derive(Clone, Debug)]
struct Step {
    /// What the person did, for the menu: `Move R501`
    name: String,
    operation: Operation,
}

impl History {
    /// Does an operation and keeps how to take it back. What was taken back before cannot be done again after it.
    pub fn apply(
        &mut self,
        on: &mut dyn Document,
        name: impl Into<String>,
        operation: &Operation,
    ) -> Result<(), Refusal> {
        if operation.is_empty() {
            return Ok(());
        }
        let inverse = on.apply(operation)?;
        self.undone.clear();
        if self.done.len() == STEPS_MAX {
            self.done.remove(0);
        }
        self.done.push(Step {
            name: name.into(),
            operation: inverse,
        });
        Ok(())
    }

    /// Takes the last step back; its name, `None` when there is none. A refused one stays the last step.
    pub fn undo(&mut self, on: &mut dyn Document) -> Result<Option<String>, Refusal> {
        turn(&mut self.done, &mut self.undone, on)
    }

    /// Does the step again that was taken back last; its name, `None` when there is none
    pub fn redo(&mut self, on: &mut dyn Document) -> Result<Option<String>, Refusal> {
        turn(&mut self.undone, &mut self.done, on)
    }

    /// What [`History::undo`] would take back
    pub fn undo_name(&self) -> Option<&str> {
        self.done.last().map(|s| s.name.as_str())
    }

    /// What [`History::redo`] would do again
    pub fn redo_name(&self) -> Option<&str> {
        self.undone.last().map(|s| s.name.as_str())
    }

    /// Forgets every step: the document was changed by another program, and the inverses no longer fit
    pub fn clear(&mut self) {
        *self = History::default();
    }
}

/// Applies the last step of `from` and puts its inverse on `to`
fn turn(
    from: &mut Vec<Step>,
    to: &mut Vec<Step>,
    on: &mut dyn Document,
) -> Result<Option<String>, Refusal> {
    let Some(step) = from.last() else {
        return Ok(None);
    };
    let inverse = on.apply(&step.operation)?;
    let name = step.name.clone();
    from.pop();
    to.push(Step {
        name: name.clone(),
        operation: inverse,
    });
    Ok(Some(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::ItemId;

    /// The text of one field
    struct Field(String);

    impl Document for Field {
        fn apply(&mut self, operation: &Operation) -> Result<Operation, Refusal> {
            let Operation::SetField {
                symbol,
                field,
                text,
            } = operation
            else {
                return Err(Refusal::Unsupported("this"));
            };
            Ok(Operation::SetField {
                symbol: symbol.clone(),
                field: field.clone(),
                text: std::mem::replace(&mut self.0, text.clone()),
            })
        }
    }

    fn set(text: &str) -> Operation {
        Operation::SetField {
            symbol: ItemId("1".into()),
            field: "Value".into(),
            text: text.into(),
        }
    }

    #[test]
    fn steps_are_taken_back_and_done_again_in_their_order() {
        let (mut on, mut history) = (Field("10k".into()), History::default());
        history.apply(&mut on, "22k", &set("22k")).unwrap();
        history.apply(&mut on, "47k", &set("47k")).unwrap();
        assert_eq!(history.undo(&mut on).unwrap().as_deref(), Some("47k"));
        assert_eq!(on.0, "22k");
        assert_eq!(history.undo(&mut on).unwrap().as_deref(), Some("22k"));
        assert_eq!((on.0.as_str(), history.undo_name()), ("10k", None));
        assert_eq!(history.undo(&mut on).unwrap(), None);
        assert_eq!(history.redo(&mut on).unwrap().as_deref(), Some("22k"));
        assert_eq!((on.0.as_str(), history.redo_name()), ("22k", Some("47k")));
    }

    #[test]
    fn a_new_step_ends_what_can_be_done_again() {
        let (mut on, mut history) = (Field("10k".into()), History::default());
        history.apply(&mut on, "22k", &set("22k")).unwrap();
        history.undo(&mut on).unwrap();
        history.apply(&mut on, "47k", &set("47k")).unwrap();
        assert_eq!(history.redo_name(), None);
    }

    #[test]
    fn a_refused_step_changes_nothing() {
        let (mut on, mut history) = (Field("10k".into()), History::default());
        let wrong = Operation::Remove(vec![ItemId("1".into())]);
        assert!(history.apply(&mut on, "Delete", &wrong).is_err());
        assert_eq!((on.0.as_str(), history.undo_name()), ("10k", None));
    }

    #[test]
    fn an_operation_without_an_effect_is_no_step() {
        let (mut on, mut history) = (Field("10k".into()), History::default());
        let nothing = Operation::Remove(Vec::new());
        history.apply(&mut on, "Delete", &nothing).unwrap();
        assert_eq!(history.undo_name(), None);
    }
}
