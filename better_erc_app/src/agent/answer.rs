//! What a [`Command`] answers: rows of the workspace's queries as JSON, on the thread that asks. What changes the app
//! goes through [`Session::apply`], as a click does.

use super::commands::{Boards, Command, PowerRows};
use crate::session::{Request, Session};
use better_erc::workspace::query::{PowerGraph, Waived};
use better_erc::workspace::{
    FindingFilter, GroupBy, ItemRef, LoadState, ProjectInfo, ProjectName, Scope, Selection,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Most rows of one answer: a list of parts at this length still fits what an agent reads at once
const ROWS_MAX: usize = 50;

/// Most items an agent selects at once
const ITEMS_MAX: usize = 200;

/// The answer to `command` of the agent of `own`, or why there is none, in words for the agent
pub(super) fn answer(
    session: &Session,
    own: &ProjectName,
    command: Command,
) -> Result<Value, String> {
    let on = |project: Option<String>| selected(session, own, project);
    match command {
        Command::Projects {} => projects(session, own),
        Command::Selection {} => {
            let focus = session.focus();
            to_json(&json!({ "items": &*focus.selection, "scope": focus.scope }))
        }
        Command::Findings {
            project,
            checks,
            severities,
            item,
            text,
            waived,
            skip,
        } => {
            let filter = FindingFilter {
                checks,
                severities: severities.into_iter().map(Into::into).collect(),
                item: item.map(|i| item_of(session, own, &i)).transpose()?,
                text,
                waived: if waived { Waived::Show } else { Waived::Hide },
                ..FindingFilter::default()
            };
            findings(&on(project)?, &filter, skip)
        }
        Command::Parts {
            project,
            text,
            skip,
        } => {
            let mut rows = on(project)?.parts();
            rows.retain(|row| {
                let more = [&row.value, &row.class, &row.mpn, &row.footprint];
                let more = more.into_iter().flatten().map(String::as_str);
                has(&text, more.chain([row.part.name.as_str()]))
            });
            page(&rows, skip)
        }
        Command::Part { item } => {
            let item = item_of(session, own, &item)?;
            let detail = selected_of(session, &item).part(&item);
            to_json(&detail.ok_or_else(|| format!("{item} is no part"))?)
        }
        Command::Nets {
            project,
            text,
            skip,
        } => {
            let mut rows = on(project)?.nets();
            rows.retain(|row| {
                let class = row.class.as_deref();
                has(&text, class.into_iter().chain([row.net.name.as_str()]))
            });
            page(&rows, skip)
        }
        Command::Net { item } => {
            let item = item_of(session, own, &item)?;
            let detail = selected_of(session, &item).net(&item);
            to_json(&detail.ok_or_else(|| format!("{item} is no net"))?)
        }
        Command::Power {
            project,
            rows,
            skip,
        } => power(&on(project)?.power(), rows, skip),
        Command::Calculations {
            project,
            name,
            skip,
        } => calculations(&on(project)?, name.as_deref(), skip),
        Command::Select { items } => select(session, own, &items),
        Command::ShowPage { page } => {
            done(session, Request::ShowPage(page));
            Ok(json!({ "page": page.key() }))
        }
        Command::SetScope { boards, project } => {
            let project = project_of(session, own, project)?.name;
            let scope = match boards {
                Boards::All => Scope::Workspace,
                Boards::Own => Scope::Project(project),
                Boards::Linked => Scope::System(project),
            };
            done(session, Request::Scope(scope.clone()));
            to_json(&json!({ "scope": scope }))
        }
        Command::SetPowerState { project, state } => power_state(session, own, project, state),
    }
}

fn to_json(value: &impl Serialize) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|e| format!("the answer has no JSON form: {e}"))
}

/// Does what a click would, and shows it
fn done(session: &Session, request: Request) {
    session.apply([request]);
    if let Some(repainter) = session.repainter() {
        repainter.repaint();
    }
}

/// Whether one of `texts` has `wanted` in it, whatever the case
fn has<'t>(wanted: &str, texts: impl IntoIterator<Item = &'t str>) -> bool {
    let wanted = wanted.to_lowercase();
    let mut texts = texts.into_iter();
    wanted.is_empty() || texts.any(|text| text.to_lowercase().contains(&wanted))
}

/// The rows after the first `skip`, with how to ask for the rest
fn page(rows: &[impl Serialize], skip: usize) -> Result<Value, String> {
    let end = rows.len().min(skip.saturating_add(ROWS_MAX));
    let shown = rows.get(skip..end).unwrap_or_default();
    let mut answer = json!({ "total": rows.len(), "rows": to_json(&shown)? });
    if end < rows.len() {
        answer["next"] = end.into();
    }
    Ok(answer)
}

fn project_of(
    session: &Session,
    own: &ProjectName,
    named: Option<String>,
) -> Result<ProjectInfo, String> {
    let name = named.as_deref().unwrap_or(own.as_str());
    let projects = session.workspace().projects();
    let known: Vec<&str> = projects.iter().map(|p| p.name.as_str()).collect();
    let unknown = format!(
        "no project {name:?} is open; the open ones: {}",
        known.join(", ")
    );
    let mut projects = projects.into_iter();
    projects.find(|p| p.name.as_str() == name).ok_or(unknown)
}

/// The boards of a project with those linked to them
fn selected(
    session: &Session,
    own: &ProjectName,
    project: Option<String>,
) -> Result<Selection, String> {
    let info = project_of(session, own, project)?;
    let name = &info.name;
    let selection = session.workspace().select(&Scope::System(name.clone()));
    if !selection.projects.is_empty() {
        return Ok(selection);
    }
    Err(match info.error {
        Some(error) => format!("{name} was not loaded: {error}"),
        None => format!("{name} is still being read: ask again in a moment"),
    })
}

fn selected_of(session: &Session, item: &ItemRef) -> Selection {
    let scope = Scope::System(item.project.clone());
    session.workspace().select(&scope)
}

/// The item `text` names, with its project or in the project `own`
fn item_of(session: &Session, own: &ProjectName, text: &str) -> Result<ItemRef, String> {
    let workspace = session.workspace();
    let whole = text.parse::<ItemRef>().ok();
    if let Some(item) = whole.filter(|item| workspace.resolve(item).is_some()) {
        return Ok(item);
    }
    let item = ItemRef::in_project(own, text).ok();
    item.filter(|item| workspace.resolve(item).is_some())
        .ok_or_else(|| {
            format!(
                "no open project has the item {text:?}: take one from the `item` of another answer"
            )
        })
}

fn projects(session: &Session, own: &ProjectName) -> Result<Value, String> {
    let workspace = session.workspace();
    let rows = workspace.projects().into_iter().map(|p| {
        let snapshot = workspace.snapshot(&p.name);
        let states = snapshot.as_ref().map(|s| s.power_states());
        let not_checked = snapshot.as_ref().and_then(|s| s.run.as_ref().err());
        json!({
            "is_yours": p.name == *own,
            "name": p.name,
            "path": p.path.display().to_string(),
            "state": p.state,
            "is_current": p.state == LoadState::Ready,
            "error": p.error.map(|e| e.to_string()),
            "not_checked": not_checked.map(|e| e.to_string()),
            "generation": p.generation,
            "power_state": p.power_state,
            "power_states": states,
        })
    });
    to_json(&rows.collect::<Vec<_>>())
}

fn findings(on: &Selection, filter: &FindingFilter, skip: usize) -> Result<Value, String> {
    let not_checked = on.not_checked();
    // An empty list would read as a clean design
    if let Some((project, why)) = not_checked.first() {
        return Err(format!("the checks of {project} could not run: {why}"));
    }
    let groups = on.findings(filter, GroupBy::Severity);
    let rows: Vec<_> = groups.iter().flat_map(|group| &group.findings).collect();
    page(&rows, skip)
}

fn power(graphs: &[PowerGraph], rows: PowerRows, skip: usize) -> Result<Value, String> {
    let mut all = Vec::new();
    for graph in graphs {
        let of_graph = match rows {
            PowerRows::Rails => to_json(&graph.rails),
            PowerRows::Sources => to_json(&graph.sources),
            PowerRows::Converters => to_json(&graph.converters),
            PowerRows::Feeds => to_json(&graph.feeds),
            PowerRows::States => to_json(&graph.states),
        }?;
        let Value::Array(of_graph) = of_graph else {
            continue;
        };
        for mut row in of_graph {
            row["circuit"] = graph.name.as_str().into();
            all.push(row);
        }
    }
    let mut answer = page(&all, skip)?;
    answer["power_state"] = to_json(&graphs.first().and_then(|g| g.state.as_ref()))?;
    Ok(answer)
}

fn calculations(on: &Selection, name: Option<&str>, skip: usize) -> Result<Value, String> {
    let sections = on.calculate(&BTreeMap::new());
    let Some(name) = name else {
        let rows = sections.iter().map(|section| {
            let (known, unknown) = section.split();
            json!({
                "name": section.name,
                "title": section.title,
                "summary": section.summary,
                "circuits": known.len(),
                "without_a_known_figure": unknown.len(),
                "missing": section.missing,
            })
        });
        return to_json(&rows.collect::<Vec<_>>());
    };
    let known: Vec<&str> = sections.iter().map(|s| s.name.as_str()).collect();
    let section = sections.iter().find(|s| s.name == name).ok_or_else(|| {
        format!(
            "no calculation {name:?}; the calculations: {}",
            known.join(", ")
        )
    })?;
    let mut answer = page(&section.entries, skip)?;
    answer["notes"] = to_json(&section.notes)?;
    Ok(answer)
}

fn select(session: &Session, own: &ProjectName, texts: &[String]) -> Result<Value, String> {
    if texts.len() > ITEMS_MAX {
        return Err(format!("at most {ITEMS_MAX} items are selected at once"));
    }
    let mut items = Vec::new();
    for text in texts {
        let item = item_of(session, own, text)?;
        // A net is selected on every board it runs on
        let net = selected_of(session, &item).net(&item);
        items.extend(net.map_or_else(|| vec![item], |net| net.row.members));
    }
    let answer = to_json(&json!({ "selected": items }));
    done(session, Request::Select(items));
    answer
}

fn power_state(
    session: &Session,
    own: &ProjectName,
    project: Option<String>,
    state: Option<String>,
) -> Result<Value, String> {
    let project = project_of(session, own, project)?.name;
    let snapshot = session.workspace().snapshot(&project);
    let snapshot = snapshot.ok_or_else(|| format!("{project} is not loaded"))?;
    let known = snapshot.power_states();
    if let Some(state) = &state
        && !known.contains(&state.as_str())
    {
        return Err(format!(
            "no power state {state:?}; the states: {}",
            known.join(", ")
        ));
    }
    let answer = json!({ "project": &project, "power_state": &state });
    done(session, Request::PowerState { project, state });
    Ok(answer)
}
