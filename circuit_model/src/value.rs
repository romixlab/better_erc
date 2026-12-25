//! Values as a datasheet states them, and the smaller types that devices are made of.

use crate::expr::Expr;
use crate::id::Ref;
use exact_units::{Fixed, Unit, prefix::One};
use std::marker::PhantomData;

/// A number in the unit `U` itself: volts, not millivolts.
pub type Amount<U> = Fixed<U, One, f64>;

/// A value with its limits and where it is written, without its unit.
///
/// What is not stated is absent. A value of SPICE or of a drawing has only `typ`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    pub min: Option<f64>,
    pub typ: Option<f64>,
    pub max: Option<f64>,
    /// The typical value computed from parameters.
    pub expr: Option<Expr>,
    /// The document and page that states it.
    pub doc: Option<String>,
    /// Read from a block diagram, not from a table.
    pub from_figure: bool,
}

impl Limits {
    /// One value without limits; an expression that is a plain number is a number.
    pub fn of(expr: Expr) -> Limits {
        match expr {
            Expr::Number(n) => Limits {
                typ: Some(n),
                ..Limits::default()
            },
            expr => Limits {
                expr: Some(expr),
                ..Limits::default()
            },
        }
    }

    /// Whether nothing but a typical value is stated.
    pub fn plain(&self) -> Option<f64> {
        let alone =
            self.min.is_none() && self.max.is_none() && self.expr.is_none() && self.doc.is_none();
        self.typ.filter(|_| alone && !self.from_figure)
    }

    pub(crate) fn is_finite(&self) -> bool {
        [self.min, self.typ, self.max]
            .iter()
            .flatten()
            .all(|v| v.is_finite())
    }
}

/// [`Limits`] in the unit `U`.
#[derive(Clone, Debug, PartialEq)]
pub struct Quantity<U: Unit> {
    pub limits: Limits,
    unit: PhantomData<U>,
}

impl<U: Unit> From<Limits> for Quantity<U> {
    fn from(limits: Limits) -> Self {
        Quantity {
            limits,
            unit: PhantomData,
        }
    }
}

impl<U: Unit> Quantity<U> {
    /// One value without limits.
    pub fn exactly(value: Amount<U>) -> Self {
        Limits::of(Expr::Number(value.get())).into()
    }

    pub fn min(&self) -> Option<Amount<U>> {
        self.limits.min.map(Amount::new)
    }

    pub fn typ(&self) -> Option<Amount<U>> {
        self.limits.typ.map(Amount::new)
    }

    pub fn max(&self) -> Option<Amount<U>> {
        self.limits.max.map(Amount::new)
    }
}

/// What must hold for a device to conduct: all of the lists that are not empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Condition {
    /// Every one of these is high.
    pub high: Vec<Ref>,
    pub low: Vec<Ref>,
    /// Every one of these has its supply.
    pub powered: Vec<Ref>,
    /// At least one of these has its supply.
    pub powered_any: Vec<Ref>,
    pub unpowered: Vec<Ref>,
    /// These are joined outside the part.
    pub joined: Vec<Ref>,
}

impl Condition {
    /// The lists with the names the text form gives them.
    pub fn lists(&mut self) -> [(&'static str, &mut Vec<Ref>); 6] {
        [
            ("high", &mut self.high),
            ("low", &mut self.low),
            ("powered", &mut self.powered),
            ("powered_any", &mut self.powered_any),
            ("unpowered", &mut self.unpowered),
            ("joined", &mut self.joined),
        ]
    }
}

/// What a switch does while it is not on.
#[derive(Clone, Debug, PartialEq)]
pub enum Off {
    /// No current either way.
    Blocks,
    /// A body diode conducts from this node to the other.
    DiodeFrom { from: Ref, from_figure: bool },
}

/// One row of a table in which a resistor chooses a voltage.
#[derive(Clone, Debug, PartialEq)]
pub struct SetPoint {
    pub ohms: f64,
    pub volts: Limits,
}

/// Above which voltage a switch opens by itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OpensAbove {
    /// The nodes it watches.
    pub pins: Vec<Ref>,
    /// The pin whose resistor chooses the row of `table`.
    pub set_by: Option<Ref>,
    pub volts: Option<Limits>,
    pub table: Vec<SetPoint>,
    pub doc: Option<String>,
}

/// A voltage between two nodes that works a switch, as SPICE's S element has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    pub plus: Ref,
    pub minus: Ref,
    pub threshold: Option<Expr>,
    pub hysteresis: Option<Expr>,
}

/// A named set of parameters of a semiconductor, as `.model` writes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub name: String,
    /// The model's equations, where one is named: `level` and its like are values.
    pub values: Vec<(String, Expr)>,
}

/// What a source puts out: a constant, and maybe a course over time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wave {
    pub dc: Option<Expr>,
    /// Magnitude of a small-signal analysis.
    pub ac: Option<Expr>,
    pub shape: Option<Shape>,
}

/// The course of a source over time. Times are in seconds, levels in the source's unit.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Pulse(Pulse),
    /// Straight lines between corners: time, level.
    Corners(Vec<(Expr, Expr)>),
    Sine(Sine),
}

/// A pulse, repeated when it has a period.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pulse {
    pub low: Option<Expr>,
    pub high: Option<Expr>,
    pub delay: Option<Expr>,
    pub rise: Option<Expr>,
    pub fall: Option<Expr>,
    pub width: Option<Expr>,
    pub period: Option<Expr>,
}

/// A sine, damped when it has a damping.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sine {
    pub offset: Option<Expr>,
    pub amplitude: Option<Expr>,
    pub frequency: Option<Expr>,
    pub delay: Option<Expr>,
    pub damping: Option<Expr>,
    pub phase: Option<Expr>,
}

impl Pulse {
    /// The values in the order of SPICE, with their names.
    pub fn values(&mut self) -> [(&'static str, &mut Option<Expr>); 7] {
        [
            ("low", &mut self.low),
            ("high", &mut self.high),
            ("delay", &mut self.delay),
            ("rise", &mut self.rise),
            ("fall", &mut self.fall),
            ("width", &mut self.width),
            ("period", &mut self.period),
        ]
    }
}

impl Sine {
    /// The values in the order of SPICE, with their names.
    pub fn values(&mut self) -> [(&'static str, &mut Option<Expr>); 6] {
        [
            ("offset", &mut self.offset),
            ("amplitude", &mut self.amplitude),
            ("frequency", &mut self.frequency),
            ("delay", &mut self.delay),
            ("damping", &mut self.damping),
            ("phase", &mut self.phase),
        ]
    }
}

/// An enum whose variants have a name in the text form.
pub trait Word: Copy + PartialEq + Sized + 'static {
    const ALL: &'static [(&'static str, Self)];

    fn word(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, v)| *v == self)
            .map(|(w, _)| *w)
            .expect("every variant is in ALL, the macro lists them")
    }

    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|(w, _)| *w == word).map(|(_, v)| *v)
    }
}

macro_rules! words {
    ($($(#[$m:meta])* $name:ident { $first:ident = $first_word:literal $(, $variant:ident = $word:literal)* $(,)? })*) => {$(
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        pub enum $name { #[default] $first $(, $variant)* }

        impl Word for $name {
            const ALL: &'static [(&'static str, Self)] =
                &[($first_word, $name::$first) $(, ($word, $name::$variant))*];
        }
    )*};
}

pub(crate) use words;

words! {
    /// Which way a pin carries a signal, as its symbol says.
    Direction {
        Passive = "passive", Input = "input", Output = "output", Bidirectional = "bidirectional",
        Tristate = "tristate", PowerIn = "power_in", PowerOut = "power_out", OpenCollector = "open_collector",
        OpenEmitter = "open_emitter", Free = "free", NoConnect = "no_connect",
    }
    /// How far a label reaches.
    LabelStyle { Local = "local", Global = "global", Sheet = "sheet", Directive = "directive" }
    BjtPolarity { Npn = "npn", Pnp = "pnp" }
    /// The channel of a field-effect transistor.
    Channel { N = "n", P = "p" }
    /// How a field-effect transistor is built.
    FetType { Enhancement = "enhancement", Depletion = "depletion", Junction = "junction" }
    /// What a source gives or senses.
    Electric { Voltage = "voltage", Current = "current" }
    Logic {
        Buffer = "buffer", Not = "not", And = "and", Nand = "nand", Or = "or", Nor = "nor", Xor = "xor",
        Xnor = "xnor",
    }
    LatchType { SetReset = "set_reset", Data = "data", EdgeData = "edge_data" }
}
