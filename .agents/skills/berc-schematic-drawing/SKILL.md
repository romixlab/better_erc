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

- `DRAW-1` Ground symbol not pointing down (rotated or mirrored)
- `DRAW-2` Positive supply symbol not pointing up (negative rails pointing down are right)
- `DRAW-3` Symbol pin, wire end, label anchor or sheet pin off the 1.27 mm connection grid ≈ WIRE-3
- `DRAW-4` Wire end or pin on the middle of another wire without a junction: drawn as a T, not connected ≈ WIRE-15
- `DRAW-5` Diagonal wire segment
- `DRAW-6` Wire drawn on top of another wire, or of zero length (left over after a drag)
- `DRAW-7` Wire running through a symbol body, a field or a label
- `DRAW-8` Reference or value reading vertically: the fields of a rotated part turned with it instead of being placed horizontally
- `DRAW-9` Text overlapping other text, a symbol body or a wire (fields, labels, notes)
- `DRAW-10` Labels stacked next to each other but not aligned (anchors a grid step or two apart)
- `DRAW-11` Net label written vertically where a horizontal wire stub would carry it
- `DRAW-12` Symbol placed so its inputs face right and its outputs left (pin types as drawn, after rotation and mirror), against the sheet's left-to-right flow
- `DRAW-13` Hierarchical sheet symbol with input pins on its right side or output pins on its left
- `DRAW-14` Connector drawn in the middle of the circuit instead of at the sheet's edge, with its protection beside it
- `DRAW-15` Decoupling capacitor drawn far from the power pin it serves, or on another sheet ≈ LAY-17
- `DRAW-16` Drawing fills too little of the sheet (paper too big for it) or runs into the frame or the title block
- `DRAW-17` Drawing not centred on the sheet
- `DRAW-18` Sheet too dense to read at its paper size: split it
- `DRAW-19` Title block without a title, revision or date, or with a text variable that does not resolve
- `DRAW-20` Sheets of one project with different revisions in their title blocks
- `DRAW-21` Sheets of one project on mixed paper sizes, or a sheet larger than A3
- `DRAW-22` Reference designator hidden on a placed part (power symbols, logos and mounting holes aside)
- `DRAW-23` Value or a field says DNP, NF, DNF, DNM, DNI, NOPOP or not fitted while the part's DNP attribute is not set: the sheet, the BOM and the placement files disagree ≈ BOM-13
- `DRAW-24` Text smaller than 1.27 mm (fields, labels, pin names, notes): unreadable on a print of the sheet's paper size
- `DRAW-25` Hierarchical sheet without a meaningful name (`Sheet1`, `Untitled`), or two sheets with the same title
- `DRAW-26` Sheet with calculated parts (feedback divider, current-set resistor, filter, timing) and no note that gives the calculation or the reason
- `DRAW-27` Colour set by hand on wires, labels or text: it carries meaning a black and white print loses
- `DRAW-28` Label not lying on its wire: text hanging off the stub's end, or justified against its side (left of a block left-justified, right of it right-justified)
- `DRAW-29` Pin joined directly to another pin, with no wire between them
- `DRAW-30` Several power or ground symbols of one rail on one pin group of a part (adjacent pins on one side), instead of the pins wired together to one symbol
- `DRAW-31` Section of a sheet without a heading naming its function
- `DRAW-32` Free-standing text, or a note that is of no kind (TODO, Information, Caution, Debug, Critical, Layout, Cost, Ref) by its box colour or its prefix
- `DRAW-33` Note laid out as a table in plain text (aligned columns, one `name: value` per line)
- `DRAW-34` Items closer than their clearance margins (symbol bodies, power symbols, fields, labels, note boxes) ≈ DRAW-9
- `DRAW-35` Capacitor between a rail and ground drawn horizontal
- `DRAW-36` Near-miss alignment: label anchors, power symbols, tie verticals or part edges on one side of a part or within a window, off a shared column or row by more than zero and less than the snap distance ≈ DRAW-10
- `DRAW-37` Note box that names a part or block and has no leader to it
- `DRAW-38` Leader line crossing a wire, a part, a label or text
- `DRAW-40` Power, tie or signal wiring much longer than its Manhattan minimum, where a cheaper drawing (a straight drop, a second symbol, a crossing, a routed wire) exists by the routing cost
- `DRAW-39` Three or more nets with related names running between the same blocks as single labels, where the sheet's arrangement draws them as a bus
- `DRAW-41` Wire bending right at a pin or power symbol: its first or last segment shorter than one major grid step, or across the pin's axis
- `DRAW-42` Touching items too close in colour (a wire and its pin, power symbol or label) on the light or the dark theme
- `DRAW-43` Sentence in a note, heading or table cell starting with a lower-case letter
- `DRAW-44` Two sections of a sheet closer than the section gap
- `DRAW-45` Section headings just off a shared row or column ≈ DRAW-36
- `DRAW-46` Leader into a small part off its centre, not diagonal, or clipped by the outline
- `DRAW-47` Run-on note text: long sentences or chains of `;`, `:`, `(`
- `DRAW-48` Functional block (parts sharing a `Block` field) with no note on its sheet: nothing says what it does or why
- `DRAW-49` Placeholder left in a note, a text or a field (`x V .. y V`, `TBD`, `???`, an empty `Max current:`) ≈ BOM-5
- `DRAW-50` Note reference (`See N12`) to a note the board's notes file does not have
- `DRAW-51` Block name that contradicts its parts: a DC-DC or buck with a linear regulator and no inductor, an LDO with an inductor
- `DRAW-52` Label island: a part, or a few parts wired only to each other, joined to its sheet by labels alone
- `DRAW-53` Sheet whose parts reach their nets by labels more than by wires
- `DRAW-54` Part placed far from every other part of its signal nets
- `DRAW-56` Net in pieces where a wire would do: a small part joined by a label to a part beside it, or a lone rail capacitor not wired to the supply pin ≈ DRAW-52, ≈ DRAW-54
- `DRAW-57` The same circuit drawn twice by hand: one sheet placed twice would show it once
- `DRAW-58` Blocks of a sheet joined by labels where placing them side by side would let wires join them
- `DRAW-59` Bus broken out into net labels that each reach one place on the sheet, where wires from the bus entries would join the parts
- `WIRE-1` Net with a single pin (a label with no partner, a typo in one of two labels)
- `WIRE-2` Net names that differ only in case, separator or suffix (`RESET_N` and `RESET_n`, `3V3` and `+3V3`): almost always one net meant
- `WIRE-3` Label not attached to a wire or pin (dangling, offset by a grid step)
- `WIRE-4` Hierarchical sheet pin without a matching label inside the sheet, or unconnected on the parent
- `WIRE-5` Power symbol and a signal label with the same name: the signal is silently on the rail
- `WIRE-6` Global label used on one sheet only, where a local label was meant (or the other end is misspelled)
- `WIRE-7` No-connect flag on a pin that also has a wire
- `WIRE-8` Unconnected pin without a no-connect flag: not decided, or forgotten ≈ TEST-1
- `WIRE-9` No-connect flag on a pin the datasheet says must be tied (an unused input, a mode pin, an exposed pad)
- `WIRE-10` Hidden power pins on a symbol connected implicitly by name: the connection is not visible on the sheet
- `WIRE-11` Unnamed (auto-named) net with many pins or crossing sheets: give it a name
- `WIRE-12` Same label text in different scopes (a local and a global label, a sheet pin and a global label): joined in one tool, separate in another, and the designer assumes one of the two
- `WIRE-13` Output pin whose net reaches no input (an output into nothing but passives or a test point)
- `WIRE-14` Ground-named pin (GND, VSS, AGND, PGND) on a net that is not a ground
- `WIRE-15` Four-way wire junction, or a label placed over several wires: the connection is ambiguous to a reader
- `WIRE-16` Bus mismatch: a member net not in the bus it joins, bus widths that differ, indices out of range
- `WIRE-17` ERC or DRC rules silenced in the project file: list them in the report, they hide findings
- `WIRE-18` Wire joining two different net names (`+12V` wired to `+12V_F1`): one name silently vanishes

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
