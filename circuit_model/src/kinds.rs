//! Every kind of object, with its fields.
//!
//! [`for_each_kind`] lists them once. The struct, the walk over its fields (which the text form uses) and the
//! conversion to the records of a file all come from that list.

use crate::drawing::*;
use crate::expr::Expr;
use crate::id::Ref;
use crate::value::*;
use exact_units::units::{Ampere, Farad, Henry, Ohm, Ratio, Second, Volt};

/// Calls the macro `$with` with the list of every kind.
///
/// A line is the class in the file, the variant of [`Body`], its name in the text form and its fields. New kinds go at
/// the end, new fields at the end of their kind.
#[macro_export]
macro_rules! for_each_kind {
    ($with:ident) => { $with! {
        /// A connection of the circuit to the outside.
        Pin Pin "pin" { node: node, number: text, direction: opt_word(Direction), undervoltage: quantity(Volt) }
        /// A point where terminals join. In a repeat it may stand for one node of each channel.
        Node Node "node" { stands_for: nodes }
        /// A named value that expressions use.
        Parameter Parameter "parameter" { value: quantity(Ratio) }
        /// A drawn line. Its corners are in nanometres.
        Wire Wire "wire" { node: opt_node, points: points, bus: flag, pen: pen }
        /// A drawn name of a node. The text of an empty `writing` is the label's own.
        Label Label "label" { text: text, node: opt_node, style: word(LabelStyle), direction: opt_word(Direction), writing: writing }
        /// Objects drawn once that exist once for each channel.
        Repeat Repeat "repeat" { }
        /// What a checker may rely on without reducing the circuit: when two nodes are joined.
        Rest Rest "rest" { a: node, b: node, closed: condition, otherwise: off }
        /// A resistor.
        Device Resistor "resistor" { a: node, b: node, ohms: quantity(Ohm), on: condition, model: model }
        /// A capacitor. `series_ohms` is its loss at the frequency of interest.
        Device Capacitor "capacitor" { a: node, b: node, farads: quantity(Farad), initial: quantity(Volt), on: condition, model: model, series_ohms: quantity(Ohm) }
        /// An inductor. `series_ohms` is the resistance of its wire.
        Device Inductor "inductor" { a: node, b: node, henries: quantity(Henry), initial: quantity(Ampere), on: condition, model: model, series_ohms: quantity(Ohm) }
        /// Inductors that share a core.
        Device Coupling "coupling" { windings: devices, factor: quantity(Ratio) }
        /// A diode.
        Device Diode "diode" { anode: node, cathode: node, volts: quantity(Volt), on: condition, model: model }
        /// A diode that conducts backwards above its voltage.
        Device Zener "zener" { anode: node, cathode: node, volts: quantity(Volt), forward: quantity(Volt), on: condition, model: model }
        /// A bipolar transistor.
        Device Bjt "bjt" { polarity: word(BjtPolarity), collector: node, base: node, emitter: node, substrate: opt_node, model: model }
        /// A field-effect transistor. Without a bulk terminal the bulk is on the source.
        Device Fet "fet" { channel: word(Channel), build: word(FetType), drain: node, gate: node, source: node, bulk: opt_node, threshold: quantity(Volt), ohms: quantity(Ohm), model: model }
        /// A switch between two nodes. With `senses`, the current through that device controls it.
        Device Switch "switch" { a: node, b: node, ohms: quantity(Ohm), off_ohms: quantity(Ohm), on: condition, off: off, passes_up_to: opt_node, control: control, opens_above: opens_above, senses: opt_device, threshold: quantity(Ampere), hysteresis: quantity(Ampere) }
        /// A transmission line without loss.
        Device Line "line" { near: node, near_return: node, far: node, far_return: node, ohms: quantity(Ohm), delay: quantity(Second) }
        /// A voltage source.
        Device VoltageSource "voltage_source" { plus: node, minus: node, wave: wave }
        /// A current source: the current flows inside from plus to minus.
        Device CurrentSource "current_source" { plus: node, minus: node, wave: wave }
        /// A source that follows a voltage between two nodes or the current of a device.
        Device ControlledSource "controlled_source" { gives: word(Electric), plus: node, minus: node, control_plus: opt_node, control_minus: opt_node, senses: opt_device, gain: quantity(Ratio) }
        /// A source by expression.
        Device ExpressionSource "expression_source" { gives: word(Electric), plus: node, minus: node, value: expr }
        /// An operational amplifier.
        Device OpAmp "op_amp" { plus: node, minus: node, output: node, supply: opt_node, ground: opt_node, gain: quantity(Ratio), offset: quantity(Volt) }
        /// A comparator.
        Device Comparator "comparator" { plus: node, minus: node, output: node, supply: opt_node, ground: opt_node, hysteresis: quantity(Volt), offset: quantity(Volt), open_drain: flag }
        /// A logic gate.
        Device Gate "gate" { logic: word(Logic), inputs: nodes, output: node, supply: opt_node, ground: opt_node, open_drain: flag }
        /// A latch or a flip-flop.
        Device Latch "latch" { build: word(LatchType), set: opt_node, reset: opt_node, data: opt_node, enable: opt_node, output: opt_node, inverted: opt_node, supply: opt_node, ground: opt_node }
        /// A part or a circuit used as a whole. `circuit` names one of the same library.
        Device Part "part" { part: text, circuit: text, pins: joins, values: values }
        /// A part that a script describes. The text is Rhai; nothing here runs it.
        Device Scripted "scripted" { pins: joins, script: text, values: values }
        /// A symbol of the drawing, which many objects share.
        Symbol Symbol "symbol" { contacts: contacts, marks: marks }
        /// A further symbol of a device that has several, or one that stands for no device; then `pins` says what it joins.
        Unit PartUnit "unit" { of: opt_device, unit: text, pins: joins }
        /// The dot where wires join.
        Junction Junction "junction" { node: opt_node }
        /// The mark of a terminal that joins nothing on purpose.
        NoConnect NoConnect "no_connect" { node: opt_node }
        /// Texts and figures of a sheet that say nothing about the circuit.
        Graphic Graphic "graphic" { marks: marks }
        /// The box that stands for another sheet.
        SheetBox SheetBox "sheet_box" { opens: opt_sheet, marks: marks }
        /// A field of a device as drawn. An empty text is the device's name.
        Caption Caption "caption" { of: opt_device, field: text, writing: writing }
        /// A source that filters its input. `transfer` is a function of the complex frequency, the parameter `s`.
        Device LaplaceSource "laplace_source" { gives: word(Electric), plus: node, minus: node, input: expr, transfer: expr }
    } };
}

/// The type of a field by its tag in [`for_each_kind`].
macro_rules! field_type {
    (node) => { Ref };
    (opt_node) => { Option<Ref> };
    (opt_device) => { Option<Ref> };
    (nodes) => { Vec<Ref> };
    (devices) => { Vec<Ref> };
    (quantity($u:ident)) => { Option<Quantity<$u>> };
    (condition) => { Option<Condition> };
    (word($t:ident)) => { $t };
    (opt_word($t:ident)) => { Option<$t> };
    (flag) => { bool };
    (text) => { String };
    (joins) => { Vec<(String, Ref)> };
    (values) => { Vec<(String, Expr)> };
    (model) => { Option<Model> };
    (wave) => { Wave };
    (off) => { Option<Off> };
    (control) => { Option<Control> };
    (opens_above) => { Option<OpensAbove> };
    (expr) => { Expr };
    (points) => { Vec<Point> };
    (contacts) => { Vec<Contact> };
    (marks) => { Vec<Mark> };
    (writing) => { Option<Writing> };
    (pen) => { Option<Pen> };
    (opt_sheet) => { Option<SheetRef> };
}

/// What a file groups objects by: the class in an object's key. The numbers never change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u16)]
pub enum Class {
    Circuit = 1,
    Sheet = 2,
    Pin = 3,
    Node = 4,
    Parameter = 5,
    Device = 6,
    Wire = 7,
    Label = 8,
    Repeat = 9,
    Rest = 10,
    Symbol = 11,
    Unit = 12,
    Junction = 13,
    NoConnect = 14,
    Graphic = 15,
    SheetBox = 16,
    Caption = 17,
}

/// Walks the fields of an object, to read them, write them or change the references in them.
///
/// Each method gets the field's name and the field; one that is not written passes the field over.
pub trait Fields {
    fn node(&mut self, _name: &'static str, _v: &mut Ref) {}
    fn opt_node(&mut self, _name: &'static str, _v: &mut Option<Ref>) {}
    fn opt_device(&mut self, _name: &'static str, _v: &mut Option<Ref>) {}
    fn nodes(&mut self, _name: &'static str, _v: &mut Vec<Ref>) {}
    fn devices(&mut self, _name: &'static str, _v: &mut Vec<Ref>) {}
    fn limits(&mut self, _name: &'static str, _v: &mut Option<Limits>) {}
    fn condition(&mut self, _name: &'static str, _v: &mut Option<Condition>) {}
    /// The words are the choices, the value is the place of the one chosen.
    fn choice(&mut self, _name: &'static str, _words: &[&'static str], _v: &mut Option<usize>) {}
    fn flag(&mut self, _name: &'static str, _v: &mut bool) {}
    fn text(&mut self, _name: &'static str, _v: &mut String) {}
    fn joins(&mut self, _name: &'static str, _v: &mut Vec<(String, Ref)>) {}
    fn values(&mut self, _name: &'static str, _v: &mut Vec<(String, Expr)>) {}
    fn model(&mut self, _name: &'static str, _v: &mut Option<Model>) {}
    fn wave(&mut self, _name: &'static str, _v: &mut Wave) {}
    fn off(&mut self, _name: &'static str, _v: &mut Option<Off>) {}
    fn control(&mut self, _name: &'static str, _v: &mut Option<Control>) {}
    fn opens_above(&mut self, _name: &'static str, _v: &mut Option<OpensAbove>) {}
    fn expr(&mut self, _name: &'static str, _v: &mut Expr) {}
    fn points(&mut self, _name: &'static str, _v: &mut Vec<Point>) {}
    fn contacts(&mut self, _name: &'static str, _v: &mut Vec<Contact>) {}
    fn marks(&mut self, _name: &'static str, _v: &mut Vec<Mark>) {}
    fn writing(&mut self, _name: &'static str, _v: &mut Option<Writing>) {}
    fn pen(&mut self, _name: &'static str, _v: &mut Option<Pen>) {}
    fn opt_sheet(&mut self, _name: &'static str, _v: &mut Option<SheetRef>) {}
}

fn quantity<U: exact_units::Unit>(
    f: &mut dyn Fields,
    name: &'static str,
    v: &mut Option<Quantity<U>>,
) {
    let mut limits = v.take().map(|q| q.limits);
    f.limits(name, &mut limits);
    *v = limits.map(Quantity::from);
}

fn opt_word<T: Word>(f: &mut dyn Fields, name: &'static str, v: &mut Option<T>) {
    let words: Vec<&'static str> = T::ALL.iter().map(|(w, _)| *w).collect();
    let mut at = v.and_then(|v| T::ALL.iter().position(|(_, x)| *x == v));
    f.choice(name, &words, &mut at);
    *v = at.and_then(|i| T::ALL.get(i)).map(|(_, x)| *x);
}

fn word<T: Word>(f: &mut dyn Fields, name: &'static str, v: &mut T) {
    let mut opt = Some(*v);
    opt_word(f, name, &mut opt);
    if let Some(x) = opt {
        *v = x;
    }
}

macro_rules! walk {
    ($f:ident, $name:expr, $v:expr, quantity($u:ident)) => {
        quantity($f, $name, $v)
    };
    ($f:ident, $name:expr, $v:expr, word($t:ident)) => {
        word($f, $name, $v)
    };
    ($f:ident, $name:expr, $v:expr, opt_word($t:ident)) => {
        opt_word($f, $name, $v)
    };
    ($f:ident, $name:expr, $v:expr, $tag:ident) => {
        $f.$tag($name, $v)
    };
}

macro_rules! define_kinds {
    ($($(#[$m:meta])* $class:ident $kind:ident $word:literal {
        $($field:ident : $tag:ident $(($arg:ident))?),*
    })*) => {
        $(
            $(#[$m])*
            #[derive(Clone, Debug, PartialEq)]
            pub struct $kind { $(pub $field: field_type!($tag $(($arg))?)),* }

            impl $kind {
                /// The kind's name in the text form.
                pub const WORD: &'static str = $word;

                /// An object of this kind whose terminals join nothing yet.
                #[allow(clippy::new_without_default, reason = "an empty one is a step of a reader, not a sensible default")]
                pub fn blank() -> Self {
                    $kind { $($field: Blank::blank()),* }
                }

                #[allow(unused_variables, reason = "a kind without fields walks nothing")]
                fn walk(&mut self, f: &mut dyn Fields) {
                    $(walk!(f, stringify!($field), &mut self.$field, $tag $(($arg))?);)*
                }
            }

            impl From<$kind> for Body {
                fn from(v: $kind) -> Body { Body::$kind(v) }
            }
        )*

        /// What an object is.
        #[derive(Clone, Debug, PartialEq)]
        #[expect(
            clippy::large_enum_variant,
            reason = "every kind matches the same way; a full library (OBJECTS_MAX) stays near 200 MB"
        )]
        pub enum Body {
            $($(#[$m])* $kind($kind),)*
            /// An object of a kind that this version does not know.
            Unknown {
                /// The kind's name in the program that wrote it.
                kind: String,
                class: u16,
            },
        }

        impl Body {
            /// Every kind's name in the text form.
            pub const WORDS: &'static [&'static str] = &[$($word),*];

            /// The kind's name.
            pub fn word(&self) -> &str {
                match self {
                    $(Body::$kind(_) => $word,)*
                    Body::Unknown { kind, .. } => kind,
                }
            }

            /// An object of the kind `word` whose terminals join nothing yet.
            pub fn blank(word: &str) -> Option<Body> {
                match word {
                    $($word => Some(Body::$kind($kind::blank())),)*
                    _ => None,
                }
            }

            /// The class in the object's key.
            pub fn class(&self) -> u16 {
                match self {
                    $(Body::$kind(_) => Class::$class as u16,)*
                    Body::Unknown { class, .. } => *class,
                }
            }

            /// Walks the fields in order.
            pub fn walk(&mut self, f: &mut dyn Fields) {
                match self {
                    $(Body::$kind(v) => v.walk(f),)*
                    Body::Unknown { .. } => {}
                }
            }
        }
    };
}

/// A field before a reader has filled it.
trait Blank {
    fn blank() -> Self;
}

macro_rules! blank_default {
    ($($t:ty),*) => { $(impl Blank for $t { fn blank() -> Self { Self::default() } })* };
}

blank_default!(
    bool,
    String,
    Wave,
    LabelStyle,
    BjtPolarity,
    Channel,
    FetType,
    Electric,
    Logic,
    LatchType
);

impl Blank for Ref {
    fn blank() -> Self {
        Ref::Name(String::new())
    }
}

impl Blank for Expr {
    fn blank() -> Self {
        Expr::Number(0.0)
    }
}

impl<T> Blank for Option<T> {
    fn blank() -> Self {
        None
    }
}

impl<T> Blank for Vec<T> {
    fn blank() -> Self {
        Vec::new()
    }
}

for_each_kind!(define_kinds);

/// What a reference points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A node, through the terminal of this name.
    Terminal(&'static str),
    /// A node that a condition or an expression names: the condition's list, or `expr`.
    Mention(&'static str),
    /// A device.
    Device,
}

struct RefWalk<'a>(&'a mut dyn FnMut(Target, &mut Ref));

impl RefWalk<'_> {
    fn mentions(&mut self, list: &'static str, v: &mut [Ref]) {
        v.iter_mut()
            .for_each(|r| (self.0)(Target::Mention(list), r));
    }

    fn in_expr(&mut self, e: &mut Expr) {
        e.each(&mut |e| match e {
            Expr::Volts { plus, minus } => {
                (self.0)(Target::Mention("expr"), plus);
                if let Some(m) = minus {
                    (self.0)(Target::Mention("expr"), m);
                }
            }
            Expr::Amperes(d) => (self.0)(Target::Device, d),
            _ => {}
        });
    }

    fn in_limits(&mut self, v: &mut Limits) {
        if let Some(e) = &mut v.expr {
            self.in_expr(e);
        }
    }
}

impl Fields for RefWalk<'_> {
    fn node(&mut self, name: &'static str, v: &mut Ref) {
        (self.0)(Target::Terminal(name), v);
    }
    fn opt_node(&mut self, name: &'static str, v: &mut Option<Ref>) {
        if let Some(v) = v {
            let target = if name == "passes_up_to" {
                Target::Mention(name)
            } else {
                Target::Terminal(name)
            };
            (self.0)(target, v);
        }
    }
    fn opt_device(&mut self, _: &'static str, v: &mut Option<Ref>) {
        if let Some(v) = v {
            (self.0)(Target::Device, v);
        }
    }
    fn nodes(&mut self, name: &'static str, v: &mut Vec<Ref>) {
        v.iter_mut()
            .for_each(|r| (self.0)(Target::Terminal(name), r));
    }
    fn devices(&mut self, _: &'static str, v: &mut Vec<Ref>) {
        v.iter_mut().for_each(|r| (self.0)(Target::Device, r));
    }
    fn limits(&mut self, _: &'static str, v: &mut Option<Limits>) {
        if let Some(v) = v {
            self.in_limits(v);
        }
    }
    fn condition(&mut self, _: &'static str, v: &mut Option<Condition>) {
        if let Some(v) = v {
            v.lists().into_iter().for_each(|(n, l)| self.mentions(n, l));
        }
    }
    fn joins(&mut self, _: &'static str, v: &mut Vec<(String, Ref)>) {
        v.iter_mut()
            .for_each(|(_, r)| (self.0)(Target::Terminal("pins"), r));
    }
    fn values(&mut self, _: &'static str, v: &mut Vec<(String, Expr)>) {
        v.iter_mut().for_each(|(_, e)| self.in_expr(e));
    }
    fn model(&mut self, name: &'static str, v: &mut Option<Model>) {
        if let Some(v) = v {
            self.values(name, &mut v.values);
        }
    }
    fn wave(&mut self, _: &'static str, v: &mut Wave) {
        v.each(&mut |e| self.in_expr(e));
    }
    fn off(&mut self, _: &'static str, v: &mut Option<Off>) {
        if let Some(Off::DiodeFrom { from, .. }) = v {
            (self.0)(Target::Mention("diode_from"), from);
        }
    }
    fn control(&mut self, _: &'static str, v: &mut Option<Control>) {
        if let Some(v) = v {
            (self.0)(Target::Terminal("control_plus"), &mut v.plus);
            (self.0)(Target::Terminal("control_minus"), &mut v.minus);
            [&mut v.threshold, &mut v.hysteresis]
                .into_iter()
                .flatten()
                .for_each(|e| self.in_expr(e));
        }
    }
    fn opens_above(&mut self, _: &'static str, v: &mut Option<OpensAbove>) {
        if let Some(v) = v {
            self.mentions("watched", &mut v.pins);
            if let Some(r) = &mut v.set_by {
                (self.0)(Target::Mention("set_by"), r);
            }
            v.volts
                .iter_mut()
                .chain(v.table.iter_mut().map(|p| &mut p.volts))
                .for_each(|l| self.in_limits(l));
        }
    }
    fn expr(&mut self, _: &'static str, v: &mut Expr) {
        self.in_expr(v);
    }
}

impl Body {
    /// Calls `f` with every reference to a node or a device.
    pub fn refs(&mut self, f: &mut dyn FnMut(Target, &mut Ref)) {
        self.walk(&mut RefWalk(f));
    }
}

struct SheetWalk<'a>(&'a mut dyn FnMut(&mut SheetRef));

impl Fields for SheetWalk<'_> {
    fn opt_sheet(&mut self, _: &'static str, v: &mut Option<SheetRef>) {
        v.iter_mut().for_each(&mut *self.0);
    }
}

impl Body {
    /// Calls `f` with every reference to a sheet.
    pub fn sheets(&mut self, f: &mut dyn FnMut(&mut SheetRef)) {
        self.walk(&mut SheetWalk(f));
    }

    /// Whether it says only how the circuit is drawn.
    pub fn is_drawing(&self) -> bool {
        matches!(self, Body::Wire(_) | Body::Label(_)) || self.is_later_drawing()
    }

    /// Whether it is one of the drawn kinds whose id follows from where it is drawn. Wires and labels are older than
    /// that rule: their ids count those that join the same node.
    pub(crate) fn is_later_drawing(&self) -> bool {
        (Class::Symbol as u16..=Class::Caption as u16).contains(&self.class())
    }
}

/// Calls a function with every expression and every part of it.
struct ExprWalk<'a>(&'a mut dyn FnMut(&mut Expr));

impl Fields for ExprWalk<'_> {
    fn limits(&mut self, _: &'static str, v: &mut Option<Limits>) {
        if let Some(e) = v.as_mut().and_then(|v| v.expr.as_mut()) {
            e.each(self.0);
        }
    }
    fn values(&mut self, _: &'static str, v: &mut Vec<(String, Expr)>) {
        v.iter_mut().for_each(|(_, e)| e.each(self.0));
    }
    fn model(&mut self, name: &'static str, v: &mut Option<Model>) {
        if let Some(v) = v {
            self.values(name, &mut v.values);
        }
    }
    fn wave(&mut self, _: &'static str, v: &mut Wave) {
        v.each(&mut |e| e.each(self.0));
    }
    fn control(&mut self, _: &'static str, v: &mut Option<Control>) {
        if let Some(v) = v {
            [&mut v.threshold, &mut v.hysteresis]
                .into_iter()
                .flatten()
                .for_each(|e| e.each(self.0));
        }
    }
    fn opens_above(&mut self, name: &'static str, v: &mut Option<OpensAbove>) {
        if let Some(v) = v {
            self.limits(name, &mut v.volts);
            v.table
                .iter_mut()
                .filter_map(|p| p.volts.expr.as_mut())
                .for_each(|e| e.each(self.0));
        }
    }
    fn expr(&mut self, _: &'static str, v: &mut Expr) {
        v.each(self.0);
    }
}

impl Body {
    /// Calls `f` with every expression and every part of it.
    pub fn expressions(&mut self, f: &mut dyn FnMut(&mut Expr)) {
        self.walk(&mut ExprWalk(f));
    }
}

impl Wave {
    /// Calls `f` with every value.
    pub fn each(&mut self, f: &mut dyn FnMut(&mut Expr)) {
        [&mut self.dc, &mut self.ac]
            .into_iter()
            .flatten()
            .for_each(&mut *f);
        match &mut self.shape {
            Some(Shape::Pulse(p)) => p
                .values()
                .into_iter()
                .filter_map(|(_, v)| v.as_mut())
                .for_each(f),
            Some(Shape::Sine(s)) => s
                .values()
                .into_iter()
                .filter_map(|(_, v)| v.as_mut())
                .for_each(f),
            Some(Shape::Corners(c)) => c.iter_mut().for_each(|(t, v)| {
                f(t);
                f(v);
            }),
            None => {}
        }
    }
}
