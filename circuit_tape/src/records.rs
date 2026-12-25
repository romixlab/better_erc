//! The records of a file, one type for each kind of object.
//!
//! These types are the format. Every file carries their description, so they only grow: a new field at the end of its
//! type with `#[default = ..]` and `#[since = ".."]`, a new kind at the end of [`Body`]. The test `evolution` compares
//! them with the saved description of the version before.
//!
//! A node or a device is referred to by its id. A list or a text that is empty is not stated.

use exact_units::units::{Ampere, Farad, Henry, Ohm, Second, Volt};
use exact_units::{Fixed, prefix::One};
use shrink_wrap::prelude::*;

ww_api::source_bundle!();

/// The value of one key: what lies in the file.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq), ww_repr = unib32)]
pub enum Entry<'i> {
    Circuit(Circuit<'i>),
    Sheet(Sheet<'i>),
    Object(Object<'i>),
}

/// A circuit. Its id is in the key.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Circuit<'i> {
    pub name: &'i str,
    /// Its place among the circuits of the file.
    pub order: i64,
    pub title: &'i str,
    pub doc: &'i str,
    pub remark: &'i str,
    pub aside: &'i str,
}

/// A page of a circuit's drawing. Its id is in the key.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Sheet<'i> {
    /// The id of the circuit it belongs to.
    pub circuit: u32,
    pub name: &'i str,
    /// Its place among the sheets of the circuit.
    pub order: i64,
    /// Width and height of the paper, in nanometres.
    #[default = None]
    #[since = "w1.2"]
    pub paper: Option<Point>,
    /// What its title block says.
    #[default = None]
    #[since = "w1.2"]
    pub title_block: Option<TitleBlock<'i>>,
}

/// One object of a circuit. Its id and the sheet or circuit it lies in are in the key.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Object<'i> {
    pub name: &'i str,
    /// Its place among the objects of the circuit.
    pub order: i64,
    /// The repeat it belongs to.
    pub within: Option<u64>,
    /// The document and page that states it.
    pub doc: &'i str,
    /// Read from a block diagram only.
    pub from_figure: bool,
    /// Comment lines above it in the text form.
    pub remark: &'i str,
    /// The comment behind its heading in the text form.
    pub aside: &'i str,
    pub place: Option<Place>,
    pub body: Body<'i>,
    /// The symbol it is drawn with.
    #[default = None]
    #[since = "w1.2"]
    pub symbol: Option<u64>,
}

/// Where a symbol is drawn, in nanometres, y down.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq))]
pub struct Place {
    pub x: i64,
    pub y: i64,
    /// Quarter turns counterclockwise, 0 to 3.
    pub quarter_turns: u8,
    /// Mirrored left to right, before the turn.
    pub mirrored: bool,
}

/// What an object is.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq), ww_repr = unib32)]
pub enum Body<'i> {
    Pin(Pin<'i>),
    Node(Node<'i>),
    Parameter(Parameter<'i>),
    Wire(Wire<'i>),
    Label(Label<'i>),
    Repeat,
    Rest(Rest<'i>),
    Resistor(Resistor<'i>),
    Capacitor(Capacitor<'i>),
    Inductor(Inductor<'i>),
    Coupling(Coupling<'i>),
    Diode(Diode<'i>),
    Zener(Zener<'i>),
    Bjt(Bjt<'i>),
    Fet(Fet<'i>),
    Switch(Switch<'i>),
    Line(Line<'i>),
    VoltageSource(VoltageSource<'i>),
    CurrentSource(CurrentSource<'i>),
    ControlledSource(ControlledSource<'i>),
    ExpressionSource(ExpressionSource<'i>),
    OpAmp(OpAmp<'i>),
    Comparator(Comparator<'i>),
    Gate(Gate<'i>),
    Latch(Latch),
    Part(Part<'i>),
    Scripted(Scripted<'i>),
    #[since = "w1.2"]
    Symbol(Symbol<'i>),
    #[since = "w1.2"]
    PartUnit(PartUnit<'i>),
    #[since = "w1.2"]
    Junction(Junction),
    #[since = "w1.2"]
    NoConnect(NoConnect),
    #[since = "w1.2"]
    Graphic(Graphic<'i>),
    #[since = "w1.2"]
    SheetBox(SheetBox<'i>),
    #[since = "w1.2"]
    Caption(Caption<'i>),
    #[since = "w1.2"]
    LaplaceSource(LaplaceSource<'i>),
}

/// A connection of the circuit to the outside.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Pin<'i> {
    pub node: u64,
    pub number: &'i str,
    pub direction: Option<Direction>,
    pub undervoltage: Option<Volts<'i>>,
}

/// A point where terminals join. In a repeat it may stand for one node of each channel.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Node<'i> {
    pub stands_for: RefVec<'i, u64>,
}

/// A named value that expressions use.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Parameter<'i> {
    pub value: Option<Numbers<'i>>,
}

/// A drawn line. Its corners are in nanometres.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Wire<'i> {
    pub node: Option<u64>,
    pub points: RefVec<'i, Point>,
    /// It is a bus: many nodes, so it names none.
    #[default = false]
    #[since = "w1.2"]
    pub bus: bool,
    #[default = None]
    #[since = "w1.2"]
    pub pen: Option<Pen>,
}

/// A drawn name of a node.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Label<'i> {
    pub text: &'i str,
    pub node: Option<u64>,
    pub style: LabelStyle,
    /// What its outline says about the node.
    #[default = None]
    #[since = "w1.2"]
    pub direction: Option<Direction>,
    /// Its text as drawn; an empty one is the label's own.
    #[default = None]
    #[since = "w1.2"]
    pub writing: Option<Writing<'i>>,
}

/// What a checker may rely on without reducing the circuit: when two nodes are joined.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Rest<'i> {
    pub a: u64,
    pub b: u64,
    pub closed: Option<Condition<'i>>,
    pub otherwise: Option<Off>,
}

/// A resistor.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Resistor<'i> {
    pub a: u64,
    pub b: u64,
    pub ohms: Option<Ohms<'i>>,
    pub on: Option<Condition<'i>>,
    pub model: Option<Model<'i>>,
}

/// A capacitor.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Capacitor<'i> {
    pub a: u64,
    pub b: u64,
    pub farads: Option<Farads<'i>>,
    pub initial: Option<Volts<'i>>,
    pub on: Option<Condition<'i>>,
    pub model: Option<Model<'i>>,
    /// Its loss, as a resistor in series.
    #[default = None]
    #[since = "w1.1"]
    pub series_ohms: Option<Ohms<'i>>,
}

/// An inductor.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Inductor<'i> {
    pub a: u64,
    pub b: u64,
    pub henries: Option<Henries<'i>>,
    pub initial: Option<Amperes<'i>>,
    pub on: Option<Condition<'i>>,
    pub model: Option<Model<'i>>,
    /// The resistance of its wire.
    #[default = None]
    #[since = "w1.1"]
    pub series_ohms: Option<Ohms<'i>>,
}

/// Inductors that share a core.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Coupling<'i> {
    pub windings: RefVec<'i, u64>,
    pub factor: Option<Numbers<'i>>,
}

/// A diode.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Diode<'i> {
    pub anode: u64,
    pub cathode: u64,
    pub volts: Option<Volts<'i>>,
    pub on: Option<Condition<'i>>,
    pub model: Option<Model<'i>>,
}

/// A diode that conducts backwards above its voltage.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Zener<'i> {
    pub anode: u64,
    pub cathode: u64,
    pub volts: Option<Volts<'i>>,
    pub forward: Option<Volts<'i>>,
    pub on: Option<Condition<'i>>,
    pub model: Option<Model<'i>>,
}

/// A bipolar transistor.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Bjt<'i> {
    pub polarity: BjtPolarity,
    pub collector: u64,
    pub base: u64,
    pub emitter: u64,
    pub substrate: Option<u64>,
    pub model: Option<Model<'i>>,
}

/// A field-effect transistor. Without a bulk terminal the bulk is on the source.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Fet<'i> {
    pub channel: Channel,
    pub build: FetType,
    pub drain: u64,
    pub gate: u64,
    pub source: u64,
    pub bulk: Option<u64>,
    pub threshold: Option<Volts<'i>>,
    pub ohms: Option<Ohms<'i>>,
    pub model: Option<Model<'i>>,
}

/// A switch between two nodes.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Switch<'i> {
    pub a: u64,
    pub b: u64,
    pub ohms: Option<Ohms<'i>>,
    pub off_ohms: Option<Ohms<'i>>,
    pub on: Option<Condition<'i>>,
    pub off: Option<Off>,
    pub passes_up_to: Option<u64>,
    pub control: Option<Control<'i>>,
    pub opens_above: Option<OpensAbove<'i>>,
    /// The device whose current controls it, with `threshold` and `hysteresis`.
    #[default = None]
    #[since = "w1.2"]
    pub senses: Option<u64>,
    #[default = None]
    #[since = "w1.2"]
    pub threshold: Option<Amperes<'i>>,
    #[default = None]
    #[since = "w1.2"]
    pub hysteresis: Option<Amperes<'i>>,
}

/// A transmission line without loss.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Line<'i> {
    pub near: u64,
    pub near_return: u64,
    pub far: u64,
    pub far_return: u64,
    pub ohms: Option<Ohms<'i>>,
    pub delay: Option<Seconds<'i>>,
}

/// A voltage source.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct VoltageSource<'i> {
    pub plus: u64,
    pub minus: u64,
    pub wave: Wave<'i>,
}

/// A current source: the current flows inside from plus to minus.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct CurrentSource<'i> {
    pub plus: u64,
    pub minus: u64,
    pub wave: Wave<'i>,
}

/// A source that follows a voltage between two nodes or the current of a device.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct ControlledSource<'i> {
    pub gives: Electric,
    pub plus: u64,
    pub minus: u64,
    pub control_plus: Option<u64>,
    pub control_minus: Option<u64>,
    pub senses: Option<u64>,
    pub gain: Option<Numbers<'i>>,
}

/// A source by expression.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct ExpressionSource<'i> {
    pub gives: Electric,
    pub plus: u64,
    pub minus: u64,
    pub value: Expression<'i>,
}

/// An operational amplifier.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct OpAmp<'i> {
    pub plus: u64,
    pub minus: u64,
    pub output: u64,
    pub supply: Option<u64>,
    pub ground: Option<u64>,
    pub gain: Option<Numbers<'i>>,
    pub offset: Option<Volts<'i>>,
}

/// A comparator.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Comparator<'i> {
    pub plus: u64,
    pub minus: u64,
    pub output: u64,
    pub supply: Option<u64>,
    pub ground: Option<u64>,
    pub hysteresis: Option<Volts<'i>>,
    pub offset: Option<Volts<'i>>,
    pub open_drain: bool,
}

/// A logic gate.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Gate<'i> {
    pub logic: Logic,
    pub inputs: RefVec<'i, u64>,
    pub output: u64,
    pub supply: Option<u64>,
    pub ground: Option<u64>,
    pub open_drain: bool,
}

/// A latch or a flip-flop.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq))]
pub struct Latch {
    pub build: LatchType,
    pub set: Option<u64>,
    pub reset: Option<u64>,
    pub data: Option<u64>,
    pub enable: Option<u64>,
    pub output: Option<u64>,
    pub inverted: Option<u64>,
    pub supply: Option<u64>,
    pub ground: Option<u64>,
}

/// A part or a circuit used as a whole. `circuit` names one of the same library.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Part<'i> {
    pub part: &'i str,
    pub circuit: &'i str,
    pub pins: RefVec<'i, Join<'i>>,
    pub values: RefVec<'i, Value<'i>>,
}

/// A part that a script describes. The text is Rhai; nothing here runs it.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Scripted<'i> {
    pub pins: RefVec<'i, Join<'i>>,
    pub script: &'i str,
    pub values: RefVec<'i, Value<'i>>,
}

/// Which way a pin carries a signal, as its symbol says.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Direction {
    Passive,
    Input,
    Output,
    Bidirectional,
    Tristate,
    PowerIn,
    PowerOut,
    OpenCollector,
    OpenEmitter,
    Free,
    NoConnect,
}

/// How far a label reaches.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum LabelStyle {
    Local,
    Global,
    Sheet,
    /// It gives its wire a property.
    #[since = "w1.2"]
    Directive,
}

/// The polarity of a bipolar transistor.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum BjtPolarity {
    Npn,
    Pnp,
}

/// The channel of a field-effect transistor.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Channel {
    N,
    P,
}

/// How a field-effect transistor is built.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum FetType {
    Enhancement,
    Depletion,
    Junction,
}

/// What a source gives or senses.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Electric {
    Voltage,
    Current,
}

/// What a gate computes.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Logic {
    Buffer,
    Not,
    And,
    Nand,
    Or,
    Nor,
    Xor,
    Xnor,
}

/// What a latch keeps and when.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum LatchType {
    SetReset,
    Data,
    EdgeData,
}

/// A value in ohms, with its limits and where it is written.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Ohms<'i> {
    pub min: Option<Fixed<Ohm, One, f64>>,
    pub typ: Option<Fixed<Ohm, One, f64>>,
    pub max: Option<Fixed<Ohm, One, f64>>,
    /// The typical value computed from parameters.
    pub expr: Option<Expression<'i>>,
    pub doc: &'i str,
    pub from_figure: bool,
}

/// A value in volts, with its limits and where it is written.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Volts<'i> {
    pub min: Option<Fixed<Volt, One, f64>>,
    pub typ: Option<Fixed<Volt, One, f64>>,
    pub max: Option<Fixed<Volt, One, f64>>,
    /// The typical value computed from parameters.
    pub expr: Option<Expression<'i>>,
    pub doc: &'i str,
    pub from_figure: bool,
}

/// A value in farads, with its limits and where it is written.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Farads<'i> {
    pub min: Option<Fixed<Farad, One, f64>>,
    pub typ: Option<Fixed<Farad, One, f64>>,
    pub max: Option<Fixed<Farad, One, f64>>,
    /// The typical value computed from parameters.
    pub expr: Option<Expression<'i>>,
    pub doc: &'i str,
    pub from_figure: bool,
}

/// A value in henries, with its limits and where it is written.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Henries<'i> {
    pub min: Option<Fixed<Henry, One, f64>>,
    pub typ: Option<Fixed<Henry, One, f64>>,
    pub max: Option<Fixed<Henry, One, f64>>,
    /// The typical value computed from parameters.
    pub expr: Option<Expression<'i>>,
    pub doc: &'i str,
    pub from_figure: bool,
}

/// A value in amperes, with its limits and where it is written.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Amperes<'i> {
    pub min: Option<Fixed<Ampere, One, f64>>,
    pub typ: Option<Fixed<Ampere, One, f64>>,
    pub max: Option<Fixed<Ampere, One, f64>>,
    /// The typical value computed from parameters.
    pub expr: Option<Expression<'i>>,
    pub doc: &'i str,
    pub from_figure: bool,
}

/// A value in seconds, with its limits and where it is written.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Seconds<'i> {
    pub min: Option<Fixed<Second, One, f64>>,
    pub typ: Option<Fixed<Second, One, f64>>,
    pub max: Option<Fixed<Second, One, f64>>,
    /// The typical value computed from parameters.
    pub expr: Option<Expression<'i>>,
    pub doc: &'i str,
    pub from_figure: bool,
}

/// A value in its own unit, or a plain number, with its limits and where it is written.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Numbers<'i> {
    pub min: Option<f64>,
    pub typ: Option<f64>,
    pub max: Option<f64>,
    /// The typical value computed from parameters.
    pub expr: Option<Expression<'i>>,
    pub doc: &'i str,
    pub from_figure: bool,
}

/// An expression as a list: every operand stands before what uses it, and the last one is the whole.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Expression<'i> {
    pub steps: RefVec<'i, Step<'i>>,
}

/// One step of an expression. An operand is the place of an earlier step, and each step is used once.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq), ww_repr = unib32)]
pub enum Step<'i> {
    Number(f64),
    Parameter(&'i str),
    /// The voltage of a node against another, or against ground.
    Volts {
        plus: u64,
        minus: Option<u64>,
    },
    /// The current through a device.
    Amperes(u64),
    Time,
    Unary {
        op: Unary,
        of: u32,
    },
    Binary {
        op: Binary,
        left: u32,
        right: u32,
    },
    Choice {
        when: u32,
        then: u32,
        otherwise: u32,
    },
    Call {
        function: &'i str,
        arguments: RefVec<'i, u32>,
    },
}

/// An operator with one operand.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Unary {
    Negate,
    Not,
}

/// An operator with two operands.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Binary {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Equal,
    NotEqual,
    And,
    Or,
}

/// What must hold for a device to conduct: all of the lists that are not empty.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Condition<'i> {
    pub high: RefVec<'i, u64>,
    pub low: RefVec<'i, u64>,
    pub powered: RefVec<'i, u64>,
    pub powered_any: RefVec<'i, u64>,
    pub unpowered: RefVec<'i, u64>,
    pub joined: RefVec<'i, u64>,
}

/// What a switch does while it is not on.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq), ww_repr = unib32)]
pub enum Off {
    Blocks,
    DiodeFrom { from: u64, from_figure: bool },
}

/// Above which voltage a switch opens by itself.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct OpensAbove<'i> {
    pub pins: RefVec<'i, u64>,
    /// The pin whose resistor chooses the row of the table.
    pub set_by: Option<u64>,
    pub volts: Option<Volts<'i>>,
    pub table: RefVec<'i, SetPoint<'i>>,
    pub doc: &'i str,
}

/// One row of a table in which a resistor chooses a voltage.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct SetPoint<'i> {
    pub ohms: Fixed<Ohm, One, f64>,
    pub volts: Volts<'i>,
}

/// A voltage between two nodes that works a switch.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Control<'i> {
    pub plus: u64,
    pub minus: u64,
    pub threshold: Option<Expression<'i>>,
    pub hysteresis: Option<Expression<'i>>,
}

/// A named set of parameters of a semiconductor.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Model<'i> {
    pub name: &'i str,
    pub values: RefVec<'i, Value<'i>>,
}

/// A value with a name.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Value<'i> {
    pub name: &'i str,
    pub value: Expression<'i>,
}

/// A pin of a part and the node it joins.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Join<'i> {
    pub pin: &'i str,
    pub node: u64,
}

/// A corner of a drawn line, in nanometres.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq))]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

/// What a source puts out: a constant, and maybe a course over time.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Wave<'i> {
    pub dc: Option<Expression<'i>>,
    /// Magnitude of a small-signal analysis.
    pub ac: Option<Expression<'i>>,
    pub shape: Option<Shape<'i>>,
}

/// The course of a source over time. Times are in seconds, levels in the unit of the source.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq), ww_repr = unib32)]
pub enum Shape<'i> {
    Pulse(Pulse<'i>),
    /// Straight lines between corners.
    Corners(RefVec<'i, Corner<'i>>),
    Sine(Sine<'i>),
}

/// A corner of a source's course.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Corner<'i> {
    pub time: Expression<'i>,
    pub level: Expression<'i>,
}

/// A pulse, repeated when it has a period.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Pulse<'i> {
    pub low: Option<Expression<'i>>,
    pub high: Option<Expression<'i>>,
    pub delay: Option<Expression<'i>>,
    pub rise: Option<Expression<'i>>,
    pub fall: Option<Expression<'i>>,
    pub width: Option<Expression<'i>>,
    pub period: Option<Expression<'i>>,
}

/// A sine, damped when it has a damping.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Sine<'i> {
    pub offset: Option<Expression<'i>>,
    pub amplitude: Option<Expression<'i>>,
    pub frequency: Option<Expression<'i>>,
    pub delay: Option<Expression<'i>>,
    pub damping: Option<Expression<'i>>,
    pub phase: Option<Expression<'i>>,
}

/// What a sheet's title block says.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct TitleBlock<'i> {
    pub entries: RefVec<'i, Property<'i>>,
}

/// One entry of a title block.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Property<'i> {
    pub name: &'i str,
    pub value: &'i str,
}

/// A symbol of the drawing, which many objects share.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Symbol<'i> {
    pub contacts: RefVec<'i, Contact<'i>>,
    pub marks: RefVec<'i, Mark<'i>>,
}

/// A further symbol of a device that has several, or one that stands for no device.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct PartUnit<'i> {
    /// The device.
    pub of: Option<u64>,
    pub unit: &'i str,
    /// What the symbol joins where there is no device.
    pub pins: RefVec<'i, Join<'i>>,
}

/// The dot where wires join.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq))]
pub struct Junction {
    pub node: Option<u64>,
}

/// The mark of a terminal that joins nothing on purpose.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq))]
pub struct NoConnect {
    pub node: Option<u64>,
}

/// Texts and figures of a sheet that say nothing about the circuit.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Graphic<'i> {
    pub marks: RefVec<'i, Mark<'i>>,
}

/// The box that stands for another sheet.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct SheetBox<'i> {
    /// The id of the sheet.
    pub opens: Option<u32>,
    pub marks: RefVec<'i, Mark<'i>>,
}

/// A field of a device as drawn. An empty text is the device's name.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Caption<'i> {
    /// The device.
    pub of: Option<u64>,
    pub field: &'i str,
    pub writing: Option<Writing<'i>>,
}

/// Where a wire meets a terminal of a symbol.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Contact<'i> {
    /// The field of the device, or the pin in its `pins`.
    pub terminal: &'i str,
    /// The point where a wire ends.
    pub at: Point,
    /// The other end of the pin's line.
    pub root: Point,
    pub hidden: bool,
    pub name: Option<Writing<'i>>,
    pub number: Option<Writing<'i>>,
}

/// A figure with its look.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Mark<'i> {
    pub figure: Figure<'i>,
    /// `None` for a figure without a line.
    pub pen: Option<Pen>,
    pub fill: Fill,
}

/// The outline of a figure, on the middle of its line.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq), ww_repr = unib32)]
pub enum Figure<'i> {
    /// Two opposite corners.
    Rect {
        from: Point,
        to: Point,
    },
    Circle {
        centre: Point,
        radius: i64,
    },
    Arc {
        start: Point,
        middle: Point,
        end: Point,
    },
    Path(RefVec<'i, Point>),
    /// A cubic curve with its two control points.
    Curve {
        start: Point,
        first: Point,
        second: Point,
        end: Point,
    },
    Text(Writing<'i>),
}

/// A text as drawn.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct Writing<'i> {
    pub text: &'i str,
    pub at: Point,
    pub upwards: bool,
    /// Width and height of a letter.
    pub size: Point,
    pub bold: bool,
    pub italic: bool,
    pub along: Along,
    pub across: Across,
    pub colour: Option<Colour>,
}

/// How a line is drawn. A width of 0 and no colour leave them to the viewer.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq))]
pub struct Pen {
    pub width: i64,
    pub dash: Dash,
    pub colour: Option<Colour>,
}

/// Red, green, blue, and how opaque it is.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq))]
pub struct Colour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub alpha: u8,
}

/// What fills a figure.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, PartialEq), ww_repr = unib32)]
pub enum Fill {
    Empty,
    /// The colour of its line.
    Line,
    /// The viewer's colour for the ground of a symbol.
    Ground,
    Colour(Colour),
}

/// How a line is broken.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Dash {
    Plain,
    Solid,
    Dash,
    Dot,
    DashDot,
    DashDotDot,
}

/// The part of a text that is at its point, along the reading direction.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Along {
    Middle,
    Left,
    Right,
}

/// The part of a text that is at its point, across the reading direction.
#[derive_shrink_wrap(borrowed, owned, derive(Debug, Clone, Copy, PartialEq), ww_repr = unib32)]
pub enum Across {
    Middle,
    Top,
    Bottom,
}

/// A source that filters its input: `transfer` is a function of the complex frequency `s`.
#[derive_shrink_wrap(owned, derive(Debug, Clone, PartialEq))]
pub struct LaplaceSource<'i> {
    pub gives: Electric,
    pub plus: u64,
    pub minus: u64,
    pub input: Expression<'i>,
    pub transfer: Expression<'i>,
}
