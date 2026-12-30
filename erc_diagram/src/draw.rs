//! Puts the diagrams together: frames, nodes, and a line for each harness or for several.

use crate::lines::{Line, lines};
use crate::sheets::{Folds, Place, SheetBlocks, sheets};
use crate::words;
use crate::{BlockPicture, Meaning, Minor, Shown, Stands, harness_color, kind_color};
use better_erc::workspace::ItemRef;
use better_erc::workspace::query::{Block, BlockDiagram, BlockId, BlockKind, HarnessFlow};
use egui::Color32;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use ve_diagram::{Arrow, Edge, Frame, Item, Node, Port, PortPlace, Row, Side};
use ve_theme::Tokens;

/// The width of a line with one signal, points
const WIDTH_MIN: f32 = 1.5;
/// The most a line with many signals gets, points
const WIDTH_MAX: f32 = 5.0;

/// The colour of a board, for its frame
pub(crate) type BoardColor<'a> = &'a dyn Fn(&ItemRef) -> Option<Color32>;

pub(crate) fn draw(
    picture: &mut BlockPicture,
    diagrams: &[BlockDiagram],
    shown: &Shown,
    (tokens, board_color): (&Tokens, BoardColor<'_>),
) {
    let boards: usize = diagrams.iter().map(|d| d.boards.len()).sum();
    let mut sheets = sheets(diagrams, shown);
    for diagram in diagrams {
        let (own, others) = sheets
            .into_iter()
            .partition(|s| s.project == &diagram.project);
        sheets = others;
        let mut draw = Draw {
            picture: &mut *picture,
            diagram,
            shown,
            tokens,
            board_color,
            has_boards: boards > 1,
            folds: Folds::new(diagram, own),
            ports: HashMap::new(),
        };
        draw.all();
    }
}

/// One diagram while it is drawn
struct Draw<'a, 'p> {
    picture: &'p mut BlockPicture,
    diagram: &'a BlockDiagram,
    shown: &'a Shown,
    tokens: &'a Tokens,
    board_color: BoardColor<'a>,
    /// Whether each board gets a frame
    has_boards: bool,
    folds: Folds<'a>,
    /// The name of the port of a line, by its place among the lines and the end: `true` is `a`
    ports: HashMap<(usize, bool), String>,
}

impl<'a> Draw<'a, '_> {
    fn all(&mut self) {
        let diagram = self.diagram;
        if self.has_boards {
            for board in &diagram.boards {
                let mut frame = Frame::new(board.item.to_string(), board.name.as_str());
                if let Some(color) = (self.board_color)(&board.item) {
                    frame = frame.color(color);
                }
                let item = Item::Frame(frame.id.clone());
                self.picture.diagram.frame(frame);
                self.stands(item, None, vec![board.item.clone()], Vec::new());
            }
        }
        let harnesses = diagram.harnesses.iter();
        let harnesses = harnesses.filter(|h| self.shown.draws(h.kind));
        let all = lines(harnesses, &self.folds);
        let is_minor = |l: &Line<'_>| !self.shown.minor_lines && l.is_minor();
        let (minor, lines): (Vec<Line<'a>>, Vec<Line<'a>>) = all.into_iter().partition(is_minor);

        let sheets = std::mem::take(&mut self.folds.sheets);
        for sheet in &sheets {
            if sheet.is_folded {
                self.folded(sheet, &lines);
            } else {
                self.sheet_frame(sheet);
            }
        }
        self.folds.sheets = sheets;
        for block in &diagram.blocks {
            match self.folds.place(&block.id) {
                Place::Sheet(_) => {}
                Place::Block(_) if block.is_open => self.block_frame(block),
                Place::Block(_) => self.node(block, &lines),
            }
        }
        for (at, line) in lines.iter().enumerate() {
            self.edge(at, line);
        }
        for line in &minor {
            self.minor(line);
        }
    }

    fn stands(
        &mut self,
        item: Item,
        meaning: Option<Meaning>,
        items: Vec<ItemRef>,
        holds: Vec<ItemRef>,
    ) {
        let stands = Stands {
            meaning,
            items,
            holds,
        };
        self.picture.stands.insert(item, stands);
    }

    fn key(&self, place: Place<'_>) -> String {
        match place {
            Place::Block(block) => format!("{} {block}", self.diagram.project),
            Place::Sheet(sheet) => format!("sheet {sheet}"),
        }
    }

    /// The frame a block is in: the open block around it, else its sheet, else its board
    fn around(&self, block: &Block) -> Option<String> {
        if let Some(parent) = &block.parent {
            return Some(self.key(Place::Block(parent)));
        }
        let sheet = self.folds.of(&block.id);
        let sheet = sheet.map(|s| self.key(Place::Sheet(&s.sheet.item)));
        sheet.or_else(|| self.board_frame(&block.board))
    }

    fn board_frame(&self, board: &ItemRef) -> Option<String> {
        self.has_boards.then(|| board.to_string())
    }

    fn block_meaning(&self, block: &BlockId) -> Option<Meaning> {
        let project = self.diagram.project.clone();
        Some(Meaning::Block(project, block.clone()))
    }

    fn block_frame(&mut self, block: &Block) {
        let mut frame = Frame::new(self.key(Place::Block(&block.id)), words::title(block))
            .color(kind_color(block.kind, self.tokens))
            .tooltip(words::block_tooltip(block));
        if let Some(around) = self.around(block) {
            frame = frame.parent(around);
        }
        let item = Item::Frame(frame.id.clone());
        self.picture.diagram.frame(frame);
        let meaning = self.block_meaning(&block.id);
        self.stands(item, meaning, items_of(block), Vec::new());
    }

    fn sheet_frame(&mut self, sheet: &SheetBlocks<'a>) {
        let key = self.key(Place::Sheet(&sheet.sheet.item));
        let mut frame =
            Frame::new(key, sheet.sheet.name.as_str()).tooltip(words::sheet_tooltip(sheet));
        if let Some(board) = self.board_frame(sheet.board) {
            frame = frame.parent(board);
        }
        let item = Item::Frame(frame.id.clone());
        self.picture.diagram.frame(frame);
        self.sheet_stands(item, sheet, Vec::new());
    }

    fn sheet_stands(&mut self, item: Item, sheet: &SheetBlocks<'_>, holds: Vec<ItemRef>) {
        let of = sheet.sheet.item.clone();
        let meaning = Meaning::Sheet(sheet.project.clone(), of.clone());
        self.stands(item, Some(meaning), vec![of], holds);
    }

    /// The box in place of the blocks of a sheet
    fn folded(&mut self, sheet: &SheetBlocks<'a>, lines: &[Line<'a>]) {
        let place = Place::Sheet(&sheet.sheet.item);
        let mut kinds = sheet.blocks.iter().map(|b| b.kind);
        let is_other = self.shown.only.is_some_and(|only| kinds.all(|k| k != only));
        let mut node = Node::new(self.key(place), sheet.sheet.name.as_str())
            .color(kind_color(kind_of(&sheet.blocks), self.tokens))
            .dimmed(is_other)
            .tooltip(words::sheet_tooltip(sheet))
            .row(Row::new(words::blocks(sheet.count()), ""));
        if let Some(board) = self.board_frame(sheet.board) {
            node = node.frame(board);
        }
        node = self.with_rails(node, &sheet.blocks);
        node = self.with_lines(node, place, lines);
        let item = Item::Node(node.id.clone());
        self.picture.diagram.node(node);
        let parts = sheet.blocks.iter().flat_map(|b| &b.parts);
        let parts = parts.map(|p| p.item.clone()).collect();
        self.sheet_stands(item, sheet, parts);
    }

    fn node(&mut self, block: &'a Block, lines: &[Line<'a>]) {
        let place = Place::Block(&block.id);
        let is_other = self.shown.only.is_some_and(|kind| kind != block.kind);
        let mut node = Node::new(self.key(place), words::title(block))
            .color(kind_color(block.kind, self.tokens))
            .dimmed(is_other)
            .tooltip(words::block_tooltip(block));
        if let Some(around) = self.around(block) {
            node = node.frame(around);
        }
        if let Some(text) = &block.text {
            node = node.row(Row::new(text.as_str(), ""));
        }
        node = self.with_rails(node, &[block]);
        node = self.with_lines(node, place, lines);
        let item = Item::Node(node.id.clone());
        self.picture.diagram.node(node);
        let meaning = self.block_meaning(&block.id);
        let parts = block.parts.iter().map(|p| p.item.clone()).collect();
        self.stands(item, meaning, items_of(block), parts);
    }

    fn with_rails(&self, mut node: Node, blocks: &[&Block]) -> Node {
        for (label, tags) in words::tags(blocks) {
            if !tags.is_empty() {
                let row = Row::new(label, words::rails(&tags));
                node = node.row(row.color(self.tokens.colors.kinds.power));
            }
        }
        node
    }

    /// A row with a port for each line that ends at the box
    fn with_lines(&mut self, mut node: Node, place: Place<'_>, lines: &[Line<'a>]) -> Node {
        let mut names: BTreeMap<String, usize> = BTreeMap::new();
        for (at, line) in lines.iter().enumerate() {
            let is_a = line.a == place;
            if !is_a && line.b != place {
                continue;
            }
            let side = match is_a == (line.flow == HarnessFlow::BToA) {
                true => Side::Left,
                false => Side::Right,
            };
            // The tooltip of the line shows the port's name
            let mut name = line.name();
            let count = names.entry(name.clone()).or_default();
            *count += 1;
            if *count > 1 {
                name = format!("{name} ({count})");
            }
            let row = node.rows.len();
            let tooltip = words::line_tooltip(line, self.diagram);
            node = node
                .row(words::line_row(line, &tooltip).color(harness_color(line.kind, self.tokens)))
                .port(Port::new(side, name.as_str()).at(PortPlace::Row(row)));
            self.ports.insert((at, is_a), name);
        }
        node
    }

    fn line_meaning(&self, line: &Line<'_>) -> Meaning {
        let ids = line.harnesses.iter().map(|h| h.id.clone()).collect();
        Meaning::Harnesses(self.diagram.project.clone(), ids)
    }

    fn edge(&mut self, at: usize, line: &Line<'_>) {
        let end = |place, is_a| Some((self.key(place), self.ports.get(&(at, is_a))?.clone()));
        let (Some(a), Some(b)) = (end(line.a, true), end(line.b, false)) else {
            return;
        };
        let (from, to, arrow) = directed(line.flow, a, b);
        let edge = Edge::new(from, to)
            .arrow(arrow)
            .width(width(line.count()))
            .color(harness_color(line.kind, self.tokens))
            .tooltip(words::line_tooltip(line, self.diagram));
        let item = Item::Edge(edge.id.clone());
        self.picture.diagram.edge(edge);
        let meaning = self.line_meaning(line);
        self.stands(item, Some(meaning), line.items(), Vec::new());
    }

    fn minor(&mut self, line: &Line<'_>) {
        let (from, to, arrow) = directed(line.flow, self.key(line.a), self.key(line.b));
        let minor = Minor {
            meaning: self.line_meaning(line),
            from: from.into(),
            to: to.into(),
            arrow,
            name: line.name(),
            tooltip: words::line_tooltip(line, self.diagram),
            color: harness_color(line.kind, self.tokens),
            width: width(line.count()),
            items: line.items(),
        };
        self.picture.minor.push(minor);
    }
}

/// The ends of a line in the order of its flow
fn directed<T>(flow: HarnessFlow, a: T, b: T) -> (T, T, Arrow) {
    match flow {
        HarnessFlow::AToB => (a, b, Arrow::To),
        HarnessFlow::BToA => (b, a, Arrow::To),
        HarnessFlow::Both => (a, b, Arrow::Both),
        HarnessFlow::Unknown => (a, b, Arrow::None),
    }
}

/// What a click on a block selects: its main parts, else its sheet, else all its parts
fn items_of(block: &Block) -> Vec<ItemRef> {
    let main = block.alike.iter().map(|m| m.item.clone());
    let main: Vec<ItemRef> = main.collect();
    if !main.is_empty() {
        return main;
    }
    match &block.sheet {
        Some(sheet) => vec![sheet.item.clone()],
        None => block.parts.iter().map(|p| p.item.clone()).collect(),
    }
}

/// The kind of a folded sheet: a controller on it, else what most of its blocks are, the first of as many
fn kind_of(blocks: &[&Block]) -> BlockKind {
    if blocks.iter().any(|b| b.kind == BlockKind::Mcu) {
        return BlockKind::Mcu;
    }
    let kinds: BTreeSet<BlockKind> = blocks.iter().map(|b| b.kind).collect();
    let count = |kind: &BlockKind| {
        let of = blocks.iter().filter(|b| b.kind == *kind);
        of.map(|b| b.alike.len().max(1)).sum::<usize>()
    };
    let most = kinds.into_iter().rev().max_by_key(count);
    most.unwrap_or(BlockKind::Other)
}

/// Wider with each doubling of the signals
fn width(signals: usize) -> f32 {
    let doublings = signals.max(1).ilog2();
    (WIDTH_MIN + 0.7 * doublings as f32).min(WIDTH_MAX)
}
