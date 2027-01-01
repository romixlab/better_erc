//! The part files: their text read into entries. Each entry is read and checked on its own, so that one mistake
//! costs one entry and is reported with its key.

use super::circuit::Source;
use super::pattern::Pattern;
use super::pin_merge;
use super::{Bound, FIGURES, PartFileError};
use circuit_script::Origin;
use erc_model::PartClass;
use erc_model::part_data::{
    Behaviour, BiasCurve, CardDetect, CentreTaps, ChannelDirection, ClockInputs, ClockOutputs,
    CoilData, ConfigPins, ContactData, ContactLoad, ConverterTransformer, CurrentLimit, Erratum,
    ErratumWhen, EthernetPhy, Exclusive, Figure, FuelGauge, FunctionClock, GateDriver, GpioLimit,
    I2cData, JoinedPads, LateClock, Magnetics, Marking, OneWire, OptoChannel, PadNames, PartData,
    PcieLanes, PinData, PoeClasses, PoweredDevice, PrecisionGrade, PrimarySense, PulsePower,
    RadioData, RailClamps, Required, RequiredKind, RequiredTo, RgmiiSkew, RomInterface, Selection,
    SpreadSetting, SpreadSpectrum, StrapWindow, SupplyOrder, TapSupply, UnbiasedInputs, UsbHub,
};
use erc_model::passive::PassiveParam;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};
use toml::Value;

/// One `[[part]]` table
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PartTable {
    name: String,
    #[serde(default, rename = "match")]
    patterns: Vec<String>,
    #[serde(default)]
    class: Option<String>,
    #[serde(default)]
    figures: BTreeMap<String, Figure>,
    #[serde(default, rename = "pin")]
    pins: Vec<PinData>,
    #[serde(default)]
    required: Vec<Required>,
    #[serde(default)]
    output_select: Vec<Selection>,
    #[serde(default)]
    reverse_blocked: Option<Behaviour>,
    #[serde(default)]
    load_disconnect: Option<Behaviour>,
    #[serde(default)]
    light_load_skips: Option<Behaviour>,
    #[serde(default)]
    i2c_stretch_unsupported: Option<Behaviour>,
    #[serde(default)]
    supply_order: Vec<SupplyOrder>,
    #[serde(default)]
    i2c: Option<I2cData>,
    #[serde(default)]
    gate_driver: Option<GateDriver>,
    #[serde(default)]
    fuel_gauge: Option<FuelGauge>,
    #[serde(default)]
    current_limit: Option<CurrentLimit>,
    #[serde(default)]
    pulse_power: Option<PulsePower>,
    #[serde(default)]
    card_detect: Option<CardDetect>,
    #[serde(default)]
    radio: Option<RadioData>,
    #[serde(default)]
    ethernet_phy: Option<EthernetPhy>,
    #[serde(default)]
    magnetics: Option<Magnetics>,
    #[serde(default)]
    clock_outputs: Option<ClockOutputs>,
    #[serde(default)]
    powered_device: Option<PoweredDevice>,
    #[serde(default)]
    one_wire: Option<OneWire>,
    #[serde(default, rename = "coil")]
    coils: Vec<CoilData>,
    #[serde(default, rename = "optocoupler")]
    optocouplers: Vec<OptoChannel>,
    #[serde(default, rename = "direction")]
    directions: Vec<ChannelDirection>,
    #[serde(default)]
    exclusive: Vec<Exclusive>,
    #[serde(default)]
    passive: BTreeMap<String, erc_model::part_data::StatedParam>,
    #[serde(default)]
    bias: Option<BiasCurve>,
    #[serde(default, rename = "erratum")]
    errata: Vec<Erratum>,
    #[serde(default)]
    config_pins: Vec<ConfigPins>,
    #[serde(default)]
    usb_hub: Option<UsbHub>,
    #[serde(default, rename = "rom_interface")]
    rom_interfaces: Vec<RomInterface>,
    #[serde(default)]
    transformer: Option<ConverterTransformer>,
    #[serde(default)]
    primary_sense: Option<PrimarySense>,
    #[serde(default)]
    config_modes: Option<erc_model::part_data::ConfigModes>,
    #[serde(default, rename = "io_bank")]
    io_banks: Vec<erc_model::part_data::IoBank>,
    #[serde(default)]
    precision: Option<PrecisionGrade>,
    #[serde(default, rename = "marking")]
    markings: Vec<Marking>,
    #[serde(default, rename = "variant")]
    variants: Vec<VariantTable>,
    #[serde(default)]
    pads: Option<PadNames>,
    /// The inside of the part: the name of a file with it, or its text form, which [`Source`] reads
    #[serde(default, rename = "circuit")]
    _circuit: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    any_supply_order: Option<Behaviour>,
    #[serde(default, rename = "contact")]
    contacts: Vec<ContactData>,
    #[serde(default, rename = "contact_load")]
    contact_loads: Vec<ContactLoad>,
    #[serde(default)]
    supervisor: Option<erc_model::part_data::Supervisor>,
    #[serde(default)]
    supply_relation: Vec<erc_model::part_data::SupplyRelation>,
    #[serde(default)]
    supply_ramp: Vec<erc_model::part_data::SupplyRamp>,
    #[serde(default)]
    function_supply: Vec<erc_model::part_data::FunctionSupply>,
    #[serde(default)]
    output_ramp: Option<erc_model::part_data::OutputRamp>,
    #[serde(default, rename = "unused_supply")]
    unused_supplies: Vec<erc_model::part_data::UnusedSupply>,
    #[serde(default)]
    boot_ends_continuous_read: Option<Behaviour>,
    #[serde(default)]
    joined_pads: Option<JoinedPads>,
    #[serde(default)]
    one_way_sense: Option<Behaviour>,
    #[serde(default, rename = "gpio_limit")]
    gpio_limits: Vec<GpioLimit>,
    #[serde(default)]
    clock_inputs: Option<ClockInputs>,
    #[serde(default)]
    spread_spectrum: Option<SpreadSpectrum>,
    #[serde(default)]
    rail_clamps: Option<RailClamps>,
    #[serde(default, rename = "function_clock")]
    function_clocks: Vec<FunctionClock>,
    #[serde(default)]
    pcie_lanes: Option<PcieLanes>,
    #[serde(default)]
    unbiased_inputs: Option<UnbiasedInputs>,
    #[serde(default, rename = "late_clock")]
    late_clocks: Vec<LateClock>,
}

/// One `[[part.variant]]` table
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VariantTable {
    #[serde(rename = "match")]
    patterns: Vec<String>,
    #[serde(default)]
    figures: BTreeMap<String, Figure>,
    #[serde(default)]
    pads: Option<PadNames>,
    /// Values of the circuit's parameters
    #[serde(default)]
    values: BTreeMap<String, Figure>,
    #[serde(default)]
    light_load_skips: Option<Behaviour>,
}

/// Part numbers of an entry with figures, pads or a light load mode of their own
#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub patterns: Vec<Pattern>,
    pub figures: BTreeMap<String, Figure>,
    /// The pads of its package, in place of the entry's
    pub pads: Option<PadNames>,
    /// Values of the circuit's parameters, in place of the entry's
    pub values: BTreeMap<String, Figure>,
    /// Whether these part numbers leave out pulses at light load, in place of what the entry says
    pub light_load_skips: Option<Behaviour>,
}

/// An entry as its file gives it
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub file: String,
    pub name: String,
    /// The texts of the file's `[docs]`, which name the maker
    pub docs: Vec<String>,
    /// Its own patterns, without those of its variants
    pub patterns: Vec<Pattern>,
    /// Without the circuit and what follows from it while `later` holds the way to them
    data: PartData,
    later: Option<Later>,
    pub variants: Vec<Variant>,
}

/// The data of an entry whose circuit is read when a part of a design first has it: most designs use few of the
/// built-in circuits
#[derive(Clone, Debug)]
struct Later {
    text: &'static str,
    named: fn(&str, &str) -> Option<&'static str>,
    data: OnceLock<PartData>,
}

/// It follows from the text, whether it is read yet or not
impl PartialEq for Later {
    fn eq(&self, other: &Later) -> bool {
        self.text == other.text
    }
}

/// The longest literal prefix among the patterns that fit
fn longest<'a>(patterns: impl IntoIterator<Item = &'a Pattern>, number: &str) -> Option<usize> {
    patterns
        .into_iter()
        .filter(|p| p.matches(number))
        .map(|p| p.literal)
        .max()
}

impl Entry {
    /// Every pattern that brings a part to this entry: its own and those of its variants
    pub fn all_patterns(&self) -> impl Iterator<Item = &Pattern> {
        self.patterns
            .iter()
            .chain(self.variants.iter().flat_map(|v| &v.patterns))
    }

    /// What the entry says of the part, with its circuit
    pub fn data(&self) -> &PartData {
        let Some(later) = &self.later else {
            return &self.data;
        };
        later.data.get_or_init(|| {
            let named = |circuit: &str| (later.named)(&self.file, circuit);
            // A test reads every built-in file whole, so that none has a mistake here
            let file = (self.file.as_str(), Origin::BuiltIn);
            let entries = read(file, later.text, &named, &mut Vec::new());
            let whole = entries.into_iter().find(|e| e.name == self.name);
            whole.map_or_else(|| self.data.clone(), |e| e.data)
        })
    }

    /// The data to fill in, of an entry that is being read
    pub(super) fn data_mut(&mut self) -> &mut PartData {
        &mut self.data
    }

    /// Whether the entry holds a circuit
    pub fn has_circuit(&self) -> bool {
        self.later.is_some() || self.data.circuit.is_some()
    }

    /// The longest literal prefix the entry matches a part number with
    pub fn matches(&self, number: &str) -> Option<usize> {
        longest(self.all_patterns(), number)
    }

    /// The data of a part number: the entry's, with the figures and pads of the variant that matches it best laid over;
    /// two variants that match equally well give none of theirs
    pub fn data_of(&self, number: &str) -> PartData {
        let mut data = self.data().clone();
        let fits: Vec<(usize, &Variant)> = self
            .variants
            .iter()
            .filter_map(|v| Some((longest(&v.patterns, number)?, v)))
            .collect();
        let best = fits.iter().map(|(literal, _)| *literal).max();
        let mut best = fits.iter().filter(|(literal, _)| Some(*literal) == best);
        if let (Some((_, variant)), None) = (best.next(), best.next()) {
            data.figures.extend(variant.figures.clone());
            if variant.pads.is_some() {
                data.pads.clone_from(&variant.pads);
            }
            if variant.light_load_skips.is_some() {
                data.light_load_skips.clone_from(&variant.light_load_skips);
            }
            if let Some(circuit) = data.circuit.as_ref().filter(|_| !variant.values.is_empty()) {
                data.circuit = Some(Arc::new(circuit.with_values(&variant.values)));
            }
        }
        let applies = |patterns: &[String]| {
            let fits = |text: &String| Pattern::parse(text).is_ok_and(|p| p.matches(number));
            patterns.is_empty() || patterns.iter().any(fits)
        };
        data.errata.retain(|e| applies(&e.patterns));
        data.precision = data.precision.filter(|p| applies(&p.patterns));
        data.markings.retain(|m| applies(&m.patterns));
        data.supply_ramp.retain(|r| applies(&r.patterns));
        data.unused_supplies.retain(|s| applies(&s.patterns));
        data.gpio_limits.retain(|g| applies(&g.patterns));
        data.late_clocks.retain(|c| applies(&c.patterns));
        data.spread_spectrum = data.spread_spectrum.filter(|s| applies(&s.patterns));
        data
    }
}

/// Reads one file: its good entries, and an error for each entry or key that is not. `named` gives the text of a circuit
/// file by the name that an entry has for it. The origin says whether its scripts run: only a caller that takes the text
/// from this program itself says that it is built in.
pub fn read<'t>(
    file: (&str, Origin),
    text: &'t str,
    named: &dyn Fn(&str) -> Option<&'t str>,
    errors: &mut Vec<PartFileError>,
) -> Vec<Entry> {
    read_with(file, text, errors, &|parts| {
        let has_circuit = parts.iter().any(|part| part.get("circuit").is_some());
        has_circuit.then(|| Source::new(text, named))
    })
}

/// [`read`] for a built-in file: the circuit of an entry is read when [`Entry::data`] is first asked for. `named` gives
/// the text of a circuit file by the part file and the name.
pub fn read_builtin(
    file: &str,
    text: &'static str,
    named: fn(&str, &str) -> Option<&'static str>,
    errors: &mut Vec<PartFileError>,
) -> Vec<Entry> {
    let mut with_circuit: Vec<String> = Vec::new();
    let found = RefCell::new(&mut with_circuit);
    let mut entries = read_with((file, Origin::BuiltIn), text, errors, &|parts| {
        let own = parts.iter().filter(|part| part.get("circuit").is_some());
        let names = own.filter_map(|part| part.get("name").and_then(Value::as_str));
        found.borrow_mut().extend(names.map(str::to_owned));
        None
    });
    for entry in &mut entries {
        if with_circuit.contains(&entry.name) {
            entry.later = Some(Later {
                text,
                named,
                data: OnceLock::new(),
            });
        }
    }
    entries
}

/// Reads one file with the circuits that `circuits` finds for its `[[part]]` tables; without any they are left out
fn read_with<'a, 't: 'a>(
    (file, origin): (&str, Origin),
    text: &str,
    errors: &mut Vec<PartFileError>,
    circuits: &dyn Fn(&[Value]) -> Option<Source<'a, 't>>,
) -> Vec<Entry> {
    let mut error = |key: &str, message: String| {
        errors.push(PartFileError {
            file: file.to_owned(),
            key: key.to_owned(),
            message,
        });
    };
    let mut table = match text.parse::<toml::Table>() {
        Ok(table) => table,
        Err(e) => {
            let place = e.to_string().lines().next().unwrap_or_default().to_owned();
            error("", format!("{place}: {}", e.message()));
            return Vec::new();
        }
    };
    let docs: BTreeMap<String, String> = match table.remove("docs").map(Value::try_into) {
        Some(Ok(docs)) => docs,
        Some(Err(e)) => {
            error("docs", one_line(&e));
            return Vec::new();
        }
        None => BTreeMap::new(),
    };
    let parts = match table.remove("part") {
        Some(Value::Array(parts)) => parts,
        Some(_) => {
            error("part", "expected `[[part]]` tables".to_owned());
            Vec::new()
        }
        None => {
            error("part", "the file has no `[[part]]`".to_owned());
            Vec::new()
        }
    };
    for key in table.keys() {
        error(
            key,
            "unknown key: a part file has `docs` and `part`".to_owned(),
        );
    }
    let circuits = circuits(&parts);
    let mut out: Vec<Entry> = Vec::new();
    for (i, value) in parts.into_iter().enumerate() {
        let name = value.get("name").and_then(Value::as_str);
        let key = name.map_or_else(|| format!("part[{i}]"), |n| format!("part.{n}"));
        let pin_tables = pin_merge::tables(&value);
        let circuit = value
            .get("circuit")
            .zip(circuits.as_ref())
            .map(|(value, circuits)| circuits.of(i, value));
        let part: PartTable = match value.try_into() {
            Ok(part) => part,
            Err(e) => {
                error(&key, one_line(&e));
                continue;
            }
        };
        if out.iter().any(|e| e.name == part.name) {
            error(&key, "a second entry of this name".to_owned());
            continue;
        }
        let mut problems = Problems {
            docs: &docs,
            origin,
            found: Vec::new(),
        };
        let mut entry = problems.entry(file, part, &pin_tables);
        if let Some(circuit) = circuit {
            problems.circuit(circuit, &mut entry);
        }
        if problems.found.is_empty() {
            out.push(entry);
        }
        for (at, message) in problems.found {
            error(&format!("{key}.{at}"), message);
        }
    }
    out
}

/// An error of a value on one line, with the key TOML names on a line of its own
fn one_line(e: &toml::de::Error) -> String {
    e.to_string().lines().collect::<Vec<_>>().join(" ")
}

/// What is wrong with an entry, by key
pub(super) struct Problems<'a> {
    docs: &'a BTreeMap<String, String>,
    pub(super) origin: Origin,
    found: Vec<(String, String)>,
}

impl Problems<'_> {
    pub(super) fn add(&mut self, key: impl Into<String>, message: impl Into<String>) {
        self.found.push((key.into(), message.into()));
    }

    fn entry(&mut self, file: &str, part: PartTable, pin_tables: &[toml::Table]) -> Entry {
        if part.name.trim().is_empty() {
            self.add("name", "empty");
        }
        if part.patterns.is_empty() && part.variants.is_empty() {
            self.add("match", "no pattern: the entry matches no part");
        }
        let patterns = self.patterns("match", &part.patterns);
        let class = part.class.as_deref().and_then(|text| self.class(text));
        self.figures("figures", &part.figures);
        for (i, pin) in part.pins.iter().enumerate() {
            self.pin(&format!("pin[{i}]"), pin);
        }
        if let Some(pads) = &part.pads {
            self.pad_names("pads", pads);
        }
        let pins = pin_merge::merge(pin_tables).unwrap_or_else(|mistakes| {
            self.found.extend(mistakes);
            Vec::new()
        });
        for (i, required) in part.required.iter().enumerate() {
            self.required(&format!("required[{i}]"), required);
        }
        for (i, supply) in part.unused_supplies.iter().enumerate() {
            self.unused_supply(&format!("unused_supply[{i}]"), supply);
        }
        for (i, selection) in part.output_select.iter().enumerate() {
            self.selection(&format!("output_select[{i}]"), selection);
        }
        for (i, exclusive) in part.exclusive.iter().enumerate() {
            let key = format!("exclusive[{i}]");
            if exclusive.peripherals.len() < 2
                || exclusive.peripherals.iter().any(|p| p.trim().is_empty())
            {
                self.add(format!("{key}.peripherals"), "fewer than two names");
            }
            if exclusive.share.trim().is_empty() {
                self.add(format!("{key}.share"), "empty");
            }
            self.doc(&key, &exclusive.doc);
        }
        for (name, stated) in &part.passive {
            let key = format!("passive.{name}");
            match PassiveParam::from_name(name) {
                None => self.add(key.as_str(), "unknown parameter"),
                Some(param) => {
                    if let Err(e) = param.check(stated.is.clone()) {
                        self.add(key.as_str(), e);
                    }
                }
            }
            self.doc(&key, &stated.doc);
        }
        if let Some(curve) = &part.bias {
            self.bias(curve);
        }
        if let Some(i2c) = &part.i2c {
            self.i2c("i2c", i2c);
        }
        if let Some(driver) = &part.gate_driver {
            self.gate_driver("gate_driver", driver);
        }
        if let Some(gauge) = &part.fuel_gauge {
            self.fuel_gauge("fuel_gauge", gauge);
        }
        if let Some(limit) = &part.current_limit {
            self.current_limit("current_limit", limit);
        }
        if let Some(curve) = &part.pulse_power {
            self.pulse_power(curve);
        }
        if let Some(detect) = &part.card_detect {
            if detect.pads == 0 {
                self.add("card_detect.pads", "the contact has no pad");
            }
            self.doc("card_detect", &detect.doc);
        }
        if let Some(radio) = &part.radio {
            self.names("radio.ports", &radio.ports);
            self.doc("radio", &radio.doc);
        }
        self.supplies(&part);
        self.supply_limits(&part);
        self.ethernet(&part);
        self.errata(&part.errata);
        if let Some(precision) = &part.precision {
            self.patterns("precision.match", &precision.patterns);
            self.doc("precision", &precision.doc);
        }
        self.config_pins(&part.config_pins);
        if let Some(hub) = &part.usb_hub {
            self.usb_hub(hub);
        }
        self.rom_interfaces(&part.rom_interfaces);
        self.flyback(&part);
        if let Some(modes) = &part.config_modes {
            self.config_modes(modes);
        }
        self.io_banks(&part.io_banks);
        self.markings(&part.markings);
        self.clocks_and_lines(&part);
        if let Some(device) = &part.one_wire {
            self.one_wire("one_wire", device);
        }
        for (i, coil) in part.coils.iter().enumerate() {
            let key = format!("coil[{i}]");
            self.pads(&format!("{key}.pads"), &coil.pads);
            self.figure(&format!("{key}.ohms"), &coil.ohms);
        }
        self.contacts(&part.contacts, &part.contact_loads);
        for (i, channel) in part.optocouplers.iter().enumerate() {
            let key = format!("optocoupler[{i}]");
            self.pads(&format!("{key}.led"), &channel.led);
            if let Some(transistor) = &channel.transistor {
                self.pads(&format!("{key}.transistor"), transistor);
            }
            self.doc(&key, &channel.doc);
        }
        if let Some(joined) = &part.joined_pads {
            self.joined_pads("joined_pads", joined);
        }
        if let Some(one_way) = &part.one_way_sense {
            self.doc("one_way_sense", &one_way.doc);
        }
        for (i, direction) in part.directions.iter().enumerate() {
            let key = format!("direction[{i}]");
            self.names(&format!("{key}.channels"), &direction.channels);
            self.names(&format!("{key}.pins"), &direction.pins);
            self.doc(&key, &direction.doc);
        }
        let variants = part
            .variants
            .into_iter()
            .enumerate()
            .map(|(i, v)| {
                let key = format!("variant[{i}]");
                if v.patterns.is_empty() {
                    self.add(format!("{key}.match"), "no pattern");
                }
                self.figures(&format!("{key}.figures"), &v.figures);
                if let Some(pads) = &v.pads {
                    self.pad_names(&format!("{key}.pads"), pads);
                }
                for (name, value) in &v.values {
                    self.figure(&format!("{key}.values.{name}"), value);
                }
                if let Some(skips) = &v.light_load_skips {
                    self.doc(&format!("{key}.light_load_skips"), &skips.doc);
                }
                let says_nothing = v.figures.is_empty()
                    && v.pads.is_none()
                    && v.values.is_empty()
                    && v.light_load_skips.is_none();
                if says_nothing {
                    self.add(
                        key.as_str(),
                        "none of `figures`, `pads`, `values` and `light_load_skips`",
                    );
                }
                Variant {
                    patterns: self.patterns(&format!("{key}.match"), &v.patterns),
                    figures: v.figures,
                    pads: v.pads,
                    values: v.values,
                    light_load_skips: v.light_load_skips,
                }
            })
            .collect();
        Entry {
            file: file.to_owned(),
            name: part.name,
            docs: self.docs.values().cloned().collect(),
            patterns,
            later: None,
            data: PartData {
                circuit: None,
                pads: part.pads,
                class,
                figures: part.figures,
                pins,
                required: part.required,
                output_select: part.output_select,
                reverse_blocked: part.reverse_blocked,
                load_disconnect: part.load_disconnect,
                light_load_skips: part.light_load_skips,
                i2c_stretch_unsupported: part.i2c_stretch_unsupported,
                supply_order: part.supply_order,
                exclusive: part.exclusive,
                passive: part.passive,
                bias: part.bias,
                errata: part.errata,
                config_pins: part.config_pins,
                usb_hub: part.usb_hub,
                rom_interfaces: part.rom_interfaces,
                config_modes: part.config_modes,
                io_banks: part.io_banks,
                precision: part.precision,
                markings: part.markings,
                i2c: part.i2c,
                gate_driver: part.gate_driver,
                fuel_gauge: part.fuel_gauge,
                current_limit: part.current_limit,
                pulse_power: part.pulse_power,
                card_detect: part.card_detect,
                radio: part.radio,
                ethernet_phy: part.ethernet_phy,
                magnetics: part.magnetics,
                clock_outputs: part.clock_outputs,
                powered_device: part.powered_device,
                one_wire: part.one_wire,
                coils: part.coils,
                optocouplers: part.optocouplers,
                directions: part.directions,
                transformer: part.transformer,
                primary_sense: part.primary_sense,
                any_supply_order: part.any_supply_order,
                contacts: part.contacts,
                contact_loads: part.contact_loads,
                supervisor: part.supervisor,
                supply_relation: part.supply_relation,
                supply_ramp: part.supply_ramp,
                function_supply: part.function_supply,
                output_ramp: part.output_ramp,
                unused_supplies: part.unused_supplies,
                boot_ends_continuous_read: part.boot_ends_continuous_read,
                joined_pads: part.joined_pads,
                one_way_sense: part.one_way_sense,
                gpio_limits: part.gpio_limits,
                clock_inputs: part.clock_inputs,
                spread_spectrum: part.spread_spectrum,
                rail_clamps: part.rail_clamps,
                function_clocks: part.function_clocks,
                pcie_lanes: part.pcie_lanes,
                unbiased_inputs: part.unbiased_inputs,
                late_clocks: part.late_clocks,
            },
            variants,
        }
    }

    /// A curve from 0 V up that does not rise by more than a little above the nominal value
    fn bias(&mut self, curve: &BiasCurve) {
        let volts = curve.left.iter().map(|p| p[0]);
        if curve.left.len() < 2
            || curve.left[0][0] != 0.0
            || !volts.clone().zip(volts.skip(1)).all(|(a, b)| a < b)
        {
            self.add("bias.left", "points from 0 V up, two at least");
        }
        if !curve.left.iter().all(|p| p[1] > 0.0 && p[1] <= 1.2) {
            self.add("bias.left", "each fraction left is above 0 and at most 1.2");
        }
        self.doc("bias", &curve.doc);
    }

    fn class(&mut self, text: &str) -> Option<PartClass> {
        let class = PartClass::stated(text);
        if class.is_none() {
            let known: Vec<String> = PartClass::stated_classes().map(|c| c.describe()).collect();
            self.add(
                "class",
                format!("unknown class `{text}`, known are {}", known.join(", ")),
            );
        }
        class
    }

    fn patterns(&mut self, key: &str, texts: &[String]) -> Vec<Pattern> {
        let mut out = Vec::new();
        for text in texts {
            match Pattern::parse(text) {
                Ok(p) => out.push(p),
                Err(e) => self.add(key, format!("`{text}`: {e}")),
            }
        }
        out
    }

    fn figures(&mut self, key: &str, figures: &BTreeMap<String, Figure>) {
        for (name, figure) in figures {
            let key = format!("{key}.{name}");
            self.figure(&key, figure);
            let Some(known) = FIGURES.iter().find(|f| f.key == name) else {
                self.add(key, "unknown figure");
                continue;
            };
            let missing = match known.bound {
                Bound::Any => None,
                Bound::Min => figure.min.is_none().then_some("min"),
                Bound::Max => figure.max.is_none().then_some("max"),
            };
            if let Some(missing) = missing {
                self.add(key, format!("this figure is given as `{missing}`"));
            }
        }
    }

    /// A value given, finite, in order, with its document
    pub(super) fn figure(&mut self, key: &str, figure: &Figure) {
        let given: Vec<f64> = [figure.min, figure.typ, figure.max]
            .into_iter()
            .flatten()
            .collect();
        if given.is_empty() {
            self.add(key, "none of `min`, `typ` and `max`");
        }
        if given.iter().any(|v| !v.is_finite()) {
            self.add(key, "not a finite number");
        }
        if given.windows(2).any(|w| w[0] > w[1]) {
            self.add(key, "`min`, `typ` and `max` out of order");
        }
        self.doc(key, &figure.doc);
    }

    fn names(&mut self, key: &str, names: &[String]) {
        if names.is_empty() || names.iter().any(|n| n.trim().is_empty()) {
            self.add(key, "a pin name is missing or empty");
        }
    }

    /// A name for each pad, by its number
    fn pad_names(&mut self, key: &str, pads: &PadNames) {
        let empty = |text: &String| text.trim().is_empty();
        if pads.names.is_empty() || pads.names.iter().any(|(n, name)| empty(n) || empty(name)) {
            self.add(
                format!("{key}.names"),
                "a pad number or a name is missing or empty",
            );
        }
        self.doc(key, &pads.doc);
    }

    /// Two pads at least in each group, and no pad in two
    fn joined_pads(&mut self, key: &str, joined: &JoinedPads) {
        let few =
            |group: &Vec<String>| group.len() < 2 || group.iter().any(|p| p.trim().is_empty());
        if joined.groups.is_empty() || joined.groups.iter().any(few) {
            self.add(format!("{key}.groups"), "a group of fewer than two pads");
        }
        let mut pads: Vec<&String> = joined.groups.iter().flatten().collect();
        pads.sort();
        if pads.windows(2).any(|w| w[0] == w[1]) {
            self.add(format!("{key}.groups"), "a pad is given twice");
        }
        self.doc(key, &joined.doc);
    }

    /// Two different pad numbers
    fn pads(&mut self, key: &str, pads: &[String; 2]) {
        if pads.iter().any(|p| p.trim().is_empty()) {
            self.add(key, "a pad number is empty");
        } else if pads[0] == pads[1] {
            self.add(key, "one pad for both ends");
        }
    }

    /// The poles of a relay, each with a throw of its own pad, and the loads they are rated for
    fn contacts(&mut self, contacts: &[ContactData], loads: &[ContactLoad]) {
        for (i, contact) in contacts.iter().enumerate() {
            let key = format!("contact[{i}]");
            let throws = [&contact.normally_open, &contact.normally_closed];
            let pads: Vec<&str> = std::iter::once(&contact.common)
                .chain(throws.into_iter().flatten())
                .map(String::as_str)
                .collect();
            if pads.iter().any(|p| p.trim().is_empty()) {
                self.add(key.as_str(), "a pad number is empty");
            } else if pads.len() < 2 {
                self.add(
                    key.as_str(),
                    "neither `normally_open` nor `normally_closed`",
                );
            } else if (1..pads.len()).any(|n| pads[n..].contains(&pads[n - 1])) {
                self.add(key.as_str(), "one pad for two contacts");
            }
            self.doc(&key, &contact.doc);
        }
        for (i, load) in loads.iter().enumerate() {
            let key = format!("contact_load[{i}]");
            if ![load.volts, load.amperes]
                .iter()
                .all(|v| v.is_finite() && *v > 0.0)
            {
                self.add(key.as_str(), "`volts` and `amperes` are above 0");
            }
            self.doc(&key, &load.doc);
        }
    }

    fn pin(&mut self, key: &str, pin: &PinData) {
        self.names(&format!("{key}.names"), &pin.names);
        if pin.supply.as_ref().is_some_and(|s| s.trim().is_empty()) {
            self.add(format!("{key}.supply"), "empty");
        }
        // Levels of different kinds are compared at a supply every logic part takes
        let at = |level: Option<erc_model::part_data::Level>| level?.volts(Some(3.3));
        if let (Some(vil), Some(vih)) = (at(pin.vil), at(pin.vih))
            && vil > vih
        {
            self.add(format!("{key}.vil"), "above `vih`");
        }
        for (name, amps) in [
            ("leakage", pin.leakage),
            ("sink_current", pin.sink_current),
            ("current_max", pin.current_max),
            ("leakage_hot", pin.leakage_hot),
        ] {
            if amps.is_some_and(|a| !a.is_finite() || a <= 0.0) {
                self.add(format!("{key}.{name}"), "not a current above zero");
            }
        }
        self.input_limits(key, pin);
        for (name, amps) in [
            ("source_current", &pin.source_current),
            ("backup_current", &pin.backup_current),
        ] {
            let Some(amps) = amps else {
                continue;
            };
            let key = format!("{key}.{name}");
            self.figure(&key, amps);
            let given = [amps.min, amps.typ, amps.max];
            if given.into_iter().flatten().any(|a| a <= 0.0) {
                self.add(key, "not a current above zero");
            }
        }
        if pin.ramp_end.is_some_and(|v| !v.is_finite() || v <= 0.0) {
            self.add(format!("{key}.ramp_end"), "not a voltage above zero");
        }
        if let Some(pull) = &pin.pull {
            self.doc(&format!("{key}.pull"), &pull.doc);
            if let Some(ohms) = &pull.ohms {
                self.figure(&format!("{key}.pull.ohms"), ohms);
            }
        }
        if let Some(strap) = &pin.strap {
            self.windows(&format!("{key}.strap.windows"), &strap.windows);
            if strap
                .wrong
                .as_ref()
                .is_some_and(|w| w.effect.trim().is_empty())
            {
                self.add(format!("{key}.strap.wrong.effect"), "empty");
            }
            let fuse = strap.wrong.as_ref().and_then(|w| w.overridden_by.as_ref());
            if fuse.is_some_and(|fuse| fuse.trim().is_empty()) {
                self.add(format!("{key}.strap.wrong.overridden_by"), "empty");
            }
        }
        if let Some(hold) = &pin.reset_hold {
            let key = format!("{key}.reset_hold");
            let given = [hold.seconds, hold.released_at];
            if given.iter().any(|v| !v.is_finite() || *v <= 0.0) {
                self.add(&key, "not a time and a voltage above zero");
            }
            self.doc(&key, &hold.doc);
        }
        if let Some(input) = &pin.lvds_input {
            if input.pair.trim().is_empty() {
                self.add(
                    format!("{key}.lvds_input.pair"),
                    "a pin name is missing or empty",
                );
            }
            if let Some(ohms) = &input.termination {
                self.figure(&format!("{key}.lvds_input.termination"), ohms);
            }
        }
        if pin
            .flash_port
            .as_ref()
            .is_some_and(|f| f.port.trim().is_empty())
        {
            self.add(format!("{key}.flash_port.port"), "empty");
        }
        if let Some(condition) = &pin.jtag_level_if {
            if condition.trim().is_empty() {
                self.add(format!("{key}.jtag_level_if"), "empty");
            }
            if pin.jtag_level.is_none() {
                self.add(format!("{key}.jtag_level_if"), "without `jtag_level`");
            }
        }
        self.doc(key, &pin.doc);
    }

    /// Edges slower than no time at all, and the currents of a bus-hold circuit, which grow with the supply
    fn input_limits(&mut self, key: &str, pin: &PinData) {
        for (name, limit) in [
            ("edge_time_max", pin.edge_time_max),
            ("edge_rate_max", pin.edge_rate_max),
        ] {
            if limit.is_some_and(|t| !t.is_finite() || t <= 0.0) {
                self.add(format!("{key}.{name}"), "not a time above zero");
            }
        }
        let above_zero = |v: f64| v.is_finite() && v > 0.0;
        let rates = &pin.edge_rates;
        if !rates
            .iter()
            .all(|row| above_zero(row.from) && above_zero(row.rate))
        {
            self.add(
                format!("{key}.edge_rates"),
                "not a voltage and a rate above zero",
            );
        }
        if rates.windows(2).any(|w| w[0].from >= w[1].from) {
            self.add(format!("{key}.edge_rates"), "not lowest supply first");
        }
        if !rates.is_empty() && pin.edge_rate_max.is_some() {
            self.add(
                format!("{key}.edge_rates"),
                "edge_rate_max gives one limit for every supply",
            );
        }
        if !pin
            .bus_hold
            .iter()
            .all(|row| above_zero(row.supply) && above_zero(row.amps))
        {
            self.add(
                format!("{key}.bus_hold"),
                "not a voltage and a current above zero",
            );
        }
        if pin.bus_hold.windows(2).any(|w| w[0].supply >= w[1].supply) {
            self.add(format!("{key}.bus_hold"), "not lowest supply first");
        }
        let empty = |name: &String| name.trim().is_empty();
        if pin.adc_reference.as_ref().is_some_and(empty) {
            self.add(format!("{key}.adc_reference"), "a pin name is empty");
        }
        let is_length = |seconds: f64| seconds.is_finite() && seconds > 0.0;
        if pin
            .power_up_glitch
            .as_ref()
            .is_some_and(|g| !is_length(g.seconds))
        {
            self.add(
                format!("{key}.power_up_glitch"),
                "seconds is not above zero",
            );
        }
    }

    /// Named pins, and a current and a voltage above zero
    fn one_wire(&mut self, key: &str, device: &OneWire) {
        for (name, pin) in [
            ("data", Some(&device.data)),
            ("supply", device.supply.as_ref()),
        ] {
            if pin.is_some_and(|p| p.trim().is_empty()) {
                self.add(format!("{key}.{name}"), "a pin name is missing or empty");
            }
        }
        for (name, value) in [("current", device.current), ("volts_min", device.volts_min)] {
            if !value.is_finite() || value <= 0.0 {
                self.add(format!("{key}.{name}"), "not above zero");
            }
        }
        self.doc(key, &device.doc);
    }

    /// Shares of the supply, lowest first and apart
    fn windows(&mut self, key: &str, windows: &[StrapWindow]) {
        if !windows
            .iter()
            .all(|w| w.min >= 0.0 && w.max <= 1.0 && w.min < w.max)
        {
            self.add(key, "a window is not a range of shares of the supply");
        }
        if windows.windows(2).any(|w| w[0].max >= w[1].min) {
            self.add(key, "the windows overlap or are not lowest first");
        }
    }

    /// Named pins with a rule each, and resistances above zero
    fn config_pins(&mut self, config: &[ConfigPins]) {
        for (i, group) in config.iter().enumerate() {
            let key = format!("config_pins[{i}]");
            self.names(&format!("{key}.pins"), &group.pins);
            if group.pull.is_none() && group.pull_down_max.is_none() {
                self.add(&*key, "neither `pull` nor `pull_down_max`");
            }
            if group
                .pull_down_max
                .is_some_and(|m| !m.is_finite() || m <= 0.0)
            {
                self.add(
                    format!("{key}.pull_down_max"),
                    "not a resistance above zero",
                );
            }
            self.doc(&key, &group.doc);
        }
    }

    /// A flash's chip select, and named modes that each read at least one pin, no pin both high and low
    fn config_modes(&mut self, modes: &erc_model::part_data::ConfigModes) {
        self.names(
            "config_modes.flash_select",
            std::slice::from_ref(&modes.flash_select),
        );
        if modes
            .against_open_max
            .is_some_and(|m| !m.is_finite() || m <= 0.0)
        {
            self.add(
                "config_modes.against_open_max",
                "not a resistance above zero",
            );
        }
        if modes.modes.is_empty() {
            self.add("config_modes.mode", "no mode");
        }
        for (i, mode) in modes.modes.iter().enumerate() {
            let key = format!("config_modes.mode[{i}]");
            if mode.name.trim().is_empty() {
                self.add(format!("{key}.name"), "empty");
            }
            let read: Vec<String> = mode.high.iter().chain(&mode.low).cloned().collect();
            self.names(&key, &read);
            if mode.high.iter().any(|pin| mode.low.contains(pin)) {
                self.add(&*key, "a pin is both high and low");
            }
            if !mode.flash_data.is_empty() {
                self.names(&format!("{key}.flash_data"), &mode.flash_data);
            }
        }
        self.doc("config_modes", &modes.doc);
    }

    /// A named supply, and ranges that run upwards and share no pin
    fn io_banks(&mut self, banks: &[erc_model::part_data::IoBank]) {
        let mut seen: Vec<&erc_model::part_data::PinRange> = Vec::new();
        for (i, bank) in banks.iter().enumerate() {
            let key = format!("io_bank[{i}]");
            self.names(&format!("{key}.supply"), std::slice::from_ref(&bank.supply));
            if bank.pins.is_empty() {
                self.add(format!("{key}.pins"), "empty");
            }
            for range in &bank.pins {
                if range.prefix.trim().is_empty() || range.first > range.last {
                    self.add(
                        format!("{key}.pins"),
                        "a range needs a prefix, and `first` up to `last`",
                    );
                }
                if seen.iter().any(|other| {
                    other.prefix == range.prefix
                        && other.first <= range.last
                        && range.first <= other.last
                }) {
                    self.add(format!("{key}.pins"), "a pin is in two ranges");
                }
                seen.push(range);
            }
            self.doc(&key, &bank.doc);
        }
    }

    /// Named pins, and a strap pin that is one of the mode pins
    fn usb_hub(&mut self, hub: &UsbHub) {
        self.names("usb_hub.upstream", &hub.upstream);
        for (name, pins) in [("mode", &hub.mode), ("non_removable", &hub.non_removable)] {
            if !pins.is_empty() {
                self.names(&format!("usb_hub.{name}"), pins);
            }
        }
        for port in &hub.ports {
            self.names("usb_hub.ports", port);
        }
        if hub
            .bus_powered_when_high
            .as_ref()
            .is_some_and(|pin| !hub.mode.contains(pin))
        {
            self.add("usb_hub.bus_powered_when_high", "not a pin of `mode`");
        }
        if let Some(charging) = &hub.charging {
            self.names("usb_hub.charging.pins", &charging.pins);
            if charging.pins.len() != hub.ports.len() {
                self.add("usb_hub.charging.pins", "not one for each port");
            }
            if !charging.amps.is_finite() || charging.amps <= 0.0 {
                self.add("usb_hub.charging.amps", "not a current above zero");
            }
            self.doc("usb_hub.charging", &charging.doc);
        }
        if !hub.power_when_high.is_empty() {
            self.names("usb_hub.power_when_high", &hub.power_when_high);
            if hub.power_when_high.len() != hub.ports.len() {
                self.add("usb_hub.power_when_high", "not one for each port");
            }
        }
        self.names(
            "usb_hub.vbus_detect",
            std::slice::from_ref(&hub.vbus_detect),
        );
        match &hub.straps_when_low {
            Some(pin) if !hub.mode.contains(pin) => {
                self.add("usb_hub.straps_when_low", "not a pin of `mode`");
            }
            None if !hub.non_removable.is_empty() => {
                self.add("usb_hub.straps_when_low", "missing beside `non_removable`");
            }
            _ => {}
        }
        self.doc("usb_hub", &hub.doc);
    }

    /// Named interfaces, and driven pins that are pins of theirs
    fn rom_interfaces(&mut self, interfaces: &[RomInterface]) {
        for (i, interface) in interfaces.iter().enumerate() {
            let key = format!("rom_interface[{i}]");
            if interface.name.trim().is_empty() {
                self.add(format!("{key}.name"), "empty");
            }
            self.names(&format!("{key}.pins"), &interface.pins);
            if !interface
                .drives_high
                .iter()
                .all(|p| interface.pins.contains(p))
            {
                self.add(format!("{key}.drives_high"), "not a pin of `pins`");
            }
            self.doc(&key, &interface.doc);
        }
    }

    /// Named pins, patterns that read, and texts for the finding
    fn markings(&mut self, markings: &[Marking]) {
        for (i, marking) in markings.iter().enumerate() {
            let key = format!("marking[{i}]");
            if marking.codes.is_empty() || marking.codes.iter().any(|c| c.trim().is_empty()) {
                self.add(format!("{key}.codes"), "a code is missing or empty");
            }
            self.patterns(&format!("{key}.match"), &marking.patterns);
            self.doc(&key, &marking.doc);
        }
    }

    /// The pins that are no plain GPIOs, the clock pins of an FPGA, the spread spectrum of a clock source, the
    /// diodes of an ESD array and the crystals that a function needs: named pins, patterns that read, and as many levels
    /// as pins
    fn clocks_and_lines(&mut self, part: &PartTable) {
        for (i, limit) in part.gpio_limits.iter().enumerate() {
            let key = format!("gpio_limit[{i}]");
            self.names(&format!("{key}.names"), &limit.names);
            self.patterns(&format!("{key}.match"), &limit.patterns);
            self.doc(&key, &limit.doc);
        }
        if let Some(inputs) = &part.clock_inputs {
            self.names("clock_inputs.marks", &inputs.marks);
            self.names("clock_inputs.io", &inputs.io);
            self.doc("clock_inputs", &inputs.doc);
        }
        if let Some(spread) = &part.spread_spectrum {
            self.names("spread_spectrum.outputs", &spread.outputs);
            self.patterns("spread_spectrum.match", &spread.patterns);
            if let SpreadSetting::Pins { names, on, .. } = &spread.setting {
                self.names("spread_spectrum.setting.names", names);
                if on.is_empty() || on.iter().any(|levels| levels.len() != names.len()) {
                    self.add(
                        "spread_spectrum.setting.on",
                        "not one level for each pin of `names`",
                    );
                }
            }
            self.doc("spread_spectrum", &spread.doc);
        }
        if let Some(clamps) = &part.rail_clamps {
            self.names("rail_clamps.supply", std::slice::from_ref(&clamps.supply));
            self.names("rail_clamps.lines", &clamps.lines);
            self.doc("rail_clamps", &clamps.doc);
        }
        for (i, clock) in part.function_clocks.iter().enumerate() {
            let key = format!("function_clock[{i}]");
            if clock.function.trim().is_empty() {
                self.add(format!("{key}.function"), "empty");
            }
            let is_frequency = |hertz: &f64| hertz.is_finite() && *hertz > 0.0;
            if clock.frequencies.is_empty() || !clock.frequencies.iter().all(is_frequency) {
                self.add(format!("{key}.frequencies"), "not frequencies above zero");
            }
            if !clock.pins.is_empty() {
                self.names(&format!("{key}.pins"), &clock.pins);
            }
            self.doc(&key, &clock.doc);
        }
        if let Some(lanes) = &part.pcie_lanes {
            // 2.5 GT/s is the first rate of PCIe; less is a rate in other units
            if !(lanes.rate_max.is_finite() && lanes.rate_max >= 2.5e9) {
                self.add(
                    "pcie_lanes.rate_max",
                    "not a PCIe rate in transfers per second",
                );
            }
            self.doc("pcie_lanes", &lanes.doc);
        }
        if let Some(inputs) = &part.unbiased_inputs {
            let names: Vec<String> = inputs.pairs.iter().flatten().cloned().collect();
            self.names("unbiased_inputs.pairs", &names);
            if let Some(reference) = &inputs.reference {
                self.names("unbiased_inputs.reference", std::slice::from_ref(reference));
            }
            self.doc("unbiased_inputs", &inputs.doc);
        }
        for (i, clock) in part.late_clocks.iter().enumerate() {
            let key = format!("late_clock[{i}]");
            self.names(&format!("{key}.outputs"), &clock.outputs);
            self.patterns(&format!("{key}.match"), &clock.patterns);
            self.doc(&key, &clock.doc);
        }
    }

    fn errata(&mut self, errata: &[Erratum]) {
        for (i, erratum) in errata.iter().enumerate() {
            let key = format!("erratum[{i}]");
            for (name, text) in [
                ("id", &erratum.id),
                ("effect", &erratum.effect),
                ("fix", &erratum.fix),
            ] {
                if text.trim().is_empty() {
                    self.add(format!("{key}.{name}"), "empty");
                }
            }
            self.patterns(&format!("{key}.match"), &erratum.patterns);
            let when = format!("{key}.when");
            match &erratum.when {
                ErratumWhen::SwitchedHigh {
                    pins,
                    pull_down_max,
                } => {
                    self.names(&when, pins);
                    if !pull_down_max.is_finite() || *pull_down_max <= 0.0 {
                        self.add(when, "`pull_down_max` is not a resistance above zero");
                    }
                }
                ErratumWhen::BesideCrystal { crystal, signal } => {
                    self.names(&when, crystal);
                    self.names(&when, signal);
                }
                ErratumWhen::BusWithoutHeldReset { bus, reset } => {
                    self.names(&when, bus);
                    self.names(&when, std::slice::from_ref(reset));
                }
                ErratumWhen::I2cController => {}
                ErratumWhen::JtagWithoutReset { reset } => {
                    self.names(&when, std::slice::from_ref(reset));
                }
                ErratumWhen::OwnReferenceBesideSignal { reference, signal } => {
                    self.names(&when, std::slice::from_ref(reference));
                    self.names(&when, signal);
                }
                ErratumWhen::BackupSupply {
                    backup,
                    supply,
                    crystal,
                    shared: _,
                } => {
                    self.names(&when, std::slice::from_ref(backup));
                    self.names(&when, supply);
                    self.names(&when, crystal);
                }
                ErratumWhen::PhyOn { pins } => self.names(&when, pins),
            }
            self.doc(&key, &erratum.doc);
        }
    }

    /// The documents of what a converter does while it is off or idle, and the named pins of each supply order
    fn supplies(&mut self, part: &PartTable) {
        for (key, behaviour) in [
            ("reverse_blocked", &part.reverse_blocked),
            ("load_disconnect", &part.load_disconnect),
            ("light_load_skips", &part.light_load_skips),
            ("i2c_stretch_unsupported", &part.i2c_stretch_unsupported),
            ("any_supply_order", &part.any_supply_order),
            ("boot_ends_continuous_read", &part.boot_ends_continuous_read),
        ] {
            if let Some(behaviour) = behaviour {
                self.doc(key, &behaviour.doc);
            }
        }
        if part.any_supply_order.as_ref().is_some_and(|any| any.is) && !part.supply_order.is_empty()
        {
            self.add("any_supply_order", "not together with supply_order");
        }
        for (i, order) in part.supply_order.iter().enumerate() {
            let key = format!("supply_order[{i}]");
            self.names(&format!("{key}.first"), &order.first);
            self.names(&format!("{key}.then"), &order.then);
            self.doc(&key, &order.doc);
        }
    }

    /// The supervisor, the relations and ramps of the supplies, what functions need of them, and the ramp of an output
    fn supply_limits(&mut self, part: &PartTable) {
        if let Some(supervisor) = &part.supervisor {
            self.names("supervisor.outputs", &supervisor.outputs);
            for (name, pin) in [
                ("sense", &supervisor.sense),
                ("watchdog_input", &supervisor.watchdog_input),
            ] {
                if let Some(pin) = pin {
                    self.names(&format!("supervisor.{name}"), std::slice::from_ref(pin));
                }
            }
            if supervisor.watchdog_off_open && supervisor.watchdog_input.is_none() {
                self.add("supervisor.watchdog_off_open", "without `watchdog_input`");
            }
            self.doc("supervisor", &supervisor.doc);
        }
        for (i, relation) in part.supply_relation.iter().enumerate() {
            let key = format!("supply_relation[{i}]");
            self.names(&format!("{key}.pins"), &relation.pins);
            self.names(&format!("{key}.to"), &relation.to);
            if relation.within.is_some_and(|v| !v.is_finite() || v < 0.0) {
                self.add(format!("{key}.within"), "not a voltage of 0 or more");
            }
            self.doc(&key, &relation.doc);
        }
        for (i, ramp) in part.supply_ramp.iter().enumerate() {
            let key = format!("supply_ramp[{i}]");
            if !ramp.patterns.is_empty() {
                self.patterns(&format!("{key}.match"), &ramp.patterns);
            }
            self.names(&format!("{key}.pins"), &ramp.pins);
            self.positive(&format!("{key}.rate"), &ramp.rate);
            if ramp.rate.min.is_none() && ramp.rate.max.is_none() {
                self.add(format!("{key}.rate"), "neither `min` nor `max`");
            }
        }
        for (i, function) in part.function_supply.iter().enumerate() {
            let key = format!("function_supply[{i}]");
            if function.function.trim().is_empty() {
                self.add(format!("{key}.function"), "empty");
            }
            self.names(&format!("{key}.pins"), &function.pins);
            self.names(&format!("{key}.supplies"), &function.supplies);
            self.positive(&format!("{key}.volts"), &function.volts);
            if function.volts.min.is_none() {
                self.add(format!("{key}.volts"), "this figure is given as `min`");
            }
        }
        if let Some(ramp) = &part.output_ramp {
            self.names("output_ramp.pin", std::slice::from_ref(&ramp.pin));
            for (name, value) in [("open", ramp.open), ("per_farad", ramp.per_farad)] {
                if !value.is_finite() || value <= 0.0 {
                    self.add(format!("output_ramp.{name}"), "not a number above zero");
                }
            }
            self.doc("output_ramp", &ramp.doc);
        }
    }

    /// The figures of a converter's transformer, and the pins and figures of a converter that measures its output there
    fn flyback(&mut self, part: &PartTable) {
        if let Some(transformer) = &part.transformer {
            for (name, figure) in [
                ("primary", &transformer.primary),
                ("ratio", &transformer.ratio),
            ] {
                self.positive(&format!("transformer.{name}"), figure);
            }
        }
        if let Some(sense) = &part.primary_sense {
            for (name, pin) in [
                ("feedback", &sense.feedback),
                ("reference", &sense.reference),
            ] {
                self.names(&format!("primary_sense.{name}"), std::slice::from_ref(pin));
            }
            for (name, figure) in [
                ("vref", &sense.vref),
                ("off_time_min", &sense.off_time_min),
                ("peak_min", &sense.peak_min),
                ("switch_max", &sense.switch_max),
            ] {
                self.positive(&format!("primary_sense.{name}"), figure);
            }
            self.doc("primary_sense", &sense.doc);
        }
    }

    /// A figure whose values are all above zero
    fn positive(&mut self, key: &str, figure: &Figure) {
        self.figure(key, figure);
        let given = [figure.min, figure.typ, figure.max];
        if given.into_iter().flatten().any(|v| v <= 0.0) {
            self.add(key, "not above zero");
        }
    }

    /// Named pins and documents of an Ethernet PHY, its magnetics, a differential clock and a PoE powered device
    fn ethernet(&mut self, part: &PartTable) {
        if let Some(phy) = &part.ethernet_phy {
            self.names("ethernet_phy.lines", &phy.lines);
            if phy.series_outputs.is_empty() == phy.series_resistor.is_some() {
                self.add(
                    "ethernet_phy.series_resistor",
                    "given without `series_outputs`, or missing beside it",
                );
            }
            if let Some(ohms) = &phy.series_resistor {
                self.figure("ethernet_phy.series_resistor", ohms);
            }
            for (name, skew) in [
                ("rgmii_tx_delay", &phy.rgmii_tx_delay),
                ("rgmii_rx_delay", &phy.rgmii_rx_delay),
            ] {
                if let Some(skew) = skew {
                    self.skew(&format!("ethernet_phy.{name}"), skew);
                }
            }
            if let Some(supply) = &phy.tap_supply {
                self.tap_supply(phy.centre_taps, supply);
            }
            self.doc("ethernet_phy", &phy.doc);
        }
        if let Some(magnetics) = &part.magnetics {
            self.names("magnetics.phy_taps", &magnetics.phy_taps);
            for (i, winding) in magnetics.windings.iter().enumerate() {
                let key = format!("magnetics.windings[{i}]");
                self.pads(&format!("{key}.phy"), &winding.phy);
                self.pads(&format!("{key}.cable"), &winding.cable);
            }
            if magnetics
                .termination
                .as_ref()
                .is_some_and(|pad| pad.trim().is_empty())
            {
                self.add("magnetics.termination", "a pad number is empty");
            }
            self.doc("magnetics", &magnetics.doc);
        }
        if let Some(clock) = &part.clock_outputs {
            self.names("clock_outputs.pins", &clock.pins);
            self.doc("clock_outputs", &clock.doc);
        }
        let Some(device) = &part.powered_device else {
            return;
        };
        self.names("powered_device.inputs", &device.inputs);
        self.names(
            "powered_device.output",
            std::slice::from_ref(&device.output),
        );
        for (name, resistor) in [
            ("detection", &device.detection),
            ("classification", &device.classification),
        ] {
            let Some(resistor) = resistor else {
                continue;
            };
            let key = format!("powered_device.{name}");
            self.names(&key, &[resistor.pin.clone(), resistor.to.clone()]);
            self.figure(&format!("{key}.ohms"), &resistor.ohms);
        }
        if let Some(classes) = &device.classes {
            self.poe_classes(classes);
        }
        self.doc("powered_device", &device.doc);
    }

    /// Named supply pins, and a range for any other supply
    fn tap_supply(&mut self, taps: CentreTaps, supply: &TapSupply) {
        let key = "ethernet_phy.tap_supply";
        if taps != CentreTaps::Supply {
            self.add(key, "for centre taps that go to no supply");
        }
        self.names(&format!("{key}.pins"), &supply.pins);
        if let Some(volts) = &supply.volts {
            self.figure(&format!("{key}.volts"), volts);
            if volts.min.is_none() || volts.max.is_none() {
                self.add(format!("{key}.volts"), "`min` and `max` are both needed");
            }
        }
        self.doc(key, &supply.doc);
    }

    /// Each class once, with a resistor and a power above zero where it has one
    fn poe_classes(&mut self, classes: &PoeClasses) {
        let key = "powered_device.classes";
        self.names(key, &[classes.pin.clone(), classes.to.clone()]);
        if classes.rows.is_empty() {
            self.add(format!("{key}.rows"), "no class");
        }
        for (i, row) in classes.rows.iter().enumerate() {
            let key = format!("{key}.rows[{i}]");
            let given = [row.ohms, row.watts];
            if given
                .into_iter()
                .flatten()
                .any(|v| !v.is_finite() || v <= 0.0)
            {
                self.add(&key, "not a value above zero");
            }
            if classes.rows[..i].iter().any(|r| r.class == row.class) {
                self.add(key, "a class listed before");
            }
        }
        self.doc(key, &classes.doc);
    }

    /// Delays from 0 up, each with one list of modes per strap pin
    fn skew(&mut self, key: &str, skew: &RgmiiSkew) {
        if !skew.straps.is_empty() {
            self.names(&format!("{key}.straps"), &skew.straps);
            self.windows(&format!("{key}.windows"), &skew.windows);
        }
        for (i, row) in skew.delays.iter().enumerate() {
            let key = format!("{key}.delays[{i}]");
            if !row.ns.is_finite() || row.ns < 0.0 {
                self.add(format!("{key}.ns"), "not a number from 0");
            }
            if row.modes.len() != skew.straps.len()
                || row
                    .modes
                    .iter()
                    .flatten()
                    .any(|m| *m == 0 || *m > skew.windows.len())
            {
                self.add(
                    format!("{key}.modes"),
                    "one list of modes, counted from 1 up to the number of `windows`, for each pin of `straps`",
                );
            }
        }
        if skew.delays.is_empty() {
            self.add(format!("{key}.delays"), "no delay given");
        }
        self.doc(key, &skew.doc);
    }

    fn unused_supply(&mut self, key: &str, supply: &erc_model::part_data::UnusedSupply) {
        self.names(&format!("{key}.pins"), &supply.pins);
        if !supply.signals.is_empty() {
            self.names(&format!("{key}.signals"), &supply.signals);
        }
        if supply.function.trim().is_empty() {
            self.add(format!("{key}.function"), "no name");
        }
        self.doc(key, &supply.doc);
    }

    fn required(&mut self, key: &str, required: &Required) {
        self.names(&format!("{key}.pins"), &required.pins);
        if let RequiredTo::Pin(name) = &required.to
            && name.trim().is_empty()
        {
            self.add(format!("{key}.to"), "a pin name is missing or empty");
        }
        if let Some(value) = &required.value {
            if required.kind == RequiredKind::Tie {
                self.add(format!("{key}.value"), "a tie has no value");
            }
            self.figure(&format!("{key}.value"), value);
        }
        let judged = matches!(
            required.kind,
            RequiredKind::Capacitor | RequiredKind::Resistor | RequiredKind::Inductor
        );
        if !judged && !required.select.is_empty() {
            self.add(
                format!("{key}.select"),
                "only a capacitor, a resistor or an inductor is selected by its kind",
            );
        }
        for (i, selection) in required.select.iter().enumerate() {
            self.selection(&format!("{key}.select[{i}]"), selection);
        }
        self.doc(key, &required.doc);
    }

    fn selection(&mut self, key: &str, selection: &Selection) {
        if let Some(mistake) = selection.mistake() {
            self.add(key, mistake);
        }
        self.doc(key, &selection.doc);
    }

    /// Named outputs, and a named pin at each end of a bootstrap capacitor
    fn gate_driver(&mut self, key: &str, driver: &GateDriver) {
        self.names(&format!("{key}.outputs"), &driver.outputs);
        for (list, names) in [("on_high", &driver.on_high), ("on_low", &driver.on_low)] {
            if names.iter().any(|name| name.trim().is_empty()) {
                self.add(format!("{key}.{list}"), "a pin name is empty");
            }
        }
        for (i, bootstrap) in driver.bootstraps.iter().enumerate() {
            let key = format!("{key}.bootstrap[{i}]");
            for (end, name) in [("pin", &bootstrap.pin), ("switch", &bootstrap.switch)] {
                if name.trim().is_empty() {
                    self.add(format!("{key}.{end}"), "a pin name is missing or empty");
                }
            }
            self.doc(&key, &bootstrap.doc);
        }
        self.doc(key, &driver.doc);
    }

    /// A named pin at each end of the sense resistor
    fn fuel_gauge(&mut self, key: &str, gauge: &FuelGauge) {
        for (end, name) in [
            ("battery_pin", &gauge.battery_pin),
            ("load_pin", &gauge.load_pin),
        ] {
            if name.trim().is_empty() {
                self.add(format!("{key}.{end}"), "a pin name is missing or empty");
            }
        }
        self.doc(key, &gauge.doc);
    }

    /// A curve with longer and longer pulses that never stands more power
    fn pulse_power(&mut self, curve: &PulsePower) {
        let points = &curve.watts;
        let falls = points
            .iter()
            .zip(points.iter().skip(1))
            .all(|(a, b)| a[0] < b[0] && a[1] >= b[1]);
        if points.len() < 2 || !falls {
            self.add(
                "pulse_power.watts",
                "two points or more, longer pulses with less power",
            );
        }
        if !points.iter().flatten().all(|v| v.is_finite() && *v > 0.0) {
            self.add("pulse_power.watts", "not a number above zero");
        }
        self.doc("pulse_power", &curve.doc);
    }

    /// Named pins, formulas and resistances above zero
    fn current_limit(&mut self, key: &str, limit: &CurrentLimit) {
        let mut pins = vec![("pin", &limit.pin), ("output", &limit.output)];
        if let Some(sense) = &limit.sense {
            pins.extend(sense.pins.iter().map(|name| ("sense.pins", name)));
        }
        for (end, name) in pins {
            if name.trim().is_empty() {
                self.add(format!("{key}.{end}"), "a pin name is missing or empty");
            }
        }
        let formulas = [
            ("min", limit.min.as_ref()),
            ("typ", Some(&limit.typ)),
            ("max", limit.max.as_ref()),
        ];
        let mut numbers: Vec<(&str, f64)> = formulas
            .into_iter()
            .filter_map(|(name, formula)| Some((name, formula?)))
            .flat_map(|(name, f)| [(name, f.amps_at_1k), (name, f.power)])
            .collect();
        numbers.extend(limit.sense.as_ref().map(|s| ("sense.ohms", s.ohms)));
        for (name, number) in numbers {
            if !number.is_finite() || number <= 0.0 {
                self.add(format!("{key}.{name}"), "not a number above zero");
            }
        }
        for (name, figure) in [("range", &limit.range), ("resistor", &limit.resistor)] {
            if let Some(figure) = figure {
                self.figure(&format!("{key}.{name}"), figure);
            }
        }
        self.doc(key, &limit.doc);
    }

    /// Addresses within 7 bits, strap pins with something to add, named channels
    fn i2c(&mut self, key: &str, i2c: &I2cData) {
        for (i, strap) in i2c.straps.iter().enumerate() {
            let key = format!("{key}.strap[{i}]");
            if strap.pin.trim().is_empty() {
                self.add(format!("{key}.pin"), "a pin name is missing or empty");
            }
            if strap.shares().next().is_none() {
                self.add(&*key, "no connection of the pin adds anything");
            }
            if strap
                .resistors
                .iter()
                .any(|r| !r.ohms.is_finite() || r.ohms <= 0.0)
            {
                self.add(format!("{key}.resistors"), "not a resistance above zero");
            }
        }
        let added: u32 = i2c
            .straps
            .iter()
            .filter_map(|s| s.shares().max())
            .map(u32::from)
            .sum();
        if i2c.count == 0 {
            self.add(format!("{key}.count"), "the part answers to no address");
        }
        let last = u32::from(i2c.address) + added + u32::from(i2c.count.saturating_sub(1));
        if last > 0x7F || i2c.shared.iter().any(|a| *a > 0x7F) {
            self.add(
                format!("{key}.address"),
                "above 0x7F: give the 7-bit address",
            );
        }
        if let Some(channels) = &i2c.channels {
            let names: Vec<String> = channels.pins.iter().flatten().cloned().collect();
            self.names(&format!("{key}.channels.pins"), &names);
            self.doc(&format!("{key}.channels"), &channels.doc);
        }
        if let Some(stretches) = &i2c.stretches {
            self.doc(&format!("{key}.stretches"), &stretches.doc);
        }
        self.doc(key, &i2c.doc);
    }

    /// `SLVSAG6D table 6.5 p. 6`: a document of the file's `[docs]`, then the place in it
    pub(super) fn doc(&mut self, key: &str, doc: &str) {
        let mut words = doc.split_whitespace();
        let key = format!("{key}.doc");
        match words.next() {
            None => self.add(key, "no document named"),
            Some(id) if !self.docs.contains_key(id) => {
                self.add(key, format!("document `{id}` is not in `[docs]`"));
            }
            Some(_) if words.next().is_none() => {
                self.add(key, "no table or page after the document");
            }
            Some(_) => {}
        }
    }
}

/// Pairs of patterns, one from each of two entries, that could match one part number equally well
#[cfg(test)]
pub fn ties(entries: &[Entry]) -> BTreeSet<(&str, &str)> {
    let mut out = BTreeSet::new();
    for (i, a) in entries.iter().enumerate() {
        for b in &entries[i + 1..] {
            for p in a.all_patterns() {
                for q in b.all_patterns() {
                    if p.literal == q.literal && p.overlaps(q) {
                        out.insert((p.text.as_str(), q.text.as_str()));
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(file: &str, text: &str, errors: &mut Vec<PartFileError>) -> Vec<Entry> {
        super::read((file, Origin::Project), text, &|_| None, errors)
    }

    use erc_model::part_data::{DetectSwitch, FlashPortLine, RestartPin, SenseLeg, StrapLevel};

    const FILE: &str = r#"
[docs]
DS1 = "Example regulator, rev. A"

[[part]]
name = "EX100"
match = ["EX100*"]

[part.figures]
vin = { min = 2.0, max = 5.5, doc = "DS1 table 1 p. 3" }

[[part.pin]]
names = ["EN"]
vih = { volts = 0.9 }
vil = { volts = 0.4 }
when_open = "forbidden"
doc = "DS1 table 2 p. 4"

[[part.required]]
pins = ["BST"]
kind = "capacitor"
to = { pin = "SW" }
value = { typ = 100e-9, doc = "DS1 table 1 p. 3" }
doc = "DS1 section 7 p. 9"

[[part.variant]]
match = ["EX10033*"]
figures.vout = { typ = 3.3, doc = "DS1 ordering p. 12" }
"#;

    fn errors_of(text: &str) -> (usize, Vec<String>) {
        let mut errors = Vec::new();
        let entries = read("ex.toml", text, &mut errors);
        (
            entries.len(),
            errors.iter().map(ToString::to_string).collect(),
        )
    }

    #[test]
    fn a_flyback_converter_and_its_transformer() {
        let text = |ratio: &str, feedback: &str| {
            format!(
                r#"
[docs]
DS1 = "Example flyback, rev. A"

[[part]]
name = "EX100"
match = ["EX100*"]

[part.transformer]
primary = {{ typ = 40e-6, doc = "DS1 table 1 p. 3" }}
ratio = {{ typ = {ratio}, doc = "DS1 table 1 p. 3" }}

[part.primary_sense]
feedback = "{feedback}"
reference = "RREF"
vref = {{ typ = 1.0, doc = "DS1 p. 3" }}
off_time_min = {{ typ = 350e-9, doc = "DS1 p. 3" }}
peak_min = {{ typ = 0.48, doc = "DS1 p. 3" }}
switch_max = {{ max = 150.0, doc = "DS1 p. 2" }}
doc = "DS1 p. 10"
"#
            )
        };
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text("6.0", "RFB"), &mut errors);
        assert_eq!(errors, []);
        let data = entries[0].data_of("EX100");
        assert_eq!(data.transformer.unwrap().ratio.typ, Some(6.0));
        assert_eq!(data.primary_sense.unwrap().feedback, "RFB");
        let (entries, errors) = errors_of(&text("0.0", ""));
        assert_eq!((entries, errors.len()), (0, 2), "{errors:?}");
    }

    #[test]
    fn an_entry_and_its_variant() {
        let mut errors = Vec::new();
        let entries = read("ex.toml", FILE, &mut errors);
        assert_eq!(errors, []);
        let e = &entries[0];
        assert_eq!((e.name.as_str(), e.file.as_str()), ("EX100", "ex.toml"));
        assert_eq!(e.matches("EX100ADJ"), Some(5));
        assert_eq!(e.matches("EX10033DBVR"), Some(7));
        assert_eq!(e.matches("EX200"), None);
        assert!(!e.data_of("EX100ADJ").figures.contains_key("vout"));
        let data = e.data_of("EX10033DBVR");
        assert_eq!(data.figures["vout"].typ, Some(3.3));
        assert_eq!(data.figures["vin"].max, Some(5.5));
        assert_eq!(data.required[0].to, RequiredTo::Pin("SW".to_owned()));
    }

    #[test]
    fn a_variant_with_a_light_load_mode() {
        let text = FILE.replace(
            "match = [\"EX10033*\"]\n",
            "match = [\"EX10033*\"]\nlight_load_skips = { is = true, doc = \"DS1 p. 9\" }\n",
        );
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let skips = |number: &str| entries[0].data_of(number).light_load_skips.map(|b| b.is);
        assert_eq!(skips("EX10033DBVR"), Some(true));
        assert_eq!(skips("EX100ADJ"), None);
        // Its document is checked like any other
        let (count, errors) = errors_of(&text.replace("DS1 p. 9", "DS2 p. 9"));
        assert_eq!((count, errors.len()), (0, 1), "{errors:?}");
        assert!(
            errors[0].contains("variant[0].light_load_skips.doc"),
            "{errors:?}"
        );
    }

    #[test]
    fn limited_gpios_and_clock_tables() {
        let text = format!(
            "{FILE}\n[part.spread_spectrum]\nsetting = {{ pins = {{ names = [\"S1\", \"S0\"], on = [[\"low\", \"high\"]], \
             open = \"high\" }} }}\noutputs = [\"CLK\"]\nmatch = [\"EX100S*\"]\ndoc = \"DS1 p. 2\"\n\n\
             [part.rail_clamps]\nsupply = \"VBUS\"\nlines = [\"IO1\"]\ndoc = \"DS1 p. 1\"\n\n\
             [part.clock_inputs]\nmarks = [\"MRCC\"]\nio = [\"IO_\"]\nrequired = true\ndoc = \"DS1 p. 1\"\n\n\
             [[part.gpio_limit]]\nnames = [\"IO16\"]\nlimit = \"own_memory\"\nmatch = [\"EX100-N?R2*\"]\n\
             doc = \"DS1 p. 3\"\n\n\
             [[part.gpio_limit]]\nnames = [\"IO34\"]\nlimit = \"input_only\"\ndoc = \"DS1 p. 3\"\n\n\
             [[part.function_clock]]\nfunction = \"USB\"\nfrequencies = [12e6]\npins = [\"DP\"]\n\
             doc = \"DS1 p. 4\"\n\n\
             [part.pcie_lanes]\nrate_max = 8e9\ndoc = \"DS1 p. 1\"\n\n\
             [part.unbiased_inputs]\npairs = [[\"INP\", \"INN\"]]\nreference = \"VREF\"\ndoc = \"DS1 p. 5\"\n\n\
             [[part.late_clock]]\noutputs = [\"CLKOUT\"]\nmatch = [\"EX100-N8*\"]\ndoc = \"DS1 p. 6\"\n"
        );
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let plain = entries[0].data_of("EX100-N4");
        assert_eq!(plain.gpio_limits.len(), 1);
        assert_eq!(plain.gpio_limits[0].names, ["IO34"]);
        assert!(plain.spread_spectrum.is_none());
        assert!(plain.rail_clamps.is_some() && plain.clock_inputs.is_some());
        assert_eq!(entries[0].data_of("EX100-N8R2").gpio_limits.len(), 2);
        assert!(plain.late_clocks.is_empty());
        assert_eq!(entries[0].data_of("EX100-N8R2").late_clocks.len(), 1);
        assert!(entries[0].data_of("EX100S-1").spread_spectrum.is_some());
        assert_eq!(plain.function_clocks[0].frequencies, [12e6]);
        assert_eq!(plain.pcie_lanes.as_ref().unwrap().rate_max, 8e9);
        assert_eq!(
            plain.unbiased_inputs.as_ref().unwrap().pairs,
            [["INP".to_owned(), "INN".to_owned()]]
        );
        let (_, errors) = errors_of(&text.replace("[[\"INP\", \"INN\"]]", "[]"));
        assert!(
            errors.iter().any(|e| e.contains("unbiased_inputs.pairs")),
            "{errors:?}"
        );
        let (_, errors) = errors_of(&text.replace("rate_max = 8e9", "rate_max = 8.0"));
        assert!(
            errors.iter().any(|e| e.contains("pcie_lanes.rate_max")),
            "{errors:?}"
        );
        let (_, errors) = errors_of(&text.replace("[12e6]", "[]"));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("function_clock[0].frequencies")),
            "{errors:?}"
        );
        // One level for two pins
        let (_, errors) = errors_of(&text.replace("[\"low\", \"high\"]", "[\"low\"]"));
        assert!(
            errors
                .iter()
                .any(|e| e.contains("spread_spectrum.setting.on")),
            "{errors:?}"
        );
    }

    #[test]
    fn mistakes_name_file_and_key() {
        for (from, to, key) in [
            ("vin = ", "vim = ", "part.EX100.figures.vim"),
            ("min = 2.0", "min = 9.0", "part.EX100.figures.vin"),
            (
                "DS1 table 1 p. 3\" }\n\n",
                "DS2 p. 3\" }\n\n",
                "part.EX100.figures.vin.doc",
            ),
            ("DS1 table 2 p. 4", "DS1", "part.EX100.pin[0].doc"),
            ("[\"EN\"]", "[\"\"]", "part.EX100.pin[0].names"),
            ("volts = 0.4", "volts = 1.4", "part.EX100.pin[0].vil"),
            ("[\"EX100*\"]", "[\"*\"]", "part.EX100.match"),
            ("when_open", "if_open", "part.EX100"),
        ] {
            let text = FILE.replacen(from, to, 1);
            assert_ne!(text, FILE, "{from}");
            let (entries, errors) = errors_of(&text);
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors
                    .iter()
                    .any(|e| e.starts_with(&format!("ex.toml: {key}: "))),
                "{key}: {errors:?}"
            );
        }
    }

    #[test]
    fn markings_by_order_code() {
        let with = |codes: &str| {
            format!(
                "{FILE}\n[[part.marking]]\nmatch = [\"EX10033D*\"]\ncodes = {codes}\ndoc = \"DS1 p. 9\"\n"
            )
        };
        let mut errors = Vec::new();
        let entries = read("ex.toml", &with("[\"X1%\"]"), &mut errors);
        assert_eq!(errors, []);
        let codes = |number: &str| entries[0].data_of(number).markings.len();
        assert_eq!((codes("EX10033DBVR"), codes("EX100ADJ")), (1, 0));
        let (entries, errors) = errors_of(&with("[]"));
        assert_eq!(entries, 0);
        assert!(errors[0].contains("marking[0].codes"), "{errors:?}");
    }

    #[test]
    fn a_stated_class() {
        let with = |class: &str| {
            let line = format!("name = \"EX100\"\nclass = \"{class}\"\n");
            FILE.replacen("name = \"EX100\"\n", &line, 1)
        };
        let mut errors = Vec::new();
        let entries = read("ex.toml", &with("load switch"), &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data.class, Some(PartClass::LoadSwitch));
        let entries = read("ex.toml", &with("P-channel MOSFET"), &mut errors);
        assert_eq!(errors, []);
        let class = entries[0].data.class.map(PartClass::describe);
        assert_eq!(class.as_deref(), Some("P-channel MOSFET"));
        let (entries, errors) = errors_of(&with("switch for loads"));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.class: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_pin_in_two_tables() {
        let second = |key: &str| {
            let table = format!("[[part.pin]]\nnames = [\"EN\"]\n{key}\ndoc = \"DS1 p. 5\"\n\n");
            FILE.replacen("[[part.required]]", &format!("{table}[[part.required]]"), 1)
        };
        let mut errors = Vec::new();
        let entries = read("ex.toml", &second("fail_safe = true"), &mut errors);
        assert_eq!(errors, []);
        let [pin] = &entries[0].data.pins[..] else {
            panic!("{:?}", entries[0].data.pins);
        };
        assert!(pin.vih.is_some() && pin.fail_safe == Some(true));
        let (entries, errors) = errors_of(&second("vih = { volts = 1.2 }"));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.pin[1].vih: "),
            "{errors:?}"
        );
    }

    #[test]
    fn an_i2c_address() {
        let i2c = r#"
[part.i2c]
address = 0x70
count = 2
channels = { pins = [["SC0", "SD0"], ["SC1", "SD1"]], together = true, doc = "DS1 p. 5" }
doc = "DS1 table 4 p. 6"

[[part.i2c.strap]]
pin = "A1"
low = 0
high = 2
resistors = [{ ohms = 4700.0, adds = 4 }]

[[part.required]]
"#;
        let text = FILE.replacen("\n[[part.required]]\n", i2c, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let data = entries[0].data.i2c.as_ref().unwrap();
        assert_eq!((data.address, data.count), (0x70, 2));
        assert_eq!(data.straps[0].shares().collect::<Vec<_>>(), [0, 2, 4]);
        for (from, to, key) in [
            ("0x70", "0xE0", "i2c.address"),
            ("adds = 4", "adds = 15", "i2c.address"),
            ("count = 2", "count = 0", "i2c.count"),
            ("ohms = 4700.0", "ohms = 0.0", "i2c.strap[0].resistors"),
            ("\"SD1\"", "\"\"", "i2c.channels.pins"),
            ("\"A1\"", "\" \"", "i2c.strap[0].pin"),
            ("DS1 table 4 p. 6", "DS1", "i2c.doc"),
        ] {
            let text = text.replacen(from, to, 1);
            let (entries, errors) = errors_of(&text);
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors
                    .iter()
                    .any(|e| e.starts_with(&format!("ex.toml: part.EX100.{key}: "))),
                "{key}: {errors:?}"
            );
        }
    }

    #[test]
    fn peripherals_that_exclude_each_other() {
        let table = r#"[[part.exclusive]]
peripherals = ["USB", "CAN"]
share = "one SRAM"
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", table, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data.exclusive[0].peripherals, ["USB", "CAN"]);
        let (entries, errors) = errors_of(&text.replacen(", \"CAN\"", "", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.exclusive[0].peripherals: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_card_detect_switch() {
        let switch = r#"[part.card_detect]
closes_to = "shell"
pads = 2
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", switch, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let detect = entries[0].data.card_detect.as_ref().unwrap();
        assert_eq!((detect.closes_to, detect.pads), (DetectSwitch::Shell, 2));
        let (entries, errors) = errors_of(&text.replacen("pads = 2", "pads = 0", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.card_detect.pads: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_fuel_gauge() {
        let gauge = r#"[part.fuel_gauge]
battery_pin = "SRP"
load_pin = "SRN"
leg = "low_side"
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", gauge, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let gauge = entries[0].data.fuel_gauge.as_ref().unwrap();
        assert_eq!(
            (gauge.battery_pin.as_str(), gauge.leg),
            ("SRP", SenseLeg::LowSide)
        );
        let (entries, errors) = errors_of(&text.replacen("\"SRN\"", "\"\"", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.fuel_gauge.load_pin: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_pulse_power_curve() {
        let curve = r#"[part.pulse_power]
watts = [[0.01, 10.0], [1.0, 1.0]]
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", curve, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let curve = entries[0].data.pulse_power.as_ref().unwrap();
        assert_eq!(curve.at(0.001), None);
        assert!((curve.at(0.1).unwrap() - 10f64.sqrt()).abs() < 1e-9);
        assert_eq!(curve.at(5.0), Some(1.0));
        let (entries, errors) = errors_of(&text.replacen("[1.0, 1.0]", "[1.0, 20.0]", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.pulse_power.watts: "),
            "{errors:?}"
        );
    }

    #[test]
    fn a_current_limit() {
        let limit = r#"[part.current_limit]
pin = "ILIM"
output = "OUT"
min = { amps_at_1k = 20.0, power = 2.0 }
typ = { amps_at_1k = 30.0 }
sense = { pins = ["CSP", "CSN"], ohms = 0.01 }
resistor = { min = 10e3, doc = "DS1 p. 5" }
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", limit, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let limit = entries[0].data.current_limit.as_ref().unwrap();
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(limit.typ.amps(10e3), 3.0));
        assert!(close(limit.min.unwrap().amps(10e3), 0.2));
        let (entries, errors) =
            errors_of(&text.replacen("amps_at_1k = 30.0", "amps_at_1k = 0.0", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.current_limit.typ: "),
            "{errors:?}"
        );
    }

    #[test]
    fn rom_bootloader_interfaces() {
        let tables = r#"[[part.rom_interface]]
name = "USART1"
pins = ["PA9", "PA10"]
drives_high = ["PA9"]
doc = "DS1 table 9 p. 12"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", tables, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data.rom_interfaces[0].drives_high, ["PA9"]);
        let (entries, errors) =
            errors_of(&text.replacen("high = [\"PA9\"]", "high = [\"PA8\"]", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.rom_interface[0].drives_high: "),
            "{errors:?}"
        );
    }

    #[test]
    fn configuration_pins_and_a_hub() {
        let tables = r#"[[part.config_pins]]
pins = ["CDONE"]
pull = "up"
open_drain = true
doc = "DS1 table 9 p. 12"

[part.usb_hub]
upstream = ["DP_UP", "DM_UP"]
ports = [["DP1", "DM1"], ["DP2", "DM2"]]
vbus_detect = "VBUS_DET"
mode = ["SEL0", "SEL1"]
straps_when_low = "SEL0"
non_removable = ["NR0"]
bus_powered_when_high = "SEL1"
charging = { pins = ["BC1", "BC2"], amps = 1.5, doc = "DS1 table 9 p. 13" }
power_when_high = ["PWR1", "PWR2"]
doc = "DS1 table 9 p. 13"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", tables, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert!(entries[0].data.config_pins[0].open_drain);
        assert_eq!(entries[0].data.usb_hub.as_ref().unwrap().ports.len(), 2);
        for (from, to, key) in [
            ("pull = \"up\"\n", "", "config_pins[0]"),
            (
                "low = \"SEL0\"",
                "low = \"SEL2\"",
                "usb_hub.straps_when_low",
            ),
            (
                "high = \"SEL1\"",
                "high = \"SEL2\"",
                "usb_hub.bus_powered_when_high",
            ),
            ("[\"BC1\", \"BC2\"]", "[\"BC1\"]", "usb_hub.charging.pins"),
            (
                "[\"PWR1\", \"PWR2\"]",
                "[\"PWR1\"]",
                "usb_hub.power_when_high",
            ),
        ] {
            let (entries, errors) = errors_of(&text.replacen(from, to, 1));
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors[0].starts_with(&format!("ex.toml: part.EX100.{key}: ")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn the_wrong_level_of_a_strap() {
        let table = r#"[[part.pin]]
names = ["IO0"]
strap = { wrong = { level = "low", effect = "it starts its ROM", starts_rom = true } }
doc = "DS1 table 4 p. 3"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", table, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let wrong = entries[0]
            .data
            .pins
            .iter()
            .find_map(|p| p.strap.as_ref()?.wrong.as_ref());
        assert!(wrong.is_some_and(|w| w.starts_rom));
        let (entries, errors) = errors_of(&text.replacen("it starts its ROM", " ", 1));
        assert_eq!(entries, 0);
        assert!(errors[0].contains("strap.wrong.effect"), "{errors:?}");
        let fuse = text.replacen("starts_rom = true", r#"overridden_by = """#, 1);
        let (entries, errors) = errors_of(&fuse);
        assert_eq!(entries, 0);
        assert!(
            errors[0].contains("strap.wrong.overridden_by"),
            "{errors:?}"
        );
    }

    #[test]
    fn configuration_modes_of_an_fpga() {
        let tables = r#"[part.config_modes]
flash_select = "SS"
open = "high"
against_open_max = 8000.0
doc = "DS1 table 9 p. 12"

[[part.config_modes.mode]]
name = "active"
high = ["SS", "M0"]
flash_data = ["D0"]

[[part.config_modes.mode]]
name = "passive"
high = ["M0"]
low = ["SS"]

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", tables, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let modes = entries[0].data.config_modes.as_ref().unwrap();
        assert_eq!(modes.modes[1].low, ["SS"]);
        assert_eq!(modes.against_open_max, Some(8000.0));
        let (entries, errors) = errors_of(&text.replacen("max = 8000.0", "max = 0.0", 1));
        assert_eq!(entries, 0);
        assert!(errors[0].contains("against_open_max"), "{errors:?}");
        let (entries, errors) = errors_of(&text.replacen("low = [\"SS\"]", "low = [\"M0\"]", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.config_modes.mode[1]: "),
            "{errors:?}"
        );
    }

    #[test]
    fn banks_of_an_fpga() {
        let tables = r#"[[part.io_bank]]
supply = "VCCIO1"
pins = [{ prefix = "IO_", first = 0, last = 9 }]
doc = "DS1 figure 3 p. 7"

[[part.io_bank]]
supply = "VCCIO2"
pins = [{ prefix = "IO_", first = 10, last = 19 }]
doc = "DS1 figure 3 p. 7"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", tables, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let banks = &entries[0].data.io_banks;
        assert!(banks[1].has_plain("IO_10"));
        assert!(!banks[1].has_plain("IO_9"));
        assert!(!banks[1].has_plain("IO_10_CLK"));
        let (entries, errors) = errors_of(&text.replacen("first = 10", "first = 9", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.io_bank[1].pins: "),
            "{errors:?}"
        );
    }

    #[test]
    fn pad_names_of_an_entry_and_of_a_package() {
        let pads = |doc: &str| {
            format!(
                "[part.pads]\nnames = {{ 1 = \"~{{OE}}\", 2 = \"A\" }}\ndoc = \"{doc}\"\n\n[[part.variant]]\nmatch = [\"EX100DPW*\"]\npads = {{ names = {{ 1 = \"A\" }}, doc = \"DS1 p. 3\" }}\n\n[[part.required]]"
            )
        };
        let with = |tables: &str| FILE.replacen("[[part.required]]", tables, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &with(&pads("DS1 p. 3")), &mut errors);
        assert_eq!(errors, []);
        let named = |number: &str| entries[0].data_of(number).pads.unwrap().names;
        assert_eq!(named("EX100DBV")["1"], "~{OE}");
        assert_eq!(named("EX100DBV").len(), 2);
        assert_eq!(named("EX100DPWR")["1"], "A");
        assert_eq!(named("EX100DPWR").len(), 1, "in place of the entry's");
        for (tables, key) in [
            (pads("DS1"), "pads.doc"),
            (
                pads("DS1 p. 3").replacen("\"A\" }\ndoc", "\"\" }\ndoc", 1),
                "pads.names",
            ),
        ] {
            let (entries, errors) = errors_of(&with(&tables));
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors[0].starts_with(&format!("ex.toml: part.EX100.{key}: ")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn an_erratum() {
        let erratum = r#"[[part.erratum]]
id = "EX100-E1"
match = ["EX100??T*"]
when = { switched_high = { pins = ["EN"], pull_down_max = 8200.0 } }
effect = "the input stays high"
fix = "a stronger pull-down"
doc = "DS1 section 9 p. 12"

[[part.erratum]]
id = "EX100-E2"
when = "i2c_controller"
effect = "the bus hangs"
fix = "clock the bus free"
by_firmware = true
doc = "DS1 section 9 p. 13"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", erratum, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data_of("EX10033T7").errata.len(), 2);
        assert_eq!(entries[0].data_of("EX10033U7").errata.len(), 1);
        for (when, right) in [
            ("{ jtag_without_reset = { reset = \"IO4\" } }", true),
            ("{ jtag_without_reset = { reset = \" \" } }", false),
            (
                "{ own_reference_beside_signal = { reference = \"REF\", signal = [\"IO1\"] } }",
                true,
            ),
            (
                "{ own_reference_beside_signal = { reference = \"REF\", signal = [] } }",
                false,
            ),
            (
                "{ backup_supply = { backup = \"BAT\", supply = [\"VDD\"], crystal = [\"X1\"], shared = true } }",
                true,
            ),
            (
                "{ backup_supply = { backup = \"BAT\", supply = [], crystal = [\"X1\"], shared = true } }",
                false,
            ),
            ("{ phy_on = { pins = [\"IO2\"] } }", true),
            ("{ phy_on = { pins = [] } }", false),
        ] {
            let other = text.replacen("\"i2c_controller\"", when, 1);
            let mut errors = Vec::new();
            let entries = read("ex.toml", &other, &mut errors);
            assert_eq!(errors.is_empty(), right, "{when}: {errors:?}");
            assert_eq!(entries.len(), usize::from(right), "{when}");
        }
        for (from, to, key) in [
            ("8200.0", "0.0", "erratum[0].when"),
            ("??T*", "[", "erratum[0].match"),
            ("the bus hangs", " ", "erratum[1].effect"),
        ] {
            let (entries, errors) = errors_of(&text.replacen(from, to, 1));
            assert_eq!(entries, 0, "{key}");
            assert!(
                errors[0].starts_with(&format!("ex.toml: part.EX100.{key}: ")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn a_powered_device() {
        let device = r#"[part.powered_device]
inputs = ["VDD", "VSS"]
output = "RTN"
detection = { pin = "DEN", to = "VDD", ohms = { typ = 24900.0, doc = "DS1 p. 5" } }
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", device, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let device = entries[0].data.powered_device.as_ref().unwrap();
        assert_eq!(device.inputs, ["VDD", "VSS"]);
        assert!(device.detection.is_some() && device.classification.is_none());
        let (entries, errors) = errors_of(&text.replacen("\"DEN\"", "\"\"", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.powered_device.detection: "),
            "{errors:?}"
        );
    }

    #[test]
    fn power_classes() {
        let device = r#"[part.powered_device]
inputs = ["VDD", "VSS"]
output = "RTN"
doc = "DS1 p. 5"

[part.powered_device.classes]
pin = "CLS"
to = "VSS"
rows = [{ class = 0, watts = 12.95 }, { class = 1, ohms = 124.0, watts = 3.84 }, { class = 4, ohms = 30.9 }]
doc = "DS1 table 2 p. 12"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", device, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let device = entries[0].data.powered_device.as_ref().unwrap();
        let rows = &device.classes.as_ref().unwrap().rows;
        assert_eq!((rows[0].ohms, rows[2].watts), (None, None));
        for (from, to) in [
            ("ohms = 124.0", "ohms = -124.0"),
            ("class = 4", "class = 1"),
        ] {
            let (entries, errors) = errors_of(&text.replacen(from, to, 1));
            assert_eq!(entries, 0);
            assert!(
                errors[0].starts_with("ex.toml: part.EX100.powered_device.classes.rows["),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn supplies_of_centre_taps() {
        let phy = r#"[part.ethernet_phy]
lines = ["TXP", "TXN"]
centre_taps = "supply"
tap_supply = { pins = ["VDDA"], volts = { min = 2.5, max = 3.3, doc = "DS1 p. 5" }, doc = "DS1 p. 5" }
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", phy, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let phy = entries[0].data.ethernet_phy.as_ref().unwrap();
        assert_eq!(phy.tap_supply.as_ref().unwrap().pins, ["VDDA"]);
        for (from, to) in [
            ("min = 2.5, ", ""),
            ("centre_taps = \"supply\"", "centre_taps = \"capacitors\""),
        ] {
            let (entries, errors) = errors_of(&text.replacen(from, to, 1));
            assert_eq!(entries, 0);
            assert!(
                errors[0].starts_with("ex.toml: part.EX100.ethernet_phy.tap_supply"),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn a_reset_held_after_power_up() {
        let pin = r#"[[part.pin]]
names = ["nRST"]
reset_hold = { seconds = 25e-3, released_at = 1.9, doc = "DS1 p. 5" }
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", pin, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let pins = &entries[0].data.pins;
        let hold = pins.iter().find_map(|p| p.reset_hold.as_ref()).unwrap();
        assert_eq!((hold.seconds, hold.released_at), (25e-3, 1.9));
        let (entries, errors) = errors_of(&text.replacen("25e-3", "0.0", 1));
        assert_eq!(entries, 0);
        assert!(errors[0].contains(".reset_hold: "), "{errors:?}");
    }

    #[test]
    fn supplies_that_are_off() {
        let data = r#"[[part.supply_order]]
first = ["VDD"]
then = ["VDDIO"]
doc = "DS1 p. 5"

[part.reverse_blocked]
is = true
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert!(entries[0].data.reverse_blocked.as_ref().unwrap().is);
        assert_eq!(entries[0].data.load_disconnect, None);
        assert_eq!(entries[0].data.supply_order[0].then, ["VDDIO"]);
        let (entries, errors) = errors_of(&text.replacen("[\"VDDIO\"]", "[]", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.supply_order[0].then: "),
            "{errors:?}"
        );
    }

    #[test]
    fn contacts_of_a_relay() {
        let data = r#"[[part.contact]]
common = "1"
normally_open = "3"
normally_closed = "4"
doc = "DS1 p. 5"

[[part.contact_load]]
kind = "inductive"
volts = 30.0
amperes = 4.0
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(
            entries[0].data.contacts[0].normally_closed.as_deref(),
            Some("4")
        );
        assert_eq!(entries[0].data.contact_loads[0].amperes, 4.0);
        for (from, to, key) in [
            (
                r#"normally_closed = "4""#,
                r#"normally_closed = "3""#,
                "contact[0]",
            ),
            (r#"common = "1""#, r#"common = "" "#, "contact[0]"),
            ("amperes = 4.0", "amperes = 0.0", "contact_load[0]"),
        ] {
            let (entries, errors) = errors_of(&text.replacen(from, to, 1));
            assert_eq!(entries, 0);
            assert!(
                errors[0].starts_with(&format!("ex.toml: part.EX100.{key}: ")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn pins_of_a_restart_and_of_a_flash_port() {
        let data = r#"[part.boot_ends_continuous_read]
is = true
doc = "DS1 p. 6"

[[part.pin]]
names = ["JTAGEN"]
jtag_level = "high"
jtag_level_if = "pin sharing is on"
restart = "power_cycle_input"
flash_port = { port = "OSPI0", line = "strobe" }
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let data = entries[0].data();
        assert!(data.boot_ends_continuous_read.as_ref().unwrap().is);
        let pin = data.pins.iter().find(|p| p.names == ["JTAGEN"]).unwrap();
        assert_eq!(pin.jtag_level, Some(StrapLevel::High));
        assert_eq!(pin.jtag_level_if.as_deref(), Some("pin sharing is on"));
        assert_eq!(pin.restart, Some(RestartPin::PowerCycleInput));
        let port = pin.flash_port.as_ref().unwrap();
        assert_eq!(port.line, FlashPortLine::Strobe);
        let (entries, errors) = errors_of(&text.replacen("\"OSPI0\"", "\" \"", 1));
        assert_eq!(entries, 0);
        assert!(errors[0].contains("flash_port.port"), "{errors:?}");
        let (entries, errors) = errors_of(&text.replacen("jtag_level = \"high\"\n", "", 1));
        assert_eq!(entries, 0);
        assert!(errors[0].contains("jtag_level_if"), "{errors:?}");
    }

    #[test]
    fn supplies_in_any_order() {
        let data = r#"[part.any_supply_order]
is = true
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert!(entries[0].data.any_supply_order.as_ref().unwrap().is);
        let order = r#"[[part.supply_order]]
first = ["VDD"]
then = ["VDDIO"]
doc = "DS1 p. 5"

[part.any_supply_order]"#;
        let (entries, errors) = errors_of(&text.replacen("[part.any_supply_order]", order, 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.any_supply_order: "),
            "{errors:?}"
        );
    }

    #[test]
    fn limits_of_supplies() {
        let data = r#"[part.supervisor]
outputs = ["RESET"]
watchdog_input = "WDI"
watchdog_off_open = true
doc = "DS1 p. 5"

[[part.supply_relation]]
pins = ["AVDD"]
level = "not_below"
to = ["VDDIO"]
within = 0.3
doc = "DS1 p. 5"

[[part.supply_ramp]]
match = ["EX100??T*"]
pins = ["VDD"]
rate = { min = 20.0, max = 18e3, doc = "DS1 p. 6" }

[[part.function_supply]]
function = "USB"
pins = ["DP", "DM"]
supplies = ["VDD"]
volts = { min = 3.0, doc = "DS1 p. 7" }

[part.output_ramp]
pin = "CT"
open = 30e-6
per_farad = 5.5e5
doc = "DS1 p. 8"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data_of("EX10033T7").supply_ramp.len(), 1);
        assert_eq!(entries[0].data_of("EX10033U7").supply_ramp, []);
        let data = &entries[0].data;
        assert!(data.supervisor.as_ref().unwrap().watchdog_off_open);
        assert_eq!(data.supply_relation[0].within, Some(0.3));
        assert!(!data.supply_relation[0].ramp);
        assert_eq!(data.function_supply[0].volts.min, Some(3.0));
        assert_eq!(data.output_ramp.as_ref().unwrap().pin, "CT");
        for (from, to, key) in [
            (
                "outputs = [\"RESET\"]",
                "outputs = []",
                "supervisor.outputs",
            ),
            ("within = 0.3", "within = -0.3", "supply_relation[0].within"),
            (
                "min = 20.0, max = 18e3",
                "typ = 20.0",
                "supply_ramp[0].rate",
            ),
            ("min = 3.0", "typ = 3.0", "function_supply[0].volts"),
            ("open = 30e-6", "open = 0.0", "output_ramp.open"),
        ] {
            let (entries, errors) = errors_of(&text.replacen(from, to, 1));
            assert_eq!(entries, 0);
            assert!(
                errors[0].starts_with(&format!("ex.toml: part.EX100.{key}: ")),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn a_precision_grade() {
        let data = r#"[part.precision]
match = ["EX100??T*"]
doc = "DS1 p. 1"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert!(entries[0].data_of("EX10033T7").precision.is_some());
        assert_eq!(entries[0].data_of("EX10033U7").precision, None);
        let (entries, errors) = errors_of(&text.replacen("??T*", "[", 1));
        assert_eq!(entries, 0);
        assert!(
            errors[0].starts_with("ex.toml: part.EX100.precision.match: "),
            "{errors:?}"
        );
    }

    #[test]
    fn strap_windows() {
        let with = |windows: &str| {
            let strap = format!("when_open = \"forbidden\"\nstrap = {{ windows = [{windows}] }}");
            FILE.replacen("when_open = \"forbidden\"", &strap, 1)
        };
        let good = "{ min = 0.0, max = 0.1 }, { min = 0.2, max = 0.3 }";
        let mut errors = Vec::new();
        let entries = read("ex.toml", &with(good), &mut errors);
        assert_eq!(errors, []);
        let strap = entries[0].data.pins[0].strap.as_ref().unwrap();
        assert_eq!(strap.windows.len(), 2);
        for bad in [
            "{ min = 0.2, max = 0.3 }, { min = 0.0, max = 0.1 }",
            "{ min = 0.3, max = 0.2 }",
            "{ min = 0.9, max = 1.2 }",
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 0, "{bad}");
            assert!(
                errors[0].starts_with("ex.toml: part.EX100.pin[0].strap.windows: "),
                "{errors:?}"
            );
        }
    }

    #[test]
    fn what_a_passive_is() {
        let with = |stated: &str| {
            let table = format!("[part.passive]\n{stated}\n\n[part.figures]");
            FILE.replacen("[part.figures]", &table, 1)
        };
        let mut errors = Vec::new();
        let good = "technology = { is = \"ta_polymer\", doc = \"DS1 p. 1\" }";
        let entries = read("ex.toml", &with(good), &mut errors);
        assert_eq!(errors, []);
        let stated = &entries[0].data.passive["technology"];
        assert_eq!(stated.is.word(), Some("ta_polymer"));
        for (bad, key) in [
            (
                "technology = { is = \"clay\", doc = \"DS1 p. 1\" }",
                "technology",
            ),
            ("esr = { is = true, doc = \"DS1 p. 1\" }", "esr"),
            ("colour = { is = \"red\", doc = \"DS1 p. 1\" }", "colour"),
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 0, "{bad}");
            let want = format!("ex.toml: part.EX100.passive.{key}: ");
            assert!(errors[0].starts_with(&want), "{errors:?}");
        }
    }

    #[test]
    fn what_a_pin_needs_from_its_capacitor() {
        let with = |select: &str| {
            let table = format!(
                "optional = true\ndoc = \"DS1 section 7 p. 9\"\n\n[[part.required.select]]\n{select}\nsays = \"as in the text\"\ndoc = \"DS1 p. 9\"\n"
            );
            FILE.replacen("doc = \"DS1 section 7 p. 9\"\n", &table, 1)
        };
        let mut errors = Vec::new();
        let good = "param = \"dielectric\"\nany = [\"class1\", \"X7R\"]";
        let entries = read("ex.toml", &with(good), &mut errors);
        assert_eq!(errors, []);
        let required = &entries[0].data.required[0];
        assert!(required.optional);
        assert_eq!(required.select[0].wanted(), "class 1 or X7R");
        for bad in [
            "param = \"dielectric\"\nany = [\"clay\"]",
            "param = \"dielectric\"\nmax = 1.0",
            "param = \"tolerance\"\nany = [\"1%\"]",
            "param = \"tolerance\"\nmin = 1.0",
            "param = \"esr\"\nmin = 2.0\nmax = 1.0",
            "param = \"esr\"",
            "param = \"polarized\"\nnot = [\"yes\"]",
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 0, "{bad}");
            let want = "ex.toml: part.EX100.required[0].select[0]: ";
            assert!(errors[0].starts_with(want), "{errors:?}");
        }
    }

    #[test]
    fn what_a_pin_drives_into_its_network() {
        let with = |keys: &str| {
            let table = format!("when_open = \"forbidden\"\n{keys}\n");
            FILE.replacen("when_open = \"forbidden\"\n", &table, 1)
        };
        let mut errors = Vec::new();
        let good = "source_current = { min = 1e-6, typ = 2e-6, max = 3e-6, doc = \"DS1 p. 4\" }\nramp_end = 0.6";
        let entries = read("ex.toml", &with(good), &mut errors);
        assert_eq!(errors, []);
        assert_eq!(entries[0].data.pins[0].ramp_end, Some(0.6));
        for (bad, key) in [
            ("ramp_end = 0.0", "ramp_end"),
            (
                "source_current = { typ = 0.0, doc = \"DS1 p. 4\" }",
                "source_current",
            ),
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 0, "{bad}");
            let want = format!("ex.toml: part.EX100.pin[0].{key}: ");
            assert!(errors[0].starts_with(&want), "{errors:?}");
        }
    }

    #[test]
    fn rgmii_delays_name_their_mistakes() {
        let with = |skew: &str| {
            format!(
                "{FILE}\n[[part]]\nname = \"EX300\"\nmatch = [\"EX300*\"]\n[part.ethernet_phy]\nlines = [\"TXP\", \"TXN\"]\ncentre_taps = \"supply\"\ndoc = \"DS1 p. 1\"\nrgmii_tx_delay = {skew}\n"
            )
        };
        let (entries, errors) = errors_of(&with(
            "{ straps = [\"S1\"], windows = [{ min = 0.0, max = 0.1 }, { min = 0.5, max = 1.0 }], delays = [{ modes = [[1, 2]], ns = 2.0 }], doc = \"DS1 p. 4\" }",
        ));
        assert_eq!((entries, errors), (2, Vec::new()));
        for (bad, key) in [
            (
                "{ delays = [{ ns = -1.0 }], doc = \"DS1 p. 4\" }",
                ".delays[0].ns",
            ),
            ("{ delays = [], doc = \"DS1 p. 4\" }", ".delays"),
            ("{ delays = [{ ns = 1.0 }], doc = \"DS1\" }", ".doc"),
            (
                "{ straps = [\"S1\"], windows = [{ min = 0.0, max = 0.1 }, { min = 0.5, max = 1.0 }], delays = [{ ns = 1.0 }], doc = \"DS1 p. 4\" }",
                ".delays[0].modes",
            ),
            (
                "{ straps = [\"S1\"], windows = [{ min = 0.0, max = 0.1 }, { min = 0.5, max = 1.0 }], delays = [{ modes = [[3]], ns = 1.0 }], doc = \"DS1 p. 4\" }",
                ".delays[0].modes",
            ),
        ] {
            let (entries, errors) = errors_of(&with(bad));
            assert_eq!(entries, 1, "{bad}");
            let want = format!("ex.toml: part.EX300.ethernet_phy.rgmii_tx_delay{key}: ");
            assert!(errors[0].starts_with(&want), "{errors:?}");
        }
    }

    #[test]
    fn one_mistake_costs_one_entry() {
        let second = "\n[[part]]\nname = \"EX200\"\nmatch = [\"EX200*\"]\nfigure = 1\n";
        let (entries, errors) = errors_of(&format!("{FILE}{second}"));
        assert_eq!((entries, errors.len()), (1, 1));
        assert!(errors[0].starts_with("ex.toml: part.EX200: "), "{errors:?}");
        let (entries, errors) = errors_of("[docs\n");
        assert_eq!((entries, errors.len()), (0, 1));
    }

    #[test]
    fn a_tie_between_entries() {
        let entry = |name: &str, pattern: &str| Entry {
            file: "ex.toml".to_owned(),
            name: name.to_owned(),
            docs: Vec::new(),
            patterns: vec![Pattern::parse(pattern).unwrap()],
            data: PartData::default(),
            later: None,
            variants: Vec::new(),
        };
        let apart = [entry("A", "EX100*"), entry("B", "EX1003*")];
        assert!(ties(&apart).is_empty());
        let tied = [entry("A", "EX100*A"), entry("B", "EX100B*")];
        assert!(ties(&tied).is_empty(), "the longer literal prefix wins");
        let tied = [entry("A", "EX100*A"), entry("B", "EX100?A")];
        assert_eq!(ties(&tied).len(), 1);
    }

    #[test]
    fn limits_of_an_input() {
        let data = r#"[[part.pin]]
names = ["A"]
edge_rate_max = 20e-9
bus_hold = [{ supply = 2.7, amps = 300e-6 }, { supply = 3.6, amps = 500e-6 }]
input_lost = "high"
leakage_hot = 20e-6
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        let pins = &entries[0].data.pins;
        let pin = pins.iter().find(|p| !p.bus_hold.is_empty()).unwrap();
        assert_eq!(pin.bus_hold[1].amps, 500e-6);
        for (right, wrong, key) in [
            (
                "edge_rate_max = 20e-9",
                "edge_rate_max = 0.0",
                ".edge_rate_max: ",
            ),
            (
                "edge_rate_max = 20e-9",
                "edge_rates = [{ from = 3.0, rate = 10e-9 }, { from = 1.65, rate = 20e-9 }]",
                ".edge_rates: ",
            ),
            (
                "edge_rate_max = 20e-9",
                "edge_rates = [{ from = 1.65, rate = 0.0 }]",
                ".edge_rates: ",
            ),
            (
                "edge_rate_max = 20e-9",
                "edge_rate_max = 20e-9\nedge_rates = [{ from = 1.65, rate = 20e-9 }]",
                ".edge_rates: ",
            ),
            ("supply = 2.7", "supply = 5.5", ".bus_hold: "),
            ("amps = 300e-6", "amps = 0.0", ".bus_hold: "),
            (
                "leakage_hot = 20e-6",
                "leakage_hot = -1.0",
                ".leakage_hot: ",
            ),
        ] {
            let (entries, errors) = errors_of(&text.replacen(right, wrong, 1));
            assert_eq!(entries, 0);
            assert!(errors[0].contains(key), "{errors:?}");
        }
    }

    #[test]
    fn joined_pads_of_a_switch() {
        let data = r#"[part.joined_pads]
groups = [["1", "2"], ["3", "4"]]
doc = "DS1 p. 5"

[[part.required]]"#;
        let text = FILE.replacen("[[part.required]]", data, 1);
        let mut errors = Vec::new();
        let entries = read("ex.toml", &text, &mut errors);
        assert_eq!(errors, []);
        assert_eq!(
            entries[0].data.joined_pads.as_ref().unwrap().groups.len(),
            2
        );
        for wrong in [r#"[["1"]]"#, r#"[["1", "2"], ["2", "3"]]"#] {
            let (entries, errors) =
                errors_of(&text.replacen(r#"[["1", "2"], ["3", "4"]]"#, wrong, 1));
            assert_eq!(entries, 0);
            assert!(errors[0].contains("joined_pads.groups: "), "{errors:?}");
        }
    }
}
