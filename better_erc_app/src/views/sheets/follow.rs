//! From a connector to the board it is linked to: a double click on a pin opens the sheet of the pin it meets.

use super::scene::SheetScene;
use crate::session::{Query, Session};
use better_erc::edit::{Hit, Target};
use better_erc::workspace::query::{LinkEnd, LinkPin};
use better_erc::workspace::{ItemRef, Scope, Selection};
use std::collections::{BTreeMap, BTreeSet};

/// The pins that meet a pin of another board, by that pin
type Links = BTreeMap<ItemRef, Vec<FarPin>>;

/// What each linked pin of the selected boards meets, as the links are drawn
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct LinksQuery;

/// A pin on the other side of a link
#[derive(Clone, Debug, PartialEq, Eq)]
struct FarPin {
    pin: ItemRef,
    /// `J1.3 of sensor`
    name: String,
    /// The sheet it is drawn on
    sheet: Result<ItemRef, Unseen>,
}

/// Why the sheet of a pin cannot be shown
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unseen {
    /// The view shows other boards only
    OtherScope,
    /// The board was read from a file without drawings
    NotDrawn,
}

impl Unseen {
    /// Why, and what would help
    fn text(self) -> &'static str {
        match self {
            Unseen::OtherScope => {
                "This view does not show that board: choose the project with linked boards above the sheet"
            }
            Unseen::NotDrawn => {
                "That board has no drawing: it was read from a file without one, such as a netlist or a PDF"
            }
        }
    }
}

impl Query for LinksQuery {
    type Answer = Links;

    fn run(&self, on: &Selection) -> Links {
        let trees = on.sheets();
        let sheets = trees.iter().flat_map(|t| &t.sheets);
        let drawn: BTreeSet<&ItemRef> = sheets
            .filter(|s| s.is_drawn)
            .map(|s| &s.sheet.item)
            .collect();
        let far_pin = |end: &LinkEnd, pin: &LinkPin| {
            let shown = on.sheets_showing(std::slice::from_ref(&pin.pin));
            let sheet = shown.into_iter().next().ok_or(Unseen::OtherScope);
            FarPin {
                pin: pin.pin.clone(),
                name: format!("{}.{} of {}", end.part.name, pin.number, end.board),
                sheet: sheet.and_then(|s| match drawn.contains(&s) {
                    true => Ok(s),
                    false => Err(Unseen::NotDrawn),
                }),
            }
        };
        let mut links = Links::new();
        for table in on.links() {
            // The first way to plug is the one drawn
            let rows = table.orientations.first().map(|o| &o.rows);
            for row in rows.into_iter().flatten() {
                let ends = [
                    (&row.host, far_pin(&table.far, &row.far)),
                    (&row.far, far_pin(&table.host, &row.host)),
                ];
                for (near, far) in ends {
                    links.entry(near.pin.clone()).or_default().push(far);
                }
            }
        }
        links
    }
}

/// Works the links out before a double click needs them; call it in every frame
pub(super) fn prepare(session: &Session, scope: &Scope) {
    session.ask(scope, &LinksQuery);
}

/// The sheet of the linked board a double click on a connector's pin goes to, and what to select there; `None` for
/// what has no link, and for a link that cannot be followed: [`refused`] says why
pub(super) fn linked(
    session: &Session,
    scope: &Scope,
    (_scene, hit): (&SheetScene, &Hit),
) -> Option<(ItemRef, Vec<ItemRef>)> {
    followed(session, scope, hit)?.ok()
}

/// Why a double click on a pin does not lead to the linked board; `None` for what has no link
pub(super) fn refused(session: &Session, scope: &Scope, hit: &Hit) -> Option<String> {
    followed(session, scope, hit)?.err()
}

/// Where the link of a pin goes, or why it cannot be followed; `None` without a link
fn followed(
    session: &Session,
    scope: &Scope,
    hit: &Hit,
) -> Option<Result<(ItemRef, Vec<ItemRef>), String>> {
    if hit.target != Target::Pin {
        return None;
    }
    let reply = session.ask(scope, &LinksQuery);
    let Some(links) = &reply.value else {
        let why = match reply.error {
            Some(error) => format!("the links of the boards are not known: {error}"),
            None => {
                "the links of the boards are still being read, try again in a moment".to_owned()
            }
        };
        return Some(Err(format!("{}: {why}", hit.name)));
    };
    follow(links, hit)
}

/// The first sheet with a pin that meets one of the hit's, a stacked pin having several, and all such pins on it
fn follow(links: &Links, hit: &Hit) -> Option<Result<(ItemRef, Vec<ItemRef>), String>> {
    let far: Vec<&FarPin> = { hit.items.iter() }
        .filter_map(|i| links.get(i))
        .flatten()
        .collect();
    let first = far.first()?;
    let Some(sheet) = far.iter().find_map(|f| f.sheet.as_ref().ok()) else {
        let why = first.sheet.as_ref().err()?.text();
        return Some(Err(format!("{} meets {}. {why}.", hit.name, first.name)));
    };
    let there = far.iter().filter(|f| f.sheet.as_ref() == Ok(sheet));
    let pins = there.map(|f| f.pin.clone()).collect();
    Some(Ok((sheet.clone(), pins)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use better_erc::model::Pt;
    use better_erc::model::geometry::Rect;
    use better_erc::workspace::{OpenSpec, Workspace, WorkspaceOptions};
    use std::path::Path;
    use std::time::Duration;

    const HOST: &str = "i2c-1_pull_ups_on_linked_board";
    /// Only a hang takes this long
    const HANG: Duration = Duration::from_secs(120);

    fn item(text: &str) -> ItemRef {
        format!("{HOST}:{text}").parse().unwrap()
    }

    fn pin(items: &[ItemRef]) -> Hit {
        let at = Pt::new(0, 0);
        Hit {
            target: Target::Pin,
            name: "J1.3".into(),
            items: items.into(),
            id: None,
            field: None,
            rect: Rect { min: at, max: at },
        }
    }

    /// The links of the test schematic, asked with its own boards or with the linked one too
    fn links(with_linked: bool) -> Links {
        let sources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
        let (workspace, _events) = Workspace::new(WorkspaceOptions {
            watch: false,
            ..WorkspaceOptions::default()
        });
        let file = sources.join(format!("{HOST}/{HOST}.kicad_sch"));
        let name = workspace.open(OpenSpec::new(file));
        assert!(workspace.wait_idle(HANG), "a load hangs");
        let scope = match with_linked {
            true => Scope::System(name),
            false => Scope::Project(name),
        };
        LinksQuery.run(&workspace.select(&scope))
    }

    #[test]
    fn a_link_leads_to_the_other_board_from_both_ends() {
        let links = links(true);
        let (host, far) = (item(&format!("{HOST}/J1.3")), item("sensor/J1.3"));
        for (from, to) in [(&host, &far), (&far, &host)] {
            let (sheet, pins) = follow(&links, &pin(&[from.clone()])).unwrap().unwrap();
            assert_eq!(sheet.board, to.board);
            assert_eq!(pins, [to.clone()]);
        }
        let free = item(&format!("{HOST}/J2.3"));
        assert_eq!(follow(&links, &pin(&[free])), None);
    }

    #[test]
    fn a_link_out_of_the_scope_says_where_it_goes() {
        let host = item(&format!("{HOST}/J1.3"));
        let why = follow(&links(false), &pin(&[host])).unwrap().unwrap_err();
        assert!(why.starts_with("J1.3 meets J1.3 of sensor."), "{why}");
        assert!(why.contains("with linked boards"), "{why}");
    }

    #[test]
    fn a_stacked_pin_selects_all_it_meets_on_the_first_sheet_there_is() {
        let near = [item("a/J1.1"), item("a/J1.2"), item("a/J1.3")];
        let far = |pin: &str, sheet| FarPin {
            pin: item(pin),
            name: pin.to_owned(),
            sheet,
        };
        let sheet = item("b/sheet:/");
        let met = [
            far("c/J1.1", Err(Unseen::NotDrawn)),
            far("b/J1.2", Ok(sheet.clone())),
            far("b/J1.3", Ok(sheet.clone())),
        ];
        let links: Links = near.iter().cloned().zip(met.map(|f| vec![f])).collect();
        let to = follow(&links, &pin(&near)).unwrap();
        assert_eq!(to, Ok((sheet, vec![item("b/J1.2"), item("b/J1.3")])));
        let why = follow(&links, &pin(&near[..1])).unwrap().unwrap_err();
        assert!(why.contains("has no drawing"), "{why}");
    }
}
