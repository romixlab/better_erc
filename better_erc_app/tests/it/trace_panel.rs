//! The panel of the Trace page: every net, to start a trace from.

use crate::history::click_with;
use crate::support::{app, options, schematic, settle};
use better_erc::lookup::NetPower;
use better_erc::workspace::query::NetRow;
use better_erc::workspace::{Item, Scope};
use better_erc_app::BetterErcApp;
use better_erc_app::session::Request;
use better_erc_app::views::TraceView;
use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, TouchPhase, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use ve_app::Layout;

type App = Harness<'static, BetterErcApp>;

const DESIGN: &str = "i2c-18_discrete_translator";
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
/// More nets than the panel has room for
const MANY: &str = "test-4_forty_rails";

fn trace_view() -> Layout {
    Layout::tabs_of(vec![Box::<TraceView>::default()])
}

/// The Trace page with its panel
fn page(designs: &[&str]) -> App {
    let mut options = options(designs.iter().map(|d| schematic(d)).collect(), trace_view);
    options.shell = options.shell.slot_panels(true, false);
    let mut h = app(options);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Num7);
    settle(&mut h);
    h
}

/// The panel's filter field: the one furthest to the left
fn field(h: &App) -> Node<'_> {
    let fields = h.get_all_by_role(Role::TextInput);
    fields
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap()
}

/// The rows of the list from the top, as far as they are drawn
fn rows(h: &App) -> Vec<Node<'_>> {
    let field = field(h).rect();
    let buttons = h.get_all_by_role(Role::Button);
    let mut rows: Vec<_> = buttons
        .filter(|n| n.accesskit_node().toggled().is_some())
        .filter(|n| n.rect().top() > field.bottom() && n.rect().left() < field.right())
        .filter(|n| n.rect().left() >= field.left() - 8.0)
        .collect();
    rows.sort_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
    rows
}

fn name(node: &Node<'_>) -> String {
    node.accesskit_node().label().unwrap_or_default()
}

fn names(h: &App) -> Vec<String> {
    rows(h).iter().map(name).collect()
}

fn row<'h>(h: &'h App, label: &str) -> Node<'h> {
    let row = rows(h).into_iter().find(|r| name(r) == label);
    row.unwrap_or_else(|| panic!("no row {label} in {:?}", names(h)))
}

/// The rows marked as the traced net
fn current(h: &App) -> Vec<String> {
    let rows = rows(h);
    let marked = rows
        .iter()
        .filter(|r| r.accesskit_node().toggled() == Some(Toggled::True));
    marked.map(name).collect()
}

fn type_text(h: &mut App, text: &str) {
    field(h).focus();
    settle(h);
    field(h).type_text(text);
    settle(h);
}

fn press(h: &mut App, key: Key) {
    h.key_press(key);
    settle(h);
}

fn selected_net(h: &App) -> Option<String> {
    let focus = h.state().session().focus();
    focus.selection.iter().find_map(|i| match &i.item {
        Item::Net(net) => Some(net.name.clone()),
        _ => None,
    })
}

/// Chooses a group in the box over the list
fn choose(h: &mut App, from: &str, group: &str) {
    {
        let mut boxes = h.get_all_by_role(Role::ComboBox);
        let own = |n: &Node<'_>| n.accesskit_node().value().as_deref() == Some(from);
        boxes.rfind(own).unwrap().click();
    }
    settle(h);
    h.get_by_label(group).click();
    settle(h);
}

fn scroll(h: &mut App, points: f32) {
    let at = rows(h)[2].rect().center();
    h.event(Event::PointerMoved(at));
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -points),
        phase: TouchPhase::Move,
        modifiers: Modifiers::NONE,
        source: egui::MouseWheelSource::Unknown,
    });
    settle(h);
}

#[test]
fn the_panel_lists_every_net_and_a_click_starts_there() {
    let mut h = page(&[DESIGN]);
    h.get_by_label("Find a net or a pin");
    row(&h, "/SCL_5V").click();
    settle(&mut h);
    assert!(h.query_by_label("Find a net or a pin").is_none());
    assert_eq!(selected_net(&h).as_deref(), Some("/SCL_5V"));
    assert_eq!(current(&h), ["/SCL_5V"]);
    h.snapshot("trace_panel");
}

#[test]
fn the_field_filters_by_name_and_enter_starts_the_first() {
    let mut h = page(&[DESIGN]);
    type_text(&mut h, "scl");
    let shown = names(&h);
    assert_eq!(
        shown,
        ["/SCL_1V8", "/SCL_3V3", "/SCL_5V", "/SCL_CONN"],
        "natural order"
    );
    h.get_by_label_contains("4 of ");
    press(&mut h, Key::Enter);
    assert_eq!(current(&h), ["/SCL_1V8"]);
    type_text(&mut h, " no such net");
    h.get_by_label_contains("No net matches ‘scl");
}

#[test]
fn up_and_down_move_and_enter_starts() {
    let mut h = page(&[DESIGN]);
    type_text(&mut h, "scl");
    for key in [Key::ArrowDown, Key::ArrowDown, Key::ArrowUp] {
        press(&mut h, key);
    }
    assert!(current(&h).is_empty(), "a move starts nothing");
    press(&mut h, Key::Enter);
    assert_eq!(current(&h), ["/SCL_3V3"]);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(current(&h), ["/SCL_5V"], "the field keeps the keyboard");
}

#[test]
fn a_ground_is_listed_and_off_with_the_reason() {
    let mut h = page(&[DESIGN]);
    let ground = row(&h, "GND");
    assert!(ground.accesskit_node().is_disabled());
    ground.hover();
    settle(&mut h);
    h.get_by_label_contains("A ground is the return of every signal");
    row(&h, "GND").click();
    settle(&mut h);
    assert!(selected_net(&h).is_none());
}

#[test]
fn the_group_is_the_pages_own() {
    let mut h = page(&[DESIGN]);
    let all = names(&h);
    choose(&mut h, "All", "Rails and grounds");
    let rails = names(&h);
    assert!(rails.len() < all.len() && rails.contains(&"GND".to_owned()));
    assert!(!rails.contains(&"/SCL_5V".to_owned()), "{rails:?}");
    let session = h.state().session();
    let filters = session.filters(&session.focus().scope);
    assert!(filters.trace.is_some() && filters.nets.is_none());
    choose(&mut h, "Rails and grounds", "All");
    assert_eq!(names(&h), all);
}

#[test]
fn a_click_leaves_the_list_where_it_is() {
    let mut h = page(&[MANY]);
    let all = names(&h);
    scroll(&mut h, 300.0);
    let before = names(&h);
    assert_ne!(before, all, "scrolled");
    let (label, top) = {
        let rows = rows(&h);
        let on = |r: &&Node<'_>| !r.accesskit_node().is_disabled();
        // The last rows can be cut by the end of the panel
        let row = rows
            .iter()
            .rev()
            .skip(3)
            .find(on)
            .expect("a signal in sight");
        (name(row), row.rect().top())
    };
    row(&h, &label).click();
    settle(&mut h);
    assert_eq!(current(&h), std::slice::from_ref(&label));
    assert_eq!(row(&h, &label).rect().top(), top, "the list did not move");
}

#[test]
fn go_back_and_forward_lead_to_the_start_before_and_after() {
    let mut h = page(&[DESIGN]);
    for net in ["/SCL_5V", "/SCL_3V3"] {
        row(&h, net).click();
        settle(&mut h);
    }
    let mut step = |button, net: &str| {
        click_with(&mut h, button);
        assert_eq!(current(&h), [net]);
        assert_eq!(selected_net(&h).as_deref(), Some(net));
    };
    step(PointerButton::Extra1, "/SCL_5V");
    step(PointerButton::Extra2, "/SCL_3V3");
}

#[test]
fn a_start_from_elsewhere_is_scrolled_into_view() {
    let mut h = page(&[MANY]);
    let session = h.state().session().clone();
    let nets = session.workspace().select(&Scope::Workspace);
    let nets = nets.nets();
    let is_signal = |n: &&NetRow| n.power == NetPower::Signal;
    let last = nets.iter().rfind(is_signal).unwrap().net.item.clone();
    let Item::Net(net) = &last.item else {
        panic!("{last} is no net")
    };
    assert!(!names(&h).contains(&net.name), "out of sight at first");
    session.apply([Request::Select(vec![last.clone()])]);
    settle(&mut h);
    assert_eq!(current(&h), std::slice::from_ref(&net.name));
}

#[test]
fn several_boards_have_their_nets_under_their_names() {
    /// The board names in the list, from the top
    fn boards(h: &App) -> Vec<String> {
        let labels = h.get_all_by_role(Role::Label);
        let names = labels.filter_map(|n| n.accesskit_node().value());
        let is_board = |n: &String| n.contains("linked_board") || n == DESIGN;
        names.filter(is_board).collect()
    }
    let mut h = page(&[LINKED, DESIGN]);
    let own = "i2c-1_pull_ups_on_linked_board";
    assert_eq!(boards(&h), [own.to_owned(), format!("{own}/sensor")]);
    type_text(&mut h, "scl");
    // The bus runs over both linked boards and is listed once, where its name is from
    assert_eq!(boards(&h), [own, DESIGN]);
    let nets = names(&h);
    assert_eq!(nets.iter().filter(|n| *n == "/SCL").count(), 1, "{nets:?}");
}

#[test]
fn without_a_design_there_is_no_list() {
    let h = page(&[]);
    assert!(rows(&h).is_empty());
}
