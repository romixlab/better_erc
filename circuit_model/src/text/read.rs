//! Reads a library from its text form.

use super::toml::{self, Section, Tree};
use super::write::{mentions, named_class};
use super::{Cause, Read, TextError};
use crate::circuit::{Circuit, Deriver, Library, Object, Sheet};
use crate::drawing::*;
use crate::expr::{Expr, Syntax};
use crate::id::{ObjectId, Ref, ScopeId};
use crate::kinds::*;
use crate::limits::OBJECTS_MAX;
use crate::value::*;
use std::collections::{HashMap, HashSet};

type Entries = Vec<(String, Tree)>;
type Res<T> = Result<T, TextError>;

/// Reads the text form of a library.
///
/// # Errors
///
/// The first thing that is no circuit, with its line. A field or a kind this version does not know is an error too: a
/// text is written by hand, and a mistyped word must not be passed over.
pub fn read(text: &str) -> Res<Read> {
    let (sections, mut comments) = toml::read(text)?;
    comments += sections.iter().map(unkept).sum::<usize>();
    if sections.len() > OBJECTS_MAX {
        return Err(TextError::new(
            0,
            format!("more than {OBJECTS_MAX} objects"),
        ));
    }
    let mut notes = Vec::new();
    if comments > 0 {
        notes.push(format!(
            "{comments} comment lines stand elsewhere than at a heading; they are not kept"
        ));
    }
    let mut parts: Vec<Part> = Vec::new();
    for s in sections {
        let path: Vec<&str> = s.path.iter().map(String::as_str).collect();
        match path.as_slice() {
            [] => {
                if let Some((k, _)) = s.entries.first() {
                    return Err(TextError::new(
                        1,
                        format!("`{k}` stands outside of a [[part]]"),
                    ));
                }
            }
            ["part"] if s.repeated => parts.push(Part::new(s, &mut notes)?),
            ["part", "circuit", ..] => match parts.last_mut() {
                Some(p) => p.take(s)?,
                None => {
                    return Err(TextError::new(
                        s.line,
                        "a circuit before the first [[part]]",
                    ));
                }
            },
            ["part", key, ..] if !parts.is_empty() => notes.push(format!(
                "line {}: `{key}` of the part is no circuit",
                s.line
            )),
            _ => {
                return Err(TextError::new(
                    s.line,
                    format!("unknown table [{}]", path.join(".")),
                ));
            }
        }
    }
    let circuits = parts
        .into_iter()
        .filter(|p| p.has_circuit)
        .map(Part::finish)
        .collect::<Res<_>>()?;
    let library = Library { circuits };
    library.check()?;
    Ok(Read { library, notes })
}

/// Reads the circuits of a part file, each on its own, so that a mistake in one costs only that part.
///
/// The parts are in the order of the file. A part without a circuit, or one that names a file for it, has none here.
/// Every other table of the file is passed over.
///
/// # Errors
///
/// A text that is no TOML, or one with too many tables. What is wrong with a circuit is in its place in the list.
pub fn read_each(text: &str) -> Res<Vec<Res<Option<Circuit>>>> {
    let (sections, _) = toml::read(text)?;
    if sections.len() > OBJECTS_MAX {
        return Err(TextError::new(
            0,
            format!("more than {OBJECTS_MAX} objects"),
        ));
    }
    let mut parts: Vec<Res<Part>> = Vec::new();
    for mut s in sections {
        let path: Vec<&str> = s.path.iter().map(String::as_str).collect();
        match path.as_slice() {
            ["part"] if s.repeated => {
                s.entries
                    .retain(|(key, value)| key != "circuit" || !matches!(value, Tree::Text(_)));
                parts.push(Part::new(s, &mut Vec::new()));
            }
            ["part", "circuit", ..] => {
                if let Some(last) = parts.last_mut()
                    && let Ok(part) = last
                    && let Err(e) = part.take(s)
                {
                    *last = Err(e);
                }
            }
            _ => {}
        }
    }
    Ok(parts
        .into_iter()
        .map(|part| {
            let part = part?;
            if !part.has_circuit {
                return Ok(None);
            }
            let mut alone = Library {
                circuits: vec![part.finish()?],
            };
            alone.check()?;
            Ok(alone.circuits.pop())
        })
        .collect())
}

/// Comment lines at headings that no object keeps.
fn unkept(s: &Section) -> usize {
    let above = s.remark.lines().filter(|l| l.starts_with('#')).count();
    let behind = usize::from(!s.aside.is_empty());
    let names: Vec<&str> = s.path.iter().skip(2).map(String::as_str).collect();
    match (names.as_slice(), s.path.len()) {
        ([], 1) => behind,
        ([], _) => above,
        (["sheet"], _) => above + behind,
        _ if !s.repeated => above + behind,
        _ => 0,
    }
}

/// An object whose references are still names.
struct Raw {
    line: usize,
    /// Its place in the list of repeats.
    repeat: Option<usize>,
    sheet: Option<String>,
    symbol: Option<String>,
    id: Option<ObjectId>,
    object: Object,
}

/// A part while its sections come in.
struct Part {
    line: usize,
    has_circuit: bool,
    circuit: Circuit,
    id: Option<ScopeId>,
    pins: Option<Vec<String>>,
    nodes: Option<Vec<String>>,
    undervoltage: Vec<(String, Limits)>,
    pin_tables: Vec<Raw>,
    node_tables: Vec<Raw>,
    objects: Vec<Raw>,
    /// The nodes of each repeat with what they stand for.
    repeats: Vec<Vec<(String, Vec<String>)>>,
}

/// What any object can say, with names where the object has ids.
struct Common {
    sheet: Option<String>,
    symbol: Option<String>,
    id: Option<ObjectId>,
}

/// The entries of one table, taken out one by one; what is left at the end is unknown.
struct Table {
    line: usize,
    what: String,
    entries: Entries,
    error: Option<TextError>,
}

impl Table {
    fn new(line: usize, what: impl Into<String>, entries: Entries) -> Table {
        Table {
            line,
            what: what.into(),
            entries,
            error: None,
        }
    }

    fn take(&mut self, name: &str) -> Option<Tree> {
        let at = self.entries.iter().position(|(k, _)| k == name)?;
        Some(self.entries.remove(at).1)
    }

    fn fail(&mut self, message: impl Into<String>) {
        if self.error.is_none() {
            self.error = Some(TextError::new(
                self.line,
                format!("{}: {}", self.what, message.into()),
            ));
        }
    }

    fn wrong(&mut self, name: &str, expected: &str) {
        self.fail(format!("`{name}` must be {expected}"));
    }

    fn string(&mut self, name: &str) -> Option<String> {
        match self.take(name)? {
            Tree::Text(t) => Some(t),
            _ => {
                self.wrong(name, "a text");
                None
            }
        }
    }

    fn strings(&mut self, name: &str) -> Option<Vec<String>> {
        let v = self.take(name)?;
        let list = texts(v);
        if list.is_none() {
            self.wrong(name, "a list of names");
        }
        list
    }

    fn boolean(&mut self, name: &str) -> bool {
        match self.take(name) {
            None => false,
            Some(Tree::Flag(b)) => b,
            Some(_) => {
                self.wrong(name, "true or false");
                false
            }
        }
    }

    fn table(&mut self, name: &str) -> Option<Table> {
        match self.take(name)? {
            Tree::Table(entries) => Some(Table::new(
                self.line,
                format!("{}, `{name}`", self.what),
                entries,
            )),
            _ => {
                self.wrong(name, "a table");
                None
            }
        }
    }

    /// Takes a table back: its error, or an entry nobody took, becomes this table's.
    fn close(&mut self, inner: Table) {
        if let Err(e) = inner.done()
            && self.error.is_none()
        {
            self.error = Some(e);
        }
    }

    fn done(mut self) -> Res<()> {
        if let Some((k, _)) = self.entries.first() {
            let k = k.clone();
            self.fail(format!("unknown key `{k}`"));
        }
        self.error.map_or(Ok(()), Err)
    }

    fn number(&mut self, name: &str) -> Option<f64> {
        let v = self.take(name)?;
        let n = number(&v);
        if n.is_none() {
            self.wrong(name, "a finite number");
        }
        n
    }

    fn expression(&mut self, name: &str) -> Option<Expr> {
        let v = self.take(name)?;
        self.as_expr(name, &v)
    }

    fn as_expr(&mut self, name: &str, v: &Tree) -> Option<Expr> {
        match v {
            Tree::Text(t) => match Expr::parse(t, Syntax::Plain) {
                Ok(e) => Some(e),
                Err(e) => {
                    self.fail(format!("`{name}`: {e}"));
                    if let Some(own) = &mut self.error {
                        own.cause.get_or_insert(Cause::Expr(e));
                    }
                    None
                }
            },
            v => {
                let n = number(v);
                if n.is_none() {
                    self.wrong(name, "a finite number or an expression in quotes");
                }
                n.map(Expr::Number)
            }
        }
    }

    fn as_limits(&mut self, name: &str, v: Tree) -> Option<Limits> {
        let entries = match v {
            Tree::Table(entries) => entries,
            v => {
                let typ = number(&v);
                if typ.is_none() {
                    self.wrong(
                        name,
                        "a finite number or a table with min, typ, max, expr, doc, from_figure",
                    );
                }
                return Some(Limits {
                    typ,
                    ..Limits::default()
                });
            }
        };
        let mut t = Table::new(self.line, format!("{}, `{name}`", self.what), entries);
        let l = t.limits_here();
        if l.min.is_none() && l.typ.is_none() && l.max.is_none() && l.expr.is_none() {
            t.fail("needs min, typ, max or expr");
        }
        self.close(t);
        Some(l)
    }

    fn limits_here(&mut self) -> Limits {
        Limits {
            min: self.number("min"),
            typ: self.number("typ"),
            max: self.number("max"),
            expr: self.expression("expr"),
            doc: self.string("doc"),
            from_figure: self.boolean("from_figure"),
        }
    }

    /// The common fields; the body's are still in the table.
    fn common(&mut self, o: &mut Object) -> Common {
        if let Some(n) = self.string("name") {
            o.name = n;
        }
        o.doc = self.string("doc").unwrap_or_default();
        o.from_figure = self.boolean("from_figure");
        if self.take("unread").is_some() {
            self.fail("was written by a newer version, and the text does not carry all of it; convert the file with that version");
        }
        if let Some(mut p) = self.table("place") {
            o.place = p.place();
            self.close(p);
        }
        let sheet = self.string("sheet");
        let id = self.string("id").and_then(|t| {
            let id = u64::from_str_radix(&t, 16).ok().filter(|_| t.len() == 16);
            if id.is_none() {
                self.wrong("id", "16 hexadecimal digits");
            }
            id.map(ObjectId)
        });
        Common {
            sheet,
            symbol: self.string("symbol"),
            id,
        }
    }

    fn place(&mut self) -> Option<Place> {
        let at = self.take("nm").and_then(|v| point(&v));
        let turns = match self.take("quarter_turns") {
            None => Some(0),
            Some(Tree::Integer(n)) => u8::try_from(n).ok().filter(|n| *n < 4),
            Some(_) => None,
        };
        let mirrored = self.boolean("mirrored");
        let (Some([x, y]), Some(quarter_turns)) = (at, turns) else {
            self.fail("needs nm = [x, y] in whole nanometres and quarter_turns from 0 to 3");
            return None;
        };
        Some(Place {
            x,
            y,
            quarter_turns,
            mirrored,
        })
    }

    fn point(&mut self, name: &str) -> Option<Point> {
        let v = self.take(name)?;
        let p = point(&v);
        if p.is_none() {
            self.wrong(name, "[x, y] in whole nanometres");
        }
        p
    }

    fn needed_point(&mut self, name: &str) -> Point {
        if !self.entries.iter().any(|(k, _)| k == name) {
            self.fail(format!("needs `{name}`"));
        }
        self.point(name).unwrap_or_default()
    }

    /// A list of `N` points; `None` with the fault noted, or when it is not there.
    fn points<const N: usize>(&mut self, name: &str) -> Option<[Point; N]> {
        let v = self.take(name)?;
        let read = path(&v).and_then(|p| p.try_into().ok());
        if read.is_none() {
            self.wrong(name, &format!("a list of {N} points"));
        }
        read
    }

    fn length(&mut self, name: &str) -> i64 {
        match self.take(name) {
            None => 0,
            Some(Tree::Integer(n)) => n,
            Some(_) => {
                self.wrong(name, "whole nanometres");
                0
            }
        }
    }

    fn word<T: Word + Default>(&mut self, name: &str) -> T {
        let Some(t) = self.string(name) else {
            return T::default();
        };
        let found = T::ALL.iter().find(|(w, _)| *w == t);
        if found.is_none() {
            let words: Vec<&str> = T::ALL.iter().map(|(w, _)| *w).collect();
            self.wrong(name, &format!("one of {}", words.join(", ")));
        }
        found.map(|(_, v)| *v).unwrap_or_default()
    }

    fn colour(&mut self) -> Option<Colour> {
        let t = self.string("colour")?;
        let c = Colour::parse(&t);
        if c.is_none() {
            self.wrong("colour", "#rrggbb or #rrggbbaa");
        }
        c
    }

    fn writing(&mut self) -> Writing {
        Writing {
            text: self.string("text").unwrap_or_default(),
            at: self.needed_point("at"),
            size: self.needed_point("size"),
            upwards: self.boolean("upwards"),
            bold: self.boolean("bold"),
            italic: self.boolean("italic"),
            along: self.word("along"),
            across: self.word("across"),
            colour: self.colour(),
        }
    }

    fn opt_writing(&mut self, name: &str) -> Option<Writing> {
        let mut t = self.table(name)?;
        let w = t.writing();
        self.close(t);
        Some(w)
    }

    fn pen(&mut self) -> Pen {
        Pen {
            width: self.length("width"),
            dash: self.word("dash"),
            colour: self.colour(),
        }
    }

    fn contact(&mut self) -> Contact {
        Contact {
            terminal: self.string("terminal").unwrap_or_default(),
            at: self.needed_point("at"),
            root: self.needed_point("root"),
            hidden: self.boolean("hidden"),
            name: self.opt_writing("name"),
            number: self.opt_writing("number"),
        }
    }

    fn mark(&mut self) -> Mark {
        let mut found: Vec<Figure> = Vec::new();
        found.extend(self.points("rect").map(Figure::Rect));
        found.extend(self.point("circle").map(|centre| Figure::Circle {
            centre,
            radius: self.length("radius"),
        }));
        found.extend(self.points("arc").map(Figure::Arc));
        found.extend(self.points("curve").map(Figure::Curve));
        if let Some(v) = self.take("path") {
            match path(&v) {
                Some(p) => found.push(Figure::Path(p)),
                None => self.wrong("path", "a list of [x, y] in whole nanometres"),
            }
        }
        found.extend(self.opt_writing("writing").map(Figure::Text));
        if found.len() != 1 {
            self.fail("needs one of rect, circle, arc, curve, path, writing");
        }
        let pen = match self.take("pen") {
            None => Some(Pen::default()),
            Some(Tree::Text(t)) if t == "none" => None,
            Some(Tree::Table(e)) => {
                let mut t = Table::new(self.line, format!("{}, `pen`", self.what), e);
                let pen = t.pen();
                self.close(t);
                Some(pen)
            }
            Some(_) => {
                self.wrong("pen", "\"none\" or a table with width, dash, colour");
                None
            }
        };
        let fill = match self.string("fill").as_deref() {
            None => Fill::Empty,
            Some("line") => Fill::Line,
            Some("ground") => Fill::Ground,
            Some(t) => Colour::parse(t).map_or_else(
                || {
                    self.wrong("fill", "line, ground, #rrggbb or #rrggbbaa");
                    Fill::Empty
                },
                Fill::Colour,
            ),
        };
        Mark {
            figure: found.pop().unwrap_or(Figure::Path(Vec::new())),
            pen,
            fill,
        }
    }

    /// A list of tables, each read by `f`.
    fn rows<T>(&mut self, name: &str, f: impl Fn(&mut Table) -> T) -> Vec<T> {
        let rows = match self.take(name) {
            None => return Vec::new(),
            Some(Tree::List(l)) => l,
            Some(_) => {
                self.wrong(name, "a list of tables");
                return Vec::new();
            }
        };
        let mut out = Vec::new();
        for row in rows {
            let Tree::Table(e) = row else {
                self.wrong(name, "a list of tables");
                continue;
            };
            let mut t = Table::new(self.line, format!("{}, `{name}`", self.what), e);
            out.push(f(&mut t));
            self.close(t);
        }
        out
    }

    fn scope(&mut self) -> Option<ScopeId> {
        let t = self.string("id")?;
        let id = u32::from_str_radix(&t, 16).ok().filter(|_| t.len() == 8);
        if id.is_none() {
            self.wrong("id", "8 hexadecimal digits");
        }
        id.map(ScopeId)
    }
}

fn number(v: &Tree) -> Option<f64> {
    match v {
        Tree::Number(n) => Some(*n).filter(|n| n.is_finite()),
        Tree::Integer(n) => Some(*n as f64),
        _ => None,
    }
}

fn point(v: &Tree) -> Option<[i64; 2]> {
    match v {
        Tree::List(l) => match l.as_slice() {
            [Tree::Integer(x), Tree::Integer(y)] => Some([*x, *y]),
            _ => None,
        },
        _ => None,
    }
}

fn path(v: &Tree) -> Option<Vec<Point>> {
    match v {
        Tree::List(l) => l.iter().map(point).collect(),
        _ => None,
    }
}

fn texts(v: Tree) -> Option<Vec<String>> {
    match v {
        Tree::List(l) => l
            .into_iter()
            .map(|v| match v {
                Tree::Text(t) => Some(t),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

impl Part {
    fn new(s: Section, notes: &mut Vec<String>) -> Res<Part> {
        let mut t = Table::new(s.line, "part", s.entries);
        let Some(name) = t.string("name") else {
            t.fail("needs a `name`");
            return Err(t
                .done()
                .err()
                .unwrap_or_else(|| TextError::new(s.line, "a part without a name")));
        };
        // The keys of a part file beside its circuit are none of this format's business
        notes.extend(
            t.entries
                .iter()
                .filter(|(k, _)| k != "circuit")
                .map(|(k, _)| format!("part {name}: `{k}` is no circuit")),
        );
        let inline = t.table("circuit");
        let mut circuit = Circuit::new(name);
        circuit.remark = s.remark;
        let mut part = Part {
            line: s.line,
            has_circuit: false,
            circuit,
            id: None,
            pins: None,
            nodes: None,
            undervoltage: Vec::new(),
            pin_tables: Vec::new(),
            node_tables: Vec::new(),
            objects: Vec::new(),
            repeats: Vec::new(),
        };
        if let Some(inline) = inline {
            part.head(inline)?;
        }
        Ok(part)
    }

    fn head(&mut self, mut t: Table) -> Res<()> {
        self.has_circuit = true;
        self.id = t.scope().or(self.id);
        self.circuit.title = t.string("title").unwrap_or_default();
        self.circuit.doc = t.string("doc").unwrap_or_default();
        self.pins = t.strings("pins");
        self.nodes = t.strings("nodes");
        if let Some(mut u) = t.table("undervoltage") {
            let doc = u.string("doc");
            for (pin, v) in std::mem::take(&mut u.entries) {
                let mut l = u.as_limits(&pin, v).unwrap_or_default();
                l.doc = l.doc.or_else(|| doc.clone());
                self.undervoltage.push((pin, l));
            }
            t.close(u);
        }
        t.done()
    }

    fn take(&mut self, s: Section) -> Res<()> {
        self.has_circuit = true;
        let path: Vec<String> = s.path.iter().skip(2).cloned().collect();
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        match (path.as_slice(), s.repeated) {
            ([], false) => {
                self.circuit.aside = s.aside;
                self.head(Table::new(s.line, "circuit", s.entries))
            }
            (["sheet"], true) => {
                let mut t = Table::new(s.line, "sheet", s.entries);
                let name = t.string("name").unwrap_or_default();
                let id = t
                    .scope()
                    .unwrap_or_else(|| ScopeId::derived(&["sheet", &self.circuit.name, &name]));
                if self.circuit.sheets.iter().any(|s| s.name == name) {
                    t.fail(format!("a second one named {name:?}"));
                }
                let mut sheet = Sheet::new(id, name);
                sheet.paper = t.point("paper");
                if let Some(mut block) = t.table("title_block") {
                    for (n, v) in std::mem::take(&mut block.entries) {
                        match v {
                            Tree::Text(v) => sheet.title_block.push((n, v)),
                            _ => block.wrong(&n, "a text"),
                        }
                    }
                    t.close(block);
                }
                self.circuit.sheets.push(sheet);
                t.done()
            }
            (["repeat"], true) => {
                let mut s = s;
                let at = s.entries.iter().position(|(k, _)| k == "names");
                let names = at.map(|i| s.entries.remove(i).1);
                let line = s.line;
                let mut own = Vec::new();
                for (name, v) in match names {
                    Some(Tree::Table(t)) => t,
                    _ => {
                        return Err(TextError::new(
                            line,
                            "repeat: needs `names`, a table of lists",
                        ));
                    }
                } {
                    let list = texts(v).ok_or_else(|| {
                        TextError::new(line, format!("repeat: `{name}` must be a list of names"))
                    })?;
                    own.push((name, list));
                }
                self.repeats.push(own);
                let raw = object("repeat", s, None)?;
                self.objects.push(raw);
                Ok(())
            }
            (["repeat", word], true) if !matches!(*word, "repeat" | "pin" | "node") => {
                let Some(repeat) = self.repeats.len().checked_sub(1) else {
                    return Err(TextError::new(
                        s.line,
                        "an object of a repeat before the repeat",
                    ));
                };
                let raw = object(word, s, Some(repeat))?;
                self.objects.push(raw);
                Ok(())
            }
            ([word], true) => {
                let raw = object(word, s, None)?;
                match raw.object.body {
                    Body::Pin(_) => self.pin_tables.push(raw),
                    Body::Node(_) => self.node_tables.push(raw),
                    _ => self.objects.push(raw),
                }
                Ok(())
            }
            // The field of an object that is too long for its line
            ([.., field], false) if path.len() >= 2 => self.long_field(field, s.line, s.entries),
            _ => Err(TextError::new(
                s.line,
                format!("unknown table [part.circuit.{}]", path.join(".")),
            )),
        }
    }

    /// A field written under a heading of its own belongs to the object before it.
    fn long_field(&mut self, field: &str, line: usize, entries: Entries) -> Res<()> {
        let last = [
            &mut self.objects,
            &mut self.pin_tables,
            &mut self.node_tables,
        ]
        .into_iter()
        .filter_map(|l| l.last_mut())
        .max_by_key(|r| r.line);
        let Some(raw) = last else {
            return Err(TextError::new(line, format!("`{field}` before any object")));
        };
        let what = raw.object.body.word().to_owned();
        let mut r = Reader {
            table: Table::new(line, what, vec![(field.to_owned(), Tree::Table(entries))]),
            only: true,
        };
        raw.object.body.walk(&mut r);
        r.table.done()
    }

    fn finish(mut self) -> Res<Circuit> {
        let line = self.line;
        if let Some(id) = self.id {
            self.circuit.id = id;
        }
        // Without lists of pins and nodes, every name an object uses is a pin
        let strict = self.pins.is_some() || self.nodes.is_some() || !self.pin_tables.is_empty();
        let mut pins = self.pins.take().unwrap_or_default();
        for r in &self.pin_tables {
            if !pins.contains(&r.object.name) {
                pins.push(r.object.name.clone());
            }
        }
        let own = |r: Option<usize>| -> Vec<String> {
            r.and_then(|r| self.repeats.get(r))
                .map(|l| l.iter().map(|(n, _)| n.clone()).collect())
                .unwrap_or_default()
        };
        if !strict {
            let supplies: Vec<String> = self.undervoltage.iter().map(|(p, _)| p.clone()).collect();
            let mut nth = 0;
            let mut bodies = Vec::new();
            for r in &self.objects {
                if matches!(r.object.body, Body::Repeat(_)) {
                    for (_, stands_for) in self.repeats.get(nth).into_iter().flatten() {
                        let stands_for = stands_for.iter().map(|n| Ref::Name(n.clone())).collect();
                        bodies.push((Body::Node(Node { stands_for }), Vec::new()));
                    }
                    nth += 1;
                } else {
                    bodies.push((r.object.body.clone(), own(r.repeat)));
                }
            }
            pins = mentions(&supplies, &mut bodies.into_iter());
        }
        let mut b = Assembly::new(self.circuit);
        b.pins_and_nodes(
            pins,
            self.nodes.unwrap_or_default(),
            self.pin_tables,
            self.node_tables,
            self.undervoltage,
            line,
        )?;
        b.objects(self.objects, self.repeats)?;
        Ok(b.circuit)
    }
}

/// Gives the objects their ids and turns names into references.
struct Assembly {
    circuit: Circuit,
    deriver: Deriver,
    nodes: HashMap<(Option<ObjectId>, String), ObjectId>,
    /// The symbols that objects name, with the line that does.
    symbols: HashMap<ObjectId, (String, usize)>,
}

impl Assembly {
    fn new(circuit: Circuit) -> Assembly {
        Assembly {
            circuit,
            deriver: Deriver::default(),
            nodes: HashMap::new(),
            symbols: HashMap::new(),
        }
    }

    fn add(&mut self, mut o: Object, id: Option<ObjectId>) -> ObjectId {
        let derived = self.deriver.id(&self.circuit.name, &o);
        o.id = id.unwrap_or(derived);
        let id = o.id;
        if matches!(o.body, Body::Node(_)) {
            self.nodes.insert((o.within, o.name.clone()), id);
        }
        self.circuit.objects.push(o);
        id
    }

    fn add_raw(&mut self, raw: Raw) -> ObjectId {
        let id = self.add(raw.object, raw.id);
        if let Some(symbol) = raw.symbol {
            self.symbols.insert(id, (symbol, raw.line));
        }
        id
    }

    fn sheet(&self, name: Option<String>, line: usize) -> Res<Option<ScopeId>> {
        let Some(name) = name else { return Ok(None) };
        match self.circuit.sheets.iter().find(|s| s.name == name) {
            Some(s) => Ok(Some(s.id)),
            None => Err(TextError::new(line, format!("no sheet is named {name:?}"))),
        }
    }

    fn pins_and_nodes(
        &mut self,
        pins: Vec<String>,
        inner: Vec<String>,
        pin_tables: Vec<Raw>,
        node_tables: Vec<Raw>,
        undervoltage: Vec<(String, Limits)>,
        line: usize,
    ) -> Res<()> {
        let once = |tables: Vec<Raw>| -> Res<HashMap<String, Raw>> {
            let mut out = HashMap::new();
            for r in tables {
                let (line, name) = (r.line, r.object.name.clone());
                if out.insert(name.clone(), r).is_some() {
                    return Err(TextError::new(line, format!("a second table for {name:?}")));
                }
            }
            Ok(out)
        };
        let (mut pin_tables, mut node_tables) = (once(pin_tables)?, once(node_tables)?);
        let mut limits: HashMap<String, Limits> = undervoltage.into_iter().collect();
        // The nodes come first, because a pin's id follows from the node it joins
        let mut raw_pins = Vec::new();
        for name in pins {
            let mut raw = pin_tables.remove(&name).unwrap_or_else(|| Raw {
                line,
                repeat: None,
                sheet: None,
                symbol: None,
                id: None,
                object: Object::new(Body::blank("pin").unwrap_or(Body::Repeat(Repeat {})))
                    .named(&name),
            });
            if let Body::Pin(p) = &mut raw.object.body {
                if p.node == Ref::Name(String::new()) {
                    p.node = Ref::Name(name.clone());
                }
                if let Some(l) = limits.remove(&name) {
                    p.undervoltage = Some(l.into());
                }
            }
            raw_pins.push(raw);
        }
        if let Some(pin) = limits.keys().min() {
            return Err(TextError::new(
                line,
                format!("`undervoltage` names {pin:?}, which is no pin"),
            ));
        }
        let mut order: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        let joined = raw_pins.iter().filter_map(|r| match &r.object.body {
            Body::Pin(Pin {
                node: Ref::Name(n), ..
            }) => Some(n.clone()),
            _ => None,
        });
        for name in joined.chain(inner) {
            if seen.insert(name.clone()) {
                order.push(name);
            }
        }
        for name in order {
            let raw = node_tables.remove(&name);
            let (id, line, sheet) = raw
                .as_ref()
                .map_or((None, line, None), |r| (r.id, r.line, r.sheet.clone()));
            let blank = Object::new(Node {
                stands_for: Vec::new(),
            })
            .named(&name);
            let mut o = raw.map_or(blank, |r| r.object);
            o.sheet = self.sheet(sheet, line)?;
            self.add(o, id);
        }
        if let Some(r) = node_tables.values().min_by_key(|r| r.line) {
            return Err(TextError::new(
                r.line,
                format!("node {:?} is not listed in `nodes`", r.object.name),
            ));
        }
        let at = self.circuit.objects.len();
        for mut raw in raw_pins {
            raw.object.sheet = self.sheet(raw.sheet.take(), raw.line)?;
            self.resolve(&mut raw.object, raw.line)?;
            self.add_raw(raw);
        }
        // The pins stand before the nodes
        self.circuit.objects.rotate_left(at);
        Ok(())
    }

    fn objects(&mut self, raws: Vec<Raw>, repeats: Vec<Vec<(String, Vec<String>)>>) -> Res<()> {
        let mut ids: Vec<ObjectId> = Vec::new();
        let mut repeats = repeats.into_iter();
        for mut raw in raws {
            let o = &mut raw.object;
            o.sheet = self.sheet(raw.sheet.take(), raw.line)?;
            o.within = raw.repeat.and_then(|r| ids.get(r).copied());
            if matches!(o.body, Body::Repeat(_)) {
                let line = raw.line;
                let id = self.add_raw(raw);
                ids.push(id);
                for (name, stands_for) in repeats.next().unwrap_or_default() {
                    let stands_for = stands_for.into_iter().map(Ref::Name).collect();
                    let mut node = Object::new(Node { stands_for }).named(name);
                    self.resolve(&mut node, line)?;
                    node.within = Some(id);
                    self.add(node, None);
                }
                continue;
            }
            self.resolve(o, raw.line)?;
            self.add_raw(raw);
        }
        self.later()
    }

    /// Resolves the names of what may come after the object that names it: devices, symbols and sheets.
    fn later(&mut self) -> Res<()> {
        let mut named: HashMap<(Class, String), Option<ObjectId>> = HashMap::new();
        for o in &self.circuit.objects {
            if let Some(class) = named_class(o) {
                named
                    .entry((class, o.name.clone()))
                    .and_modify(|d| *d = None)
                    .or_insert(Some(o.id));
            }
        }
        let find = |class: Class, n: &str| {
            let found = named.get(&(class, n.to_owned())).copied().flatten();
            found.or_else(|| by_id(n))
        };
        let sheets = &self.circuit.sheets;
        for o in &mut self.circuit.objects {
            let mut lost = None;
            if let Some((n, line)) = self.symbols.get(&o.id) {
                o.symbol = find(Class::Symbol, n);
                if o.symbol.is_none() {
                    lost = Some((*line, "symbol", n.clone()));
                }
            }
            o.body.refs(&mut |target, r| {
                if let (Target::Device, Ref::Name(n)) = (target, &*r) {
                    match find(Class::Device, n) {
                        Some(id) => *r = Ref::Id(id),
                        None => lost = Some((0, "device", n.clone())),
                    }
                }
            });
            o.body.sheets(&mut |s| {
                if let SheetRef::Name(n) = &*s {
                    match sheets.iter().find(|s| s.name == *n) {
                        Some(found) => *s = SheetRef::Id(found.id),
                        None => lost = Some((0, "sheet", n.clone())),
                    }
                }
            });
            if let Some((line, what, n)) = lost {
                let of = format!("{} {}", o.body.word(), o.name);
                return Err(TextError::new(
                    line,
                    format!("{}: no single {what} is named {n:?}", of.trim_end()),
                ));
            }
        }
        Ok(())
    }

    fn resolve(&self, o: &mut Object, line: usize) -> Res<()> {
        let within = o.within;
        let mut lost = None;
        o.body.refs(&mut |target, r| {
            if let (true, Ref::Name(n)) = (target != Target::Device, &*r) {
                let of = |w: Option<ObjectId>| self.nodes.get(&(w, n.clone())).copied();
                match within
                    .and_then(|w| of(Some(w)))
                    .or_else(|| of(None))
                    .or_else(|| by_id(n))
                {
                    Some(id) => *r = Ref::Id(id),
                    None => {
                        lost.get_or_insert_with(|| n.clone());
                    }
                }
            }
        });
        match lost {
            Some(n) => Err(TextError::new(
                line,
                format!(
                    "{}: {n:?} is no pin and no node of the circuit",
                    o.body.word()
                ),
            )),
            None => Ok(()),
        }
    }
}

/// `#` and an id: how an object without a name of its own is referred to.
fn by_id(name: &str) -> Option<ObjectId> {
    let digits = name.strip_prefix('#').filter(|d| d.len() == 16)?;
    u64::from_str_radix(digits, 16).ok().map(ObjectId)
}

/// One object from its table, the short forms turned into the fields they stand for.
fn object(word: &str, s: Section, repeat: Option<usize>) -> Res<Raw> {
    let mut entries = s.entries;
    let kind = if word == "clamp" { "zener" } else { word };
    let Some(mut body) = Body::blank(kind) else {
        return Err(TextError::new(
            s.line,
            format!("unknown kind of object `{word}`"),
        ));
    };
    if matches!(
        body,
        Body::Resistor(_)
            | Body::Capacitor(_)
            | Body::Inductor(_)
            | Body::Switch(_)
            | Body::Rest(_)
    ) && let Some(at) = entries.iter().position(|(k, _)| k == "between")
    {
        match entries.remove(at).1 {
            Tree::List(two) if two.len() == 2 => {
                entries.extend(["a", "b"].map(str::to_owned).into_iter().zip(two))
            }
            _ => {
                return Err(TextError::new(
                    s.line,
                    format!("{word}: `between` must be a list of two names"),
                ));
            }
        }
    }
    if matches!(body, Body::Diode(_) | Body::Zener(_)) {
        for (k, _) in &mut entries {
            match k.as_str() {
                "from" => *k = "anode".into(),
                "to" => *k = "cathode".into(),
                _ => {}
            }
        }
        let mut names: Vec<&str> = entries.iter().map(|(k, _)| k.as_str()).collect();
        names.sort_unstable();
        if names.windows(2).any(|w| w[0] == w[1]) {
            return Err(TextError::new(
                s.line,
                format!("{word}: an end is given twice"),
            ));
        }
    }
    let mut table = Table::new(s.line, word, entries);
    let mut o = Object::new(Repeat {});
    let common = table.common(&mut o);
    let mut r = Reader { table, only: false };
    body.walk(&mut r);
    r.table.done()?;
    if matches!(body, Body::Pin(_) | Body::Node(_)) && o.name.is_empty() {
        return Err(TextError::new(s.line, format!("{word}: needs a `name`")));
    }
    if word == "clamp" && matches!(&body, Body::Zener(z) if z.volts.is_none()) {
        return Err(TextError::new(s.line, "clamp: needs `volts`"));
    }
    o.body = body;
    o.remark = s.remark;
    o.aside = s.aside;
    Ok(Raw {
        line: s.line,
        repeat,
        sheet: common.sheet,
        symbol: common.symbol,
        id: common.id,
        object: o,
    })
}

struct Reader {
    table: Table,
    /// Reads one field that came under a heading of its own, into an object that has its others.
    only: bool,
}

impl Reader {
    fn take(&mut self, name: &str) -> Option<Tree> {
        self.table.take(name)
    }

    fn list<T>(
        &mut self,
        name: &str,
        expected: &str,
        v: &mut Vec<T>,
        f: impl Fn(Tree) -> Option<T>,
    ) {
        if let Some(t) = self.take(name) {
            let read = match t {
                Tree::List(l) => l.into_iter().map(f).collect(),
                _ => None,
            };
            match read {
                Some(l) => *v = l,
                None => self.table.wrong(name, expected),
            }
        }
    }
}

fn named(t: Tree) -> Option<Ref> {
    match t {
        Tree::Text(n) => Some(Ref::Name(n)),
        _ => None,
    }
}

impl Table {
    fn reference(&mut self, name: &str) -> Option<Ref> {
        self.string(name).map(Ref::Name)
    }

    fn needed(&mut self, name: &str) -> Ref {
        self.reference(name).unwrap_or_else(|| {
            self.fail(format!("needs `{name}`"));
            Ref::Name(String::new())
        })
    }

    fn fill<const N: usize>(&mut self, of: [(&'static str, &mut Option<Expr>); N]) {
        for (name, v) in of {
            *v = self.expression(name);
        }
    }
}

impl Fields for Reader {
    fn node(&mut self, name: &'static str, v: &mut Ref) {
        match self.table.reference(name) {
            Some(r) => *v = r,
            None if self.only || self.table.what == "pin" => {}
            None => self.table.fail(format!("needs `{name}`")),
        }
    }
    fn opt_node(&mut self, name: &'static str, v: &mut Option<Ref>) {
        if let Some(r) = self.table.reference(name) {
            *v = Some(r);
        }
    }
    fn opt_device(&mut self, name: &'static str, v: &mut Option<Ref>) {
        self.opt_node(name, v);
    }
    fn nodes(&mut self, name: &'static str, v: &mut Vec<Ref>) {
        self.list(name, "a list of names", v, named);
    }
    fn devices(&mut self, name: &'static str, v: &mut Vec<Ref>) {
        self.nodes(name, v);
    }
    fn limits(&mut self, name: &'static str, v: &mut Option<Limits>) {
        if let Some(t) = self.take(name) {
            *v = self.table.as_limits(name, t);
        }
    }
    fn condition(&mut self, name: &'static str, v: &mut Option<Condition>) {
        if let Some(mut t) = self.table.table(name) {
            let mut c = Condition::default();
            for (n, l) in c.lists() {
                *l = t
                    .strings(n)
                    .unwrap_or_default()
                    .into_iter()
                    .map(Ref::Name)
                    .collect();
            }
            self.table.close(t);
            *v = Some(c);
        }
    }
    fn choice(&mut self, name: &'static str, words: &[&'static str], v: &mut Option<usize>) {
        if let Some(t) = self.table.string(name) {
            match words.iter().position(|w| *w == t) {
                Some(i) => *v = Some(i),
                None => self
                    .table
                    .wrong(name, &format!("one of {}", words.join(", "))),
            }
        }
    }
    fn flag(&mut self, name: &'static str, v: &mut bool) {
        *v |= self.table.boolean(name);
    }
    fn text(&mut self, name: &'static str, v: &mut String) {
        if let Some(t) = self.table.string(name) {
            *v = t;
        }
    }
    fn joins(&mut self, name: &'static str, v: &mut Vec<(String, Ref)>) {
        if let Some(mut t) = self.table.table(name) {
            for (pin, node) in std::mem::take(&mut t.entries) {
                match named(node) {
                    Some(r) => v.push((pin, r)),
                    None => t.wrong(&pin, "the name of a node"),
                }
            }
            self.table.close(t);
        }
    }
    fn values(&mut self, name: &'static str, v: &mut Vec<(String, Expr)>) {
        if let Some(mut t) = self.table.table(name) {
            for (n, e) in std::mem::take(&mut t.entries) {
                v.extend(t.as_expr(&n, &e).map(|e| (n, e)));
            }
            self.table.close(t);
        }
    }
    fn model(&mut self, name: &'static str, v: &mut Option<Model>) {
        if let Some(t) = self.table.table(name) {
            let mut r = Reader {
                table: t,
                only: true,
            };
            let mut m = Model::default();
            r.text("name", &mut m.name);
            r.values("values", &mut m.values);
            self.table.close(r.table);
            *v = Some(m);
        }
    }
    fn wave(&mut self, name: &'static str, v: &mut Wave) {
        let Some(mut t) = self.table.table(name) else {
            return;
        };
        t.fill([("dc", &mut v.dc), ("ac", &mut v.ac)]);
        if let Some(mut p) = t.table("pulse") {
            let mut pulse = Pulse::default();
            p.fill(pulse.values());
            t.close(p);
            v.shape = Some(Shape::Pulse(pulse));
        }
        if let Some(mut s) = t.table("sine") {
            let mut sine = Sine::default();
            s.fill(sine.values());
            t.close(s);
            v.shape = Some(Shape::Sine(sine));
        }
        if let Some(c) = t.take("corners") {
            let mut corners = Vec::new();
            for corner in match c {
                Tree::List(l) => l,
                other => vec![other],
            } {
                match corner {
                    Tree::List(two) if two.len() == 2 => {
                        let mut two = two.iter().filter_map(|e| t.as_expr("corners", e));
                        corners.extend(two.next().zip(two.next()));
                    }
                    _ => t.wrong("corners", "a list of [time, level]"),
                }
            }
            v.shape = Some(Shape::Corners(corners));
        }
        self.table.close(t);
    }
    fn off(&mut self, name: &'static str, v: &mut Option<Off>) {
        match self.take(name) {
            None => {}
            Some(Tree::Text(t)) if t == "blocks" => *v = Some(Off::Blocks),
            Some(Tree::Table(e)) => {
                let mut t =
                    Table::new(self.table.line, format!("{}, `{name}`", self.table.what), e);
                let from = t.needed("diode_from");
                let from_figure = t.boolean("from_figure");
                self.table.close(t);
                *v = Some(Off::DiodeFrom { from, from_figure });
            }
            Some(_) => self
                .table
                .wrong(name, "\"blocks\" or { diode_from = \"...\" }"),
        }
    }
    fn control(&mut self, name: &'static str, v: &mut Option<Control>) {
        if let Some(mut t) = self.table.table(name) {
            let (plus, minus) = (t.needed("plus"), t.needed("minus"));
            let (threshold, hysteresis) = (t.expression("threshold"), t.expression("hysteresis"));
            self.table.close(t);
            *v = Some(Control {
                plus,
                minus,
                threshold,
                hysteresis,
            });
        }
    }
    fn opens_above(&mut self, name: &'static str, v: &mut Option<OpensAbove>) {
        let Some(mut t) = self.table.table(name) else {
            return;
        };
        let mut o = OpensAbove {
            pins: t
                .strings("pins")
                .unwrap_or_default()
                .into_iter()
                .map(Ref::Name)
                .collect(),
            set_by: t.reference("set_by"),
            ..OpensAbove::default()
        };
        for key in ["volts", "table"] {
            match t.take(key) {
                None => {}
                Some(Tree::List(rows)) => {
                    for row in rows {
                        let Tree::Table(e) = row else {
                            t.wrong(key, "a list of tables with ohms, min, typ, max");
                            continue;
                        };
                        let mut r = Table::new(t.line, format!("{}, `{key}`", t.what), e);
                        let ohms = r.number("ohms");
                        if ohms.is_none() {
                            r.fail("needs `ohms`");
                        }
                        let volts = r.limits_here();
                        t.close(r);
                        o.table.extend(ohms.map(|ohms| SetPoint { ohms, volts }));
                    }
                }
                Some(l) => o.volts = t.as_limits(key, l),
            }
        }
        o.doc = t.string("doc");
        self.table.close(t);
        *v = Some(o);
    }
    fn expr(&mut self, name: &'static str, v: &mut Expr) {
        match self.table.expression(name) {
            Some(e) => *v = e,
            None if self.only => {}
            None => self.table.fail(format!("needs `{name}`")),
        }
    }
    fn points(&mut self, name: &'static str, v: &mut Vec<Point>) {
        self.list(name, "a list of [x, y] in whole nanometres", v, |t| {
            point(&t)
        });
    }
    fn contacts(&mut self, name: &'static str, v: &mut Vec<Contact>) {
        v.append(&mut self.table.rows(name, Table::contact));
    }
    fn marks(&mut self, name: &'static str, v: &mut Vec<Mark>) {
        v.append(&mut self.table.rows(name, Table::mark));
    }
    fn writing(&mut self, name: &'static str, v: &mut Option<Writing>) {
        if let Some(w) = self.table.opt_writing(name) {
            *v = Some(w);
        }
    }
    fn pen(&mut self, name: &'static str, v: &mut Option<Pen>) {
        if let Some(mut t) = self.table.table(name) {
            *v = Some(t.pen());
            self.table.close(t);
        }
    }
    fn opt_sheet(&mut self, name: &'static str, v: &mut Option<SheetRef>) {
        if let Some(t) = self.table.string(name) {
            *v = Some(SheetRef::Name(t));
        }
    }
}
