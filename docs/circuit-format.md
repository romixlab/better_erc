# The circuit format

A circuit can be drawn in KiCad, written as a SPICE netlist, or read out of a datasheet. better_erc turns each of these into the same objects: pins, nodes, and devices with named terminals. This page describes these objects, their text form, the file they are stored in, and what the importers keep. It is for anyone who reads or writes circuits with a program, or who wants to know what a conversion loses.

The format covers the inside of a part as well as a whole schematic. A load switch is a circuit with four pins and a few transistors. A board is a circuit without pins and with several sheets.

## Convert and show a circuit

`berc circuit show` prints any source in the text form, and `berc circuit convert` writes it to a file:

```sh
berc circuit show models/loadswitch.lib
berc circuit convert loadswitch.kicad_sch loadswitch.circuit
berc circuit show loadswitch.circuit --edit 0
berc circuit show loadswitch.kicad_sch --no-drawing
```

The ending of the second file decides what `convert` writes: `.circuit` is the file described [below](#the-file), and `.toml` is the text form. When the `.circuit` file is there already, `convert` adds the changes to it as one more edit. `--edit` shows the file as it was after an earlier edit, where 0 is the file as it was made. `--no-drawing` leaves out how the circuit is drawn, which is often most of the text.

Both commands name on the standard error output what the source holds and the circuit does not. Included files are read only from the folder of the source and below it. `--folder` names a higher folder.

For readable git diffs, add `*.circuit diff=kicad` to `.gitattributes`, as [Readable git diffs](git-diffs.md) describes for KiCad files.

## What a circuit is made of

A library holds circuits, and a circuit holds objects. Every object has an id, may have a name, and may say where it is documented (`doc`) and whether it was only read from a block diagram (`from_figure`).

| Object | What it is |
|---|---|
| `pin` | A connection to the outside, joined to a node |
| `node` | A point where terminals join |
| `parameter` | A named value that expressions use |
| `resistor`, `capacitor`, `inductor`, `coupling` | Passive devices; a coupling joins inductors that share a core |
| `diode`, `zener`, `bjt`, `fet` | Semiconductors |
| `switch`, `line` | A switch between two nodes, and a transmission line |
| `voltage_source`, `current_source` | A constant value, and optionally a pulse, a sine, or corners joined by straight lines |
| `controlled_source`, `expression_source` | A source that follows a voltage or a current, and one that an expression computes |
| `laplace_source` | A source that filters its input; the transfer function is an expression over the complex frequency `s` |
| `op_amp`, `comparator`, `gate`, `latch` | Building blocks with an ideal function |
| `part` | A part or another circuit of the library, used as a whole |
| `scripted` | A part that a Rhai script describes; the script is stored as text; [The inside of a chip](part-circuits.md#a-script-for-a-table-of-states) says how a checker runs it |
| `repeat` | Objects that exist once for each channel but are written once |
| `rest` | A statement about when two nodes are joined, for a chip whose elements do not say it |
| `wire`, `junction`, `no_connect`, `label` | The drawn connections, each with the node it belongs to |
| `symbol` | A drawn symbol, which many objects share |
| `unit` | A further symbol of a part that has several, or a symbol that stands for no device |
| `sheet_box` | The box that stands for another sheet |
| `caption`, `graphic` | A field of a device as drawn, and the texts and figures of a sheet |

A device joins its terminals to nodes, never to another device. The terminals have names, such as `drain`, `gate`, and `source`, so no reader has to know an order. An internal pull-up is an ordinary resistor between two nodes.

A value has a `min`, a `typ`, and a `max`, of which any may be missing, in a unit that the field fixes: ohms, volts, or seconds, always without a prefix. Instead of `typ`, an expression over the parameters can give the value. Programs get an expression as a tree and never have to parse text.

A switch, a resistor, and a few other devices can depend on a condition. `on` lists the nodes that must be high or powered, `off` says what remains when the switch is open, `opens_above` gives the voltage at which it opens by itself, and `passes_up_to` names the node that limits what it passes.

Positions are optional. A circuit without sheets and places is complete.

## The drawing

A drawn circuit has sheets, and each object says on which sheet it is drawn. All lengths are nanometres. The y axis points down, as in KiCad.

A device that is drawn has a `place`: the point where its symbol stands, the number of quarter turns counterclockwise, and whether it is mirrored first. It also names its `symbol`. The symbol is an object of its own, so a hundred resistors share one. Without a symbol, a viewer draws the usual one for the kind of device.

A symbol has two lists:

- `contacts` are the points where wires end. Each one names the terminal of the device that it belongs to, such as `drain`, or the pin of a part. It also gives the line of the pin and the texts of its name and number.
- `marks` are the figures: rectangles, circles, arcs, paths, curves, and texts, each with its line and its fill.

The points of a symbol are relative to the place of the device, and turn with it. `Place::on_sheet` and `Contact::on_sheet` in `circuit_model` compute where they are on the sheet. Texts stay readable in every turn, and the number of a pin stays above its line, or left of it. Wires, junctions, figures of a sheet, and all other objects without a place use points of the sheet.

A wire names its node, so a reader does not have to find out what touches. A bus is a wire with `bus = true` and has no node. A part with several units is one device: its first unit is the place of the device, and each further unit is a `unit` object that points to it.

A width of 0 and a missing color mean that the viewer uses its own.

## The text form

The text form is TOML. It is what `berc circuit show` prints, what a git diff shows, and what is convenient to write by hand. This is a load switch with a pull-down on its enable pin:

```toml
[[part]]
name = "SW1"
[[part.circuit.switch]]
between = ["IN", "OUT"]
ohms = { typ = 0.02, max = 0.03, doc = "p. 5" }
on = { high = ["EN"] }
off = "blocks"
[[part.circuit.resistor]]
between = ["EN", "GND"]
ohms = 1e6
```

The short forms expand into whole objects. `between` gives the two terminals of a device with two like ends, a plain number is a value with only a `typ`, and a node that a device names does not have to be listed. When a circuit lists neither pins nor nodes, as above, every node is a pin; `pins = ["IN", "OUT"]` lists them otherwise. The writer uses the short form wherever it says the same. Text that it wrote stays unchanged when it is read and written again, including the comments above objects.

Objects appear in a fixed order: pins, nodes, and then everything else in the order it was added. An id is only written where it does not follow from what the object is.

## The file

A `.circuit` file is a tape of the crate `ww_tape`: a sequence of checked blocks to which programs only append. The crate `circuit_tape` reads and writes it. All of its functions work on bytes, so they also run where there is no file system.

### Keys

The file has one track, `circuit/objects`, on which every record has a key and the newest record of a key counts. Every circuit, sheet, and object is one key of 16 bytes. Its numbers are stored with the highest byte first:

| Bytes | Field | Meaning |
|---|---|---|
| 0 and 1 | branch | Always 0; the place for branches of a circuit within one file |
| 2 to 5 | scope | The sheet that the object is drawn on, or its circuit when it is on none; 0 for circuits and sheets themselves |
| 6 and 7 | class | 1 circuit, 2 sheet, 3 pin, 4 node, 5 parameter, 6 device, 7 wire, 8 label, 9 repeat, 10 rest, 11 symbol, 12 unit, 13 junction, 14 no-connect mark, 15 graphic, 16 sheet box, 17 caption |
| 8 to 15 | id | The id of the object |

Keys sort by these fields, so all wires of one sheet lie next to each other. One track is enough because the class in the key already separates the kinds, and most edits touch objects of several classes at once.

### Ids

An id never changes, not when the object is renamed, moved, or given another value. Objects have ids of 64 bits, and circuits and sheets have ids of 32 bits. An id is unique within the file.

An importer derives the id from what the object is: its circuit, its kind, and its name, or the nodes it joins when it has no name. Drawn objects other than wires and labels also count where they are drawn. The same source therefore always gives the same ids, and importing a changed source changes only the objects that differ. An editor draws random ids for new objects.

Two circuits or sheets can get the same 32-bit id by chance. Importing and opening such a library fails with an error that names both. A program that merges two files has to make the same check, because each of the two files can be correct by itself.

### Records

A record is encoded with `shrink_wrap`, a compact binary encoding. Its types are in `circuit_tape::records`, apart from the types that programs work with, so those can change without touching the format. Every file contains a description of its record types. A program can therefore name the kinds and fields that a newer program wrote.

The order of the objects is a number in each record, with gaps of 1024 between neighbors. Inserting an object between two others usually changes no other record.

### Edits

Each edit is one group of records: a reader sees all of it or nothing. The clock of the track counts edits from 0, not time, so a file depends only on what was put into it. Writing the same library as a new file gives the same bytes.

An edit appends only the keys that changed. Earlier states stay in the file and can be opened by their number. Undoing an edit is another edit that writes the older values.

### How the format grows

A new field is appended at the end of its record with a default value, and a new kind is appended at the end of the list of kinds. Nothing is removed or reordered. A test compares the record types with their saved description and fails when a change breaks this rule.

A newer program reads an older file, and missing fields get their defaults. A fixture written before a field was added proves it in the tests.

An older program opens a newer file as well:

- An object of a kind it does not know is kept as an unknown object with its name.
- An object with fields it does not know keeps its original bytes. The fields are named when the file opens, and in the text form.
- Such an object can stay or be deleted. Changing it is refused with a reason, because writing it would drop the fields. Every other object can be edited.
- The newer type description stays in the file.

The version number does not decide which of the two is newer. A program compares the types that the file describes with its own, so two builds of one version with different types do not lose anything either. There are two more cases:

- The file has fields or kinds that the program does not know, and lacks some that it does know. Such a file can be read but not changed.
- The file has another field or kind in a place that the program uses. Such a file does not open, and the error names the field.

The record types have a version of their own, which a release of the other crates does not change. A test fails when that version changes without a new saved description.

### Damage

Every block has a checksum. A file that was cut or changed either fails to open with an error, or opens with a list of what is missing. A damaged file is never written to.

### Size and time

Measured with `cargo run --release -p circuit_tape --example numbers` on a laptop with an x86-64 processor:

| What | Size | Time |
|---|---|---|
| One chip with 9 objects, new file | 24 KiB | |
| Three chips with 70 objects, new file | 36 KiB | |
| The first edit of a file | 24 KiB more | |
| Each later small edit | 4 KiB more | |
| 1000 objects | 200 KiB | 7 ms to 12 ms to open |
| 10 000 objects | 1.75 MiB | 80 ms to 140 ms to open, about as long to write |

A closed file ends on a boundary of 4096 bytes. In a small file, the type description takes most of the space. The first edit repeats it, so that one damaged block does not lose it.

### Limits

Reading and writing check the same limits, which are constants in `circuit_model::limits` and `circuit_tape`:

| What | At most |
|---|---|
| A file | 1 GiB |
| Objects in a library, circuits and sheets included | 200 000 |
| A name | 1024 bytes |
| A script, a comment, or a document reference | 64 KiB |
| Levels of an expression | 64 |
| Parts of one expression | 10 000 |
| Entries of a list, such as the corners of a waveform | 10 000 |
| The text form | 64 MiB |

## What the SPICE importer reads

The crate `circuit_spice` reads netlists in the syntax of ngspice. Each `.subckt` becomes a circuit. Elements outside of any `.subckt` become a circuit named after the file.

| Netlist | Circuit |
|---|---|
| `R`, `C`, `L`, `K` | `resistor`, `capacitor`, `inductor`, `coupling` |
| `D` | `diode`, or `zener` when its model has a breakdown voltage (`BV`) |
| `Q`, `M`, `J` | `bjt`, `fet` |
| `S` with a model of type `SW` | `switch` with a controlling voltage |
| `W` with a model of type `CSW` | `switch` with `senses`, the device whose current controls it |
| `T` | `line` |
| `V`, `I` with `DC`, `AC`, `PULSE`, `SIN`, `PWL` | `voltage_source`, `current_source` |
| `E`, `F`, `G`, `H` | `controlled_source`, or `expression_source` with `VOL=`, `CUR=`, or `VALUE=` |
| `E`, `F`, `G`, `H` with `POLY` | `expression_source` with the polynomial written out |
| `E`, `G` with `TABLE` | `expression_source` with the function `table(input, x1, y1, x2, y2)` |
| `E`, `G` with `LAPLACE` | `laplace_source` with its input and its transfer function |
| `B` | `expression_source` |
| `X` | `part` that uses another circuit |
| `.model` | The values on each device that uses the model |
| `.param`, `PARAMS:` | `parameter` objects of each circuit that uses them |
| `.func` | Put into every expression that calls it |
| `.include`, `.lib` | The included file, or the named section of it |

Comment lines directly above an element stay with it. Names keep the spelling of their first use, although SPICE does not distinguish upper and lower case.

Everything else is named in a note with its file and line, such as an unknown element, `.if`, `FREQ` sources, and values that a device does not hold. SPICE's node 0 inside a `.subckt` is the ground of the whole netlist; the importer keeps it as a node `0` and adds a note.

A netlist is foreign input. Files are read only within the folder of the main file, or the one that `--folder` names, also when a link points elsewhere. One file may have 16 MiB and all files together 64 MiB. At most 256 files are included, 16 levels deep, and subcircuits nest at most 16 levels deep. All functions of a netlist together expand to at most 1 000 000 parts of expressions, and one that calls itself stays a call, with a note.

## What the KiCad importer reads

The crate `circuit_kicad` reads a schematic through the same reader as the checks. KiCad is only imported from: nothing writes a circuit back into a KiCad file.

- The hierarchical labels of the root sheet are the pins. A schematic without them, such as a whole board, is a circuit without pins.
- Every net is a node. Sheets below the root belong to the same circuit, and each object says on which sheet it is drawn.
- The whole drawing is kept: wires, buses, junctions, labels, symbols with all units, sheet boxes, texts, tables, figures, and the title block. A test compares every wire end of the test schematics with what it meets in KiCad.
- A bus entry becomes a short wire. Groups are not kept, but what is in them is; a note says so. Pictures and the frame of the drawing sheet are not kept.
- A symbol that is not fitted is no device, with a note. It stays in the drawing as a `unit` without a device.

What a symbol becomes depends on its simulation fields when it has them: `Sim.Device`, `Sim.Type`, `Sim.Params`, `Sim.Pins`, and `Sim.Name`. A symbol without these fields is read by its part class, its pin names, and its value. A tolerance in the value, such as `10k 1%`, gives the `min` and the `max`.

A symbol whose kind or terminals remain unclear becomes a `part` with its pins, and a note says why. A part's pins are named by their names where these are unique, and otherwise by their numbers.

## Compare two circuits

`circuit_model::meaning::differences` compares two circuits by what they are: the devices, how they are joined, and their values. Ids, order, drawing, device names, and the names of inner nodes do not count. The tests use it to show that a KiCad sheet and a SPICE netlist of the same load switch give the same circuit.
