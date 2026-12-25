//! Libraries, circuits and their objects.

use crate::drawing::*;
use crate::expr::Expr;
use crate::id::{ObjectId, Ref, ScopeId};
use crate::kinds::{Body, Class, Fields, Node, Pin, Target};
use crate::limits::{EXPR_DEPTH_MAX, LIST_MAX, NAME_MAX, OBJECTS_MAX, TEXT_FIELD_MAX};
use crate::value::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

/// The distance of two neighbours in order, so that an editor can put an object between them.
pub const ORDER_STEP: i64 = 1024;

/// What one file holds. One chip is a library with one circuit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub circuits: Vec<Circuit>,
}

/// A circuit: the inside of a part, a board or a building block.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Circuit {
    pub id: ScopeId,
    /// Unique in the library.
    pub name: String,
    pub title: String,
    /// The document it was read from.
    pub doc: String,
    /// Comment lines above the circuit, and the one behind its heading.
    pub remark: String,
    pub aside: String,
    /// Empty for a circuit without a drawing.
    pub sheets: Vec<Sheet>,
    /// In order: that of the pins and of the text form.
    pub objects: Vec<Object>,
}

/// A page of a circuit's drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub id: ScopeId,
    /// Unique in the circuit.
    pub name: String,
    /// Width and height of the paper.
    pub paper: Option<Point>,
    /// What its title block says, by name: `title`, `date`, `rev`.
    pub title_block: Vec<(String, String)>,
}

impl Sheet {
    /// A sheet without a paper size and a title block.
    pub fn new(id: ScopeId, name: impl Into<String>) -> Sheet {
        Sheet {
            id,
            name: name.into(),
            ..Sheet::default()
        }
    }
}

/// What a newer program wrote that this version cannot read.
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    /// The whole object with the names its writer gave, to look at.
    pub shown: String,
    /// The record as it is in the file. It is written back as it is, so the object cannot be changed.
    pub record: Vec<u8>,
}

/// One thing of a circuit.
#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub id: ObjectId,
    /// The sheet it is drawn on.
    pub sheet: Option<ScopeId>,
    /// The repeat it belongs to.
    pub within: Option<ObjectId>,
    /// Empty for an object without a name.
    pub name: String,
    /// The document and page that states it.
    pub doc: String,
    /// Read from a block diagram only.
    pub from_figure: bool,
    /// Comment lines above the object, and the one behind its heading.
    pub remark: String,
    pub aside: String,
    pub place: Option<Place>,
    /// The symbol it is drawn with, at its place. Without one it has the usual symbol of its kind.
    pub symbol: Option<ObjectId>,
    pub body: Body,
    pub unread: Option<Unread>,
}

impl Object {
    /// An object without a name, a drawing or an id; [`Circuit::add`] gives the id.
    pub fn new(body: impl Into<Body>) -> Object {
        Object {
            id: ObjectId(0),
            sheet: None,
            within: None,
            name: String::new(),
            doc: String::new(),
            from_figure: false,
            remark: String::new(),
            aside: String::new(),
            place: None,
            symbol: None,
            body: body.into(),
            unread: None,
        }
    }

    pub fn named(mut self, name: impl Into<String>) -> Object {
        self.name = name.into();
        self
    }
}

/// Why a library cannot be written or used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelError {
    /// Two things have the same id: circuits, sheets or objects.
    SameId {
        id: String,
        first: String,
        second: String,
    },
    /// Two circuits, or two nodes of a circuit, have the same name.
    SameName { what: &'static str, name: String },
    /// A pin or a node without a name.
    NoName { of: String },
    /// A reference that finds nothing.
    Dangling { of: String, to: String },
    /// Something is longer or deeper than [`crate::limits`] allow, or not a finite number.
    Limit { of: String, what: String },
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::SameId { id, first, second } => {
                write!(f, "{first} and {second} have the same id {id}")
            }
            ModelError::SameName { what, name } => write!(f, "two {what}s are named {name:?}"),
            ModelError::NoName { of } => write!(f, "{of} needs a name"),
            ModelError::Dangling { of, to } => {
                write!(f, "{of} refers to {to}, which is not in the circuit")
            }
            ModelError::Limit { of, what } => write!(f, "{of}: {what}"),
        }
    }
}

impl std::error::Error for ModelError {}

/// The parts an id is derived from that tell objects of one kind apart: the name, else what the terminals join.
fn identity(object: &Object) -> Vec<String> {
    let mut parts = vec![
        object.body.word().to_owned(),
        object.within.map(|w| w.to_string()).unwrap_or_default(),
        object.name.clone(),
    ];
    if object.name.is_empty() {
        object.body.clone().refs(&mut |target, r| {
            if matches!(target, Target::Terminal(_)) {
                parts.push(match r {
                    Ref::Id(id) => id.to_string(),
                    Ref::Name(n) => n.clone(),
                });
            }
        });
        if object.body.is_later_drawing() {
            parts.extend(object.sheet.map(|s| s.to_string()));
            let place = object.place.map(|p| format!("{} {}", p.x, p.y));
            parts.extend(place);
            object.body.clone().walk(&mut Traits(&mut parts));
        }
    }
    parts
}

/// Collects what tells one drawn thing from another.
struct Traits<'a>(&'a mut Vec<String>);

impl Fields for Traits<'_> {
    fn text(&mut self, _: &'static str, v: &mut String) {
        self.0.push(v.clone());
    }
    fn marks(&mut self, _: &'static str, v: &mut Vec<Mark>) {
        v.iter().for_each(|m| m.figure.traits(self.0));
    }
    fn writing(&mut self, _: &'static str, v: &mut Option<Writing>) {
        if let Some(w) = v {
            Figure::Text(w.clone()).traits(self.0);
        }
    }
}

/// Gives objects the ids that follow from what they are.
#[derive(Default)]
pub(crate) struct Deriver {
    seen: HashMap<Vec<String>, u32>,
}

impl Deriver {
    pub(crate) fn id(&mut self, circuit: &str, object: &Object) -> ObjectId {
        let identity = identity(object);
        let count = self.seen.entry(identity.clone()).or_default();
        let nth = count.to_string();
        *count += 1;
        let parts: Vec<&str> = [circuit]
            .into_iter()
            .chain(identity.iter().map(String::as_str))
            .chain([nth.as_str()])
            .collect();
        ObjectId::derived(&parts)
    }
}

impl Circuit {
    /// An empty circuit whose id follows from its name.
    pub fn new(name: impl Into<String>) -> Circuit {
        let name = name.into();
        Circuit {
            id: ScopeId::derived(&["circuit", &name]),
            name,
            ..Circuit::default()
        }
    }

    /// The object of an id.
    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.objects.iter().find(|o| o.id == id)
    }

    /// The pins in order.
    pub fn pins(&self) -> impl Iterator<Item = (&Object, &Pin)> {
        self.objects.iter().filter_map(|o| match &o.body {
            Body::Pin(p) => Some((o, p)),
            _ => None,
        })
    }

    /// The objects this version could not read whole.
    pub fn unread(&self) -> impl Iterator<Item = &Object> {
        self.objects.iter().filter(|o| o.unread.is_some())
    }

    /// Makes one circuit of what one channel of a repeat stands for: every object of a repeat once for each channel.
    ///
    /// # Errors
    ///
    /// A repeat whose nodes stand for different numbers of channels, and more than [`OBJECTS_MAX`] objects.
    pub fn unrolled(&self) -> Result<Circuit, ModelError> {
        let repeats: BTreeSet<ObjectId> = self
            .objects
            .iter()
            .filter(|o| matches!(o.body, Body::Repeat(_)))
            .map(|o| o.id)
            .collect();
        // What each node of a repeat stands for, channel by channel
        let mut stands: BTreeMap<ObjectId, BTreeMap<ObjectId, Vec<Ref>>> = BTreeMap::new();
        for o in &self.objects {
            if let (Some(w), Body::Node(n)) = (o.within, &o.body) {
                stands
                    .entry(w)
                    .or_default()
                    .insert(o.id, n.stands_for.clone());
            }
        }
        let mut out = Circuit {
            objects: Vec::new(),
            ..self.clone()
        };
        for o in &self.objects {
            let Some(w) = o.within.filter(|w| repeats.contains(w)) else {
                if !matches!(o.body, Body::Repeat(_)) {
                    out.objects.push(o.clone());
                }
                continue;
            };
            if matches!(o.body, Body::Node(_)) {
                continue;
            }
            let empty = BTreeMap::new();
            let nodes = stands.get(&w).unwrap_or(&empty);
            let channels = nodes.values().map(Vec::len).max().unwrap_or(0);
            if let Some(short) = nodes.iter().find(|(_, v)| v.len() != channels) {
                return Err(ModelError::Limit {
                    of: self.describe(*short.0),
                    what: format!(
                        "stands for {} nodes where another of its repeat has {channels}",
                        short.1.len()
                    ),
                });
            }
            for channel in 0..channels {
                let mut copy = o.clone();
                copy.within = None;
                copy.body.refs(&mut |_, r| {
                    if let Some(to) = r
                        .id()
                        .and_then(|id| nodes.get(&id))
                        .and_then(|v| v.get(channel))
                    {
                        *r = to.clone();
                    }
                });
                if channel > 0 {
                    copy.id = ObjectId::derived(&[&o.id.to_string(), &channel.to_string()]);
                }
                if !copy.name.is_empty() {
                    copy.name = format!("{}[{}]", copy.name, channel + 1);
                }
                out.objects.push(copy);
                if out.objects.len() > OBJECTS_MAX {
                    return Err(too_many());
                }
            }
        }
        Ok(out)
    }

    /// What an error calls the object.
    pub fn describe(&self, id: ObjectId) -> String {
        match self.object(id) {
            Some(o) => self.label(o),
            None => format!("object {id} of {}", self.name),
        }
    }

    fn label(&self, o: &Object) -> String {
        if o.name.is_empty() {
            format!("a {} ({}) of {}", o.body.word(), o.id, self.name)
        } else {
            format!("{} {} of {}", o.body.word(), o.name, self.name)
        }
    }

    /// Puts the objects in the order every reader gives them: the pins, the nodes in the order of the pins that join
    /// them, then the others in their own order, those of a repeat right after it.
    pub fn arrange(&mut self) {
        let mut of_node: HashMap<ObjectId, usize> = HashMap::new();
        let mut of_repeat: HashMap<ObjectId, usize> = HashMap::new();
        for (i, o) in self.objects.iter().enumerate() {
            match &o.body {
                Body::Pin(p) => {
                    if let Some(id) = p.node.id() {
                        of_node.entry(id).or_insert(i);
                    }
                }
                Body::Repeat(_) => {
                    of_repeat.insert(o.id, i);
                }
                _ => {}
            }
        }
        // Class, place of the object it follows, its own rank there; the sort keeps the order of equals
        self.objects.sort_by_cached_key({
            let mut own = 0;
            move |o| {
                own += 1;
                let repeat = o.within.and_then(|w| of_repeat.get(&w));
                match (&o.body, repeat) {
                    (Body::Pin(_), _) => (0, own, 0),
                    (Body::Node(_), None) => {
                        (1, of_node.get(&o.id).copied().unwrap_or(usize::MAX), own)
                    }
                    (Body::Repeat(_), None) => (2, own - 1, 0),
                    (Body::Node(_), Some(at)) => (2, *at, 1),
                    (_, Some(at)) => (2, *at, 1 + own),
                    (_, None) => (2, own - 1, 0),
                }
            }
        });
    }

    fn check(&self, ids: &mut HashMap<ObjectId, String>) -> Result<(), ModelError> {
        let sheets: BTreeSet<ScopeId> = self.sheets.iter().map(|s| s.id).collect();
        let kinds: HashMap<ObjectId, &Body> =
            self.objects.iter().map(|o| (o.id, &o.body)).collect();
        let (mut nodes, mut pins) = (BTreeSet::new(), BTreeSet::new());
        for o in &self.objects {
            let this = || self.label(o);
            if let Some(first) = ids.insert(o.id, this()) {
                return Err(ModelError::SameId {
                    id: o.id.to_string(),
                    first,
                    second: this(),
                });
            }
            if matches!(o.body, Body::Pin(_) | Body::Node(_)) && o.name.is_empty() {
                return Err(ModelError::NoName { of: this() });
            }
            if matches!(o.body, Body::Node(_)) && !nodes.insert((o.within, &o.name)) {
                return Err(ModelError::SameName {
                    what: "node",
                    name: o.name.clone(),
                });
            }
            if matches!(o.body, Body::Pin(_)) && !pins.insert(&o.name) {
                return Err(ModelError::SameName {
                    what: "pin",
                    name: o.name.clone(),
                });
            }
            if o.within.is_some() && matches!(o.body, Body::Pin(_) | Body::Repeat(_)) {
                return Err(ModelError::Limit {
                    of: this(),
                    what: "a pin or a repeat cannot lie in a repeat".into(),
                });
            }
            let dangling = |to: String| ModelError::Dangling { of: this(), to };
            if let Some(s) = o.sheet.filter(|s| !sheets.contains(s)) {
                return Err(dangling(format!("sheet {s}")));
            }
            if let Some(w) = o
                .within
                .filter(|w| !matches!(kinds.get(w), Some(Body::Repeat(_))))
            {
                return Err(dangling(format!("repeat {w}")));
            }
            let mut lost = None;
            let mut body = o.body.clone();
            body.refs(&mut |target, r| {
                let found = match (r.id().and_then(|id| kinds.get(&id)), target) {
                    // What an unknown kind is good for, only a newer program knows
                    (Some(Body::Unknown { .. }), _) => true,
                    (Some(Body::Node(_)), Target::Terminal(_) | Target::Mention(_)) => true,
                    (Some(b), Target::Device) => b.class() == Class::Device as u16,
                    _ => false,
                };
                if !found && lost.is_none() {
                    lost = Some(match r {
                        Ref::Id(id) => format!("object {id}"),
                        Ref::Name(n) => format!("{n:?}"),
                    });
                }
            });
            if let Some(to) = lost {
                return Err(dangling(to));
            }
            let is_symbol =
                |s: &ObjectId| matches!(kinds.get(s), Some(Body::Symbol(_) | Body::Unknown { .. }));
            if let Some(s) = o.symbol.filter(|s| !is_symbol(s)) {
                return Err(dangling(format!("symbol {s}")));
            }
            let mut lost = None;
            body.sheets(&mut |s| {
                if !matches!(s, SheetRef::Id(id) if sheets.contains(id)) {
                    lost = Some(format!("sheet {s}"));
                }
            });
            if let Some(to) = lost {
                return Err(dangling(to));
            }
            if let Some(what) = over_limit(o, &mut body) {
                return Err(ModelError::Limit { of: this(), what });
            }
        }
        Ok(())
    }
}

fn too_many() -> ModelError {
    ModelError::Limit {
        of: "the library".into(),
        what: format!("more than {OBJECTS_MAX} objects"),
    }
}

fn over_limit(o: &Object, body: &mut Body) -> Option<String> {
    if o.name.len() > NAME_MAX.get() as usize {
        return Some(format!("a name longer than {NAME_MAX}"));
    }
    if [&o.doc, &o.remark, &o.aside]
        .iter()
        .any(|t| t.len() > TEXT_FIELD_MAX.get() as usize)
    {
        return Some(format!("a text longer than {TEXT_FIELD_MAX}"));
    }
    if o.place.is_some_and(|p| p.quarter_turns > 3) {
        return Some("more than three quarter turns".into());
    }
    let mut check = Check(None);
    body.walk(&mut check);
    check.0
}

/// Finds the first field that breaks a limit.
struct Check(Option<String>);

impl Check {
    fn need(&mut self, ok: bool, what: impl FnOnce() -> String) {
        if !ok && self.0.is_none() {
            self.0 = Some(what());
        }
    }
    fn list(&mut self, name: &str, len: usize) {
        self.need(len <= LIST_MAX, || {
            format!("{name} has more than {LIST_MAX} entries")
        });
    }
    fn long(&mut self, name: &str, text: &str) {
        self.need(text.len() <= TEXT_FIELD_MAX.get() as usize, || {
            format!("{name} is longer than {TEXT_FIELD_MAX}")
        });
    }
    fn stated(&mut self, name: &str, v: &mut Limits) {
        self.need(v.is_finite(), || format!("{name} is not a finite number"));
        if let Some(e) = &mut v.expr {
            self.tree(name, e);
        }
    }
    fn tree(&mut self, name: &str, e: &mut Expr) {
        self.need(e.depth() <= EXPR_DEPTH_MAX, || {
            format!("{name} is nested deeper than {EXPR_DEPTH_MAX} levels")
        });
        let mut finite = true;
        e.each(&mut |e| finite &= !matches!(e, Expr::Number(n) if !n.is_finite()));
        self.need(finite, || format!("{name} has a number that is not finite"));
    }
}

impl Fields for Check {
    fn nodes(&mut self, name: &'static str, v: &mut Vec<Ref>) {
        self.list(name, v.len());
    }
    fn devices(&mut self, name: &'static str, v: &mut Vec<Ref>) {
        self.list(name, v.len());
    }
    fn limits(&mut self, name: &'static str, v: &mut Option<Limits>) {
        if let Some(v) = v {
            self.stated(name, v);
        }
    }
    fn condition(&mut self, _: &'static str, v: &mut Option<Condition>) {
        if let Some(v) = v {
            v.lists()
                .iter()
                .for_each(|(name, l)| self.list(name, l.len()));
        }
    }
    fn text(&mut self, name: &'static str, v: &mut String) {
        self.long(name, v);
    }
    fn joins(&mut self, name: &'static str, v: &mut Vec<(String, Ref)>) {
        self.list(name, v.len());
        let mut names: Vec<&str> = v.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        self.need(names.windows(2).all(|w| w[0] != w[1]), || {
            format!("{name} joins one pin twice")
        });
    }
    fn values(&mut self, name: &'static str, v: &mut Vec<(String, Expr)>) {
        self.list(name, v.len());
        let mut names: Vec<&str> = v.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        self.need(names.windows(2).all(|w| w[0] != w[1]), || {
            format!("{name} gives one value twice")
        });
        v.iter_mut().for_each(|(n, e)| self.tree(n, e));
    }
    fn model(&mut self, name: &'static str, v: &mut Option<Model>) {
        if let Some(v) = v {
            self.values(name, &mut v.values);
        }
    }
    fn wave(&mut self, name: &'static str, v: &mut Wave) {
        if let Some(Shape::Corners(c)) = &v.shape {
            self.list("corners", c.len());
        }
        v.each(&mut |e| self.tree(name, e));
    }
    fn control(&mut self, name: &'static str, v: &mut Option<Control>) {
        if let Some(v) = v {
            [&mut v.threshold, &mut v.hysteresis]
                .into_iter()
                .flatten()
                .for_each(|e| self.tree(name, e));
        }
    }
    fn opens_above(&mut self, name: &'static str, v: &mut Option<OpensAbove>) {
        if let Some(v) = v {
            self.list(name, v.table.len().max(v.pins.len()));
            self.need(v.table.iter().all(|p| p.ohms.is_finite()), || {
                format!("{name} is not a finite number")
            });
            v.volts
                .iter_mut()
                .chain(v.table.iter_mut().map(|p| &mut p.volts))
                .for_each(|l| self.stated(name, l));
        }
    }
    fn expr(&mut self, name: &'static str, v: &mut Expr) {
        self.tree(name, v);
    }
    fn points(&mut self, name: &'static str, v: &mut Vec<Point>) {
        self.list(name, v.len());
    }
    fn contacts(&mut self, name: &'static str, v: &mut Vec<Contact>) {
        self.list(name, v.len());
        for c in v {
            self.long(name, &c.terminal);
            self.writing(name, &mut c.name);
            self.writing(name, &mut c.number);
        }
    }
    fn marks(&mut self, name: &'static str, v: &mut Vec<Mark>) {
        self.list(name, v.len());
        for m in v {
            match &m.figure {
                Figure::Path(p) => self.list(name, p.len()),
                Figure::Text(w) => self.long(name, &w.text),
                _ => {}
            }
        }
    }
    fn writing(&mut self, name: &'static str, v: &mut Option<Writing>) {
        if let Some(w) = v {
            self.long(name, &w.text);
        }
    }
}

impl Library {
    /// Takes away everything that says only how the circuits are drawn.
    pub fn undraw(&mut self) {
        for c in &mut self.circuits {
            c.objects.retain(|o| !o.body.is_drawing());
            for o in &mut c.objects {
                (o.place, o.symbol, o.sheet) = (None, None, None);
            }
            c.sheets.clear();
        }
    }

    /// Checks what a file relies on: ids that are unique, references that find something, and the limits.
    ///
    /// # Errors
    ///
    /// The first thing found wrong.
    pub fn check(&self) -> Result<(), ModelError> {
        let count: usize = self
            .circuits
            .iter()
            .map(|c| 1 + c.sheets.len() + c.objects.len())
            .sum();
        if count > OBJECTS_MAX {
            return Err(too_many());
        }
        let mut scopes: HashMap<ScopeId, String> = HashMap::new();
        scopes.insert(ScopeId::FILE, "the file itself".into());
        let mut names = BTreeSet::new();
        for c in &self.circuits {
            if !names.insert(&c.name) {
                return Err(ModelError::SameName {
                    what: "circuit",
                    name: c.name.clone(),
                });
            }
            let blocks = c.sheets.iter().flat_map(|s| &s.title_block);
            let long = [&c.title, &c.doc, &c.remark, &c.aside]
                .into_iter()
                .chain(blocks.flat_map(|(n, v)| [n, v]))
                .any(|t| t.len() > TEXT_FIELD_MAX.get() as usize)
                || c.sheets.iter().any(|s| s.title_block.len() > LIST_MAX);
            if c.name.len() > NAME_MAX.get() as usize
                || c.sheets
                    .iter()
                    .any(|s| s.name.len() > NAME_MAX.get() as usize)
                || long
            {
                return Err(ModelError::Limit {
                    of: "a circuit".into(),
                    what: "a name or a text that is too long".into(),
                });
            }
            let sheets = c
                .sheets
                .iter()
                .map(|s| (s.id, format!("sheet {} of {}", s.name, c.name)));
            for (id, this) in [(c.id, format!("circuit {}", c.name))]
                .into_iter()
                .chain(sheets)
            {
                if let Some(first) = scopes.insert(id, this.clone()) {
                    return Err(ModelError::SameId {
                        id: id.to_string(),
                        first,
                        second: this,
                    });
                }
            }
        }
        let mut ids = HashMap::new();
        self.circuits.iter().try_for_each(|c| c.check(&mut ids))
    }
}

/// Fills a circuit object by object, finding nodes by name.
///
/// Importers use it. The ids follow from what the objects are, so the same source gives the same ids.
pub struct Builder {
    circuit: Circuit,
    nodes: HashMap<String, ObjectId>,
    deriver: Deriver,
}

impl Builder {
    pub fn new(name: impl Into<String>) -> Builder {
        Builder {
            circuit: Circuit::new(name),
            nodes: HashMap::new(),
            deriver: Deriver::default(),
        }
    }

    /// The circuit so far, for what the builder has no method for.
    pub fn circuit(&mut self) -> &mut Circuit {
        &mut self.circuit
    }

    /// The node of this name, made when it is new.
    pub fn node(&mut self, name: &str) -> Ref {
        if let Some(id) = self.nodes.get(name) {
            return Ref::Id(*id);
        }
        let id = self.add(
            Object::new(Node {
                stands_for: Vec::new(),
            })
            .named(name),
        );
        self.nodes.insert(name.to_owned(), id);
        Ref::Id(id)
    }

    /// A pin and the node it joins.
    pub fn pin(&mut self, name: &str, node: &str) -> ObjectId {
        let node = self.node(node);
        let pin = Pin {
            node,
            number: String::new(),
            direction: None,
            undervoltage: None,
        };
        self.add(Object::new(pin).named(name))
    }

    /// Adds an object at the end and gives it its id.
    pub fn add(&mut self, mut object: Object) -> ObjectId {
        object.id = self.deriver.id(&self.circuit.name, &object);
        let id = object.id;
        self.circuit.objects.push(object);
        id
    }

    /// Resolves the references that are still names, devices among them, and gives the circuit out.
    ///
    /// The second value names what was not found.
    pub fn finish(mut self) -> (Circuit, Vec<ModelError>) {
        let devices: HashMap<String, ObjectId> = self
            .circuit
            .objects
            .iter()
            .filter(|o| o.body.class() == Class::Device as u16 && !o.name.is_empty())
            .map(|o| (o.name.clone(), o.id))
            .collect();
        let mut lost = Vec::new();
        for o in &mut self.circuit.objects {
            let of = format!("{} {}", o.body.word(), o.name);
            let nodes = &self.nodes;
            o.body.refs(&mut |target, r| {
                if let Ref::Name(name) = r {
                    let found = if target == Target::Device {
                        devices.get(name)
                    } else {
                        nodes.get(name)
                    };
                    match found {
                        Some(id) => *r = Ref::Id(*id),
                        None => lost.push(ModelError::Dangling {
                            of: of.clone(),
                            to: name.clone(),
                        }),
                    }
                }
            });
        }
        self.circuit.arrange();
        (self.circuit, lost)
    }
}
