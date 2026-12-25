//! Between the types of [`circuit_model`] and the records of a file.
//!
//! The fields have the same names on both sides, so one macro writes the conversion of every kind from
//! [`circuit_model::for_each_kind`]: a kind or a field that is missing on one side does not compile.

use crate::records::{self as r, BodyOwned, StepOwned};
use circuit_model as m;
use circuit_model::limits::{EXPR_DEPTH_MAX, EXPR_NODES_MAX};
use circuit_model::{Body, Expr, ObjectId, Ref};
use exact_units::units::{Ampere, Farad, Henry, Ohm, Ratio, Second, Volt};
use exact_units::{Fixed, Unit, prefix::One};

/// Why a record is no object, or an object no record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mismatch {
    /// An expression whose steps do not form one tree.
    Expression,
    /// An expression that is nested too deep or too long.
    Deep,
    /// A reference by name: the object it means was not found.
    Named,
    /// A number that is not finite.
    Number,
    /// A kind of object that this version does not know.
    Kind,
}

impl std::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Mismatch::Expression => "an expression whose steps form no tree",
            Mismatch::Deep => "an expression that is nested too deep or too long",
            Mismatch::Named => "a reference to something that is not in the circuit",
            Mismatch::Number => "a number that is not finite",
            Mismatch::Kind => "a kind of object that this version does not know",
        })
    }
}

type Res<T> = Result<T, Mismatch>;

/// A type of the model that has a type in the file.
pub(crate) trait Packed: Sized {
    type Record;
    fn pack(&self) -> Res<Self::Record>;
    fn unpack(record: Self::Record) -> Res<Self>;
}

impl<T: Packed> Packed for Option<T> {
    type Record = Option<T::Record>;
    fn pack(&self) -> Res<Self::Record> {
        self.as_ref().map(T::pack).transpose()
    }
    fn unpack(record: Self::Record) -> Res<Self> {
        record.map(T::unpack).transpose()
    }
}

impl<T: Packed> Packed for Vec<T> {
    type Record = Vec<T::Record>;
    fn pack(&self) -> Res<Self::Record> {
        self.iter().map(T::pack).collect()
    }
    fn unpack(record: Self::Record) -> Res<Self> {
        record.into_iter().map(T::unpack).collect()
    }
}

impl Packed for bool {
    type Record = bool;
    fn pack(&self) -> Res<bool> {
        Ok(*self)
    }
    fn unpack(record: bool) -> Res<bool> {
        Ok(record)
    }
}

impl Packed for String {
    type Record = String;
    fn pack(&self) -> Res<String> {
        Ok(self.clone())
    }
    fn unpack(record: String) -> Res<String> {
        Ok(record)
    }
}

impl Packed for Ref {
    type Record = u64;
    fn pack(&self) -> Res<u64> {
        self.id().map(|id| id.0).ok_or(Mismatch::Named)
    }
    fn unpack(record: u64) -> Res<Ref> {
        Ok(Ref::Id(ObjectId(record)))
    }
}

/// Structs whose fields have the same names on both sides.
macro_rules! same_fields {
    ($($model:ident = $record:ident { $($field:ident),* })*) => {$(
        impl Packed for m::$model {
            type Record = r::$record;
            fn pack(&self) -> Res<Self::Record> {
                Ok(r::$record { $($field: self.$field.pack()?),* })
            }
            fn unpack(record: Self::Record) -> Res<Self> {
                let r::$record { $($field),* } = record;
                Ok(m::$model { $($field: Packed::unpack($field)?),* })
            }
        }
    )*};
}

same_fields! {
    Condition = ConditionOwned { high, low, powered, powered_any, unpowered, joined }
    Control = ControlOwned { plus, minus, threshold, hysteresis }
    Model = ModelOwned { name, values }
    Wave = WaveOwned { dc, ac, shape }
    Pulse = PulseOwned { low, high, delay, rise, fall, width, period }
    Sine = SineOwned { offset, amplitude, frequency, delay, damping, phase }
    Contact = ContactOwned { terminal, at, root, hidden, name, number }
    Mark = MarkOwned { figure, pen, fill }
    Writing = WritingOwned { text, at, upwards, size, bold, italic, along, across, colour }
    Pen = Pen { width, dash, colour }
}

/// Pairs, which have named fields in the file.
macro_rules! pairs {
    ($($first:ty, $second:ty = $record:ident { $a:ident, $b:ident })*) => {$(
        impl Packed for ($first, $second) {
            type Record = r::$record;
            fn pack(&self) -> Res<Self::Record> {
                Ok(r::$record { $a: self.0.pack()?, $b: self.1.pack()? })
            }
            fn unpack(record: Self::Record) -> Res<Self> {
                Ok((Packed::unpack(record.$a)?, Packed::unpack(record.$b)?))
            }
        }
    )*};
}

pairs! {
    String, Ref = JoinOwned { pin, node }
    String, Expr = ValueOwned { name, value }
    Expr, Expr = CornerOwned { time, level }
}

impl Packed for i64 {
    type Record = i64;
    fn pack(&self) -> Res<i64> {
        Ok(*self)
    }
    fn unpack(record: i64) -> Res<i64> {
        Ok(record)
    }
}

impl Packed for m::SheetRef {
    type Record = u32;
    fn pack(&self) -> Res<u32> {
        match self {
            m::SheetRef::Id(id) => Ok(id.0),
            m::SheetRef::Name(_) => Err(Mismatch::Named),
        }
    }
    fn unpack(record: u32) -> Res<Self> {
        Ok(m::SheetRef::Id(m::ScopeId(record)))
    }
}

impl Packed for m::Colour {
    type Record = r::Colour;
    fn pack(&self) -> Res<r::Colour> {
        let [red, green, blue, alpha] = self.0;
        Ok(r::Colour {
            red,
            green,
            blue,
            alpha,
        })
    }
    fn unpack(c: r::Colour) -> Res<Self> {
        Ok(m::Colour([c.red, c.green, c.blue, c.alpha]))
    }
}

impl Packed for m::Fill {
    type Record = r::Fill;
    fn pack(&self) -> Res<r::Fill> {
        Ok(match self {
            m::Fill::Empty => r::Fill::Empty,
            m::Fill::Line => r::Fill::Line,
            m::Fill::Ground => r::Fill::Ground,
            m::Fill::Colour(c) => r::Fill::Colour(c.pack()?),
        })
    }
    fn unpack(record: r::Fill) -> Res<Self> {
        Ok(match record {
            // As a word of a newer version: the object packs to another record, so it is kept as unread
            r::Fill::Empty | r::Fill::Unknown(_) => m::Fill::Empty,
            r::Fill::Line => m::Fill::Line,
            r::Fill::Ground => m::Fill::Ground,
            r::Fill::Colour(c) => m::Fill::Colour(Packed::unpack(c)?),
        })
    }
}

impl Packed for m::Figure {
    type Record = r::FigureOwned;
    fn pack(&self) -> Res<r::FigureOwned> {
        use r::FigureOwned as F;
        Ok(match self {
            m::Figure::Rect([from, to]) => F::Rect {
                from: from.pack()?,
                to: to.pack()?,
            },
            m::Figure::Circle { centre, radius } => F::Circle {
                centre: centre.pack()?,
                radius: *radius,
            },
            m::Figure::Arc([start, middle, end]) => F::Arc {
                start: start.pack()?,
                middle: middle.pack()?,
                end: end.pack()?,
            },
            m::Figure::Path(p) => F::Path(p.pack()?),
            m::Figure::Curve([start, first, second, end]) => F::Curve {
                start: start.pack()?,
                first: first.pack()?,
                second: second.pack()?,
                end: end.pack()?,
            },
            m::Figure::Text(w) => F::Text(w.pack()?),
        })
    }
    fn unpack(record: r::FigureOwned) -> Res<Self> {
        use r::FigureOwned as F;
        let point = <m::Point as Packed>::unpack;
        Ok(match record {
            F::Rect { from, to } => m::Figure::Rect([point(from)?, point(to)?]),
            F::Circle { centre, radius } => m::Figure::Circle {
                centre: point(centre)?,
                radius,
            },
            F::Arc { start, middle, end } => {
                m::Figure::Arc([point(start)?, point(middle)?, point(end)?])
            }
            F::Path(p) => m::Figure::Path(Packed::unpack(p)?),
            F::Curve {
                start,
                first,
                second,
                end,
            } => m::Figure::Curve([point(start)?, point(first)?, point(second)?, point(end)?]),
            F::Text(w) => m::Figure::Text(Packed::unpack(w)?),
            F::Unknown(_) => return Err(Mismatch::Kind),
        })
    }
}

impl Packed for [i64; 2] {
    type Record = r::Point;
    fn pack(&self) -> Res<r::Point> {
        let [x, y] = *self;
        Ok(r::Point { x, y })
    }
    fn unpack(record: r::Point) -> Res<Self> {
        Ok([record.x, record.y])
    }
}

/// Enums with the same variants on both sides. A variant of a newer version reads as the first one: the caller finds
/// out, because the object then packs to another record.
macro_rules! same_words {
    ($($name:ident { $first:ident $(, $variant:ident)* })*) => {$(
        impl Packed for m::$name {
            type Record = r::$name;
            fn pack(&self) -> Res<r::$name> {
                Ok(match self {
                    m::$name::$first => r::$name::$first,
                    $(m::$name::$variant => r::$name::$variant,)*
                })
            }
            fn unpack(record: r::$name) -> Res<Self> {
                Ok(match record {
                    r::$name::$first | r::$name::Unknown(_) => m::$name::$first,
                    $(r::$name::$variant => m::$name::$variant,)*
                })
            }
        }
    )*};
}

same_words! {
    Direction {
        Passive, Input, Output, Bidirectional, Tristate, PowerIn, PowerOut, OpenCollector, OpenEmitter, Free, NoConnect
    }
    LabelStyle { Local, Global, Sheet, Directive }
    Dash { Plain, Solid, Dash, Dot, DashDot, DashDotDot }
    Along { Middle, Left, Right }
    Across { Middle, Top, Bottom }
    BjtPolarity { Npn, Pnp }
    Channel { N, P }
    FetType { Enhancement, Depletion, Junction }
    Electric { Voltage, Current }
    Logic { Buffer, Not, And, Nand, Or, Nor, Xor, Xnor }
    LatchType { SetReset, Data, EdgeData }
    Unary { Negate, Not }
    Binary {
        Add, Subtract, Multiply, Divide, Power, Less, LessOrEqual, Greater, GreaterOrEqual, Equal, NotEqual, And, Or
    }
}

/// A number as the file has it in the unit of its record.
trait Stored: Sized {
    fn store(n: f64) -> Res<Self>;
    fn load(self) -> f64;
}

impl Stored for f64 {
    fn store(n: f64) -> Res<f64> {
        if n.is_finite() {
            Ok(n)
        } else {
            Err(Mismatch::Number)
        }
    }
    fn load(self) -> f64 {
        self
    }
}

impl<U: Unit> Stored for Fixed<U, One, f64> {
    fn store(n: f64) -> Res<Self> {
        Fixed::try_new(f64::store(n)?).map_err(|_nan| Mismatch::Number)
    }
    fn load(self) -> f64 {
        self.get()
    }
}

macro_rules! limits {
    ($($unit:ident = $record:ident)*) => {$(
        impl Packed for m::Quantity<$unit> {
            type Record = r::$record;
            fn pack(&self) -> Res<Self::Record> {
                let l = &self.limits;
                Ok(r::$record {
                    min: l.min.map(Stored::store).transpose()?,
                    typ: l.typ.map(Stored::store).transpose()?,
                    max: l.max.map(Stored::store).transpose()?,
                    expr: l.expr.pack()?,
                    doc: l.doc.clone().unwrap_or_default(),
                    from_figure: l.from_figure,
                })
            }
            fn unpack(record: Self::Record) -> Res<Self> {
                let limits = m::Limits {
                    min: record.min.map(Stored::load),
                    typ: record.typ.map(Stored::load),
                    max: record.max.map(Stored::load),
                    expr: Packed::unpack(record.expr)?,
                    doc: Some(record.doc).filter(|d| !d.is_empty()),
                    from_figure: record.from_figure,
                };
                Ok(limits.into())
            }
        }
    )*};
}

limits! {
    Ohm = OhmsOwned
    Volt = VoltsOwned
    Farad = FaradsOwned
    Henry = HenriesOwned
    Ampere = AmperesOwned
    Second = SecondsOwned
    Ratio = NumbersOwned
}

impl Packed for m::Limits {
    type Record = r::VoltsOwned;
    fn pack(&self) -> Res<Self::Record> {
        m::Quantity::<Volt>::from(self.clone()).pack()
    }
    fn unpack(record: Self::Record) -> Res<Self> {
        m::Quantity::<Volt>::unpack(record).map(|q| q.limits)
    }
}

impl Packed for m::SetPoint {
    type Record = r::SetPointOwned;
    fn pack(&self) -> Res<Self::Record> {
        Ok(r::SetPointOwned {
            ohms: Stored::store(self.ohms)?,
            volts: self.volts.pack()?,
        })
    }
    fn unpack(record: Self::Record) -> Res<Self> {
        Ok(m::SetPoint {
            ohms: record.ohms.load(),
            volts: Packed::unpack(record.volts)?,
        })
    }
}

impl Packed for m::OpensAbove {
    type Record = r::OpensAboveOwned;
    fn pack(&self) -> Res<Self::Record> {
        Ok(r::OpensAboveOwned {
            pins: self.pins.pack()?,
            set_by: self.set_by.pack()?,
            volts: self.volts.pack()?,
            table: self.table.pack()?,
            doc: self.doc.clone().unwrap_or_default(),
        })
    }
    fn unpack(record: Self::Record) -> Res<Self> {
        Ok(m::OpensAbove {
            pins: Packed::unpack(record.pins)?,
            set_by: Packed::unpack(record.set_by)?,
            volts: Packed::unpack(record.volts)?,
            table: Packed::unpack(record.table)?,
            doc: Some(record.doc).filter(|d| !d.is_empty()),
        })
    }
}

impl Packed for m::Off {
    type Record = r::Off;
    fn pack(&self) -> Res<r::Off> {
        Ok(match self {
            m::Off::Blocks => r::Off::Blocks,
            m::Off::DiodeFrom { from, from_figure } => r::Off::DiodeFrom {
                from: from.pack()?,
                from_figure: *from_figure,
            },
        })
    }
    fn unpack(record: r::Off) -> Res<Self> {
        Ok(match record {
            r::Off::Blocks | r::Off::Unknown(_) => m::Off::Blocks,
            r::Off::DiodeFrom { from, from_figure } => m::Off::DiodeFrom {
                from: Packed::unpack(from)?,
                from_figure,
            },
        })
    }
}

impl Packed for m::Shape {
    type Record = r::ShapeOwned;
    fn pack(&self) -> Res<Self::Record> {
        Ok(match self {
            m::Shape::Pulse(p) => r::ShapeOwned::Pulse(p.pack()?),
            m::Shape::Corners(c) => r::ShapeOwned::Corners(c.pack()?),
            m::Shape::Sine(s) => r::ShapeOwned::Sine(s.pack()?),
        })
    }
    fn unpack(record: Self::Record) -> Res<Self> {
        Ok(match record {
            r::ShapeOwned::Pulse(p) => m::Shape::Pulse(Packed::unpack(p)?),
            r::ShapeOwned::Corners(c) => m::Shape::Corners(Packed::unpack(c)?),
            r::ShapeOwned::Sine(s) => m::Shape::Sine(Packed::unpack(s)?),
            r::ShapeOwned::Unknown(_) => m::Shape::Corners(Vec::new()),
        })
    }
}

impl Packed for m::Place {
    type Record = r::Place;
    fn pack(&self) -> Res<r::Place> {
        Ok(r::Place {
            x: self.x,
            y: self.y,
            quarter_turns: self.quarter_turns,
            mirrored: self.mirrored,
        })
    }
    fn unpack(record: r::Place) -> Res<Self> {
        Ok(m::Place {
            x: record.x,
            y: record.y,
            quarter_turns: record.quarter_turns,
            mirrored: record.mirrored,
        })
    }
}

/// Appends the steps of `e`, its operands first, and gives the place of its own.
fn steps(e: &Expr, out: &mut Vec<StepOwned>) -> Res<u32> {
    let step = match e {
        Expr::Number(n) => StepOwned::Number(f64::store(*n)?),
        Expr::Parameter(p) => StepOwned::Parameter(p.clone()),
        Expr::Volts { plus, minus } => StepOwned::Volts {
            plus: plus.pack()?,
            minus: minus.pack()?,
        },
        Expr::Amperes(d) => StepOwned::Amperes(d.pack()?),
        Expr::Time => StepOwned::Time,
        Expr::Unary(op, a) => StepOwned::Unary {
            op: op.pack()?,
            of: steps(a, out)?,
        },
        Expr::Binary(op, a, b) => StepOwned::Binary {
            op: op.pack()?,
            left: steps(a, out)?,
            right: steps(b, out)?,
        },
        Expr::Choice(c) => {
            let [when, then, otherwise] = &**c;
            StepOwned::Choice {
                when: steps(when, out)?,
                then: steps(then, out)?,
                otherwise: steps(otherwise, out)?,
            }
        }
        Expr::Call(function, arguments) => StepOwned::Call {
            function: function.clone(),
            arguments: arguments
                .iter()
                .map(|a| steps(a, out))
                .collect::<Res<_>>()?,
        },
    };
    let place = u32::try_from(out.len())
        .ok()
        .filter(|_| out.len() < EXPR_NODES_MAX);
    out.push(step);
    place.ok_or(Mismatch::Deep)
}

/// The steps read so far, each with its depth, until another step takes it.
struct Operands(Vec<Option<(Expr, usize)>>);

impl Operands {
    /// Takes the operand at `place`, and lifts `depth` to its own. A step used twice would let a short list stand for
    /// a tree of any size.
    fn take(&mut self, place: u32, depth: &mut usize) -> Res<Expr> {
        let slot = usize::try_from(place).ok().and_then(|p| self.0.get_mut(p));
        let (e, deep) = slot.and_then(Option::take).ok_or(Mismatch::Expression)?;
        *depth = (*depth).max(deep);
        Ok(e)
    }
}

impl Packed for Expr {
    type Record = r::ExpressionOwned;
    fn pack(&self) -> Res<Self::Record> {
        let mut out = Vec::new();
        steps(self, &mut out)?;
        Ok(r::ExpressionOwned { steps: out })
    }
    fn unpack(record: Self::Record) -> Res<Self> {
        if record.steps.len() > EXPR_NODES_MAX {
            return Err(Mismatch::Deep);
        }
        let mut done = Operands(Vec::with_capacity(record.steps.len()));
        for step in record.steps {
            let mut depth = 0;
            let mut of = |place: u32| done.take(place, &mut depth);
            let e = match step {
                StepOwned::Number(n) => Expr::Number(f64::store(n)?),
                StepOwned::Parameter(p) => Expr::Parameter(p),
                StepOwned::Volts { plus, minus } => Expr::Volts {
                    plus: Ref::unpack(plus)?,
                    minus: Packed::unpack(minus)?,
                },
                StepOwned::Amperes(d) => Expr::Amperes(Ref::unpack(d)?),
                StepOwned::Time => Expr::Time,
                StepOwned::Unary { op, of: a } => {
                    Expr::Unary(Packed::unpack(op)?, Box::new(of(a)?))
                }
                StepOwned::Binary { op, left, right } => Expr::Binary(
                    Packed::unpack(op)?,
                    Box::new(of(left)?),
                    Box::new(of(right)?),
                ),
                StepOwned::Choice {
                    when,
                    then,
                    otherwise,
                } => Expr::Choice(Box::new([of(when)?, of(then)?, of(otherwise)?])),
                StepOwned::Call {
                    function,
                    arguments,
                } => Expr::Call(function, arguments.into_iter().map(of).collect::<Res<_>>()?),
                // A step of a newer version: its operands stay behind, so the list is no tree here
                StepOwned::Unknown(_) => return Err(Mismatch::Kind),
            };
            if depth >= EXPR_DEPTH_MAX {
                return Err(Mismatch::Deep);
            }
            done.0.push(Some((e, depth + 1)));
        }
        let whole = done.0.pop().flatten().ok_or(Mismatch::Expression)?;
        if done.0.iter().any(Option::is_some) {
            return Err(Mismatch::Expression);
        }
        Ok(whole.0)
    }
}

/// The records of the kinds under the names of the kinds.
mod made {
    pub(super) use crate::records::{
        BjtOwned as Bjt, CapacitorOwned as Capacitor, CaptionOwned as Caption,
        ComparatorOwned as Comparator, ControlledSourceOwned as ControlledSource,
        CouplingOwned as Coupling, CurrentSourceOwned as CurrentSource, DiodeOwned as Diode,
        ExpressionSourceOwned as ExpressionSource, FetOwned as Fet, GateOwned as Gate,
        GraphicOwned as Graphic, InductorOwned as Inductor, Junction, LabelOwned as Label,
        LaplaceSourceOwned as LaplaceSource, Latch, LineOwned as Line, NoConnect,
        NodeOwned as Node, OpAmpOwned as OpAmp, ParameterOwned as Parameter, PartOwned as Part,
        PartUnitOwned as PartUnit, PinOwned as Pin, ResistorOwned as Resistor, RestOwned as Rest,
        ScriptedOwned as Scripted, SheetBoxOwned as SheetBox, SwitchOwned as Switch,
        SymbolOwned as Symbol, VoltageSourceOwned as VoltageSource, WireOwned as Wire,
        ZenerOwned as Zener,
    };
}

macro_rules! kinds {
    // A kind without fields has no type of its own in the file
    (@to $kind:ident $v:ident) => {{ let m::$kind {} = $v; BodyOwned::$kind }};
    (@to $kind:ident $v:ident $($field:ident)+) => {
        BodyOwned::$kind(made::$kind { $($field: $v.$field.pack()?),+ })
    };
    ($($(#[$m:meta])* $class:ident $kind:ident $word:literal {
        $($field:ident : $tag:ident $(($arg:ident))?),*
    })*) => {
        fn pack_body(body: &Body) -> Res<BodyOwned> {
            Ok(match body {
                $(Body::$kind(v) => kinds!(@to $kind v $($field)*),)*
                Body::Unknown { .. } => return Err(Mismatch::Kind),
            })
        }

        with_fields! { [] $($kind { $($field),* })* }
    };
}

/// Splits the kinds with fields from the one without, whose variant has no content.
macro_rules! with_fields {
    ([$($done:tt)*] $kind:ident { $($field:ident),+ } $($rest:tt)*) => {
        with_fields! { [$($done)* $kind { $($field),+ }] $($rest)* }
    };
    ([$($done:tt)*] $kind:ident { } $($rest:tt)*) => {
        with_fields! { [$($done)*] $($rest)* }
    };
    ([$($kind:ident { $($field:ident),+ })*]) => {
        /// The object of a record; `None` for a kind of a newer version.
        fn unpack_body(record: BodyOwned) -> Res<Option<Body>> {
            Ok(Some(match record {
                $(BodyOwned::$kind(made::$kind { $($field),+ }) => {
                    Body::$kind(m::$kind { $($field: Packed::unpack($field)?),+ })
                })*
                BodyOwned::Repeat => Body::Repeat(m::Repeat {}),
                BodyOwned::Unknown(_) => return Ok(None),
            }))
        }
    };
}

circuit_model::for_each_kind!(kinds);

/// The record of an object at the place `order` of its circuit.
pub(crate) fn pack(o: &m::Object, order: i64) -> Res<r::ObjectOwned> {
    Ok(r::ObjectOwned {
        name: o.name.clone(),
        order,
        within: o.within.map(|w| w.0),
        doc: o.doc.clone(),
        from_figure: o.from_figure,
        remark: o.remark.clone(),
        aside: o.aside.clone(),
        place: o.place.pack()?,
        body: pack_body(&o.body)?,
        symbol: o.symbol.map(|s| s.0),
    })
}

/// The object of a record. `kind` names what it is where this version does not know.
pub(crate) fn unpack(
    id: ObjectId,
    class: u16,
    record: r::ObjectOwned,
    kind: impl FnOnce() -> String,
) -> Res<m::Object> {
    let body = match unpack_body(record.body)? {
        Some(b) => b,
        None => Body::Unknown {
            kind: kind(),
            class,
        },
    };
    Ok(m::Object {
        id,
        sheet: None,
        within: record.within.map(ObjectId),
        name: record.name,
        doc: record.doc,
        from_figure: record.from_figure,
        remark: record.remark,
        aside: record.aside,
        place: Packed::unpack(record.place)?,
        symbol: record.symbol.map(ObjectId),
        body,
        unread: None,
    })
}

/// The record of a sheet at the place `order` of its circuit.
pub(crate) fn pack_sheet(s: &m::Sheet, circuit: m::ScopeId, order: i64) -> Res<r::SheetOwned> {
    let entries = s.title_block.iter().map(|(name, value)| r::PropertyOwned {
        name: name.clone(),
        value: value.clone(),
    });
    let block = r::TitleBlockOwned {
        entries: entries.collect(),
    };
    Ok(r::SheetOwned {
        circuit: circuit.0,
        name: s.name.clone(),
        order,
        paper: s.paper.pack()?,
        title_block: (!s.title_block.is_empty()).then_some(block),
    })
}

/// The sheet of a record.
pub(crate) fn unpack_sheet(id: m::ScopeId, s: r::SheetOwned) -> Res<m::Sheet> {
    let block = s.title_block.map(|b| b.entries).unwrap_or_default();
    Ok(m::Sheet {
        id,
        name: s.name,
        paper: Packed::unpack(s.paper)?,
        title_block: block.into_iter().map(|p| (p.name, p.value)).collect(),
    })
}
