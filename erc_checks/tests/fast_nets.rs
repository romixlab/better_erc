//! What counts as fast on the test schematics, and why (NET-37)

use erc_analysis::fast::{FastNets, Link, Role};
use erc_checks::project_file::nets::NetFacts;
use erc_checks::{Config, Ctx};
use erc_model::{Board, BoardId, Design, DirFiles, ImportOptions, NetId};
use std::path::Path;

fn design(name: &str) -> Design {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../test_schematics/sources");
    let file = format!("{name}.kicad_sch");
    let read = erc_kicad::project::read(&DirFiles(dir), &file, &ImportOptions::default());
    read.unwrap().design
}

fn with<T>(name: &str, config: &Config, ask: impl FnOnce(&Board, &FastNets) -> T) -> T {
    let design = design(name);
    let cx = Ctx::new(&design, BoardId::from_index(0), None, config);
    ask(cx.board(), cx.fast_nets())
}

/// `/A_P /A_N USB 3` for each pair
fn pairs(name: &str) -> Vec<String> {
    with(name, &Config::default(), |board, fast| {
        let net = |id: NetId| board.net(id).name.clone();
        let mut out: Vec<String> = fast
            .pairs
            .iter()
            .map(|p| format!("{} {} {}", net(p.positive), net(p.negative), p.link.name()))
            .collect();
        out.sort();
        out
    })
}

fn reason(name: &str, config: &Config, net: &str) -> Option<(Role, Link, String)> {
    with(name, config, |board, fast| {
        let found = fast.get(board.net_by_name(net).unwrap())?;
        Some((found.role, found.link, found.reason(board)))
    })
}

#[test]
fn pairs_on_both_sides_of_the_parts_in_them() {
    let wanted = [
        "/SSTX_HUB_P /SSTX_HUB_N USB 3",
        "/SSTX_P /SSTX_N USB 3",
        "/USB_DP /USB_DM USB 2.0",
        "/USB_DP_HUB /USB_DM_HUB USB 2.0",
    ];
    assert_eq!(pairs("hs-9_choke_on_lanes"), wanted);
}

#[test]
fn the_pins_of_the_phy_say_what_a_pair_is() {
    let found = pairs("eth-8_pair_order");
    // Two lines of this port are exchanged at the jack, whose transformer has the pairs the other way
    let port: Vec<&String> = found.iter().filter(|p| p.contains("/E4_")).collect();
    assert_eq!(
        port,
        [
            "/E4_A_P /E4_A_N Ethernet MDI",
            "/E4_B_P /E4_B_N Ethernet MDI"
        ]
    );
    // Behind a transformer of its own the pair goes on to the jack
    assert!(found.contains(&"/E6_A_P_C /E6_A_N_C Ethernet MDI".to_owned()));
}

#[test]
fn clocks_from_clock_parts() {
    let config = Config::default();
    let found = reason("clk-18_clock_fan_out", &config, "/CLK25");
    let why = "the clock from X1.3".to_owned();
    assert_eq!(found, Some((Role::Clock, Link::Clock, why)));
    assert!(pairs("hs-16_clock_outputs").contains(&"/A_P /A_N clock".to_owned()));
}

#[test]
fn lines_that_one_strobe_samples() {
    with("mem-2_byte_lanes", &Config::default(), |board, fast| {
        let named = |name: &str| fast.groups.iter().find(|g| g.name == name).unwrap();
        let low = named("M2 byte 0");
        assert_eq!(low.lines.len(), 9, "eight bits and the mask");
        assert_eq!(low.clock, board.net_by_name("/M2_DQS0P"));
        // The bit that the sheet wires to the other byte goes with the pin it reaches
        assert!(low.lines.contains(&board.net_by_name("/M2_DQ11").unwrap()));
        let address = named("M2 address and command");
        assert!(address.clock.is_none() && address.lines.len() == 7);
    });
}

#[test]
fn of_a_slow_bus_only_the_clock_counts() {
    let config = Config::default();
    let (role, link, _) = reason("hs-3_quad_spi", &config, "/C_CLK").unwrap();
    assert_eq!((role, link), (Role::Clock, Link::Slow));
    with("hs-3_quad_spi", &config, |_, fast| {
        let mut slow = fast.iter().filter(|n| n.link == Link::Slow);
        assert!(slow.all(|n| n.role == Role::Clock));
    });
}

#[test]
fn a_stated_speed() {
    let stating = |speed: f64| {
        let facts = NetFacts {
            speed: Some(speed),
            ..NetFacts::default()
        };
        Config {
            nets: [("/SKEW_C".to_owned(), facts)].into(),
            ..Config::default()
        }
    };
    let found = reason("eth-2_rgmii_delay", &stating(125e6), "/SKEW_C");
    let why = "125 MHz by the project file".to_owned();
    assert_eq!(found, Some((Role::Data, Link::Other, why)));
    assert_eq!(reason("eth-2_rgmii_delay", &stating(1e6), "/SKEW_C"), None);
}

/// Every limit names the document it is from, and a figure that no document at hand sets is left out
#[test]
fn limits_have_a_source() {
    let usb = Link::Usb2.limits();
    assert_eq!(usb.pair_ohms.unwrap().value, 90.0);
    assert!(usb.pair_ohms.unwrap().source.contains("SPRAAR7"));
    let rgmii = Link::Rgmii.limits().group_skew.unwrap();
    assert!((rgmii.value - 1_524_000.0).abs() < 1.0, "60 mil in nm");
    assert!(Link::Other.limits().length.is_none());
}
