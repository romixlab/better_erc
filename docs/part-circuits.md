# The inside of a chip

A load switch, a level translator, and a port protector all join two pins of a chip, but only under a condition. The pin names do not say which one. If a part file holds the circuit inside the chip, better_erc knows which pins are joined, when, and through what. It uses this to find a current that flows back into a rail, a pull-up that is missing while the board is off, and the next step of a signal trace.

This page is for anyone who adds a circuit to a part file. The circuit is `[part.circuit]` in the entry of the part, either in a built-in file under `erc_parts/parts/` or in a file in the `parts/` directory of your project. [The part database](part-database.md) describes the rest of the file.

## A first circuit

This load switch joins `IN` and `OUT` while `EN` is high. When it is off, one diode from `OUT` to `IN` remains.

```toml
[docs]
DS1 = "Example EX100, Rev. A"

[[part]]
name = "EX100"
match = ["EX100*"]

[[part.pin]]
names = ["IN", "OUT", "EN", "GND"]
doc = "DS1 p. 3"

[part.circuit]
[[part.circuit.switch]]
between = ["IN", "OUT"]
ohms = { typ = 0.02, max = 0.03, doc = "DS1 p. 5" }
on = { high = ["EN"] }
off = { diode_from = "OUT" }
doc = "DS1 p. 8"
```

Every element needs a `doc`, the page that states it. A fact that you read only from a block diagram gets `from_figure = true`. Such an element counts as an estimate, and so does every finding that rests on it.

## Describe a chip from its datasheet

This section goes through one chip, the load switch AOZ1375DI, from its datasheet to the finished circuit. The same six questions work for every chip.

1. **Which pins can a current join?** Read the pin table and the detailed description. The AOZ1375DI passes power between `VINT` and `VBUS`, in either direction. That is one `switch` between these two pins.
2. **When are they joined?** Page 12 says that the chip is enabled while `EN` is high, and that it takes its own power from `VBUS` or from `VINT`. Both have to hold, so both are in `on`: `high = ["EN"]` and `powered_any = ["VINT", "VBUS"]`.
3. **What remains while they are not joined?** The same page says that two transistors back to back isolate `VINT` from `VBUS` when the switch is off. That is `off = "blocks"`. A switch with a single transistor usually has a body diode there. Look for the words "disabled", "reverse", and "without supply", and for the figure of the leakage current.
4. **Does the chip open the switch by itself?** Over-voltage protection does. Here the resistor at `POVP` selects the threshold, so `opens_above` names that pin in `set_by` and has one row for each resistance in the table.
5. **Which values does the datasheet give?** Take the resistance of the switch from the electrical characteristics. The table has only a typical value of 17.8 mΩ, so the entry has only a `typ`. Do not add a `max` of your own.
6. **What else is at the pins?** Look for internal pull-ups, pull-downs, discharge resistors, clamps, and diodes. The datasheet of this chip names none, so the entry has none.

The result is this circuit. The `[[part.pin]]` table names every pin that the circuit uses.

```toml
[docs]
AOZ1375DI = "Alpha & Omega Semiconductor AOZ1375DI, Rev. 2.1, February 2025"

[[part]]
name = "AOZ1375DI"
match = ["AOZ1375DI*"]

[[part.pin]]
names = ["VINT", "VBUS", "EN", "POVP"]
doc = "AOZ1375DI p. 2"

[part.circuit]
undervoltage = { VINT = { min = 3.0, max = 3.35 }, VBUS = { min = 3.0, max = 3.35 }, doc = "AOZ1375DI p. 3" }

[[part.circuit.switch]]
between = ["VINT", "VBUS"]
ohms = { typ = 0.0178, doc = "AOZ1375DI p. 3, both transistors" }
on = { high = ["EN"], powered_any = ["VINT", "VBUS"] }
off = "blocks"
doc = "AOZ1375DI p. 5 and p. 12"

[part.circuit.switch.opens_above]
pins = ["VINT", "VBUS"]
set_by = "POVP"
volts = [{ ohms = 20e3, min = 23.0, typ = 24.0, max = 25.0 }, { ohms = 301e3, min = 6.2, typ = 6.4, max = 6.6 }]
doc = "AOZ1375DI p. 3, table 1 p. 12"
```

`undervoltage` holds the lockout thresholds of the supply pins. A pin with such a threshold is a supply of the chip, so a resistor from another pin to it counts as a pull-up. The table above is shortened to two of its four rows.

Then check the entry. `cargo test -p erc_parts db` reports a pin that does not exist, a value without a page, and a fact that is there twice. `cargo test -p erc_analysis --test builtin_circuits` reports an element of a built-in part that better_erc cannot follow.

### Take care with these

- **A pin has several names.** Use the name that the symbol has, or one that the pin shares with it. If the symbol has no pin of that name, the way at this pin is not known.
- **A block diagram is a simplification.** A diode that only the block diagram shows gets `from_figure = true`. If only the diode of a switch comes from the figure, put it into `off`: `off = { diode_from = "SYS", from_figure = true }`.
- **"High impedance" is not "blocks".** An output in high impedance can still have a diode to its supply. Write `off = "blocks"` only if the datasheet says that nothing passes in either direction.
- **A pull-up has a condition too.** The 10 kΩ pull-ups of the TXS0102 are there only while `OE` is high. A resistor without `on` is always there.

## The elements

| Element | Keys | Meaning |
|---|---|---|
| `switch` | `between`, `ohms`, `on`, `off`, `opens_above`, `passes_up_to` | A contact between two nodes |
| `resistor` | `between`, `ohms`, `on` | An internal pull-up, pull-down, or discharge resistor |
| `diode` | `from`, `to`, `volts` | Conducts from the first node to the second |
| `clamp` | `from`, `to`, `volts` | Conducts from `to` to `from` above its voltage, and from `from` to `to` as a diode |

A clamp that protects a line against a high voltage therefore has `from = "GND"` and `to` at the line. Written the other way round, it is a diode from the line to ground, and the checks do not take it for a protection.

These are the short forms of [the circuit format](circuit-format.md). A part file can use every other device of that format too.

### When a switch is closed

`on` lists what has to hold. All of its keys have to hold together.

| Key | Holds while |
|---|---|
| `high`, `low` | These pins are high, or low |
| `powered` | All of these pins have their supply |
| `powered_any` | One of these pins has its supply |
| `unpowered` | These pins have no supply |
| `joined` | These pins are connected outside the chip |

### What remains when a switch is open

`off = "blocks"` states that nothing passes in either direction. `off = { diode_from = "OUT" }` states that a diode from `OUT` to the other node remains. If the datasheet says neither, leave `off` out.

### Channels that repeat

Write equal channels once with `repeat`. The names of each list go together, first with first and second with second.

```toml
[[part.circuit.repeat]]
names = { A = ["A1", "A2"], B = ["B1", "B2"] }
[[part.circuit.repeat.switch]]
between = ["A", "B"]
on = { high = ["OE"], powered = ["VCCA", "VCCB"] }
off = "blocks"
passes_up_to = "VCCA"
doc = "DS1 p. 16"
```

### Nodes inside the chip

If all nodes are pins, you do not have to list them. If the circuit has a node that is not a pin, list both: `pins = ["IN", "OUT"]` and `nodes = ["MID"]`. An inner node is never a net of the board.

### A pin with a further name

Symbols of the same chip can name a pin differently. Give the pin its further name with `pin`, and name in `node` the pin that it is the same as. Here, some symbols call the pin `1D+` of a USB switch `D1+`.

```toml
[part.circuit]
pins = ["D+", "1D+", "D1+", "OE", "VCC"]
[[part.circuit.pin]]
name = "D1+"
node = "1D+"
[[part.circuit.switch]]
between = ["D+", "1D+"]
on = { low = ["OE"], powered = ["VCC"] }
off = "blocks"
doc = "DS1 p. 6"
```

With such a table, `pins` has to name every pin of the circuit. Without the list, the file does not load, because only the pins with a table of their own are known. The further name also belongs in the `names` of a `[[part.pin]]`.

### Gates that drive a switch

In many chips, a pin does not drive a switch directly: an inverter or a gate is between them. Describe it with a `gate`, and name its output in `on`. This load switch is closed while `EN` is high and `FAULT` is low.

```toml
[docs]
DS1 = "Example EX300, Rev. A"

[[part]]
name = "EX300"
match = ["EX300*"]

[[part.pin]]
names = ["IN", "OUT", "EN", "FAULT", "GND"]
doc = "DS1 p. 3"

[part.circuit]
pins = ["IN", "OUT", "EN", "FAULT", "GND"]
nodes = ["OK", "GATE"]

[[part.circuit.gate]]
name = "inverter"
logic = "not"
inputs = ["FAULT"]
output = "OK"
doc = "DS1 p. 7"

[[part.circuit.gate]]
name = "both"
logic = "and"
inputs = ["EN", "OK"]
output = "GATE"
doc = "DS1 p. 7"

[[part.circuit.switch]]
between = ["IN", "OUT"]
on = { high = ["GATE"] }
off = "blocks"
doc = "DS1 p. 8"
```

better_erc follows the condition back through the gates to the pins. The inspector then says that the switch is closed while `EN` is high and `FAULT` is low.

If a gate has a `supply`, the switch also depends on that supply. Without it, the output of the gate is not high, and nobody knows whether it is low.

A buffer or an inverter from one pin to another passes a signal but no current. A level translator with a direction pin is described in this way, with one buffer for each direction.

### A circuit inside a circuit

A chip with two equal halves can use one circuit twice. Write the half as a circuit of its own in a [circuit file](#circuits-of-one-project), and use it with `part`. `pins` joins each pin of the inner circuit to a node of the outer one, and `values` sets its parameters.

```toml
[[part]]
name = "EX200"

[part.circuit]
pins = ["IN", "OUT", "EN"]

[[part.circuit.part]]
name = "X1"
circuit = "half"
pins = { A = "IN", B = "OUT", ON = "EN" }
doc = "DS1 p. 5"

[[part]]
name = "half"

[part.circuit]
pins = ["A", "B", "ON"]

[[part.circuit.switch]]
name = "S"
between = ["A", "B"]
on = { high = ["ON"] }
off = "blocks"
doc = "DS1 p. 5"
```

The switch inside `X1` is called `X1.S` in findings and in the inspector. Join every pin of the inner circuit: a pin that is left out makes the part "not known", because nobody says whether it is open or forgotten.

## A fact is written once

A circuit replaces the keys that say the same. If an element states a fact with certainty, better_erc fills in the key, and the loader refuses an entry that also writes it.

An element with `from_figure = true` is no certain statement. It fills in no key, and you can still write the key beside it. The key `pull` is the exception: it is refused in every entry with a circuit.

| Key of the entry | Follows from |
|---|---|
| `pull` of a pin | A resistor from the pin to a supply or a ground, if it is always there, or there while pins have a level or supplies are present |
| `fail_safe` of a pin | A diode without `on` from the pin to a supply: the pin is not fail-safe |
| `dead_battery_rd` of a pin | A resistor to ground with `unpowered` and without `joined` |
| `reverse_blocked` | `off = "blocks"` at every switch between two pins |
| `load_disconnect` | The switch from the switching node of a boost converter to its output. If the circuit does not settle it, the key may stay in the entry |
| `figures.output_discharge` | The resistor from the output to ground while the switch is open |

`rest` is the only exception. It states when two nodes are joined, for a chip whose elements do not say it. It may repeat what an element says:

```toml
[[part.circuit.rest]]
between = ["IN", "OUT"]
closed = { high = ["EN"] }
otherwise = "blocks"
doc = "DS1 p. 8"
```

### A script for a table of states

A multiplexer has one decoder and many switches, and the datasheet gives them as one table. A `scripted` part says that table as a short script in [Rhai](https://rhai.rs), instead of a switch with its own condition for each row:

```toml
[[part.circuit.scripted]]
name = "MUX"
pins = { S1 = "S1", S2 = "S2", D = "D", A0 = "A0", VDD = "VDD" }
script = '''
fn reads() { #{ A0: "level", VDD: "supply" } }
fn rest(pin) {
    if pin.VDD == "unpowered" {
        return #{ D: #{ S1: "unknown", S2: "unknown" } };
    }
    let is_second = pin.A0 == "high";
    #{ D: #{
        S1: if is_second { "open" } else { "closed" },
        S2: if is_second { "closed" } else { "open" },
    } }
}
'''
doc = "DS1 p. 9"
```

- `reads()` names the pins that decide. A `"level"` is `"high"` or `"low"`, a `"supply"` is `"powered"` or `"unpowered"`.
- `rest(pin)` gets one state of these pins and says for pairs of pins whether they are `"closed"`, `"open"` or `"unknown"`.
- A pair that `rest` names in some states only is not known in the others.
- A script gives no resistance, so the ways through it have none.

better_erc asks `rest` about every state once, when it reads the part file, and keeps the answers as a table. No check runs a script. If a level is not known on the board, better_erc works out what follows from the answers for both levels.

| Limit | Value |
|---|---|
| Steps of all runs of one script | 1,000,000 |
| States of the pins that `reads` names | 256, which is eight pins |
| Pairs of pins that one run tells of | 128 |
| Answers in the table: states times pairs | 8192 |

A script that reaches a limit gives no table. What it would say is then not known, and the reason names the limit.

Only the scripts in the part files built into better_erc run. A script has no access to files, the network or a clock, but its memory has no limit as a whole. A script in a part file of your project is therefore refused: the entry stays, and the inspector shows the part as not known with this reason.

## What is not known

Write down what the datasheet says, and leave out the rest. A missing element means that nobody knows it, never that it is not there.

better_erc cannot follow every element. These make the answer "not known", and the inspector shows them:

- A comparator, an operational amplifier, or a latch that decides whether a switch is closed. It decides by a voltage, or by what happened before.
- The output stage of a gate that drives a pin. The signal is followed, but not the current from the supply of the gate.
- A `part` that has no circuit, or whose pins are not all joined.
- A `scripted` part in a part file of your project. [Its script does not run](#a-script-for-a-table-of-states). Describe such a chip with a `rest` or a switch for each state.
- A `scripted` part whose script reaches a limit or has an error. The inspector shows the reason.
- Two clamps against each other, or a clamp against a diode.
- A switch without `off`. While it is open, a diode in either direction may remain.
- A switch that a voltage or a current works, instead of the level of a pin.
- A depletion or junction field-effect transistor, which conducts without a gate voltage.
- A capacitor, or a voltage or current source.

No check concludes that a way is open because of such an element.

## From elements to ways

A check asks whether a current can pass from one pin to another. better_erc therefore joins the elements of a circuit into ways, each from one pin to another. The ways are what the inspector lists and what the checks use.

- **In series**, the conditions of all elements have to hold. The resistances add up, but only if every element has one. A switch of 20 mΩ in front of a switch without a value gives a way without a value.
- **Side by side**, two ways of the same kind become one way that conducts when either of them does. It keeps only the voltages and limits that both have, and no resistance, unless one of them is 0 Ω at all times.
- **A pin that the symbol does not have** makes a way "not known" if the other end of that way is a pin of the symbol.

A diode between a signal pin and a supply or a ground is a protection diode. A check that follows a signal or a supply through the chip does not go through it. The diode stays in the list of ways, and a check that looks for such diodes finds it. A diode beside a contact, or between two supplies, can carry the current of the circuit, so it is a way like any other.

A way has at most eight elements. If a circuit is larger than better_erc can follow, the inspector says where it stopped.

## What the checks do with a circuit

A check asks about a [power state](app/power-states.md#choose-a-state): which rails are on, and which pins are high. A way is then conducting, open, or not known. A finding that rests on a way that is not known, or on a block diagram, is an estimate or a warning.

| Check | What it takes from the circuit |
|---|---|
| [`BKF-3`](checks/bkf/bkf-3.md) | A pass gate that stays closed while the rail of one side is off |
| [`BKF-4`](checks/bkf/bkf-4.md) | The diode from the output of a load switch to its input, and a switch that stays closed while its input loses its source |
| [`BKF-5`](checks/bkf/bkf-5.md) | The diode of a linear regulator, or a switch that blocks |
| [`BKF-6`](checks/bkf/bkf-6.md) | A diode, a switch, or a resistor between two supplies of a chip |
| [`BKF-10`](checks/bkf/bkf-10.md) | When the internal pull-ups of a translator are there |
| [`SEQ-9`](checks/seq/seq-9.md) | The resistor that discharges an output while the switch is open |
| [`USB-2`](checks/usb/usb-2.md) | The voltage at which a port protector opens, and a diode past it |
| [`USB-7`](checks/usb/usb-7.md), [`USB-20`](checks/usb/usb-20.md) | Rd that a port protector shows while the board has no supply |
| [`USB-18`](checks/usb/usb-18.md) | The voltage of a clamp, and a protector that opens below VCONN |
| [`CONN-1`](checks/conn/conn-1.md) | A clamp to ground, or a switch that opens above a voltage, and the side it watches |
| [`ANA-26`](checks/ana/ana-26.md) | The channels of an analog switch, and the diodes to its supplies |
| [`DRV-9`](checks/drv/drv-9.md) | The flyback diodes and clamps inside a driver |
| [`DBG-7`](checks/dbg/dbg-7.md) | A pull inside the chip that holds an open enable pin |

The other checks that read an internal pull do not ask for its condition. For them, a pull-up that is there only while `OE` is high counts as always there. They do not see a pull at all if its condition names an inner node, such as a register bit, or uses `joined` or `unpowered`.

A circuit also decides the voltages of the power states. A pass gate passes no more than the supply in `passes_up_to`. A protector passes nothing above the highest voltage at which it opens. Between its lowest and its highest voltage, the answer is "not known". If `set_by` names a pin, the resistor from that pin to ground on the board chooses the row of the table.

## Look at a circuit

- `berc circuit part AOZ1375DI` prints the circuit of a part, and `berc circuit part --list` names the parts that have one. Add `--project PATH` to read the part files of a design too. An entry there replaces the built-in entry of the same name.
- [The inspector of the app](app/trace.md#look-inside-a-chip) shows a picture of the circuit and lists the ways in it. For each way it says whether it conducts in the state shown, and why not.
- The [signal trace](app/trace.md#start-a-trace) names the element that each step through a chip takes.

### Read the picture

The picture shows the chip as a box with its pins on the edge, on the same sides as in the symbol of the sheet. Each way between two pins has a row. Supplies are at the top and grounds at the bottom, so a pull-up goes up from its row and a clamp to ground goes down. In the inspector and in a narrow tile, a pull-up or a clamp has a row of its own, with the sign of its supply or ground at the end.

| In the picture | Meaning |
|---|---|
| Solid lines | The element conducts in the state shown |
| Grey with a gap | It is open |
| Dashed with a question mark | It is not known whether it conducts |
| Dashed with an unequal sign | The channels that it stands for are in different states |
| A contact with a diode beside it | A switch that leaves this diode while it is open |
| A contact with two opposed diodes beside it | A switch with `off = "blocks"` |

An element that is on no way between two pins also has a question mark. A gate that only drives a switch is such an element: the picture marks it, although better_erc follows the condition through it. The list of ways below the picture says when the switch is closed.

The name and the value of an element are above it, and its condition and its limits are below it. The channels of a `repeat` are drawn once, under a header that names them all. If they are in different states, they are drawn once for each state, with how many channels that is and their pins. A repeat is drawn channel by channel if something outside it joins only one of its channels.

An element without a symbol of its own, such as a transistor, is a box with the names of its terminals.

## Circuits of one project

The `parts/` directory of a project can hold part files with a circuit. An entry can also name a circuit file that is beside the part file, either a `.circuit` file or its text form, whose name ends with `.circuit.toml`:

```toml
[[part]]
name = "EX200"
match = ["EX200*"]
circuit = "ex200.circuit"
```

The first circuit of the file is the inside of the part. The others are building blocks that it uses.
