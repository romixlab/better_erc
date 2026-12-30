//! The details of a net.

use super::parts::{
    NO_NAME, NOT_WRITTEN, facts, gap, leads, list, long_list, muted_cut, row, source, span_words,
    stated_by, supply, title,
};
use super::query::{NetMore, Statement};
use super::signal;
use super::source::Source;
use crate::draw;
use crate::pages::Page;
use crate::session::{Focus, Request};
use better_erc::analysis::pins::Drive;
use better_erc::analysis::value::format_si;
use better_erc::checks::project_file::edit::Edit;
use better_erc::checks::project_file::nets::NetVoltage;
use better_erc::lookup::NetPower;
use better_erc::model::Unit;
use better_erc::workspace::query::{Named, NetDetail, NetFacts, NetPin, PullFact, PullSide};
use better_erc::workspace::{Item, ItemRef};
use egui::{Label, Ui};
use ve_theme::props::TextField;
use ve_theme::{ActionButton, Tone, UiExt};

pub(crate) fn show(
    ui: &mut Ui,
    focus: &Focus,
    net: &NetDetail,
    more: &NetMore,
    out: &mut Vec<Request>,
) {
    let stated = more.stated.as_slice();
    let row = &net.row;
    let role = match row.power {
        NetPower::Ground => "ground",
        NetPower::Rail { .. } => "rail",
        NetPower::Signal => "signal",
    };
    // One over several boards names each of them below
    let on = Some(&row.net.item).filter(|_| row.members.len() < 2);
    title(ui, (&row.net.name, on), "net", role);
    facts(ui, |f| {
        f.row("Voltage", |ui| voltage(ui, focus, net, stated, out));
        f.row("Project file", |ui| in_file(ui, net, more, out));
        f.row("Supply", |ui| {
            let why = match row.power {
                NetPower::Ground => "Ground needs no supply",
                _ => "berc knows of no power that reaches this signal",
            };
            supply(ui, focus, row.supply.as_ref(), why, out);
        });
        f.row("Net class", |ui| {
            draw::text_or_dash(ui, row.class.as_deref(), NOT_WRITTEN);
        });
        if row.members.len() > 1 {
            f.row("Runs over", |ui| {
                ui.vertical(|ui| {
                    for member in &row.members {
                        let named = Named {
                            item: member.clone(),
                            name: member_name(member),
                        };
                        ui.horizontal(|ui| {
                            draw::board_mark(ui, member);
                            draw::name(ui, focus, &named, &row.members, out);
                        });
                    }
                })
            });
        }
        let Some(known) = &more.facts else {
            return;
        };
        f.row("Interface", |ui| {
            if known.buses.is_empty() {
                draw::text_or_dash(
                    ui,
                    None,
                    "berc knows of no interface or bus it is a line of",
                );
            }
            ui.vertical(|ui| {
                for (bus, signal) in &known.buses {
                    ui.add(Label::new(format!("{signal} of {bus}")).wrap());
                }
            });
        });
        let connectors = "On no connector: it stays on the board";
        let points = "No test point is on it";
        for (name, items, why) in [
            ("Leaves by", &known.connectors, connectors),
            ("Test points", &known.test_points, points),
            ("Sheets", &known.sheets, "The design has no drawing of it"),
        ] {
            f.row(name, |ui| {
                if items.is_empty() {
                    draw::text_or_dash(ui, None, why);
                }
                ui.vertical(|ui| {
                    for item in items {
                        draw::name(ui, focus, item, &[], out);
                    }
                });
            });
        }
    });
    pages(ui, net, out);
    gap(ui);
    if stated.len() > 1 {
        let help = "Everything that states the net's voltage; berc goes by the first";
        list("Stated voltages", stated.len(), help).show(ui, |ui| {
            for (i, statement) in stated.iter().enumerate() {
                if i > 0 {
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    ui.label(span_words(statement.span));
                    if statement.is_used {
                        ui.badge("used", Tone::Neutral, "berc goes by this one");
                    }
                });
                stated_by(ui, focus, statement, out);
            }
        });
    }
    match &more.facts {
        Some(known) => around(ui, focus, net, known, out),
        None => {
            ui.muted_label("Its board is taken off in the state now: All on shows what is on it.");
        }
    }
    long_list("Pins", net.pins.len(), "The pins on the net").show(ui, |ui| {
        for pin in &net.pins {
            net_pin(ui, focus, pin, out);
        }
    });
}

/// The pages that show more of the net
fn pages(ui: &mut Ui, net: &NetDetail, out: &mut Vec<Request>) {
    let row = &net.row;
    let members = match row.members.is_empty() {
        true => vec![row.net.item.clone()],
        false => row.members.clone(),
    };
    ui.horizontal_wrapped(|ui| {
        let trace = ActionButton::new("Signal trace", "Follows the net through its series parts");
        if ui.add(trace).clicked() {
            out.push(Request::Trace {
                start: row.net.item.clone(),
                select: members.clone(),
            });
            out.push(Request::ShowPage(Page::Trace));
        }
        let nets = ActionButton::new("Nets page", "Shows the net among the others");
        if ui.add(nets).clicked() {
            out.push(Request::Select(members));
            out.push(Request::ShowPage(Page::Nets));
        }
    });
}

/// What drives the net, pulls it and lies in series with it, and its levels
fn around(ui: &mut Ui, focus: &Focus, net: &NetDetail, known: &NetFacts, out: &mut Vec<Request>) {
    signal::states(ui, &known.states);
    if net.row.power == NetPower::Signal {
        // On a signal it matters that there is none
        if known.drivers.is_empty() {
            ui.muted_label(
                "No driver is known: neither a symbol nor a part file says that a pin drives it.",
            );
        }
        if known.pulls.is_empty() {
            ui.muted_label("No resistor pulls it up or down.");
        }
    }
    if !known.drivers.is_empty() {
        let help = "The pins that can drive the net";
        long_list("Drivers", known.drivers.len(), help).show(ui, |ui| {
            for driver in &known.drivers {
                row(
                    ui,
                    1,
                    |ui| {
                        draw::name(ui, focus, &driver.pin, &[], out);
                    },
                    |ui| {
                        ui.label(drive(driver.drive.value));
                    },
                );
                source(ui, &Source::of(&driver.drive));
            }
        });
    }
    if !known.pulls.is_empty() {
        let help = "The resistors that pull the net, with their value and where they pull it to";
        long_list("Pulls", known.pulls.len(), help).show(ui, |ui| {
            for one in &known.pulls {
                pull(ui, focus, one, out);
            }
        });
    }
    if !known.series.is_empty() {
        let help = "The parts the net goes through, with the net behind each";
        long_list("Series parts", known.series.len(), help).show(ui, |ui| {
            for part in &known.series {
                row(
                    ui,
                    1,
                    |ui| {
                        draw::name(ui, focus, &part.part, &[], out);
                    },
                    |ui| {
                        ui.label(part.value.as_deref().unwrap_or(part.what))
                            .on_hover_text(part.what);
                    },
                );
                leads(ui, focus, "to", &part.far, out);
            }
        });
    }
    signal::levels(ui, focus, &known.levels, out);
}

fn drive(drive: Drive) -> &'static str {
    match drive {
        Drive::Input => "input",
        Drive::PushPull => "push-pull",
        Drive::OpenDrain => "open drain",
        Drive::OpenSource => "open source",
        Drive::Tristate => "tri-state",
        Drive::Bidirectional => "bidirectional",
    }
}

fn pull(ui: &mut Ui, focus: &Focus, pull: &PullFact, out: &mut Vec<Request>) {
    row(
        ui,
        1,
        |ui| {
            draw::name(ui, focus, &pull.part, &[], out);
        },
        |ui| {
            let ohms = pull.ohms.map(|ohms| format_si(ohms, Unit::Ohm));
            let why = "Its value does not read as a resistance";
            draw::text_or_dash(ui, ohms.as_deref(), why);
        },
    );
    let side = match pull.side {
        PullSide::Up => "up to",
        PullSide::Down => "down to",
        PullSide::Switched => "switched, to",
    };
    leads(ui, focus, side, &pull.to, out);
    if let Some(via) = &pull.via {
        leads(ui, focus, "through", via, out);
    }
}

fn member_name(member: &ItemRef) -> String {
    match &member.item {
        Item::Net(net) => format!("{} on {}", net.name, member.board.name),
        _ => member.to_string(),
    }
}

fn voltage(
    ui: &mut Ui,
    focus: &Focus,
    net: &NetDetail,
    stated: &[Statement],
    out: &mut Vec<Request>,
) {
    let why = match net.row.power {
        NetPower::Ground => {
            ui.label("0 V")
                .on_hover_text("Ground: voltages are against it");
            return;
        }
        NetPower::Signal => "A signal has no nominal voltage",
        NetPower::Rail { .. } => {
            "Neither the net's name nor the project file nor a converter states it"
        }
    };
    let Some(used) = stated.iter().find(|s| s.is_used) else {
        draw::text_or_dash(ui, None, why);
        return;
    };
    ui.vertical(|ui| {
        ui.label(span_words(used.span))
            .on_hover_text("Nominal voltage, with the lowest and highest it can be");
        stated_by(ui, focus, used, out);
    });
}

/// The voltage the project file states for the net, to change it there
fn in_file(ui: &mut Ui, net: &NetDetail, more: &NetMore, out: &mut Vec<Request>) {
    let (name, now, why_off) = match &more.in_file {
        Ok(file) => (file.net.as_str(), file.voltage, None),
        Err(why) => (net.row.net.name.as_str(), None, Some(why.as_str())),
    };
    let text = now.map(|v| v.to_string()).unwrap_or_default();
    let field = TextField::new(&text)
        .id_salt(&net.row.net.item)
        .label(format!("Voltage of {name} in the project file"))
        .hint("not stated")
        .tooltip(
            "The voltage the project file states, which goes before every other: 3.3, 3 to 4.2, or 3.7 (3 to 4.2). \
             An empty text takes it back.",
        )
        .disabled_because(why_off)
        .trim()
        .show(ui);
    let Some(typed) = &field.committed else {
        return;
    };
    let voltage = match typed.as_str() {
        "" => None,
        typed => match typed.parse::<NetVoltage>() {
            Ok(v) => Some(v),
            Err(e) => {
                field.refuse(ui.ctx());
                out.push(Request::Refuse(format!("Voltage of {name}: {e}")));
                return;
            }
        },
    };
    let edit = Edit::NetVoltage {
        net: name.to_owned(),
        voltage,
    };
    out.push(Request::Edit(net.row.net.item.project.clone(), vec![edit]));
}

fn net_pin(ui: &mut Ui, focus: &Focus, pin: &NetPin, out: &mut Vec<Request>) {
    let about = [pin.class.as_deref(), pin.value.as_deref()];
    let about: Vec<&str> = about.into_iter().flatten().collect();
    row(
        ui,
        2,
        |ui| {
            draw::name(ui, focus, &pin.pin, &[], out);
            muted_cut(ui, &about.join(" ")).on_hover_text("The part's class and value");
        },
        |ui| {
            draw::text_or_dash(ui, pin.function.as_deref(), NO_NAME);
            if !pin.fitted {
                ui.muted_label("not fitted")
                    .on_hover_text("The checked variant leaves the part out");
            }
        },
    );
}
