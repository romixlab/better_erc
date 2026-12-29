//! The nets between two blocks as one line (VIEW-61): interfaces the analyses know, differential pairs, buses by name,
//! what control pins do, the supplies, and the other signals together. A connector pair of two linked boards is a
//! harness too, and so are all contacts of their own (the needles of a fixture) between the same two blocks.
//!
//! A net that reaches more than two blocks runs from one of them, the host of its interface or the driver, to each
//! other one: a line between every two would hide what is on it.

mod known;

use super::reduce::Reduced;
use super::{
    At, BlockId, Boards, Harness, HarnessFlow, HarnessId, HarnessKind, HarnessLine, SupplyTag,
    serve,
};
use crate::lookup::NetPower;
use crate::workspace::Circuit;
use crate::workspace::query::Named;
use erc_analysis::bundle::{Flow, Relation, bus_name, key};
use erc_analysis::buses::InterfaceKind;
use erc_analysis::names::base;
use erc_model::{
    BoardId, BoardLink, Design, EcadPinType, NetId, PartId, PinId, Subject, natural_cmp,
};
use known::{Control, Group, Index, Known};
use std::collections::{BTreeMap, BTreeSet};

/// The least nets with a run of numbers that are a bus
const BUS_NETS_MIN: usize = 3;
/// The most runs of numbers a bus names one by one; more are named by the first and the last number
const BUS_RUNS_MAX: usize = 2;
/// The most interfaces or pairs a harness names one by one; more are counted by kind
const NAMES_MAX: usize = 3;
/// The least links of one contact between two blocks that are one harness; a single one has the names of its parts
const CONTACTS_MIN: usize = 2;

/// The blocks at the ends of a harness, its kind and its name
type Place = (usize, usize, HarnessKind, String);

/// A harness while it is collected
#[derive(Default)]
struct Bundle {
    lines: Vec<HarnessLine>,
    /// The interfaces its lines are of, by their number: without a name, several have one place
    groups: BTreeSet<usize>,
    /// The interfaces that run over a board link, by kind and name
    over: BTreeMap<(HarnessKind, String), Over>,
}

/// The interfaces of one kind and name that run over a board link
#[derive(Default)]
struct Over {
    signals: Vec<String>,
    /// Their numbers
    groups: BTreeSet<usize>,
}

type Bundles = BTreeMap<Place, Bundle>;

impl Bundle {
    /// Adds a line; several contacts on one net, as those for a ground, are one line with the pins of them all
    fn add(&mut self, line: HarnessLine, kind: HarnessKind) {
        let is_same = |l: &&mut HarnessLine| l.net == line.net && l.far == line.far;
        match self.lines.iter_mut().find(is_same) {
            Some(same) if kind == HarnessKind::Contacts => {
                same.flow = together([same.flow, line.flow].into_iter());
                same.a.extend(line.a);
                same.b.extend(line.b);
            }
            _ => self.lines.push(line),
        }
    }
}

/// Whether a link joins one pin with one pin: a needle on a test point, or on one pin of a connector
fn is_contact(link: &BoardLink, design: &Design) -> bool {
    link.pairs(design).len() == 1
}

/// The blocks and the boards with what is known of the nets of each circuit
struct Nets<'a> {
    boards: &'a Boards<'a>,
    reduced: &'a Reduced<'a>,
    known: Vec<(&'a Circuit, Index)>,
}

impl<'a> Nets<'a> {
    fn of(boards: &'a Boards<'a>, reduced: &'a Reduced<'a>) -> Nets<'a> {
        let mut known: Vec<(&Circuit, Index)> = Vec::new();
        for on in boards.on.values() {
            if !known.iter().any(|(c, _)| std::ptr::eq(*c, on.circuit)) {
                known.push((on.circuit, Index::of(on.circuit)));
            }
        }
        Nets {
            boards,
            reduced,
            known,
        }
    }

    /// The circuit a board is in, with what is known of its nets
    fn on(&self, board: BoardId) -> (&'a Circuit, &Index) {
        let circuit = self.boards.on[&board].circuit;
        let mut known = self.known.iter();
        let found = known.find(|(c, _)| std::ptr::eq(*c, circuit));
        let (_, index) = found.expect("every circuit of the boards has its nets read");
        (circuit, index)
    }

    /// The closed block that a part of a circuit is in, when the part is on `board`
    fn block(&self, circuit: &Circuit, board: BoardId, part: PartId) -> Option<usize> {
        let at = part_at(circuit, part).filter(|(on, _)| *on == board)?;
        self.reduced.shown.get(&at).copied()
    }
}

/// The part of a board that a part of the circuit is
fn part_at(circuit: &Circuit, part: PartId) -> Option<At> {
    match circuit.origin(Subject::Part(circuit.board, part)) {
        Subject::Part(board, part) => Some((board, part)),
        _ => None,
    }
}

/// The harnesses between the closed blocks
pub(super) fn harnesses(boards: &Boards<'_>, reduced: &Reduced<'_>) -> Vec<Harness> {
    let nets = Nets::of(boards, reduced);
    let mut bundles = Bundles::new();
    for board in boards.on.keys() {
        nets.on_board(*board, &mut bundles);
    }
    let mut bundles = with_buses(bundles);
    let contacts = nets.contacts();
    for link in &boards.selected.snapshot.design.links {
        nets.linked(link, &contacts, &mut bundles);
    }
    let id = |at: usize| reduced.drafts[at].id.clone();
    bundles
        .into_iter()
        .map(|((a, b, kind, name), bundle)| harness((id(a), id(b)), kind, &name, bundle))
        .collect()
}

fn harness((a, b): (BlockId, BlockId), kind: HarnessKind, name: &str, bundle: Bundle) -> Harness {
    let mut lines = bundle.lines;
    lines.sort_by(|x, y| natural_cmp(&x.net.name, &y.net.name));
    if kind == HarnessKind::Contacts {
        lines.sort_by(|x, y| (rank(x), &x.signal).cmp(&(rank(y), &y.signal)));
    }
    let is_minor =
        matches!((kind, &lines[..]), (HarnessKind::Signals, [one]) if one.signal.is_none());
    Harness {
        id: HarnessId(format!("{a} | {b} | {} {name}", kind.name())),
        a,
        b,
        kind,
        name: title(kind, name, &lines, (&bundle.groups, &bundle.over)),
        flow: together(lines.iter().map(|l| l.flow)),
        lines,
        is_minor,
    }
}

/// Where a net stands among those of contacts: interfaces first, then supplies, then the other signals
fn rank(line: &HarnessLine) -> u8 {
    match (&line.signal, line.carries) {
        (Some(_), _) => 0,
        (None, NetPower::Rail { .. }) => 1,
        (None, NetPower::Ground) => 2,
        (None, NetPower::Signal) => 3,
    }
}

/// What to write on a harness
fn title(
    kind: HarnessKind,
    name: &str,
    lines: &[HarnessLine],
    (groups, over): (&BTreeSet<usize>, &BTreeMap<(HarnessKind, String), Over>),
) -> String {
    match (kind, lines) {
        (HarnessKind::Supply, [one]) => base(&one.net.name).to_owned(),
        (HarnessKind::Supply, _) => format!("{} supplies", lines.len()),
        (HarnessKind::Signals, [one]) => match &one.signal {
            // A net without a label has a name nobody knows
            Some(word) if base(&one.net.name).starts_with("Net-(") => word.clone(),
            _ => base(&one.net.name).to_owned(),
        },
        (HarnessKind::Signals, _) => {
            let words: Vec<&str> = lines.iter().filter_map(|l| l.signal.as_deref()).collect();
            if words.len() == lines.len() {
                counted(words)
            } else {
                format!("{} signals", lines.len())
            }
        }
        (HarnessKind::Bus, _) => short_bus(lines.iter()).unwrap_or_else(|| name.to_owned()),
        (HarnessKind::Link, _) => link_title(name, over),
        (HarnessKind::Contacts, _) => contacts_title(lines, over),
        (HarnessKind::I2c | HarnessKind::Interface(_) | HarnessKind::Pair, _) => {
            let signals = lines.iter().filter_map(|l| l.signal.as_deref());
            several(
                kind,
                name,
                groups.len(),
                interface_title(kind, name, signals),
            )
        }
    }
}

/// The title of interfaces that have one because they have no name: `2 x UART`. Pairs without one list their own names.
fn several(kind: HarnessKind, name: &str, count: usize, title: String) -> String {
    let lists_pairs = matches!(
        kind,
        HarnessKind::Pair | HarnessKind::Interface(InterfaceKind::HighSpeed)
    );
    match count {
        2.. if name.is_empty() && !lists_pairs => format!("{count} x {title}"),
        _ => title,
    }
}

/// Words with how often each is there: `EN, 2 x INT`
fn counted<'w>(words: impl IntoIterator<Item = &'w str>) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for word in words {
        *counts.entry(word).or_default() += 1;
    }
    let texts = counts.into_iter().map(|(word, count)| match count {
        1 => word.to_owned(),
        _ => format!("{count} x {word}"),
    });
    texts.collect::<Vec<_>>().join(", ")
}

/// An interface by its kind and its name, which says the kind once: `SPI1`, `SPI FLASH`
fn interface_title<'w>(
    kind: HarnessKind,
    name: &str,
    signals: impl Iterator<Item = &'w str>,
) -> String {
    let signals: BTreeSet<&str> = signals.collect();
    let has_pairs = matches!(
        kind,
        HarnessKind::Pair | HarnessKind::Interface(InterfaceKind::HighSpeed)
    );
    if has_pairs {
        let halves = signals.iter().map(|s| s.trim_end_matches(['+', '-']));
        let pairs: BTreeSet<&str> = halves.collect();
        return if name.is_empty() {
            pairs_title(&pairs)
        } else {
            name.to_owned()
        };
    }
    let word = match kind {
        HarnessKind::Interface(InterfaceKind::Debug) => {
            let has = |word: &str| signals.iter().any(|s| s.split('/').any(|s| s == word));
            if has("SWDIO") || has("SWCLK") {
                "SWD"
            } else if has("TCK") || has("TMS") {
                "JTAG"
            } else {
                kind.name()
            }
        }
        _ => kind.name(),
    };
    let plain = |text: &str| -> String {
        let kept = text.chars().filter(char::is_ascii_alphanumeric);
        kept.collect::<String>().to_ascii_uppercase()
    };
    // The bus of `I2C2_SDA` is called `I2C2_I2C`
    let name = match name.strip_suffix("I2C") {
        Some(stem) if kind == HarnessKind::I2c && plain(stem).contains("I2C") => {
            stem.trim_end_matches(['_', '.', '-', ' '])
        }
        _ => name,
    };
    let name_plain = plain(name);
    if name.is_empty() {
        word.to_owned()
    } else if word.split('/').any(|w| name_plain.contains(&plain(w))) {
        name.to_owned()
    } else {
        format!("{word} {name}")
    }
}

/// Differential pairs by their names, a run of numbers as one
fn pairs_title(pairs: &BTreeSet<&str>) -> String {
    let mut runs: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    let mut words: Vec<String> = Vec::new();
    for pair in pairs {
        match split_number(pair) {
            Some((stem, number)) => runs.entry(stem).or_default().push(number),
            None => words.push((*pair).to_owned()),
        }
    }
    words.extend(runs.into_iter().map(|(stem, numbers)| run(stem, numbers)));
    words.sort_by(|x, y| natural_cmp(x, y));
    if words.len() > NAMES_MAX {
        format!("{} pairs", pairs.len())
    } else {
        words.join(", ")
    }
}

/// A name's stem and the number at its end: `XS3` is `XS` and 3
fn split_number(name: &str) -> Option<(&str, u32)> {
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let number = name[stem.len()..].parse().ok()?;
    (!stem.is_empty()).then_some((stem, number))
}

/// A stem with its numbers: `A[2..3,6..8]`, or `A[2..12]` when it has more gaps than a line of text is for
fn run(stem: &str, mut numbers: Vec<u32>) -> String {
    numbers.sort_unstable();
    numbers.dedup();
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for number in numbers {
        match runs.last_mut() {
            Some((_, last)) if number - *last == 1 => *last = number,
            _ => runs.push((number, number)),
        }
    }
    if runs.len() > BUS_RUNS_MAX {
        let (first, last) = (runs[0].0, runs[runs.len() - 1].1);
        runs = vec![(first, last)];
    }
    if let [(one, last)] = runs[..]
        && one == last
    {
        return format!("{stem}{one}");
    }
    let texts = runs.iter().map(|(first, last)| {
        if first == last {
            first.to_string()
        } else {
            format!("{first}..{last}")
        }
    });
    format!("{stem}[{}]", texts.collect::<Vec<_>>().join(","))
}

/// The name of a bus, whose nets have one stem; the lines have the full names
fn short_bus<'l>(lines: impl Iterator<Item = &'l HarnessLine>) -> Option<String> {
    let mut numbers = Vec::new();
    let mut stem = None;
    for line in lines {
        let name = base(&line.net.name);
        stem = stem.or_else(|| key(Relation::Index, name));
        // The brace of an active-low name stands after its number
        let (_, number) = split_number(name.trim_end_matches('}'))?;
        numbers.push(number);
    }
    Some(bus_title(&stem?, numbers))
}

/// The numbers behind the stem of a bus, and how often: sheets that are the same have nets of the same name
fn bus_title(stem: &str, numbers: Vec<u32>) -> String {
    let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
    for number in &numbers {
        *counts.entry(*number).or_default() += 1;
    }
    let (lines, most) = (
        numbers.len(),
        counts.values().copied().max().unwrap_or_default(),
    );
    let title = run(stem, numbers);
    if most == 1 {
        title
    } else if counts.values().all(|count| *count == most) {
        format!("{most} x {title}")
    } else {
        format!("{title}, {lines} nets")
    }
}

/// A connector pair with the interfaces that run over it
fn link_title(name: &str, over: &BTreeMap<(HarnessKind, String), Over>) -> String {
    match over_title(over) {
        Some(what) => format!("{name}: {what}"),
        None => name.to_owned(),
    }
}

/// Contacts by what they carry: the interfaces, the supplies, the buses and how many other signals
fn contacts_title(lines: &[HarnessLine], over: &BTreeMap<(HarnessKind, String), Over>) -> String {
    let mut words: Vec<String> = over_title(over).into_iter().collect();
    let of_rank = |wanted: u8| lines.iter().filter(move |l| rank(l) == wanted);
    let rails: Vec<&HarnessLine> = of_rank(1).collect();
    match rails[..] {
        [] => {}
        [one] => words.push(base(&one.net.name).to_owned()),
        _ => words.push(format!("{} supplies", rails.len())),
    }
    let mut runs: BTreeMap<Option<String>, Vec<&HarnessLine>> = BTreeMap::new();
    for line in of_rank(3) {
        let stem = key(Relation::Index, base(&line.net.name));
        runs.entry(stem).or_default().push(line);
    }
    let mut others: Vec<&HarnessLine> = Vec::new();
    for (stem, lines) in runs {
        let is_bus = stem.is_some() && lines.len() >= BUS_NETS_MIN;
        match short_bus(lines.iter().copied()).filter(|_| is_bus) {
            Some(bus) => words.push(bus),
            None => others.extend(lines),
        }
    }
    match others[..] {
        [] => {}
        [one] => words.push(base(&one.net.name).to_owned()),
        _ => words.push(format!("{} signals", others.len())),
    }
    if words.is_empty() {
        words.extend(of_rank(2).take(1).map(|l| base(&l.net.name).to_owned()));
    }
    words.join(", ")
}

/// The interfaces that run over links, none when there are none
fn over_title(over: &BTreeMap<(HarnessKind, String), Over>) -> Option<String> {
    let titles = over.iter().map(|((kind, name), over)| {
        let title = interface_title(*kind, name, over.signals.iter().map(String::as_str));
        several(*kind, name, over.groups.len(), title)
    });
    let titles: BTreeSet<String> = titles.collect();
    if titles.is_empty() {
        return None;
    }
    let what = if titles.len() > NAMES_MAX {
        let kinds = over.iter().flat_map(|((kind, _), over)| {
            let groups = over.groups.iter();
            groups.map(|_| kind.name())
        });
        counted(kinds)
    } else {
        titles.into_iter().collect::<Vec<_>>().join(", ")
    };
    Some(what)
}

/// The pins of a net in one block
#[derive(Default)]
struct End {
    pins: Vec<PinId>,
    drives: bool,
    listens: bool,
    /// A pin that does both
    talks: bool,
    /// A pin of a controller
    controls: bool,
    /// What its pins are for, when they carry no data
    control: Option<Control>,
}

impl End {
    fn add(&mut self, id: PinId, etype: Option<EcadPinType>) {
        self.pins.push(id);
        match etype.map(Flow::of) {
            Some(Flow::Out) => self.drives = true,
            Some(Flow::In) => self.listens = true,
            Some(Flow::Both) => {
                let both = [EcadPinType::Bidirectional, EcadPinType::TriState];
                self.talks |= etype.is_some_and(|t| both.contains(&t));
            }
            None => {}
        }
    }

    fn only_drives(&self) -> bool {
        self.drives && !self.listens && !self.talks
    }

    fn only_listens(&self) -> bool {
        self.listens && !self.drives && !self.talks
    }
}

fn flow(a: &End, b: &End) -> HarnessFlow {
    let to = |x: &End, y: &End| {
        (x.only_drives() && !y.only_drives()) || (y.only_listens() && !x.only_listens())
    };
    if to(a, b) {
        HarnessFlow::AToB
    } else if to(b, a) {
        HarnessFlow::BToA
    } else if a.talks || b.talks {
        HarnessFlow::Both
    } else {
        HarnessFlow::Unknown
    }
}

/// The flow of lines side by side; one that is not known does not count
fn together(flows: impl Iterator<Item = HarnessFlow>) -> HarnessFlow {
    let known = flows.filter(|f| *f != HarnessFlow::Unknown);
    known
        .reduce(|x, y| if x == y { x } else { HarnessFlow::Both })
        .unwrap_or_default()
}

fn turned(flow: HarnessFlow) -> HarnessFlow {
    match flow {
        HarnessFlow::AToB => HarnessFlow::BToA,
        HarnessFlow::BToA => HarnessFlow::AToB,
        other => other,
    }
}

/// Which way a signal of an interface runs at its host; `None` when its name does not tell
fn from_host(kind: HarnessKind, signal: &str) -> Option<Flow> {
    use InterfaceKind as I;
    // A pin that is SWDIO and TMS is named for both
    let signal = signal.split('/').next().unwrap_or(signal);
    let interface = match kind {
        HarnessKind::I2c if signal == "SCL" => return Some(Flow::Out),
        HarnessKind::I2c => return Some(Flow::Both),
        HarnessKind::Interface(interface) => interface,
        _ => return None,
    };
    let is_select = signal.starts_with("CS") || signal.starts_with("NSS");
    match (interface, signal) {
        (I::Spi | I::Qspi, "SCK" | "MOSI") => Some(Flow::Out),
        (I::Spi | I::Qspi, "MISO") => Some(Flow::In),
        (I::Spi | I::Qspi, _) if is_select => Some(Flow::Out),
        (I::Qspi, _) => Some(Flow::Both),
        (I::Uart, "TX" | "RTS") | (I::Can | I::Rs485 | I::Lin, "TX") => Some(Flow::Out),
        (I::Uart, "RX" | "CTS") | (I::Can | I::Rs485 | I::Lin, "RX") => Some(Flow::In),
        (I::Can | I::Rs485 | I::Lin | I::OneWire | I::Usb, _) => Some(Flow::Both),
        (I::Debug, "SWCLK" | "TCK" | "TMS" | "TDI" | "TRST") => Some(Flow::Out),
        (I::Debug, "SWO" | "TDO") => Some(Flow::In),
        (I::Debug, "SWDIO") => Some(Flow::Both),
        (I::Sd, "CLK") | (I::Mdio, "MDC") => Some(Flow::Out),
        (I::Sd, _) | (I::Mdio, "MDIO") => Some(Flow::Both),
        (I::Rmii, _) if signal.starts_with("TX") => Some(Flow::Out),
        (I::Rmii, _) if signal.starts_with("RX") || signal.starts_with("CRS") => Some(Flow::In),
        _ => None,
    }
}

/// The flow of a line between `a` and `b` that runs this way at `a`
fn at_a(flow: Flow) -> HarnessFlow {
    match flow {
        Flow::Out => HarnessFlow::AToB,
        Flow::In => HarnessFlow::BToA,
        Flow::Both => HarnessFlow::Both,
    }
}

/// The flow of a line of an interface with its host at one end: as the pins say it, else as the host runs it
fn hosted(pins: HarnessFlow, (group, known): (&Group, &Known), is_at: [bool; 2]) -> HarnessFlow {
    if matches!(pins, HarnessFlow::AToB | HarnessFlow::BToA) || !group.is_only_host {
        return pins;
    }
    let told = from_host(group.kind, &known.signal).map(at_a);
    match (told, is_at) {
        (Some(flow), [true, false]) => flow,
        (Some(flow), [false, true]) => turned(flow),
        _ => pins,
    }
}

/// The closed blocks on a net of a board, with its pins there
fn ends(
    boards: &Boards<'_>,
    reduced: &Reduced<'_>,
    board: BoardId,
    net: NetId,
) -> BTreeMap<usize, End> {
    let b = boards.board(board);
    let circuit = boards.on[&board].circuit;
    let mut out: BTreeMap<usize, End> = BTreeMap::new();
    for id in &b.net(net).pins {
        let pin = b.pin(*id);
        if let Some(at) = reduced.shown.get(&(board, pin.part)) {
            let end = out.entry(*at).or_default();
            end.add(*id, pin.etype.get().copied());
            end.controls |= boards.class((board, pin.part)).is_programmable();
            let control = circuit.pin(board, *id);
            let control = control.and_then(|pin| known::control(circuit, pin));
            if control.is_some_and(|c| end.control.is_none_or(|had| c.is_input && !had.is_input)) {
                end.control = control;
            }
        }
    }
    out
}

/// What a line is part of
struct Role {
    kind: HarnessKind,
    /// The name in the id of its harness
    name: String,
    signal: Option<String>,
    pair: Option<String>,
    flow: HarnessFlow,
}

impl Nets<'_> {
    fn on_board(&self, board: BoardId, bundles: &mut Bundles) {
        let boards = self.boards;
        let (circuit, index) = self.on(board);
        for i in 0..boards.board(board).nets.len() {
            let net = NetId::from_index(i);
            let ends = ends(boards, self.reduced, board, net);
            let Some(joined) = circuit.net(board, net).filter(|_| ends.len() > 1) else {
                continue;
            };
            let carries = carries(circuit, joined);
            if carries == NetPower::Ground {
                continue;
            }
            let known = index.nets.get(&joined).filter(|_| !carries.is_power());
            let host = known.and_then(|k| self.host_end(board, &index.groups[k.group], k, &ends));
            let maker = match carries.is_power() {
                true => self.maker_end(board, joined, &ends),
                false => None,
            };
            let hub = match host.or(maker) {
                Some(at) => at,
                None if carries.is_power() => any(&ends),
                None => driver(&ends),
            };
            for other in ends.keys().filter(|at| **at != hub) {
                let (a, b) = (hub.min(*other), hub.max(*other));
                let pins_say = flow(&ends[&a], &ends[&b]);
                let role = if let Some(known) = known {
                    let group = &index.groups[known.group];
                    let is_at = [a, b].map(|at| host == Some(at));
                    Role {
                        kind: group.kind,
                        // The pairs between two blocks are one harness
                        name: match group.kind {
                            HarnessKind::Pair => String::new(),
                            _ => group.name.clone(),
                        },
                        signal: Some(known.signal.clone()),
                        pair: known.pair.clone(),
                        flow: hosted(pins_say, (group, known), is_at),
                    }
                } else if carries.is_power() {
                    Role {
                        kind: HarnessKind::Supply,
                        name: String::new(),
                        signal: None,
                        pair: None,
                        flow: match maker {
                            Some(maker) => at_a(if maker == a { Flow::Out } else { Flow::In }),
                            None => HarnessFlow::Unknown,
                        },
                    }
                } else {
                    self.signal(board, joined, [(a, &ends[&a]), (b, &ends[&b])])
                };
                let line = HarnessLine {
                    net: net_named(boards, board, net),
                    far: None,
                    members: members(boards, circuit, joined),
                    signal: role.signal,
                    pair: role.pair,
                    carries,
                    flow: role.flow,
                    a: pins(boards, board, &ends[&a].pins),
                    b: pins(boards, board, &ends[&b].pins),
                    a_volts: self.levels(board, joined, &ends[&a].pins, Some(a)),
                    b_volts: self.levels(board, joined, &ends[&b].pins, Some(b)),
                };
                let place = (a, b, role.kind, role.name);
                let bundle = bundles.entry(place).or_default();
                bundle.lines.push(line);
                bundle.groups.extend(known.map(|k| k.group));
            }
        }
    }

    /// A signal on no interface: a control signal by what its pin is for, with those of the same block, else plain
    fn signal(&self, board: BoardId, net: NetId, ends: [(usize, &End); 2]) -> Role {
        let (circuit, index) = self.on(board);
        let pins_say = flow(ends[0].1, ends[1].1);
        let direct = ends.iter().enumerate().filter_map(|(side, (_, end))| {
            let control = end.control?;
            Some((control, side, (!control.is_input, end.controls)))
        });
        let direct = direct.min_by_key(|(_, _, rank)| *rank);
        let direct = direct.map(|(control, side, _)| (control, Some(side)));
        let found = direct.or_else(|| {
            let far = index.controls.get(&net)?;
            let block = far.via.and_then(|part| self.block(circuit, board, part));
            // A controller with the series part in its own block sends the signal and does not read it
            let reads = |end: &End| !end.controls && !end.only_drives();
            let side = ends
                .iter()
                .position(|(at, end)| Some(*at) == block && reads(end));
            Some((far.control, side))
        });
        let Some((control, side)) = found else {
            return Role {
                kind: HarnessKind::Signals,
                name: String::new(),
                signal: None,
                pair: None,
                flow: pins_say,
            };
        };
        let at_owner = if control.is_input {
            Flow::In
        } else {
            Flow::Out
        };
        let told = match side {
            Some(0) => at_a(at_owner),
            Some(_) => turned(at_a(at_owner)),
            None => pins_say,
        };
        let is_one_way = matches!(pins_say, HarnessFlow::AToB | HarnessFlow::BToA);
        Role {
            kind: HarnessKind::Signals,
            name: match side {
                Some(0) => "control of a".to_owned(),
                Some(_) => "control of b".to_owned(),
                None => "control".to_owned(),
            },
            signal: Some(control.word.to_owned()),
            pair: None,
            flow: if is_one_way { pins_say } else { told },
        }
    }

    /// The block on a net from which its interface is run: that of the host, else of the part or the board connector
    /// between the net and the host
    fn host_end(
        &self,
        board: BoardId,
        group: &Group,
        known: &Known,
        ends: &BTreeMap<usize, End>,
    ) -> Option<usize> {
        let host = group.host?;
        let (circuit, _) = self.on(board);
        let block = |part| {
            let block = self.block(circuit, board, part);
            block.filter(|at| ends.contains_key(at))
        };
        let near = block(host).or_else(|| block(known.via?));
        if near.is_some() || part_at(circuit, host).is_none_or(|(on, _)| on == board) {
            return near;
        }
        self.link_end(board, ends)
    }

    /// The block on a net by which it comes from another board; `None` when several can be it
    fn link_end(&self, board: BoardId, ends: &BTreeMap<usize, End>) -> Option<usize> {
        let links = self.boards.selected.snapshot.design.links.iter();
        let connectors = links.flat_map(|link| [link.a, link.b]);
        let connectors = connectors.filter(|(on, _)| *on == board);
        let blocks = connectors.filter_map(|at| self.reduced.shown.get(&at).copied());
        let blocks: BTreeSet<usize> = blocks.filter(|at| ends.contains_key(at)).collect();
        blocks.first().copied().filter(|_| blocks.len() == 1)
    }

    /// The block a rail runs from: the first that makes it, else the board connector it comes in by; `None` when nothing
    /// says where it comes from
    fn maker_end(&self, board: BoardId, net: NetId, ends: &BTreeMap<usize, End>) -> Option<usize> {
        let (circuit, _) = self.on(board);
        let here = makers(circuit, board, net);
        let mut blocks = here.iter().filter_map(|m| self.reduced.shown.get(m));
        if let Some(at) = blocks.find(|at| ends.contains_key(at)) {
            return Some(*at);
        }
        let is_elsewhere = here.is_empty() && !serve::makers(circuit, net).is_empty();
        is_elsewhere.then(|| self.link_end(board, ends)).flatten()
    }

    /// The voltages the pins of a block signal at, the lowest first: of their supplies, else of the pins of the block
    /// behind a series part; none when nothing tells, and none for a supply
    fn levels(&self, board: BoardId, net: NetId, pins: &[PinId], block: Option<usize>) -> Vec<f64> {
        let (circuit, _) = self.on(board);
        if circuit.analyses.power.is_power_net(net) {
            return Vec::new();
        }
        let of_circuit = circuit.design.board(circuit.board);
        let pins: Vec<PinId> = pins.iter().filter_map(|p| circuit.pin(board, *p)).collect();
        let mut volts: Vec<f64> = pins.iter().filter_map(|p| level(circuit, *p)).collect();
        if volts.is_empty() {
            let parts: BTreeSet<PartId> = pins.iter().map(|p| of_circuit.pin(*p).part).collect();
            let edges = circuit.analyses.conduction.edges_at(net);
            let edges = edges.filter(|e| parts.contains(&e.part));
            let is_power = |net| circuit.analyses.power.is_power_net(net);
            let nets = edges
                .filter(|e| known::passes(circuit, e) == Some(false))
                .map(|e| e.far(net))
                .filter(|far| !is_power(*far));
            let behind = nets.flat_map(|far| &of_circuit.net(far).pins);
            let behind = behind.filter(|pin| {
                let at = self.block(circuit, board, of_circuit.pin(**pin).part);
                at.is_some() && (block.is_none() || at == block)
            });
            volts = behind.filter_map(|pin| level(circuit, *pin)).collect();
        }
        volts.sort_by(f64::total_cmp);
        volts.dedup();
        volts
    }

    /// The blocks at the ends of a link; none when one is not drawn, or when a block of the project file holds both
    /// connectors
    fn link_blocks(&self, link: &BoardLink) -> Option<(usize, usize)> {
        let block = |at: &At| self.reduced.shown.get(at).copied();
        let (host, far) = (block(&link.a)?, block(&link.b)?);
        (host != far).then_some((host, far))
    }

    /// The blocks, the lower first, with several links between them that join one contact each
    fn contacts(&self) -> BTreeSet<(usize, usize)> {
        let design = &self.boards.selected.snapshot.design;
        let mut counts: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for link in &design.links {
            if let Some((host, far)) = self.link_blocks(link)
                && is_contact(link, design)
            {
                *counts.entry((host.min(far), host.max(far))).or_default() += 1;
            }
        }
        let several = counts.into_iter().filter(|(_, n)| *n >= CONTACTS_MIN);
        several.map(|(blocks, _)| blocks).collect()
    }

    /// A connector pair of two boards as a harness, with every net that goes over it; one of the `contacts` between
    /// two blocks goes to the harness of them all
    fn linked(&self, link: &BoardLink, contacts: &BTreeSet<(usize, usize)>, bundles: &mut Bundles) {
        let boards = self.boards;
        let Some((host, far)) = self.link_blocks(link) else {
            return;
        };
        let design = &boards.selected.snapshot.design;
        let (circuit, index) = self.on(link.a.0);
        let mut by_nets: BTreeMap<(NetId, NetId), [Vec<PinId>; 2]> = BTreeMap::new();
        for (a, b) in link.pairs(design) {
            let nets = (
                design.board(link.a.0).pin(a).net,
                design.board(link.b.0).pin(b).net,
            );
            if let (Some(on_host), Some(on_far)) = nets {
                let pins = by_nets.entry((on_host, on_far)).or_default();
                pins[0].push(a);
                pins[1].push(b);
            }
        }
        let is_turned = host > far;
        let mut bundle = Bundle::default();
        for ((on_host, on_far), at) in by_nets {
            let Some(joined) = circuit.net(link.a.0, on_host) else {
                continue;
            };
            let carries = carries(circuit, joined);
            let known = index.nets.get(&joined).filter(|_| !carries.is_power());
            let sides = [(link.a, on_host), (link.b, on_far)];
            let behind = sides.map(|(at, net)| self.behind(at, net));
            let mut line = HarnessLine {
                net: net_named(boards, link.a.0, on_host),
                far: Some(net_named(boards, link.b.0, on_far)),
                members: members(boards, circuit, joined),
                signal: known.map(|k| over(index, k, &mut bundle)),
                pair: known.and_then(|k| {
                    let name = &index.groups[k.group].name;
                    k.pair.as_ref().map(|pair| format!("{name} {pair}"))
                }),
                carries,
                flow: self.over_link(circuit, joined, known, [link.a, link.b], &behind),
                a: pins(boards, link.a.0, &at[0]),
                b: pins(boards, link.b.0, &at[1]),
                a_volts: self.levels(link.a.0, joined, &behind[0].pins, None),
                b_volts: self.levels(link.b.0, joined, &behind[1].pins, None),
            };
            if is_turned {
                line = across(line);
            }
            bundle.lines.push(line);
        }
        let [a, b] = if is_turned {
            [link.b, link.a]
        } else {
            [link.a, link.b]
        };
        let name = |(board, part): At| design.board(board).part(part).designator.clone();
        let blocks = (host.min(far), host.max(far));
        let (kind, name) = if contacts.contains(&blocks) && is_contact(link, design) {
            (HarnessKind::Contacts, String::new())
        } else {
            (HarnessKind::Link, format!("{} to {}", name(a), name(b)))
        };
        if !bundle.lines.is_empty() {
            let there = bundles.entry((blocks.0, blocks.1, kind, name)).or_default();
            for line in bundle.lines {
                there.add(line, kind);
            }
            for (interface, over) in bundle.over {
                let all = there.over.entry(interface).or_default();
                all.signals.extend(over.signals);
                all.groups.extend(over.groups);
            }
        }
    }

    /// The pins of a net on the board of a link's connector, without those of the connector
    fn behind(&self, (board, connector): At, net: NetId) -> End {
        let b = self.boards.board(board);
        let mut end = End::default();
        for id in &b.net(net).pins {
            let pin = b.pin(*id);
            if pin.part != connector {
                end.add(*id, pin.etype.get().copied());
            }
        }
        end
    }

    /// Which way a net runs over a link: a rail from the board that makes it, a signal as the pins behind the
    /// connectors say it, else from the host of its interface
    fn over_link(
        &self,
        circuit: &Circuit,
        net: NetId,
        known: Option<&Known>,
        links: [At; 2],
        behind: &[End; 2],
    ) -> HarnessFlow {
        if circuit.analyses.power.is_ground(net) {
            return HarnessFlow::Unknown;
        }
        if circuit.analyses.power.is_rail(net) {
            // The connectors of the link bring a rail to a board without making it
            let makes = |at: At| makers(circuit, at.0, net).iter().any(|m| *m != at);
            return match links.map(makes) {
                [true, false] => HarnessFlow::AToB,
                [false, true] => HarnessFlow::BToA,
                _ => HarnessFlow::Unknown,
            };
        }
        let pins_say = flow(&behind[0], &behind[1]);
        let Some(known) = known else {
            return pins_say;
        };
        let (_, index) = self.on(links[0].0);
        let group = &index.groups[known.group];
        let host = group.host.and_then(|part| part_at(circuit, part));
        let is_at = links.map(|(board, _)| host.is_some_and(|(on, _)| on == board));
        hosted(pins_say, (group, known), is_at)
    }
}

/// Notes that an interface runs over a link; the signal as the link lists it
fn over(index: &Index, known: &Known, bundle: &mut Bundle) -> String {
    let group = &index.groups[known.group];
    let place = (group.kind, group.name.clone());
    let over = bundle.over.entry(place).or_default();
    over.signals.push(known.signal.clone());
    over.groups.insert(known.group);
    // The signal of a pair has its name in it
    if group.kind == HarnessKind::Pair {
        return known.signal.clone();
    }
    let all = index.nets.values().filter(|k| k.group == known.group);
    let name = interface_title(group.kind, &group.name, all.map(|k| k.signal.as_str()));
    format!("{name} {}", known.signal)
}

/// The line of a link seen from its other end
fn across(line: HarnessLine) -> HarnessLine {
    let far = line.far.expect("a line of a link has a net on both boards");
    HarnessLine {
        net: far,
        far: Some(line.net),
        flow: turned(line.flow),
        a: line.b,
        b: line.a,
        a_volts: line.b_volts,
        b_volts: line.a_volts,
        ..line
    }
}

/// The voltage a pin of the circuit signals at: that of its supply
fn level(circuit: &Circuit, pin: PinId) -> Option<f64> {
    let analyses = &circuit.analyses;
    let stated = analyses.pins.get(pin).and_then(|p| p.supply.as_ref());
    let volts = stated.and_then(|net| analyses.power_tree.volts(net.value));
    volts.or_else(|| Some(analyses.electrical.supplies.get(&pin)?.volts))
}

fn carries(circuit: &Circuit, net: NetId) -> NetPower {
    let power = &circuit.analyses.power;
    if power.is_ground(net) {
        NetPower::Ground
    } else if power.is_power_net(net) {
        NetPower::Rail {
            volts: circuit.analyses.power_tree.volts(net),
        }
    } else {
        NetPower::Signal
    }
}

fn net_named(boards: &Boards<'_>, board: BoardId, net: NetId) -> Named {
    let name = &boards.board(board).net(net).name;
    boards.selected.item_named(Subject::Net(board, net), name)
}

fn members(boards: &Boards<'_>, circuit: &Circuit, net: NetId) -> Vec<crate::workspace::ItemRef> {
    let members = circuit.members(net).iter();
    members
        .filter_map(|(board, net)| boards.selected.snapshot.item(Subject::Net(*board, *net)))
        .collect()
}

fn pins(boards: &Boards<'_>, board: BoardId, ids: &[PinId]) -> Vec<Named> {
    let b = boards.board(board);
    let named = ids.iter().map(|id| {
        let subject = Subject::Pin(board, *id);
        boards.selected.item_named(subject, &b.pin_name(*id))
    });
    named.collect()
}

/// The block a signal runs from: the only one that drives it, else a controller, else any. Of several, the one with the
/// most pins on it.
fn driver(ends: &BTreeMap<usize, End>) -> usize {
    let mut drivers = ends.iter().filter(|(_, e)| e.only_drives());
    if let (Some((at, _)), None) = (drivers.next(), drivers.next()) {
        return *at;
    }
    let controllers = ends.iter().filter(|(_, e)| e.controls);
    most_pins(controllers).unwrap_or_else(|| any(ends))
}

/// The block with the most pins on a net between blocks
fn any(ends: &BTreeMap<usize, End>) -> usize {
    most_pins(ends.iter()).expect("a net between blocks has an end")
}

fn most_pins<'e>(ends: impl Iterator<Item = (&'e usize, &'e End)>) -> Option<usize> {
    let most = ends.max_by_key(|(at, e)| (e.pins.len(), std::cmp::Reverse(**at)));
    most.map(|(at, _)| *at)
}

/// The parts of a board among those that bring a rail of its circuit up
fn makers(circuit: &Circuit, board: BoardId, net: NetId) -> BTreeSet<At> {
    let parts = serve::makers(circuit, net).into_iter();
    parts
        .filter_map(|part| part_at(circuit, part))
        .filter(|(on, _)| *on == board)
        .collect()
}

/// The rails at each closed block, by its place among the drafts
pub(super) fn supplies(
    boards: &Boards<'_>,
    reduced: &Reduced<'_>,
) -> BTreeMap<usize, Vec<SupplyTag>> {
    let mut out: BTreeMap<usize, Vec<SupplyTag>> = BTreeMap::new();
    for (board, on) in &boards.on {
        for index in 0..boards.board(*board).nets.len() {
            let net = NetId::from_index(index);
            let Some(joined) = on.circuit.net(*board, net) else {
                continue;
            };
            let NetPower::Rail { volts } = carries(on.circuit, joined) else {
                continue;
            };
            let makers = makers(on.circuit, *board, joined);
            let makers = makers.iter().filter_map(|m| reduced.shown.get(m));
            let makers: BTreeSet<usize> = makers.copied().collect();
            for at in ends(boards, reduced, *board, net).into_keys() {
                out.entry(at).or_default().push(SupplyTag {
                    net: net_named(boards, *board, net),
                    volts,
                    is_source: makers.contains(&at),
                });
            }
        }
    }
    for tags in out.values_mut() {
        tags.sort_by(|x, y| {
            let by_role = y.is_source.cmp(&x.is_source);
            by_role.then_with(|| natural_cmp(&x.net.name, &y.net.name))
        });
    }
    out
}

/// Takes the nets with a run of numbers out of the other signals: a bus each
fn with_buses(bundles: Bundles) -> Bundles {
    let mut out = Bundles::new();
    for (place, bundle) in bundles {
        // A name says that the signals are of one block's control pins
        if place.2 != HarnessKind::Signals || !place.3.is_empty() {
            out.insert(place, bundle);
            continue;
        }
        let (a, b, ..) = place;
        let mut runs: BTreeMap<Option<String>, Vec<HarnessLine>> = BTreeMap::new();
        for line in bundle.lines {
            let stem = key(Relation::Index, base(&line.net.name));
            runs.entry(stem).or_default().push(line);
        }
        for (stem, lines) in runs {
            let place = if stem.is_some() && lines.len() >= BUS_NETS_MIN {
                let names: Vec<&str> = lines.iter().map(|l| base(&l.net.name)).collect();
                (a, b, HarnessKind::Bus, bus_name(&names))
            } else {
                (a, b, HarnessKind::Signals, String::new())
            };
            out.entry(place).or_default().lines.extend(lines);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEBUG: HarnessKind = HarnessKind::Interface(InterfaceKind::Debug);
    const SPI: HarnessKind = HarnessKind::Interface(InterfaceKind::Spi);

    #[test]
    fn numbers_of_a_bus_are_short() {
        assert_eq!(run("A", vec![3, 1, 2, 2]), "A[1..3]");
        assert_eq!(run("A", vec![2, 3, 6, 7, 8]), "A[2..3,6..8]");
        assert_eq!(run("A", vec![2, 4]), "A[2,4]");
        assert_eq!(run("A", vec![1, 3, 5, 9]), "A[1..9]");
        assert_eq!(run("A", vec![7]), "A7");
    }

    #[test]
    fn an_interface_says_its_kind_once() {
        let title =
            |kind, name, signals: &[&str]| interface_title(kind, name, signals.iter().copied());
        assert_eq!(title(SPI, "SPI1", &["SCK"]), "SPI1");
        assert_eq!(title(SPI, "FLASH", &["SCK"]), "SPI FLASH");
        assert_eq!(title(SPI, "", &["SCK"]), "SPI");
        assert_eq!(
            title(HarnessKind::I2c, "SENSOR_I2C", &["SCL"]),
            "SENSOR_I2C"
        );
        assert_eq!(title(HarnessKind::I2c, "I2C2_I2C", &["SCL"]), "I2C2");
        assert_eq!(title(HarnessKind::I2c, "I2C_INT.I2C", &["SCL"]), "I2C_INT");
        assert_eq!(title(DEBUG, "", &["SWDIO/TMS", "SWCLK/TCK"]), "SWD");
        assert_eq!(title(DEBUG, "", &["TMS", "TCK", "TDI"]), "JTAG");
    }

    #[test]
    fn pairs_are_named_once() {
        let title =
            |signals: &[&str]| interface_title(HarnessKind::Pair, "", signals.iter().copied());
        assert_eq!(title(&["TX0+", "TX0-", "TX1+", "TX1-"]), "TX[0..1]");
        assert_eq!(title(&["CLK+", "CLK-", "D+", "D-"]), "CLK, D");
        let many = ["A+", "A-", "B+", "B-", "C+", "C-", "E+", "E-"];
        assert_eq!(title(&many), "4 pairs");
    }

    #[test]
    fn words_are_counted() {
        assert_eq!(counted(["RST", "EN", "EN"]), "2 x EN, RST");
    }

    #[test]
    fn the_host_tells_the_direction_where_the_pins_do_not() {
        assert_eq!(from_host(SPI, "MISO"), Some(Flow::In));
        assert_eq!(from_host(SPI, "CS2"), Some(Flow::Out));
        assert_eq!(from_host(DEBUG, "SWCLK/TCK"), Some(Flow::Out));
        assert_eq!(from_host(HarnessKind::I2c, "SDA"), Some(Flow::Both));
        assert_eq!(from_host(HarnessKind::Pair, "X+"), None);
    }

    #[test]
    fn nets_and_interfaces_of_one_name_are_counted() {
        assert_eq!(bus_title("PWM", vec![1, 2, 3]), "PWM[1..3]");
        assert_eq!(bus_title("PWM", vec![1, 1, 1]), "3 x PWM1");
        assert_eq!(bus_title("A", vec![1, 1, 2]), "A[1..2], 3 nets");
        let uart = HarnessKind::Interface(InterfaceKind::Uart);
        let title = |name, count| several(uart, name, count, "UART".to_owned());
        assert_eq!(title("", 2), "2 x UART");
        assert_eq!(title("", 1), "UART");
        assert_eq!(title("GPS", 2), "UART");
    }
}
