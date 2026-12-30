//! What stands around the views: the inspector on the right and the open projects as tabs. The panels are drawn from a query's answer and return requests, as a view does.

mod board_facts;
pub(crate) mod inspector;
pub(crate) mod projects;

pub(crate) use board_facts::FactsDialog;
pub(crate) use inspector::Inspector;
pub(crate) use projects::ProjectTabs;
