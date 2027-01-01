---
name: berc-schematic-drawing
description: Use when drawing, editing or tidying a KiCad schematic sheet to better_erc's style, fixing DRAW or WIRE findings, moving overlapping symbol fields with `berc place-fields`, or planning the blocks of a sheet with `berc arrange`.
---
# Draw schematics the better_erc way

<!-- Blocks between `berc:from` lines are written by `just skills-text` from the code and the book; edit their source, not this file. -->

## Rules

- Close the sheet in KiCad before editing its file. KiCad's next save overwrites the edit; `~NAME.kicad_sch.lck` beside the file says it is open.
- Read [references/drawing-guide.md](references/drawing-guide.md) before drawing a new sheet: it has the measures and the reasons.
- Check the result with `berc check PATH --only DRAW,WIRE`, and compare the netlist before and after: tidying never changes a connection.

## What the checks look for

Each line is a mistake. `berc explain ID` says how to correct it.

<!-- berc:from checks DRAW WIRE -->

- `DRAW-1` Ground symbol not pointing down
- `DRAW-2` Positive supply symbol not pointing up
- `DRAW-3` Pin, wire end or label off the connection grid
- `DRAW-4` Wire meets another wire without a junction
- `DRAW-5` Diagonal wire segment
- `DRAW-6` Wire on top of another wire, or of zero length
- `DRAW-7` Wire running through a symbol body, a field or a label
- `DRAW-8` Reference or value reads vertically
- `DRAW-9` Text overlaps other text, a symbol or a wire
- `DRAW-10` Stacked labels not aligned
- `DRAW-11` Net label written vertically
- `DRAW-12` Symbol drawn against the left-to-right signal flow
- `DRAW-13` Sheet symbol with inputs on the right or outputs left
- `DRAW-14` Connector drawn in the middle of the circuit
- `DRAW-15` Decoupling capacitor drawn far from its power pin
- `DRAW-16` Drawing too small for its sheet, or into the frame
- `DRAW-17` Drawing not centred on the sheet
- `DRAW-18` Sheet too dense to read at its paper size
- `DRAW-19` Title block without a title, revision or date
- `DRAW-20` Sheets of one project with different revisions
- `DRAW-21` Mixed paper sizes, or a sheet larger than A3
- `DRAW-22` Reference designator hidden on a placed part
- `DRAW-23` Field says not fitted, but the DNP attribute is not set
- `DRAW-24` Text smaller than 1.27 mm
- `DRAW-25` Sheet without a meaningful name, or a title used twice
- `DRAW-26` Calculated part without a note that gives the calculation
- `DRAW-27` Colour set by hand on a wire, label or text
- `DRAW-28` Label not lying on its wire
- `DRAW-29` Pin joined directly to another pin without a wire
- `DRAW-30` Several power symbols of one rail on one pin group
- `DRAW-31` Section of a sheet without a heading
- `DRAW-32` Free-standing text, or a note of no known kind
- `DRAW-33` Note laid out as a table in plain text
- `DRAW-34` Items closer than their clearance margins
- `DRAW-35` Capacitor between a rail and ground drawn horizontal
- `DRAW-36` Near-miss alignment
- `DRAW-37` Note box about a part without a leader to it
- `DRAW-38` Leader line crosses a wire, a part or text
- `DRAW-40` Wiring much longer than it needs to be
- `DRAW-39` Nets that run together drawn as single labels
- `DRAW-41` Wire bending right at a pin or a power symbol
- `DRAW-42` Touching items too close in colour
- `DRAW-43` Sentence starting with a lower-case letter
- `DRAW-44` Two sections of a sheet closer than the section gap
- `DRAW-45` Section headings just off a shared row or column
- `DRAW-46` Leader into a small part off centre or not diagonal
- `DRAW-47` Run-on note text
- `DRAW-48` Functional block with no note on its sheet
- `DRAW-49` Placeholder left in a note, a text or a field
- `DRAW-50` Note reference to a note the notes file does not have
- `DRAW-51` Block name that contradicts its parts
- `DRAW-52` Parts joined to their sheet by labels alone
- `DRAW-53` Sheet joined by labels more than by wires
- `DRAW-54` Part far from the other parts of its nets
- `DRAW-56` Net in pieces where a wire would do
- `DRAW-57` The same circuit drawn twice
- `DRAW-58` Blocks joined by labels where wires would do
- `DRAW-59` Bus broken out into labels where wires would do
- `WIRE-1` Net with a single pin
- `WIRE-2` Net names that differ only in case, separator or suffix
- `WIRE-3` Label not attached to a wire or pin
- `WIRE-4` Sheet pin without a label inside, or unconnected outside
- `WIRE-5` Power symbol and a signal label with the same name
- `WIRE-6` Global label used on one sheet only
- `WIRE-7` No-connect flag on a pin that also has a wire
- `WIRE-8` Unconnected pin without a no-connect flag
- `WIRE-9` No-connect flag on a pin that must be tied
- `WIRE-10` Hidden power pin connected by name
- `WIRE-11` Unnamed net with many pins or crossing sheets
- `WIRE-12` Same label text in different scopes
- `WIRE-13` Output pin whose net reaches no input
- `WIRE-14` Ground-named pin on a net that is not a ground
- `WIRE-15` Four-way junction or a label over several wires
- `WIRE-16` Bus member, width or index mismatch
- `WIRE-17` ERC or DRC rule silenced in the project file
- `WIRE-18` Wire joining two different net names
- `WIRE-19` KiCad's own ERC or DRC has open errors

<!-- berc:from-end -->

## Move overlapping fields

<!-- berc:from command place-fields -->

Move symbol fields that overlap something into a column beside their body (DRAW-9, DRAW-34).

Each placed symbol whose shown fields overlap text, a body, a wire or the sheet edge, or come closer than the drawing.clearance margins, gets the first that clears them: rating fields touching a power symbol hidden in place; a column (Reference, Value, the rest) on the first side where it hits nothing (above first for a horizontal two-pin part, else right); Reference and Value at the ends of a packed two-pin part, the rest hidden; a column shortened by its last rating fields. Text stays upright. The layout follows the drawing.fields settings (line pitch 2 mm, 0.635 mm from the body, on 0.25 mm steps); a column clear of everything but off that style is placed again, and fields more than 2 mm from their body too. Bodies, wires, labels, power symbols and notes never move. A dry run by default; --write edits the .kicad_sch files in place.

```sh
berc place-fields [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one .kicad_pro, or the .kicad_pro; default `.`
- `--sheet <NAME>`: Only this sheet: its name in the parent sheet or its file
- `--write`: Edit the .kicad_sch files in place; without it nothing is written
- `--set <NAME=VALUE>`: A setting over its default, repeatable: `drawing.clearance.text=0.5`, `drawing.clearance.spacing=sparse`, `drawing.fields.pitch=2.54`

Exit codes: 0 planned (or written), 2 usage, read or write error; nothing is written when any file fails to edit or is open in KiCad.

A written file differs only in the moved fields' (at ...) and justify, the hidden fields' (hide yes), and its moved symbols lose (fields_autoplaced yes), so KiCad keeps the new places. Close the schematic in KiCad before --write: a sheet that KiCad has open, by its own lock file or that of the root schematic, is refused.

```sh
berc place-fields
berc place-fields hw/board
berc place-fields hw/board --sheet power --write
```

<!-- berc:from-end -->

## Plan a sheet

<!-- berc:from command arrange -->

Propose a placement of a sheet's blocks that draws more of the nets between them as wires and buses (DRAW-39, DRAW-58).

Each sheet is reduced to blocks (ICs, connectors, sheet symbols, wired groups of more than DRAW-52.parts_max parts) and the signal nets between them. Nets that travel together become buses. The blocks are placed in columns from several starts (drawing.arrange.starts) improved over drawing.arrange.passes rounds, the pins of each sheet symbol are ordered by their partners, and each net between neighbours is routed on the grid. A net to more than drawing.arrange.places_max places keeps its labels. Read-only: nothing is written.

```sh
berc arrange [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one .kicad_pro, or the .kicad_pro; default `.`
- `--sheet <NAME>`: Only this sheet: its name in the parent sheet or its file
- `--format <FORMAT>` (`text`, `json`); default `text`
- `--svg <FILE>`: Write an SVG preview of the proposal: to FILE for one sheet, else one file per sheet beside it
- `--set <NAME=VALUE>`: A setting over its default, repeatable: `drawing.arrange.starts=16`, `drawing.arrange.places_max=5`

Exit codes: 0 arranged, 2 usage or read error.

```sh
berc arrange hw/board
berc arrange hw/board --sheet mcu
berc arrange hw/board --sheet matrix --svg matrix.svg
berc arrange hw/board --format json --set drawing.arrange.starts=16
```

<!-- berc:from-end -->

## More

- [references/drawing-guide.md](references/drawing-guide.md): every rule with its measures
- [references/settings.md](references/settings.md): the settings of the drawing checks
- [references/place-fields.md](references/place-fields.md): how `berc place-fields` chooses a layout, its settings
- [references/arrange.md](references/arrange.md): what makes a block and a bus for `berc arrange`, its settings
- [references/kicad-tips.md](references/kicad-tips.md): the KiCad commands for the rules

<!-- berc:covers TOOL-13 TOOL-22 -->
