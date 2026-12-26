//! The signal trace on test schematics.

use crate::support::{app, copy, options, painted, schematic, settle};
use better_erc::workspace::states::SwitchKey;
use better_erc::workspace::{Item, ItemRef};
use better_erc_app::BetterErcApp;
use better_erc_app::session::{Request, StateChange};
use better_erc_app::views::TraceView;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use ve_app::Layout;

/// An I2C bus over two MOSFET translators and a ferrite bead to a connector
const DESIGN: &str = "i2c-18_discrete_translator";
/// An I2C bus from a microcontroller to a sensor on another board
const LINKED: &str = "i2c-1_pull_ups_on_linked_board/i2c-1_pull_ups_on_linked_board";
/// Four sources, two converters, a load switch and a driven transistor
const POWER: &str = "bkf-4_live_output";
/// A mux with one signal on its common pin
const MUX: &str = "mux-5_debug_pins_reused";

fn trace_view() -> Layout {
    Layout::tabs_of(vec![Box::<TraceView>::default()])
}

fn short_view() -> Layout {
    Layout::tabs_of(vec![Box::new(TraceView::stopping_after(1))])
}

fn select(h: &mut Harness<'static, BetterErcApp>, item: &str) {
    let item = item.parse().unwrap();
    h.state().session().apply([Request::Select(vec![item])]);
    settle(h);
}

/// The trace of `item` (`net:/SCL`, `U1.3`) of a design's own board
fn trace(design: &str, item: &str, layout: fn() -> Layout) -> Harness<'static, BetterErcApp> {
    let mut h = app(options(vec![schematic(design)], layout));
    let name = design.rsplit('/').next().unwrap();
    select(&mut h, &format!("{name}:{name}/{item}"));
    h
}

fn selected(h: &Harness<'static, BetterErcApp>) -> Vec<ItemRef> {
    h.state()
        .session()
        .focus()
        .selection
        .iter()
        .cloned()
        .collect()
}

/// The view with nothing selected
fn untraced(designs: &[&str]) -> Harness<'static, BetterErcApp> {
    app(options(
        designs.iter().map(|d| schematic(d)).collect(),
        trace_view,
    ))
}

/// Types into the search field: the first is the toolbar's, the last is in the middle of an empty page
fn find(h: &mut Harness<'static, BetterErcApp>, field: usize, text: &str) {
    let fields = |h: &Harness<'static, BetterErcApp>| h.get_all_by_role(Role::TextInput).count();
    assert!(field < fields(h), "{} search fields", fields(h));
    let nth = |h: &Harness<'static, BetterErcApp>, act: &dyn Fn(egui_kittest::Node<'_>)| {
        act(h.get_all_by_role(Role::TextInput).nth(field).unwrap());
    };
    nth(h, &|f| f.focus());
    settle(h);
    nth(h, &|f| f.type_text(text));
    settle(h);
}

/// The matches in the open list, from the top
fn matches(h: &Harness<'static, BetterErcApp>) -> Vec<String> {
    let rows = h.get_all(
        egui_kittest::kittest::By::new()
            .predicate(|n| n.toggled().is_some() && n.role() == Role::Button),
    );
    // The tabs and the top bar have buttons of this kind too
    let mut fields = h.get_all_by_role(Role::TextInput);
    let under = fields.next().unwrap().rect().bottom();
    let mut rows: Vec<_> = rows
        .filter(|n| n.rect().top() > under)
        .map(|n| {
            (
                n.rect().top(),
                n.accesskit_node().label().unwrap_or_default(),
            )
        })
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, label)| label).collect()
}

fn double_click(h: &mut Harness<'static, BetterErcApp>, label: &str) {
    let at = h.get_by_label(label).rect().center();
    double_click_at(h, at);
}

fn double_click_at(h: &mut Harness<'static, BetterErcApp>, at: egui::Pos2) {
    // A frame of the harness is long, and each event takes one
    h.ctx
        .options_mut(|o| o.input_options.max_double_click_delay = 5.0);
    for pressed in [true, false, true, false] {
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    settle(h);
}

#[test]
fn the_empty_page_finds_a_net_by_keyboard() {
    let mut h = untraced(&[DESIGN]);
    h.get_by_label("Find a net or a pin");
    find(&mut h, 1, "scl_5");
    h.key_press(Key::Enter);
    settle(&mut h);
    h.get_by_label("/SCL_5V");
    h.get_by_label("/SCL_CONN");
    assert!(
        matches!(&selected(&h)[..], [ItemRef { item: Item::Net(n), .. }] if n.name == "/SCL_5V")
    );
    assert!(h.query_by_label("Find a net or a pin").is_none());
}

#[test]
fn the_toolbar_finds_a_pin_by_its_part_and_the_mouse_takes_it() {
    let mut h = trace(LINKED, "net:/SCL", trace_view);
    find(&mut h, 0, "u1.17");
    let all = matches(&h);
    assert!(all[0].starts_with("U1.17"), "{all:?}");
    h.get_by_label(&all[0]).click();
    settle(&mut h);
    assert!(
        matches!(&selected(&h)[..], [ItemRef { item: Item::Pin { part, pin }, .. }] if part.name == "U1" && pin.name == "17")
    );
}

#[test]
fn arrows_move_over_the_matches() {
    let mut h = untraced(&[DESIGN]);
    find(&mut h, 0, "/scl_");
    let all = matches(&h);
    assert_eq!(
        all[..4],
        ["/SCL_1V8", "/SCL_3V3", "/SCL_5V", "/SCL_CONN"],
        "{all:?}"
    );
    h.key_press(Key::ArrowDown);
    settle(&mut h);
    h.key_press(Key::ArrowDown);
    settle(&mut h);
    h.key_press(Key::ArrowUp);
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(
        matches!(&selected(&h)[..], [ItemRef { item: Item::Net(n), .. }] if n.name == "/SCL_3V3")
    );
}

#[test]
fn a_double_click_on_an_end_starts_at_its_pin() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", trace_view);
    double_click(&mut h, "U1.3");
    assert!(
        matches!(&selected(&h)[..], [ItemRef { item: Item::Pin { part, .. }, .. }] if part.name == "U1")
    );
    assert!(!h.get_by_label("Back").accesskit_node().is_disabled());
    h.get_by_label("U1.3");
}

#[test]
fn a_match_says_its_net_and_its_board_when_several_are_open() {
    let mut h = untraced(&[DESIGN, MUX]);
    find(&mut h, 1, "u1.3");
    h.get_by_label_contains("U1.3 SCL").hover();
    settle(&mut h);
    let text = "On /SCL_3V3\ni2c-18_discrete_translator";
    h.get_by_label_contains(text);
}

#[test]
fn a_long_list_shows_the_rest_on_a_click() {
    let mut h = untraced(&["test-4_forty_rails"]);
    find(&mut h, 0, "");
    let cut = matches(&h).len();
    // The row is scrolled out of sight, where the pointer does not reach it
    h.get_by_label_contains("Show ").click_accesskit();
    settle(&mut h);
    let all = matches(&h).len();
    assert!(all > cut, "{all} of {cut}");
    assert!(h.query_by_label_contains("more").is_none());
}

#[test]
fn escape_closes_the_list_and_starts_nothing() {
    let mut h = untraced(&[DESIGN]);
    find(&mut h, 0, "scl");
    assert!(!matches(&h).is_empty());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label("/SCL_5V").is_none());
    h.get_by_label("Find a net or a pin");
}

#[test]
fn a_ground_is_found_but_starts_nothing() {
    let mut h = untraced(&[DESIGN]);
    find(&mut h, 0, "gnd");
    assert!(h.get_by_label("GND").accesskit_node().is_disabled());
    h.get_by_label("GND").hover();
    settle(&mut h);
    h.get_by_label_contains("A ground is the return of every signal and supply");
    find(&mut h, 0, " no such net");
    h.get_by_label("No net or pin matches ‘gnd no such net’.");
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(selected(&h).is_empty());
}

#[test]
fn a_supply_is_found_and_starts_its_trace() {
    let mut h = untraced(&[DESIGN]);
    find(&mut h, 0, "+3v3");
    h.key_press(Key::Enter);
    settle(&mut h);
    h.get_by_label_contains("1 rail, ");
}

#[test]
fn without_a_design_the_search_is_off() {
    let h = untraced(&[]);
    assert!(
        h.get_by_role(Role::TextInput)
            .accesskit_node()
            .is_disabled()
    );
}

#[test]
fn a_double_click_starts_the_trace_there_and_back_undoes_it() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", short_view);
    assert!(h.get_by_label("Back").accesskit_node().is_disabled());
    assert!(h.query_by_label("/SCL_5V").is_none(), "out of the limit");
    double_click(&mut h, "/SCL_3V3");
    h.get_by_label("/SCL_5V");
    assert!(
        matches!(&selected(&h)[..], [ItemRef { item: Item::Net(n), .. }] if n.name == "/SCL_3V3")
    );
    h.get_by_label("Back").click();
    settle(&mut h);
    assert!(h.query_by_label("/SCL_5V").is_none(), "the first trace");
    h.get_by_label("/SCL_1V8");
    assert!(h.get_by_label("Back").accesskit_node().is_disabled());
}

#[test]
fn a_double_click_on_a_part_starts_nothing() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", trace_view);
    double_click(&mut h, "Q1");
    h.get_by_label("/SCL_1V8");
    assert!(h.get_by_label("Back").accesskit_node().is_disabled());
}

#[test]
fn a_net_is_followed_through_translators_to_its_ends() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", trace_view);
    for title in [
        "/SCL_1V8",
        "Q3",
        "/SCL_3V3",
        "Q1",
        "/SCL_5V",
        "FB1",
        "/SCL_CONN",
    ] {
        h.get_by_label(title);
    }
    h.snapshot("trace");
}

#[test]
fn a_pin_is_followed_to_a_linked_board() {
    let mut h = trace(LINKED, "U1.17", trace_view);
    h.snapshot("trace_linked");
}

#[test]
fn a_click_selects_and_leaves_the_trace() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", trace_view);
    h.get_by_label("Q1").click();
    settle(&mut h);
    assert!(matches!(&selected(&h)[..], [ItemRef { item: Item::Part(p), .. }] if p.name == "Q1"));
    h.get_by_label("/SCL_5V").click();
    settle(&mut h);
    assert!(
        matches!(&selected(&h)[..], [ItemRef { item: Item::Net(n), .. }] if n.name == "/SCL_5V")
    );
    h.get_by_label("/SCL_1V8");
}

#[test]
fn trace_from_here_starts_at_the_clicked_net() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", short_view);
    h.get_by_label("/SCL_3V3").click();
    settle(&mut h);
    assert!(h.query_by_label("/SCL_5V").is_none(), "out of the limit");
    h.get_by_label("Trace from here").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V");
}

#[test]
fn go_on_follows_the_signal_past_the_limit() {
    let mut h = trace(DESIGN, "net:/SCL_1V8", short_view);
    h.get_by_label_contains("Stopped at 1 net");
    h.snapshot("trace_stopped");
    h.get_by_label("Go on through 1 part").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V");
    h.get_by_label("Go on through 1 part").click();
    settle(&mut h);
    h.get_by_label("/SCL_CONN");
    assert!(h.query_by_label_contains("Stopped").is_none());
}

#[test]
fn the_fold_mark_hides_the_side_parts() {
    let mut h = trace(DESIGN, "net:/SCL_5V", trace_view);
    h.get_by_label("Fold /SCL_5V").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V with 1 side part");
    h.get_by_label("Open /SCL_5V with 1 side part").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V");
}

#[test]
fn a_mux_passes_no_signal_from_throw_to_throw() {
    let mut h = trace(MUX, "net:/SWDIO3_A", trace_view);
    h.get_by_label("/SWDIO3");
    assert!(h.query_by_label("/SWDIO3_B").is_none());
    h.snapshot("trace_mux");
}

#[test]
fn a_ground_starts_no_trace() {
    let h = trace(DESIGN, "net:GND", trace_view);
    h.get_by_label("GND is a ground");
}

#[test]
fn a_rail_is_followed_to_its_sources_and_loads() {
    let mut h = trace(POWER, "net:+3V3_SW", trace_view);
    for title in ["+3V3_SW", "+3V3_IN"] {
        h.get_by_label(title);
    }
    h.snapshot("trace_rail");
}

#[test]
fn what_is_off_in_the_state_is_drawn_off() {
    let mut h = trace(POWER, "net:+3V3_SW", trace_view);
    let session = h.state().session();
    let project = session.workspace().projects()[0].name.clone();
    let absent = StateChange::Toggle(SwitchKey::source("J3"));
    session.apply([Request::State(project, absent)]);
    settle(&mut h);
    h.snapshot("trace_rail_off");
}

#[test]
fn the_loads_of_a_rail_open_by_kind() {
    let mut h = trace(DESIGN, "net:+3V3", trace_view);
    h.get_by_label("Open 2 pull-ups").click();
    settle(&mut h);
    h.snapshot("trace_rail_loads");
}

#[test]
fn a_rail_goes_on_past_the_limit() {
    let mut h = trace("test-4_forty_rails", "net:+8V_CORE", short_view);
    h.get_by_label_contains("Stopped at 1 rail");
    h.snapshot("trace_rail_stopped");
    h.get_by_label("Go on through 1 part").click();
    settle(&mut h);
    h.get_by_label("+20V");
    assert!(h.query_by_label_contains("Stopped").is_none());
}

#[test]
fn a_double_click_on_a_line_with_a_rail_starts_its_trace() {
    let mut h = trace(DESIGN, "net:/SCL_5V", trace_view);
    let node = h.get_by_label("/SCL_5V").rect();
    // Its only line, the pull-up to +5V, is the lower part of the node
    double_click_at(
        &mut h,
        node.center_bottom() - egui::vec2(0.0, node.height() / 4.0),
    );
    assert!(matches!(&selected(&h)[..], [ItemRef { item: Item::Net(n), .. }] if n.name == "+5V"));
    h.get_by_label_contains("1 rail, ");
    h.get_by_label("Back").click();
    settle(&mut h);
    h.get_by_label("/SCL_5V");
}

/// The design with 300 more of U2, each with its own supply and ground symbol, below the sheet
#[test]
fn a_rail_with_hundreds_of_loads_is_one_box() {
    // The drawing checks say nothing here, and take seconds on a sheet of 900 symbols
    let ids: Vec<String> = (1..=59).map(|n| format!("\"DRAW-{n}\"")).collect();
    let off = format!("[checks]\ndisabled = [{}]\n", ids.join(", "));
    let path = copy(DESIGN, "trace_300_loads", &off);
    let text = std::fs::read_to_string(&path).unwrap();
    // The +5V and the GND symbol stand on the pins of U2 and follow it in the file
    let mut starts = text.match_indices("\n\t(symbol (lib_id ").map(|(at, _)| at);
    let from = text
        .find("\n\t(symbol (lib_id \"Fixture:Sensor\")")
        .unwrap();
    let to = starts.find(|at| *at > from).unwrap();
    let to = starts.nth(1).filter(|end| *end > to).unwrap();
    let copies: String = (100..400)
        .map(|n| {
            let mut one = text[from..to].replace("\"U2\"", &format!("\"U{n}\""));
            one = one.replace("#PWR", &format!("#PWR{n}"));
            let ids = format!("(uuid \"64000000-0000-4000-8{n}-");
            one = one.replace("(uuid \"64000000-0000-4000-8000-", &ids);
            for y in ["47.46", "50", "52.54"] {
                let below = y.parse::<f64>().unwrap() + 25.4 * f64::from(n);
                one = one.replace(&format!(" {y} 0)"), &format!(" {below:.2} 0)"));
            }
            one
        })
        .collect();
    std::fs::write(&path, format!("{}{copies}{}", &text[..to], &text[to..])).unwrap();

    let mut h = app(options(vec![path], trace_view));
    select(&mut h, &format!("{DESIGN}:{DESIGN}/net:+5V"));
    h.get_by_label("Open 301 ICs").click();
    settle(&mut h);
    h.get_by_label("301 ICs");
}

#[test]
fn a_part_starts_no_trace() {
    let h = trace(DESIGN, "Q1", trace_view);
    h.get_by_label("Find a net or a pin");
}

#[test]
fn nothing_open_is_no_empty_diagram() {
    let h = app(options(Vec::new(), trace_view));
    h.get_by_label("No project is open");
}

#[test]
fn a_divider_is_one_side_of_its_tap() {
    let mut h = trace("pas-23_high_voltage_divider", "net:/VSENSE1", trace_view);
    h.get_by_label_contains("1 net,");
    h.snapshot("trace_divider");
}

#[test]
fn a_step_through_a_chip_says_when_the_way_inside_is_closed() {
    let mut h = trace("bkf-10_translator_pull_ups", "net:/IO_1", trace_view);
    h.get_by_label_contains("2 nets,");
    // The condition is there to its end, whether it holds now, and the page
    let texts: Vec<String> = painted(&h).iter().map(|g| g.text().to_owned()).collect();
    let all = texts.join(" ");
    for part in [
        "inside", "VCCB", "supply", "now", "conducts", "page", "SCES640L",
    ] {
        assert!(all.contains(part), "{part} is not in {all}");
    }
    h.snapshot("trace_inside_a_chip");
}
