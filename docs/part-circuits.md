# The inside of a chip

A load switch, a level translator, and a port protector all join two pins of a chip, but only under a condition. The pin names do not say which one. If a part file holds the circuit inside the chip, better_erc knows which pins are joined, when, and through what. It uses this to find a current that flows back into a rail, a pull-up that is missing while the board is off, and the next step of a signal trace.

This page is for anyone who adds a circuit to a part file. [The part database](part-database.md) describes the rest of the file.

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
| `clamp` | `from`, `to`, `volts` | Conducts only above its voltage |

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

## A fact is written once

A circuit replaces the keys that say the same. The loader refuses an entry that states a fact in both places.

| Key of the entry | Follows from |
|---|---|
| `pull` of a pin | A resistor from the pin to a supply or a ground; the key is refused for every pin of the entry |
| `fail_safe` of a pin | A diode from the pin to a supply: the pin is not fail-safe |
| `dead_battery_rd` of a pin | A resistor to ground that is there without a supply |
| `reverse_blocked`, `load_disconnect` | What remains when the switch is open |
| `figures.output_discharge` | The resistor from the output to ground while the switch is open |

`rest` is the only exception. It states when two nodes are joined, for a chip whose elements do not say it. It may repeat what an element says:

```toml
[[part.circuit.rest]]
between = ["IN", "OUT"]
closed = { high = ["EN"] }
otherwise = "blocks"
doc = "DS1 p. 8"
```

## What is not known

Write down what the datasheet says, and leave out the rest. A missing element means that nobody knows it, never that it is not there.

better_erc follows a condition from a pin. It cannot follow every element yet: a buffer or a gate that drives a switch, another part inside the circuit, and a `scripted` part whose script did not run. Such an element makes the answer "not known", and the inspector names it. No check concludes that a way is open because of it.

## From elements to ways

A check asks whether a current can pass from one pin to another. better_erc therefore joins the elements of a circuit into ways, each from one pin to another. The ways are what the inspector lists and what the checks use.

- **In series**, the conditions of all elements have to hold. The resistances add up, but only if every element has one. A switch of 20 mΩ in front of a switch without a value gives a way without a value.
- **Side by side**, two ways of the same kind become one way that conducts when either of them does. It keeps only the values and limits that both have.
- **A pin that the symbol does not have** makes a way "not known" if the other end of that way is a pin of the symbol.

A way has at most eight elements. If a circuit is larger than better_erc can follow, the inspector says where it stopped.

## Look at a circuit

- `berc circuit part AOZ1375DI` prints the circuit of a part, and `berc circuit part --list` names the parts that have one.
- The inspector of the app lists the ways inside the selected chip, and whether each one conducts in the state shown.
- The signal trace names the element that each step through a chip takes.

## Circuits of one project

The `parts/` directory of a project can hold part files with a circuit. An entry can also name a circuit file that is beside the part file, either a `.circuit` file or its text form, whose name ends with `.circuit.toml`:

```toml
[[part]]
name = "EX200"
match = ["EX200*"]
circuit = "ex200.circuit"
```

The first circuit of the file is the inside of the part. The others are building blocks that it uses.
