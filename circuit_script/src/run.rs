//! One script in its engine: its two functions called, and what they give read.

use crate::{Limits, ScriptError};
use circuit_model::kinds::Scripted;
use erc_model::part_circuit::{PinState, ScriptAnswer};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::sync::Arc;
use sw_script_engine::rhai::grain::{Program, Vm};
use sw_script_engine::rhai::{Dynamic, Engine, FuncArgs, Map, Scope};
use sw_script_engine::ww_si::Count;
use sw_script_engine::{Meter, Steps, compile, engine, fault};

/// What the engine holds one script to. A script that says how a chip's pins are joined is far below each.
const ENGINE_LIMITS: sw_script_engine::Limits = sw_script_engine::Limits {
    calls_max: Count::new(16),
    text_max: Count::new(1024),
    list_max: Count::new(256),
    map_max: Count::new(256),
    variables_max: Count::new(64),
    functions_max: Count::new(32),
    nesting_max: Count::new(32),
};

/// What one run says of the pins, two by two
pub(crate) type Answer = BTreeMap<(String, String), ScriptAnswer>;

pub(crate) struct Run<'a> {
    engine: Engine,
    meter: Arc<Meter>,
    program: Program<'static>,
    /// The pins the part joins: a script names no other
    known: BTreeSet<&'a str>,
    limits: &'a Limits,
}

impl<'a> Run<'a> {
    pub(crate) fn new(scripted: &'a Scripted, limits: &'a Limits) -> Result<Run<'a>, ScriptError> {
        let mut engine = engine(&ENGINE_LIMITS, |_| None);
        let go_on = Box::new(|_| ControlFlow::Continue(()));
        // Never started over: its steps are those of all runs
        let meter = Meter::install(&mut engine, Steps::new(limits.steps_max), go_on);
        let (_, program) = compile(&engine, &scripted.script).map_err(ScriptError::Ended)?;
        Ok(Run {
            engine,
            meter,
            program,
            known: scripted
                .pins
                .iter()
                .map(|(name, _)| name.as_str())
                .collect(),
            limits,
        })
    }

    /// The pins the script reads, with the states each can have
    pub(crate) fn reads(&self) -> Result<Vec<(String, [PinState; 2])>, ScriptError> {
        let given = self.call("reads", ())?;
        let pins = map(given, "`reads`")?;
        pins.into_iter()
            .map(|(name, kind)| {
                let name = self.pin(&name)?;
                match kind.into_string().as_deref() {
                    Ok("level") => Ok((name, [PinState::High, PinState::Low])),
                    Ok("supply") => Ok((name, [PinState::Powered, PinState::Unpowered])),
                    _ => Err(ScriptError::Answer(format!(
                        "`reads` calls {name} neither a \"level\" nor a \"supply\""
                    ))),
                }
            })
            .collect()
    }

    /// What the script says while `pins` are in `states`
    pub(crate) fn rest(&self, pins: &[String], states: &[PinState]) -> Result<Answer, ScriptError> {
        let given = pins.iter().zip(states);
        let given: Map = given
            .map(|(pin, state)| (pin.as_str().into(), word(*state).into()))
            .collect();
        let said = self.call("rest", (given,))?;
        let mut out = Answer::new();
        for (a, others) in map(said, "`rest`")? {
            let a = self.pin(&a)?;
            for (b, answer) in map(others, &format!("what `rest` says of {a}"))? {
                let b = self.pin(&b)?;
                if a == b {
                    return Err(ScriptError::Answer(format!("`rest` joins {a} to itself")));
                }
                let answer = said_of(answer, (&a, &b))?;
                let pair = if a < b {
                    (a.clone(), b)
                } else {
                    (b, a.clone())
                };
                if let Some(before) = out.insert(pair, answer)
                    && before != answer
                {
                    return Err(ScriptError::Answer(format!(
                        "`rest` says two things of {a} and another pin"
                    )));
                }
                if out.len() > self.limits.output_pairs_max {
                    return Err(ScriptError::Output(self.limits.output_pairs_max));
                }
            }
        }
        Ok(out)
    }

    fn call(&self, function: &str, arguments: impl FuncArgs) -> Result<Dynamic, ScriptError> {
        let mut vm = Vm::new(&self.engine);
        vm.call_fn::<Dynamic>(&mut Scope::new(), &self.program, function, arguments)
            .map_err(|error| {
                let fault = fault(error, &self.meter);
                if self.meter.is_out_of_steps() {
                    ScriptError::Steps(self.limits.steps_max)
                } else {
                    ScriptError::Ended(fault)
                }
            })
    }

    fn pin(&self, name: &str) -> Result<String, ScriptError> {
        if self.known.contains(name) {
            Ok(name.to_owned())
        } else {
            let what = format!("it names {name}, which is none of its `pins`");
            Err(ScriptError::Answer(what))
        }
    }
}

/// A state as a script reads it
fn word(state: PinState) -> &'static str {
    match state {
        PinState::High => "high",
        PinState::Low => "low",
        PinState::Unknown => "unknown",
        PinState::Powered => "powered",
        PinState::Unpowered => "unpowered",
    }
}

/// What `rest` says of one pair
fn said_of(answer: Dynamic, (a, b): (&str, &str)) -> Result<ScriptAnswer, ScriptError> {
    match answer.into_string().as_deref() {
        Ok("closed") => Ok(ScriptAnswer::Closed),
        Ok("open") => Ok(ScriptAnswer::Open),
        Ok("unknown") => Ok(ScriptAnswer::Unknown),
        _ => Err(ScriptError::Answer(format!(
            "`rest` says neither \"closed\", \"open\" nor \"unknown\" of {a} and {b}"
        ))),
    }
}

fn map(value: Dynamic, what: &str) -> Result<Map, ScriptError> {
    value.try_cast::<Map>().ok_or_else(|| {
        ScriptError::Answer(format!("{what} is no map, such as #{{ A: \"level\" }}"))
    })
}
