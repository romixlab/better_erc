//! Writes a library as text.

use super::toml::{self, Section, Tree};
use crate::circuit::{Circuit, Deriver, Library, Object};
use crate::drawing::*;
use crate::expr::Expr;
use crate::id::{ObjectId, Ref, ScopeId};
use crate::kinds::*;
use crate::value::*;
use std::collections::{BTreeSet, HashMap, HashSet};

/// The text form of a library: the same library always gives the same text.
///
/// An object with [`Object::unread`] is written with what is known of it and an `unread` line that shows the whole; such
/// a text cannot be read back, because the text cannot carry the record.
pub fn write(library: &Library) -> String {
    let mut out = Vec::new();
    for c in &library.circuits {
        let mut c = c.clone();
        c.arrange();
        circuit(&c, &mut out);
    }
    toml::write(&out)
}

type Entries = Vec<(String, Tree)>;

fn text(t: impl Into<String>) -> Tree {
    Tree::Text(t.into())
}

/// How references are written: by name where the name finds the object, else by id.
struct Names<'a> {
    nodes: HashMap<ObjectId, (&'a str, Option<ObjectId>)>,
    /// Devices and symbols.
    devices: HashMap<ObjectId, &'a str>,
    sheets: HashMap<ScopeId, &'a str>,
    /// Names of each repeat's own nodes: they hide the circuit's.
    hidden: HashSet<(ObjectId, &'a str)>,
    /// Names that more than one object of the class has.
    twice: HashSet<(Class, &'a str)>,
}

impl<'a> Names<'a> {
    fn of(c: &'a Circuit) -> Names<'a> {
        let mut n = Names {
            nodes: HashMap::new(),
            devices: HashMap::new(),
            sheets: c.sheets.iter().map(|s| (s.id, s.name.as_str())).collect(),
            hidden: HashSet::new(),
            twice: HashSet::new(),
        };
        let mut seen = HashSet::new();
        for o in &c.objects {
            if matches!(o.body, Body::Node(_)) {
                n.nodes.insert(o.id, (&o.name, o.within));
                n.hidden.extend(o.within.map(|w| (w, o.name.as_str())));
            } else if let Some(class) = named_class(o) {
                n.devices.insert(o.id, &o.name);
                if !seen.insert((class, o.name.as_str())) {
                    n.twice.insert((class, &o.name));
                }
            }
        }
        n
    }

    fn name(&self, r: &Ref, within: Option<ObjectId>) -> String {
        let id = match r {
            Ref::Name(n) => return n.clone(),
            Ref::Id(id) => *id,
        };
        let plain = |n: &str| !n.is_empty() && !n.starts_with('#');
        if let Some((name, of)) = self.nodes.get(&id) {
            let shadowed =
                of.is_none() && within.is_some_and(|w| self.hidden.contains(&(w, *name)));
            if plain(name) && !shadowed && (of.is_none() || *of == within) {
                return (*name).to_owned();
            }
        }
        self.of_class(id, Class::Device)
    }

    /// The name of a device or a symbol.
    fn of_class(&self, id: ObjectId, class: Class) -> String {
        let name = self.devices.get(&id);
        let clear =
            |n: &&&str| !n.is_empty() && !n.starts_with('#') && !self.twice.contains(&(class, **n));
        name.filter(clear)
            .map_or_else(|| format!("#{id}"), |n| (*n).to_owned())
    }

    fn sheet(&self, id: ScopeId) -> String {
        let name = self.sheets.get(&id);
        name.map_or_else(|| format!("#{id}"), |n| (*n).to_owned())
    }

    /// The body with names in place of ids.
    fn named(&self, o: &Object) -> Body {
        let mut body = o.body.clone();
        body.refs(&mut |_, r| *r = Ref::Name(self.name(r, o.within)));
        body.sheets(&mut |s| {
            if let SheetRef::Id(id) = s {
                *s = SheetRef::Name(self.sheet(*id));
            }
        });
        body
    }
}

/// The class of an object that others refer to by its name, nodes left out.
pub(super) fn named_class(o: &Object) -> Option<Class> {
    let classes = [Class::Device, Class::Symbol].into_iter();
    classes
        .filter(|_| !o.name.is_empty())
        .find(|c| o.body.class() == *c as u16)
}

/// The names of nodes in the order a reader of the text meets them.
pub(super) fn mentions(
    undervoltage: &[String],
    bodies: &mut dyn Iterator<Item = (Body, Vec<String>)>,
) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<String> = Vec::new();
    let mut meet = |name: &str, out: &mut Vec<String>| {
        if seen.insert(name.to_owned()) {
            out.push(name.to_owned());
        }
    };
    undervoltage.iter().for_each(|n| meet(n, &mut out));
    for (mut body, own) in bodies {
        body.refs(&mut |target, r| {
            if let (Ref::Name(n), true) = (&*r, target != Target::Device)
                && !own.contains(n)
            {
                meet(n, &mut out);
            }
        });
    }
    out
}

/// A pin that says nothing but its name: it joins the node of that name.
fn bare(o: &Object, pin: &Pin, names: &Names, derived: bool) -> bool {
    derived
        && names.name(&pin.node, None) == o.name
        && pin.number.is_empty()
        && pin.direction.is_none()
        && common_entries(o, None, names).is_empty()
}

fn circuit(c: &Circuit, out: &mut Vec<Section>) {
    let names = Names::of(c);
    let mut deriver = Deriver::default();
    let derived: HashMap<ObjectId, bool> = c
        .objects
        .iter()
        .map(|o| (o.id, deriver.id(&c.name, o) == o.id))
        .collect();
    let is_derived = |o: &Object| derived.get(&o.id).copied().unwrap_or(false);

    out.push(Section {
        path: vec!["part".into()],
        repeated: true,
        remark: c.remark.clone(),
        entries: vec![("name".into(), text(&c.name))],
        ..Section::default()
    });
    let mut head = Entries::new();
    if c.id != ScopeId::derived(&["circuit", &c.name]) {
        head.push(("id".into(), text(c.id.to_string())));
    }
    for (name, v) in [("title", &c.title), ("doc", &c.doc)] {
        if !v.is_empty() {
            head.push((name.into(), text(v)));
        }
    }
    let path = |word: &str| vec!["part".to_owned(), "circuit".to_owned(), word.to_owned()];
    let mut below = Vec::new();
    let mut push = |word: &str, entries: Entries, o: Option<&Object>| {
        below.push(Section {
            path: path(word),
            repeated: true,
            remark: o.map(|o| o.remark.clone()).unwrap_or_default(),
            aside: o.map(|o| o.aside.clone()).unwrap_or_default(),
            entries,
            ..Section::default()
        });
    };
    for s in &c.sheets {
        let mut e = vec![("name".into(), text(&s.name))];
        if s.id != ScopeId::derived(&["sheet", &c.name, &s.name]) {
            e.push(("id".into(), text(s.id.to_string())));
        }
        if let Some(p) = s.paper {
            e.push(("paper".into(), point(&p)));
        }
        if !s.title_block.is_empty() {
            let block = s.title_block.iter();
            let block = block.map(|(n, v)| (n.clone(), text(v))).collect();
            e.push(("title_block".into(), Tree::Table(block)));
        }
        push("sheet", e, None);
    }

    pins_and_nodes(c, &names, &is_derived, &mut head, &mut push);
    let head_section = Section {
        path: vec!["part".into(), "circuit".into()],
        aside: c.aside.clone(),
        entries: head,
        ..Section::default()
    };
    if !head_section.entries.is_empty()
        || !head_section.aside.is_empty()
        || (below.is_empty() && c.objects.is_empty())
    {
        out.push(head_section);
    }
    out.append(&mut below);

    for o in &c.objects {
        if matches!(o.body, Body::Pin(_) | Body::Node(_)) {
            continue;
        }
        let (word, mut entries) = object(o, &names);
        if matches!(o.body, Body::Repeat(_)) {
            let own = c.objects.iter().filter(|n| n.within == Some(o.id));
            let stands: Entries = own
                .filter_map(|n| match &n.body {
                    Body::Node(b) => {
                        let list = b
                            .stands_for
                            .iter()
                            .map(|r| text(names.name(r, None)))
                            .collect();
                        Some((n.name.clone(), Tree::List(list)))
                    }
                    _ => None,
                })
                .collect();
            entries.push(("names".into(), Tree::Table(stands)));
        }
        entries.append(&mut common_entries(
            o,
            (!is_derived(o)).then_some(o.id),
            &names,
        ));
        let mut path = path(&word);
        if o.within.is_some() {
            path.insert(2, "repeat".into());
        }
        out.push(Section {
            path,
            repeated: true,
            remark: o.remark.clone(),
            aside: o.aside.clone(),
            entries,
            ..Section::default()
        });
    }
}

/// Writes the pins and nodes: not at all where the objects name them in the same order, else as lists, and those that
/// say more as tables.
fn pins_and_nodes(
    c: &Circuit,
    names: &Names,
    is_derived: &dyn Fn(&Object) -> bool,
    head: &mut Entries,
    push: &mut dyn FnMut(&str, Entries, Option<&Object>),
) {
    let joined: HashSet<ObjectId> = c.pins().filter_map(|(_, p)| p.node.id()).collect();
    let inner: Vec<&Object> = c
        .objects
        .iter()
        .filter(|o| {
            matches!(o.body, Body::Node(_)) && o.within.is_none() && !joined.contains(&o.id)
        })
        .collect();
    let node_says_more = |o: &Object| !is_derived(o) || !common_entries(o, None, names).is_empty();
    let limits: Vec<(&Object, &Limits)> = c
        .pins()
        .filter_map(|(o, p)| p.undervoltage.as_ref().map(|q| (o, &q.limits)))
        .collect();

    let all_bare = c.pins().all(|(o, p)| bare(o, p, names, is_derived(o)));
    let supplies: Vec<String> = limits.iter().map(|(o, _)| o.name.clone()).collect();
    let mut bodies = c
        .objects
        .iter()
        .filter(|o| !matches!(o.body, Body::Pin(_)))
        .filter_map(|o| {
            if o.within.is_some() && matches!(o.body, Body::Node(_)) {
                return Some((names.named(o), Vec::new()));
            }
            if matches!(o.body, Body::Node(_)) {
                return None;
            }
            let own = names
                .hidden
                .iter()
                .filter(|(w, _)| Some(*w) == o.within)
                .map(|(_, n)| (*n).to_owned())
                .collect();
            Some((names.named(o), own))
        });
    let met = mentions(&supplies, &mut bodies);
    let implied = all_bare
        && inner.is_empty()
        && met
            .iter()
            .map(String::as_str)
            .eq(c.pins().map(|(o, _)| o.name.as_str()));
    if !implied {
        let list =
            |l: &mut dyn Iterator<Item = &Object>| Tree::List(l.map(|o| text(&o.name)).collect());
        head.push(("pins".into(), list(&mut c.pins().map(|(o, _)| o))));
        if !inner.is_empty() {
            head.push(("nodes".into(), list(&mut inner.iter().copied())));
        }
    }
    if !limits.is_empty() {
        head.push(("undervoltage".into(), undervoltage(&limits)));
    }
    for (o, p) in c.pins().filter(|(o, p)| !bare(o, p, names, is_derived(o))) {
        let mut e = vec![("name".into(), text(&o.name))];
        let shown = Pin {
            undervoltage: None,
            ..p.clone()
        };
        let shown = Object {
            body: shown.into(),
            ..o.clone()
        };
        e.append(&mut fields(names.named(&shown)));
        e.append(&mut common_entries(
            o,
            (!is_derived(o)).then_some(o.id),
            names,
        ));
        push("pin", e, Some(o));
    }
    for o in c
        .objects
        .iter()
        .filter(|o| matches!(o.body, Body::Node(_)) && o.within.is_none() && node_says_more(o))
    {
        let mut e = vec![("name".into(), text(&o.name))];
        e.append(&mut common_entries(
            o,
            (!is_derived(o)).then_some(o.id),
            names,
        ));
        push("node", e, Some(o));
    }
}

/// One table of all supplies, with the document said once where it is the same for all.
fn undervoltage(of: &[(&Object, &Limits)]) -> Tree {
    let doc = of
        .first()
        .and_then(|(_, l)| l.doc.clone())
        .filter(|d| of.iter().all(|(_, l)| l.doc.as_ref() == Some(d)));
    let mut table: Entries = of
        .iter()
        .map(|(o, l)| {
            let mut l = (*l).clone();
            if doc.is_some() {
                l.doc = None;
            }
            (o.name.clone(), limits(&l, false))
        })
        .collect();
    table.extend(doc.map(|d| ("doc".to_owned(), text(d))));
    Tree::Table(table)
}

/// What any object can say, behind the fields of its kind.
fn common_entries(o: &Object, id: Option<ObjectId>, names: &Names) -> Entries {
    let mut e = Entries::new();
    if o.from_figure {
        e.push(("from_figure".into(), Tree::Flag(true)));
    }
    if !o.doc.is_empty() {
        e.push(("doc".into(), text(&o.doc)));
    }
    if let Some(s) = o.sheet {
        e.push(("sheet".into(), text(names.sheet(s))));
    }
    if let Some(p) = o.place {
        let mut at = vec![(
            "nm".to_owned(),
            Tree::List(vec![Tree::Integer(p.x), Tree::Integer(p.y)]),
        )];
        if p.quarter_turns > 0 {
            at.push((
                "quarter_turns".into(),
                Tree::Integer(p.quarter_turns.into()),
            ));
        }
        if p.mirrored {
            at.push(("mirrored".into(), Tree::Flag(true)));
        }
        e.push(("place".into(), Tree::Table(at)));
    }
    if let Some(s) = o.symbol {
        e.push(("symbol".into(), text(names.of_class(s, Class::Symbol))));
    }
    if let Some(id) = id {
        e.push(("id".into(), text(id.to_string())));
    }
    if let Some(u) = &o.unread {
        e.push(("unread".into(), text(&u.shown)));
    }
    e
}

/// The kind's name in the text and the fields, in the short form where it says the same.
fn object(o: &Object, names: &Names) -> (String, Entries) {
    let mut word = o.body.word().to_owned();
    let mut e = Entries::new();
    if !o.name.is_empty() {
        e.push(("name".into(), text(&o.name)));
    }
    let mut f = fields(names.named(o));
    let ends = |f: &mut Entries| {
        for (long, short) in [("anode", "from"), ("cathode", "to")] {
            f.iter_mut()
                .filter(|(k, _)| k == long)
                .for_each(|(k, _)| *k = short.into());
        }
    };
    match &o.body {
        Body::Resistor(_)
        | Body::Capacitor(_)
        | Body::Inductor(_)
        | Body::Switch(_)
        | Body::Rest(_) => {
            let two = f.drain(..2).map(|(_, v)| v).collect();
            f.insert(0, ("between".into(), Tree::List(two)));
        }
        Body::Diode(_) => ends(&mut f),
        Body::Zener(z) if z.volts.is_some() && f.len() == 3 => {
            word = "clamp".into();
            ends(&mut f);
        }
        _ => {}
    }
    e.append(&mut f);
    (word, e)
}

/// The fields of an object on one line.
pub(crate) fn line(body: Body) -> String {
    let of = fields(body)
        .into_iter()
        .map(|(k, v)| format!("{k} = {}", v.inline()));
    of.collect::<Vec<_>>().join(", ")
}

fn fields(mut body: Body) -> Entries {
    let mut w = Writer(Entries::new());
    body.walk(&mut w);
    w.0
}

fn name(r: &Ref) -> Tree {
    match r {
        Ref::Name(n) => text(n),
        Ref::Id(id) => text(format!("#{id}")),
    }
}

fn names(l: &[Ref]) -> Tree {
    Tree::List(l.iter().map(name).collect())
}

fn expr(e: &Expr) -> Tree {
    match e {
        Expr::Number(n) => Tree::Number(*n),
        e => text(e.to_string()),
    }
}

fn exprs<'a>(of: impl IntoIterator<Item = (&'a str, &'a mut Option<Expr>)>) -> Entries {
    of.into_iter()
        .filter_map(|(n, v)| v.as_ref().map(|v| (n.to_owned(), expr(v))))
        .collect()
}

fn values(v: &[(String, Expr)]) -> Tree {
    Tree::Table(v.iter().map(|(n, e)| (n.clone(), expr(e))).collect())
}

fn limits(l: &Limits, short: bool) -> Tree {
    if let Some(typ) = l.plain().filter(|_| short) {
        return Tree::Number(typ);
    }
    let mut t = Entries::new();
    for (n, v) in [("min", l.min), ("typ", l.typ), ("max", l.max)] {
        t.extend(v.map(|v| (n.to_owned(), Tree::Number(v))));
    }
    t.extend(
        l.expr
            .as_ref()
            .map(|e| ("expr".to_owned(), text(e.to_string()))),
    );
    t.extend(l.doc.as_ref().map(|d| ("doc".to_owned(), text(d))));
    if l.from_figure {
        t.push(("from_figure".into(), Tree::Flag(true)));
    }
    Tree::Table(t)
}

struct Writer(Entries);

impl Writer {
    fn put(&mut self, name: &'static str, v: Tree) {
        self.0.push((name.to_owned(), v));
    }
}

impl Fields for Writer {
    fn node(&mut self, n: &'static str, v: &mut Ref) {
        self.put(n, name(v));
    }
    fn opt_node(&mut self, n: &'static str, v: &mut Option<Ref>) {
        if let Some(v) = v {
            self.put(n, name(v));
        }
    }
    fn opt_device(&mut self, n: &'static str, v: &mut Option<Ref>) {
        self.opt_node(n, v);
    }
    fn nodes(&mut self, n: &'static str, v: &mut Vec<Ref>) {
        if !v.is_empty() {
            self.put(n, names(v));
        }
    }
    fn devices(&mut self, n: &'static str, v: &mut Vec<Ref>) {
        self.nodes(n, v);
    }
    fn limits(&mut self, n: &'static str, v: &mut Option<Limits>) {
        if let Some(v) = v {
            self.put(n, limits(v, true));
        }
    }
    fn condition(&mut self, n: &'static str, v: &mut Option<Condition>) {
        if let Some(v) = v {
            let lists = v.lists().into_iter().filter(|(_, l)| !l.is_empty());
            let table = lists.map(|(n, l)| (n.to_owned(), names(l))).collect();
            self.put(n, Tree::Table(table));
        }
    }
    fn choice(&mut self, n: &'static str, words: &[&'static str], v: &mut Option<usize>) {
        if let Some(w) = v.and_then(|i| words.get(i)) {
            self.put(n, text(*w));
        }
    }
    fn flag(&mut self, n: &'static str, v: &mut bool) {
        if *v {
            self.put(n, Tree::Flag(true));
        }
    }
    fn text(&mut self, n: &'static str, v: &mut String) {
        if !v.is_empty() {
            self.put(n, text(v.clone()));
        }
    }
    fn joins(&mut self, n: &'static str, v: &mut Vec<(String, Ref)>) {
        if !v.is_empty() {
            self.put(
                n,
                Tree::Table(v.iter().map(|(p, r)| (p.clone(), name(r))).collect()),
            );
        }
    }
    fn values(&mut self, n: &'static str, v: &mut Vec<(String, Expr)>) {
        if !v.is_empty() {
            self.put(n, values(v));
        }
    }
    fn model(&mut self, n: &'static str, v: &mut Option<Model>) {
        if let Some(v) = v {
            let mut t = vec![("name".to_owned(), text(&v.name))];
            if !v.values.is_empty() {
                t.push(("values".into(), values(&v.values)));
            }
            self.put(n, Tree::Table(t));
        }
    }
    fn wave(&mut self, n: &'static str, v: &mut Wave) {
        let mut t = exprs([("dc", &mut v.dc), ("ac", &mut v.ac)]);
        t.extend(v.shape.as_mut().map(|s| match s {
            Shape::Pulse(p) => ("pulse".to_owned(), Tree::Table(exprs(p.values()))),
            Shape::Sine(s) => ("sine".to_owned(), Tree::Table(exprs(s.values()))),
            Shape::Corners(c) => {
                let corners = c
                    .iter()
                    .map(|(t, v)| Tree::List(vec![expr(t), expr(v)]))
                    .collect();
                ("corners".to_owned(), Tree::List(corners))
            }
        }));
        if !t.is_empty() {
            self.put(n, Tree::Table(t));
        }
    }
    fn off(&mut self, n: &'static str, v: &mut Option<Off>) {
        match v {
            None => {}
            Some(Off::Blocks) => self.put(n, text("blocks")),
            Some(Off::DiodeFrom { from, from_figure }) => {
                let mut t = vec![("diode_from".to_owned(), name(from))];
                if *from_figure {
                    t.push(("from_figure".into(), Tree::Flag(true)));
                }
                self.put(n, Tree::Table(t));
            }
        }
    }
    fn control(&mut self, n: &'static str, v: &mut Option<Control>) {
        if let Some(v) = v {
            let mut t = vec![
                ("plus".to_owned(), name(&v.plus)),
                ("minus".to_owned(), name(&v.minus)),
            ];
            t.append(&mut exprs([
                ("threshold", &mut v.threshold),
                ("hysteresis", &mut v.hysteresis),
            ]));
            self.put(n, Tree::Table(t));
        }
    }
    fn opens_above(&mut self, n: &'static str, v: &mut Option<OpensAbove>) {
        let Some(v) = v else { return };
        let mut t = vec![("pins".to_owned(), names(&v.pins))];
        t.extend(v.set_by.as_ref().map(|r| ("set_by".to_owned(), name(r))));
        t.extend(
            v.volts
                .as_ref()
                .map(|l| ("volts".to_owned(), limits(l, true))),
        );
        if !v.table.is_empty() {
            let rows = v.table.iter().map(|p| {
                let mut row = vec![("ohms".to_owned(), Tree::Number(p.ohms))];
                if let Tree::Table(mut l) = limits(&p.volts, false) {
                    row.append(&mut l);
                }
                Tree::Table(row)
            });
            let rows = Tree::List(rows.collect());
            t.push((
                if v.volts.is_some() { "table" } else { "volts" }.to_owned(),
                rows,
            ));
        }
        t.extend(v.doc.as_ref().map(|d| ("doc".to_owned(), text(d))));
        self.put(n, Tree::Table(t));
    }
    fn expr(&mut self, n: &'static str, v: &mut Expr) {
        self.put(n, expr(v));
    }
    fn points(&mut self, n: &'static str, v: &mut Vec<Point>) {
        if !v.is_empty() {
            self.put(n, points(v));
        }
    }
    fn contacts(&mut self, n: &'static str, v: &mut Vec<Contact>) {
        if !v.is_empty() {
            self.put(n, Tree::List(v.iter().map(contact).collect()));
        }
    }
    fn marks(&mut self, n: &'static str, v: &mut Vec<Mark>) {
        if !v.is_empty() {
            self.put(n, Tree::List(v.iter().map(mark).collect()));
        }
    }
    fn writing(&mut self, n: &'static str, v: &mut Option<Writing>) {
        if let Some(v) = v {
            self.put(n, Tree::Table(writing(v)));
        }
    }
    fn pen(&mut self, n: &'static str, v: &mut Option<Pen>) {
        if let Some(v) = v {
            self.put(n, Tree::Table(pen(v)));
        }
    }
    fn opt_sheet(&mut self, n: &'static str, v: &mut Option<SheetRef>) {
        if let Some(v) = v {
            self.put(
                n,
                match v {
                    SheetRef::Id(id) => text(format!("#{id}")),
                    SheetRef::Name(name) => text(name.clone()),
                },
            );
        }
    }
}

fn point(p: &Point) -> Tree {
    Tree::List(p.iter().map(|n| Tree::Integer(*n)).collect())
}

fn points(of: &[Point]) -> Tree {
    Tree::List(of.iter().map(point).collect())
}

/// A choice, where it is not the one that needs no saying.
fn chosen<T: Word + Default>(name: &str, v: T) -> Option<(String, Tree)> {
    let word = T::ALL.iter().find(|(_, x)| *x == v)?.0;
    (v != T::default()).then(|| (name.to_owned(), text(word)))
}

fn flagged(name: &str, v: bool) -> Option<(String, Tree)> {
    v.then(|| (name.to_owned(), Tree::Flag(true)))
}

fn colour(v: Option<Colour>) -> Option<(String, Tree)> {
    v.map(|c| ("colour".to_owned(), text(c.to_string())))
}

fn writing(w: &Writing) -> Entries {
    let mut t = Entries::new();
    t.push(("text".into(), text(&w.text)));
    t.push(("at".into(), point(&w.at)));
    t.push(("size".into(), point(&w.size)));
    t.extend(flagged("upwards", w.upwards));
    t.extend(flagged("bold", w.bold));
    t.extend(flagged("italic", w.italic));
    t.extend(chosen("along", w.along));
    t.extend(chosen("across", w.across));
    t.extend(colour(w.colour));
    t
}

fn pen(p: &Pen) -> Entries {
    let mut t = Entries::new();
    if p.width != 0 {
        t.push(("width".into(), Tree::Integer(p.width)));
    }
    t.extend(chosen("dash", p.dash));
    t.extend(colour(p.colour));
    t
}

fn contact(c: &Contact) -> Tree {
    let mut t = vec![
        ("terminal".to_owned(), text(&c.terminal)),
        ("at".to_owned(), point(&c.at)),
        ("root".to_owned(), point(&c.root)),
    ];
    t.extend(flagged("hidden", c.hidden));
    for (n, w) in [("name", &c.name), ("number", &c.number)] {
        t.extend(w.as_ref().map(|w| (n.to_owned(), Tree::Table(writing(w)))));
    }
    Tree::Table(t)
}

fn mark(m: &Mark) -> Tree {
    let mut t = match &m.figure {
        Figure::Rect(p) => vec![("rect".to_owned(), points(p))],
        Figure::Circle { centre, radius } => vec![
            ("circle".to_owned(), point(centre)),
            ("radius".to_owned(), Tree::Integer(*radius)),
        ],
        Figure::Arc(p) => vec![("arc".to_owned(), points(p))],
        Figure::Path(p) => vec![("path".to_owned(), points(p))],
        Figure::Curve(p) => vec![("curve".to_owned(), points(p))],
        Figure::Text(w) => vec![("writing".to_owned(), Tree::Table(writing(w)))],
    };
    match &m.pen {
        Some(p) if *p != Pen::default() => t.push(("pen".into(), Tree::Table(pen(p)))),
        Some(_) => {}
        None => t.push(("pen".into(), text("none"))),
    }
    let fill = match m.fill {
        Fill::Empty => None,
        Fill::Line => Some("line".to_owned()),
        Fill::Ground => Some("ground".to_owned()),
        Fill::Colour(c) => Some(c.to_string()),
    };
    t.extend(fill.map(|f| ("fill".to_owned(), text(f))));
    Tree::Table(t)
}
