# DRAW checks, explained

Detail page for the `DRAW` category of the [check catalogue](../checks.md#draw-1). The one-line entries in the
catalogue stay the source of truth for ID, severity and wording; this page is the commentary. The rules behind them
are in the [schematic drawing guide](../drawing-guide.md). Most checks here are obvious and get one line on why they
matter; the ones that are not (a measure with a setting, a KiCad quirk, a judgement) say how better_erc finds them.

These checks read the drawing, not the netlist: positions, angles, fields, text, the title block. The drawing facts
(`NET-21`) carry labels and flags today; the geometry they need (wires with their ends, field positions and angles,
text, text boxes, tables and groups, paper size, title block, symbol body extents) is `NET-26`, planned. The
**Impl.** line says how hard the check is for better_erc in pure Rust: `mid` once `NET-26` is there, `hard` where
symbol and text extents must be computed, `judgement` where better_erc can only list candidates.

**Boxes.** Several checks compare item boxes: a symbol's body with its pins (from the library graphics, placed by its
rotation and mirror), a field's or label's text box (from font size, text length, justification and the angle relative
to its symbol), a power symbol with its name, a note box, a wire as a thin box. A symbol body is not one box but the
set of what its library draws, each on the centreline of its stroke, the width left out: a rectangle, a circle, a
closed or filled polyline as a filled shape, an open polyline segment or a piece of an arc as a line, a bezier by its
control points' box. Two bodies, or a body and a box, are as far apart as their nearest primitives; the outer boxes
are compared first, so a pair far apart costs one test. A text box drawn wholly around an item counts against it by
its text alone: the border is a frame around the parts a note is about, not something in their way. An item the border
crosses (partly inside) still overlaps the box. Against a wire a text box always counts by its text: its border
may cross or run beside wires, its text may not. A prototype of this measure (Python, run on a real board's sheets) is
kept with the house-style notes; it is the reference for `NET-26`.

**Text extents.** <a id="text-extents"></a> A text is measured in the font KiCad draws it in: its own face
(`(font (face "..."))`), else the default font, else KiCad's stroke font. The default font is `drawing.font`, set in
the project file or with `--set`; unset, it is KiCad's own (`appearance.default_font` in `eeschema.json` of the
newest KiCad configuration, under `$KICAD_CONFIG_HOME` when that is set). Inside KiCad the schematic editor passes its
live setting. An outline (TrueType, OpenType) family is found among the system's fonts, in the text's weight and
slant, and measured as KiCad's outline font does: HarfBuzz's advances with kerning, at 1.4 times the text size; widths
match `kicad-cli`'s to 0.001 mm. The box height stays the text size, as for the stroke font: an outline font's cap
height at KiCad's scale is within a few percent of it. A family the system does not have is measured in the stroke
font, and the run's notes say so once. `_{sub}` and `^{super}` text is measured at its smaller size.
A free text (not a field or a label) sits higher than its anchor and justification alone say, and its box follows
it. KiCad lifts every free text by 0.25 mm, and a text in an outline font by a further 0.4 times the amount its line
box (the face's ascender plus descender) exceeds the text size. A 1.5 mm cost line in IBM Plex Sans sits 0.84 mm
above where a field with the same anchor would, nearly half its height.

**Style checks.** <a id="style-checks"></a> Some checks judge only how the drawing looks: DRAW-1, 2, 5, 7 to 14,
16 to 18, 21, 24, 27 to 38 and 40 to 49 (`erc_checks::STYLE`). An editor shows their findings as a group of their
own, so the reader can fix the circuit first and tidy the drawing later; the C++ bridge marks them with
`Violation::style`. The other DRAW checks stay with the schematic findings, because what they catch can hide a real
mistake, such as a T without a junction (DRAW-4) or a DNP part the BOM does not
know about (DRAW-23).

**Drawing settings.** The spacing checks share named settings with defaults, set per project in its better_erc
project file (`CFG-2`); see [clearance margins](../drawing-guide.md#room-around-everything-clearance-margins):

| Setting | Default | Meaning |
|---|---|---|
| `drawing.clearance.part` | 1.27 mm | margin around a symbol's body and its pins |
| `drawing.clearance.power` | 1.27 mm | margin around a power or ground symbol and its name |
| `drawing.clearance.text` | 0.635 mm | margin around a field, a label, a pin name or number, a note box |
| `drawing.clearance.spacing` | tight | `tight`: two parts' bodies, pins and fields need only the packed margin between them; `sparse`: their own margins |
| `drawing.clearance.packed` | 0.127 mm | margin around a part's body, pins and fields against another part's, in tight spacing |
| `drawing.section_gap` | 10 mm | gap that separates two sections (`DRAW-31`, `DRAW-16`) |
| `drawing.bus_hint.places` | 3 | places each net of a group must reach before `DRAW-39` suggests a bus |
| `drawing.bus_hint.members` | 4 | nets a group needs before `DRAW-39` suggests a bus |
| `drawing.route.w_len`, `.w_bend`, `.w_cross`, `.w_cross_near`, `.w_symbol`, `.w_detour` | 1, 2, 4, 8, 6, 4 | the routing cost weights ([routing is a weighed compromise](../drawing-guide.md#routing-is-a-weighed-compromise)), `DRAW-40` |
| `drawing.route.detour_max` | 1.5 | drawn length over Manhattan length of a tie above which `DRAW-40` looks for a cheaper drawing |
| `drawing.pin_lead` | 1.27 mm | straight wire at a pin or power symbol before the first bend (`DRAW-41`), and the least wire between two pins (`DRAW-29`) |
| `drawing.align.window` | 20.32 mm | neighbourhood within which items must align exactly (`DRAW-36`, `DRAW-40`) |
| `drawing.align.snap` | 5.08 mm | offsets below this (and above zero) are near misses (`DRAW-36`, `DRAW-40`) |
| `drawing.align.reach` | 0.5 | farthest apart two items may be and still be compared, as a share of the page's longer side (`DRAW-36`, `DRAW-40`) |
| `drawing.font` | KiCad's default font | font family a text that names none is measured in; `KiCad Font` is the stroke font ([text extents](#text-extents)) |
| `drawing.label.stub_extra` | 1.27 mm | stub a local label needs beyond its text length (`DRAW-28`) |
| `drawing.heading_size` | 2.54 mm | text size of a section heading (`DRAW-31`, `DRAW-32`) |
| `drawing.group_heading_size` | 1.905 mm | text size of a group heading (a table's title, a group of directives); free text this size or larger is a heading (`DRAW-32`) |
| `drawing.leader.clear` | 0.635 mm | gap from a leader's tip to the part's outline, along the leader's line (`DRAW-46`) |
| `drawing.leader.aim` | 2.54 mm | how far from the body centre a leader's line may pass (`DRAW-46`) |
| `drawing.fields.pitch` | 2 mm | baseline-to-baseline distance between the lines of a field column, the same on every part (`berc place-fields`) |
| `drawing.fields.body_gap` | 0.635 mm | space between a field column (or a packed part's Reference and Value) and the body and pins (`berc place-fields`) |
| `drawing.fields.step` | 0.25 mm | grid field anchors are placed on, and the step a column slides or moves out by (`berc place-fields`) |
| `drawing.fields.gap_max` | 2 mm | fields farther than this from their body are placed again (`berc place-fields`) |
| `drawing.fields.ends_raise` | 1.27 mm | how far above a horizontal packed part's pin line its Reference and Value sit (`berc place-fields`) |
| `drawing.fields.rating_rounding_max` | 1 % | most a rounded `Voltage` or `Power` text may differ from the lowest rating of a part's MPNs (`BOM-12`, `berc fields sync`) |
| `drawing.leader.angle_slack` | 3° | how far the last segment may be off 45° (`DRAW-46`) |
| `drawing.leader.reach` | 5.08 mm | how far from a part a leader's tip still counts as ending at it (`DRAW-46`) |
| `DRAW-46.max_pins` | 4 | most pins of a small part (`DRAW-46`) |
| `drawing.note.item_words` | 15 | most words in a sentence of a note item (`DRAW-47`) |
| `drawing.note.item_marks` | 3 | most `;`, `:` and `(` in one sentence of a note (`DRAW-47`) |
| `drawing.note.colour_slack` | 8 | counts per RGB channel a note box colour may be off its kind's colour (`DRAW-32`) |
| `drawing.note.colour.todo`, `.information`, `.caution`, `.debug`, `.critical`, `.layout`, `.cost`, `.ref` | unset | a note kind's box stroke colour, `rgb(r, g, b)`; unset: a legend box's, else the [drawing guide's](../drawing-guide.md#notes-live-in-boxes-by-kind) (`DRAW-32`) |
| `drawing.block.reach` | 25.4 mm | how far from a block's nearest part or heading a note may stand and still belong to it (`DRAW-48`) |
| `drawing.block.tie` | 2.54 mm | blocks this much farther from a note than the nearest one get the note too (`DRAW-48`) |
| `drawing.notes` | unset | the board's notes files, paths relative to the project directory, separated by commas (`DRAW-50`) |
| `drawing.route.k_power`, `.k_ground`, `.k_signal` | 2, 2, 1 | factor on the bends and detours of power, ground and signal ties (`DRAW-40`) |
| `drawing.route.min_saving` | 2 | cost a redraw must save to be reported (`DRAW-40`) |
| `drawing.route.step` | 2.54 mm | the grid step wire is counted in (`DRAW-40`) |
| `drawing.section.reach` | 5.08 mm | how far left of its heading a section's parts may stand |
| `drawing.section.snap` | 10.16 mm | offsets of section tops or left edges below this are near misses (`DRAW-45`) |
| `drawing.colour.pair_min` | 20 | least CIEDE2000 difference between touching items (`DRAW-42`) |

## `DRAW-1` Ground symbol not pointing down (rotated or mirrored) <a id="draw-1"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-1)

**Impl.** mid · depends on NET-21, NET-26

A ground symbol on its side reads as a signal; with ground down, the vertical axis reads as voltage.

## `DRAW-2` Positive supply symbol not pointing up (negative rails pointing down are right) <a id="draw-2"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-2)

**Impl.** mid · depends on NET-5, NET-26

A supply hanging below a part reads as a ground.

## `DRAW-3` Symbol pin, wire end, label anchor or sheet pin off the 1.27 mm connection grid ≈ WIRE-3 <a id="draw-3"></a>

⚠️ warning · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-3)

**Impl.** mid · depends on NET-26

KiCad connects only coinciding points: an item half a step off looks connected and is not (KiCad ERC
`endpoint_off_grid`).

## `DRAW-4` Wire end or pin on the middle of another wire without a junction: drawn as a T, not connected ≈ WIRE-15 <a id="draw-4"></a>

⚠️ warning · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-4)

**Impl.** mid · depends on NET-26

**What it catches.** A wire end or a pin that lies on the interior of another wire with no junction there.

**Why it matters.** The eye reads a T as a joint whether the dot is there or not; KiCad joins a wire end to the
middle of a wire only through a junction, so the net splits silently. ERC reports at most a dangling end.

**How to check.** Each wire end and pin against the interior of every wire segment of its sheet; no junction at that
point is a finding.

## `DRAW-5` Diagonal wire segment <a id="draw-5"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-5)

**Impl.** mid · depends on NET-26

Diagonal wires cross more and are harder to follow.

## `DRAW-6` Wire drawn on top of another wire, or of zero length (left over after a drag) <a id="draw-6"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-6)

**Impl.** mid · depends on NET-26

Overlapping and zero-length pieces make junctions nobody drew.

## `DRAW-7` Wire running through a symbol body, a field or a label <a id="draw-7"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-7)

**Impl.** hard · depends on NET-26

A wire over a body looks like a pin connection; over text it makes both unreadable.

**Scope.** A wire through a symbol body, a power symbol or a pin of another net; a wire over text (fields, labels, notes) is `DRAW-9`. A wire on a part's own pin may cross that part's body, except for a symbol with one shown pin (a test point pad, a mounting hole): its wire ends at the pin's tip, and one running through its circle is a finding.

## `DRAW-8` Reference or value reading vertically: the fields of a rotated part turned with it instead of being placed horizontally <a id="draw-8"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-8)

**Impl.** mid · depends on NET-26

Vertical text is read with a tilted head. The field angle in the file is relative to the symbol: the effective angle
is field angle plus symbol rotation, so horizontal text on a part rotated by 90° has a field angle of 90°.

## `DRAW-9` Text overlapping other text, a symbol body or a wire (fields, labels, notes) <a id="draw-9"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-9)

**Impl.** hard · depends on NET-26

**What it catches.** A field, label, pin name or number, or note box whose box overlaps another text, a symbol body
or a wire, with no margin: the hard overlap. Closeness within the clearance margins is `DRAW-34`. Bodies overlap
only where what they draw does (two test points whose boxes cross but whose drawings stay apart do not); a text box
around parts overlaps them only where its text or its border touches them (see **Boxes** at the top).

**Why it matters.** Overlapping text cannot be read in print or PDF; it is the most common reason a sheet looks
messy.

**How to check.** The item boxes described at the top of this page, pairwise; exempt a label against the wire it lies
on and a part's own pin names against its own body. Text extents in the font KiCad draws the text in (see **Text
extents** at the top).

**Fix.** `berc place-fields PROJECT` moves the fields of each symbol in the way into a column beside its body, on
the side where the column hits nothing (see the README, "Placing fields").

## `DRAW-10` Labels stacked next to each other but not aligned (anchors a grid step or two apart) <a id="draw-10"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-10)

**Impl.** mid · depends on NET-21, NET-26

**What it catches.** Horizontal labels of the same justification in one column whose anchors are a grid step or two
apart in x.

**Why it matters.** A column of labels reads like a pin list; a step off looks careless.

**How to check.** Cluster labels into columns first: same justification, anchors within 5 mm in x, and each within
7.62 mm in y of the next one in the column, so labels far apart on the sheet that merely share a y band are never
paired. A column whose anchors differ but by less than 5 mm is a finding. The aligned edge is the anchor: the left
end of left-justified labels, the right end of right-justified ones (`DRAW-28`).

## `DRAW-11` Net label written vertically where a horizontal wire stub would carry it <a id="draw-11"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-11)

**Impl.** mid · depends on NET-21, NET-26

Labels are the most read text on a sheet; vertical ones slow every reading, and a horizontal stub almost always fits.

## `DRAW-12` Symbol placed so its inputs face right and its outputs left (pin types as drawn, after rotation and mirror), against the sheet's left-to-right flow <a id="draw-12"></a>

ℹ️ info · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-12)

**Impl.** mid · depends on NET-7, NET-26

A hint, never a warning. Library orientation is the default. Mirroring, or even an upside-down IC, is fine when it
makes the signal flow read better, such as a level shifter whose line side faces the connector it serves. Found
from each pin's side after the placement transform and its electrical type: more inputs on the right than the left
and more outputs on the left than the right.

## `DRAW-13` Hierarchical sheet symbol with input pins on its right side or output pins on its left <a id="draw-13"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-13)

**Impl.** mid · depends on NET-21, NET-26

On the parent sheet the sheet symbols are the block diagram; inputs left, outputs right make it read as signal flow.

## `DRAW-14` Connector drawn in the middle of the circuit instead of at the sheet's edge, with its protection beside it <a id="draw-14"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-14)

**Impl.** mid · depends on NET-19, NET-26

With the connector at the edge and its protection beside it, a reviewer sees at once that every line passes its
protection first. Found from connectors (`NET-19`) outside the outer fifth of the circuit's bounding box on both
sides.

## `DRAW-15` Decoupling capacitor drawn far from the power pin it serves, or on another sheet ≈ LAY-17 <a id="draw-15"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-15)

**Impl.** mid · depends on NET-22, NET-26

The layout is placed from the schematic: caps drawn in a pile end up in a pile. Found as decoupling caps (`NET-22`)
more than about 25 mm from the nearest power pin on their rail.

## `DRAW-16` Drawing fills too little of the sheet (paper too big for it) or runs into the frame or the title block <a id="draw-16"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-16)

**Impl.** mid · depends on NET-26

**What it catches.** A circuit covering under about 30 % of the usable area inside the frame, or any item outside
the frame or over the title block.

**Why it matters.** A small drawing on a big sheet prints small; one under the title block loses parts in print.

**How to check.** The fill is measured on the circuit alone: symbols, wires, labels, section headings and parameter
boxes, without note boxes, tables and free text, which are often parked in a column and would make a cramped circuit
look like a full sheet. The frame and title block test takes every item.

## `DRAW-17` Drawing not centred on the sheet <a id="draw-17"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-17)

**Impl.** mid · depends on NET-26

A drawing in a corner leaves the reader looking for it. Measured like `DRAW-16`, on the circuit without the note
boxes: its bounding box centre more than 10 % of the usable width or height from the centre of the area above the
title block.

## `DRAW-18` Sheet too dense to read at its paper size: split it <a id="draw-18"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-18)

**Impl.** mid · depends on NET-26

A crowded sheet means long wires and colliding text. Threshold `max_density`, default 4 parts per dm² of paper.

## `DRAW-19` Title block without a title, revision or date, or with a text variable that does not resolve <a id="draw-19"></a>

💡 suggestion · needs: the title block · [catalogue entry](../checks.md#draw-19)

**Impl.** mid · depends on NET-26

A printed page is read alone: without a title and revision nobody knows what it shows.

## `DRAW-20` Sheets of one project with different revisions in their title blocks <a id="draw-20"></a>

⚠️ warning · needs: the title blocks of all sheets · [catalogue entry](../checks.md#draw-20)

**Impl.** mid · depends on NET-26

One of them is wrong, and a reader with only that page takes it for another revision.

## `DRAW-21` Sheets of one project on mixed paper sizes, or a sheet larger than A3 <a id="draw-21"></a>

💡 suggestion · needs: the paper size of all sheets · [catalogue entry](../checks.md#draw-21)

**Impl.** mid · depends on NET-26

Zoom and print settings change from page to page; A2 and up does not print readably on a desk printer.

## `DRAW-22` Reference designator hidden on a placed part (power symbols, logos and mounting holes aside) <a id="draw-22"></a>

💡 suggestion · needs: symbol fields · [catalogue entry](../checks.md#draw-22)

**Impl.** mid · depends on NET-26

A part without a visible reference cannot be named in review, the BOM or on the board.

## `DRAW-23` Value or a field says DNP, NF or DNF while the part's DNP attribute is not set: the sheet, the BOM and the placement files disagree ≈ BOM-13 <a id="draw-23"></a>

⚠️ warning · needs: symbol fields and attributes · [catalogue entry](../checks.md#draw-23)

**Impl.** mid · depends on NET-20

**What it catches.** A part whose value or another field says DNP, DNF, NF or DNM while its DNP attribute (in the
variant view, `NET-20`) is not set.

**Why it matters.** The text marks nothing: the part stays in the BOM and placement files and is bought and placed
with a value of "DNP"; the sheet does not cross it out.

## `DRAW-24` Text smaller than 1.27 mm (fields, labels, pin names, notes): unreadable on a print of the sheet's paper size <a id="draw-24"></a>

💡 suggestion · needs: text sizes · [catalogue entry](../checks.md#draw-24)

**Impl.** mid · depends on NET-26

Below 1.27 mm text disappears when an A3 is printed on A4.

## `DRAW-25` Hierarchical sheet without a meaningful name (`Sheet1`, `Untitled`), or two sheets with the same title <a id="draw-25"></a>

💡 suggestion · needs: sheet names · [catalogue entry](../checks.md#draw-25)

**Impl.** mid · depends on NET-26

The sheet name is the navigator entry, the PDF bookmark and the page title.

## `DRAW-26` Sheet with calculated parts (feedback divider, current-set resistor, filter, timing) and no note that gives the calculation or the reason <a id="draw-26"></a>

💡 suggestion · needs: text notes and part roles · [catalogue entry](../checks.md#draw-26)

**Impl.** judgement · depends on NET-23, NET-26

**What it catches.** A sheet with parts whose value is calculated (`NET-23` passive roles) and no note, parameter box
or table that names them or their values.

**Why it matters.** A value without its calculation gets "fixed" in the next revision.

**How to check.** Notes, parameter boxes and table cells are searched for the parts' references or values; whether
a note really explains is judgement, so better_erc lists candidates only.

## `DRAW-27` Colour set by hand on wires, labels or text: it carries meaning a black and white print loses <a id="draw-27"></a>

💡 suggestion · needs: colours of drawing items · [catalogue entry](../checks.md#draw-27)

**Impl.** mid · depends on NET-26

Off by default: it only matters for a black and white PDF, so a project that prints in black and white turns it on.
Hand-set colours vanish there. Not reported: net class colours (the class is in the data) and the note box kinds of
`DRAW-32` (their heading names the kind).

## `DRAW-28` Label not lying on its wire: text hanging off the stub's end, or justified against its side <a id="draw-28"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-28)

**Impl.** mid · depends on NET-21, NET-26

**What it catches.** A horizontal label whose text does not lie along the wire it is anchored on: the text runs off
the end of the stub into free space, or past the far end of a stub too short for it into the pin.

**Why it matters.** Text over its wire says which wire it names; text in the air next to a wire end can be read as
naming the wire below, and a label on the left of a block that runs away from it breaks the column of label ends.
House style (Roman, 31 Oct 2026): left side left-justified, right side right-justified.

**Example.** `SEL` anchored at the left end of the stub to `SEL1` with `justify right`: the text sits left of the
wire end, over nothing.

**How to check.** For each local, global or hierarchical label at 0° or 180°: the direction its text runs comes
from the justification (KiCad 10 ignores the angle for this: `justify left` runs right, `justify right` runs left),
the direction of its stub from the wire attached at the anchor. They must agree, and the stub must be at least as
long as the text box plus one grid step. A label on a pin or a joint without a stub of its own is reported here too.

**Fix.** Set the justification in the label's properties; lengthen the stub.

**Scope.** Local labels only: a global or hierarchical label's flag always starts at the wire end. The stub must be as long as the text plus `drawing.label.stub_extra`.

## `DRAW-29` Pin joined directly to another pin, with no wire between them <a id="draw-29"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-29)

**Impl.** mid · depends on NET-26

A pin-on-pin joint is invisible, cannot take a branch, and opens silently when a part is moved; at least
`drawing.pin_lead` (1.27 mm, 50 mil, by default) of wire goes between two pins.

**Scope.** A power symbol on a pin is normal and not reported; two pins facing each other over less than `drawing.pin_lead` of wire count as joined.

## `DRAW-30` Several power or ground symbols of one rail on one pin group of a part, instead of the pins wired together to one symbol <a id="draw-30"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-30)

**Impl.** mid · depends on NET-21, NET-26

**What it catches.** A pin group (pins of one net next to each other on one side of a part's body) with more than
`max_symbols_per_rail` (default 1) power or ground symbols of that net attached, each directly or through a stub
that touches no other part. Two groups of one part with a symbol each are fine: whether they should share one is
the routing cost's call (`DRAW-40`).

**Why it matters.** A row of identical ground symbols under one IC is noise; wiring the pins together says "all
ground pins to ground" once.

**How to check.** Walk from each power symbol along its wires to the pins it reaches; count, per part and net, the
symbols whose wire reaches only that part. Decoupling capacitors and other two-pin parts are not counted against
the IC (they keep their own symbols).

**Scope.** At most `DRAW-30.max_symbols_per_rail` (default 1) symbols of one rail per pin group of a part.

## `DRAW-31` Section of a sheet without a heading naming its function <a id="draw-31"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-31)

**Impl.** judgement · depends on NET-26

**What it catches.** A sheet with two or more sections (groups of parts and wires separated by gaps of at least
`drawing.section_gap`) where a section has no heading text above it: bold, larger than the body text, within one
section gap of its top edge.

**Why it matters.** A heading says what a group of parts is before the reader works it out; without it the sheet is
a puzzle. House style (Roman, 31 Oct 2026).

**How to check.** Sections are clusters of symbol and wire boxes joined when closer than the section gap; whether
the heading names the function is judgement, so better_erc lists sections without any heading.

## `DRAW-32` Free-standing text, or a note that is of no kind (TODO, Information, Caution, Debug, Critical, Layout, Cost, Ref) by its box colour or its prefix <a id="draw-32"></a>

💡 suggestion · needs: text and text boxes · [catalogue entry](../checks.md#draw-32)

**Impl.** mid · depends on NET-26

**What it catches.** A free text that is no heading, no cost line and has no kind prefix; a free text that starts
with `.` but is no simulator directive; a text box that is of no note kind; and a text box whose stroke colour names
one kind while its prefix or heading names another.

**Why it matters.** Loose text has no owner and no weight: a design reason, a forgotten TODO and a layout
instruction look the same. A note's kind tells the reader at a glance what it is and how much it matters. House style
(Roman, 31 Oct 2026).

**How a note gets its kind.** A note has one of eight kinds: TODO, Information, Caution, Debug, Critical, Layout,
Cost and Ref (a pointer to notes kept elsewhere). Its kind comes from either of two marks:

- the stroke colour of its text box, within `drawing.note.colour_slack` counts per channel of the kind's colour;
- a prefix: the first word of its text, followed by a colon, names the kind (`TODO:`, `Information:` or `Info:`,
  `Caution:`, `Debug:`, `Critical:`, `Layout:`, `Cost:`, `Ref:`), case ignored. For a text box, the first word of a text
  grouped with the box (its heading, `Caution` or `Caution: back-feed`) counts as well.

A prefix tags a short text without a box, or a box on a sheet that does not use colours. For example, the free text
`Debug: J3 shorts the boot pin` is a Debug note, and so is a plain black box whose text starts with `debug:`. A cost
line (`$0.19 @25 · $0.12 @1k`, also after a label such as `Sheet:`) is a Cost note by itself, with no prefix, and a
text that starts with `See` and a note number (`See N4`, `see N12, N14`, `See N18 for the firmware`) is a Ref note by
itself. The note number list must come first: `see N16` at the end of a sentence leaves the note's kind to its colour.

**Where the colours come from.** The way to set them is a legend: a sheet with one text box per kind, each box's whole
text the kind's name and its stroke the kind's colour ([drawing guide](../drawing-guide.md#notes-live-in-boxes-by-kind)).
Each kind's colour comes from the first of these that gives one:

1. The setting `drawing.note.colour.<kind>` in the project file, such as
   `[drawing.note.colour] caution = "rgb(194, 194, 0)"`, for a project without a legend sheet.
2. A legend box: a text box anywhere on the board whose whole text is the kind's name, with or without a colon
   (`Caution`, `Info:`). Its stroke colour is the kind's colour; the first such box in sheet order counts.
3. The colours of the [drawing guide](../drawing-guide.md#notes-live-in-boxes-by-kind), only as the fallback. Cost
   has none, so a Cost box needs a setting, a legend or a prefix.

The run notes once where the colours came from (`note colours (DRAW-32): ...` under Notes), naming the sheet of each
legend box used, so a wrong colour can be traced to its source.

**Scope.** Accepted outside a note box: section and group headings (text at `drawing.group_heading_size` or larger,
bold or not), a bold or kind-named text grouped with a text box (the box's heading), the captions in a sheet box,
simulator directives, cost lines, pointers to notes and texts with a kind prefix. A parameter box (a solid stroke in
the Information colour, `rgb(110, 110, 110)` by default) needs no kind.

## `DRAW-33` Note laid out as a table in plain text (aligned columns, one `name: value` per line) <a id="draw-33"></a>

💡 suggestion · needs: text and text boxes · [catalogue entry](../checks.md#draw-33)

**Impl.** judgement · depends on NET-26

Space-padded columns break in any other font or in a PDF; a KiCad table stays aligned. Candidates: notes with three
or more lines of `name: value` or `name = value`, or runs of two or more spaces in the same column on several lines.

## `DRAW-34` Items closer than their clearance margins (symbol bodies, power symbols, fields, labels, note boxes) <a id="draw-34"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-34)

**Impl.** hard · depends on NET-26

**What it catches.** Two items whose boxes, each grown by its own margin (`drawing.clearance.part`, `.power`,
`.text`), overlap, when the bare boxes do not (that is `DRAW-9`). With the defaults: two parts less than 2.54 mm
apart, a field less than 1.905 mm from another part, two labels less than 0.635 mm apart: two texts share one
margin, the larger of theirs, so labels on neighbouring 2.54 mm rows pass. A power symbol counts as text here, since
its box is mostly its name: two power symbols, or a power symbol and a text, need 1.27 mm between them, not the sum
of their margins. Two ground symbols at 5.08 mm pitch, whose names in IBM Plex Sans are 1.4 mm apart, pass. In tight spacing
(`drawing.clearance.spacing`, the default) two parts' bodies, pins and fields are held only to
`drawing.clearance.packed` each, so parts packed at grid pitch pass; `sparse` holds them to their own margins. A body is measured by its
drawn primitives, never closer than the box of the same primitives would be; a text box against anything but text by its
text, clipped to the box: its border may run close by, as when it is drawn around the wire it points at; two boxes are apart by the larger of the x and y gaps, anything else by the straight
distance between the drawn outlines.

**Why it matters.** A sheet where every gap is the minimum reads as one block, and a field close to the next part is
read as belonging to it. The margins are settings because how much air a sheet needs is taste: Roman's own dense
real-board sheets were too dense at zero, the defaults stay small.

**Example.** A `+3V3` power symbol on a one-step stub beside a series resistor: its name lies 0.5 mm from the
resistor's body.

**How to check.** The item boxes at the top of this page, grown by their margins; exempt a part's own fields and pin
names against its own body, a label against any wire of its own net, a heading against its parameter box, a wire against the
sheet box whose pin it ends on (coming in from outside). Report per sheet, closest pairs first.

**Fix.** `berc place-fields PROJECT` moves the fields of each symbol in the way into a column beside its body, on
the side where the column hits nothing (see the README, "Placing fields").

## `DRAW-35` Capacitor between a rail and ground drawn horizontal <a id="draw-35"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-35)

**Impl.** mid · depends on NET-5, NET-26

A decoupling or bulk capacitor, one pin on a rail and one on ground, reads as the rail's decoupling when it stands
on the vertical voltage axis, and as a part in the signal path when it lies horizontal. Found from the direction of
its rail and ground pins after the placement transform: pointing left or right is a finding.

**Scope.** Capacitors only, with up to `DRAW-35.max_pins` (default 4) shown pins, and only those with a pin on a rail
and a pin on ground. Resistors, inductors, ferrites and diodes tied to power are not checked: a pull-up or pull-down
runs from its rail to the signal it holds, and a series part sits in the power path, so either direction reads right.

## `DRAW-36` Near-miss alignment <a id="draw-36"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-36)

**Impl.** mid · depends on NET-26

**What it catches.** Two alignable items (label anchors, power and ground symbol pins, vertical or horizontal tie
wires, part body edges and centre lines) that are neighbours (on the same side of the same part, or within
`drawing.align.window` of each other) and whose x (or y) differs by more than zero and less than
`drawing.align.snap`. Each finding names the pair and the offset ("+3V3_LDO at x 152.4, GND at x 149.86: 2.54 mm").
Larger offsets are deliberate and not reported. Within a section the ladders are compared on their own: its ground
symbols, its supplies, its input ports and its output ports ([ladders](../drawing-guide.md#ladders-one-row-for-ground-one-for-supplies-ports-in-columns)).
Wires that end on pins of one symbol are not compared (their pitch is the symbol's), and bodies of different size
compare centres only (a shared pin line or edge clears them), and only when the two parts are wired to each other by
a net without a power symbol: unrelated parts of different sizes only happen to stand near each other. Labels compare with labels of their own kind only
(local labels on stubs, ports in port columns). "The same side of a part" counts along that side: a column for its
left and right sides, a row for its top and bottom; across it the labels sit on the part's pin rows. Two ties whose
wires overlap on neighbouring lines are not a miss: lining them up would join or cross them. Nothing farther apart
than `drawing.align.reach` (a share of the page's longer side, half by default) is compared.

**Only what can be lined up.** A pair is reported only when one of the two can move onto the other's line and
leave a drawing that works. A wire takes the wires joined at its ends along, stretched or shortened; a label or a
power symbol slides along its wire or stretches it. A move fails when it would:

- drag a wire that ends on a part's pin or a sheet pin (lining up means moving the part, and the part pair says so);
- bend a wire at a label or a power symbol (`DRAW-41`);
- touch or cross another tie, or run through a part's body;
- run wire over a pin;
- bring a fourth wire or pin to one point: a four-way junction;
- put a new piece of wire, or a label the move carries, over another tie's text, field, pin name, power symbol,
  sheet box or sheet field;
- take an item off a line it already shares with a neighbour of its kind: that trades one line for another.

Part bodies are compared as they are. When only one of the two can move, the message says which one and where to:
`wire of X at x 210.82 could move to x 208.28, in line with wire of Y`.

**One finding per item off a line.** Misses that share an item are a group. An item off the line most of the group
is on is one finding against all of them ("B6_D+ at x 231.12, off the column at x 231.14 of A10, A11, A2 and 6
more: 0.02 mm"); a group with no such line is reported pair by pair.

## `DRAW-37` Note box that names a part or block and has no leader to it <a id="draw-37"></a>

💡 suggestion · needs: text boxes, graphic lines · [catalogue entry](../checks.md#draw-37)

**Impl.** judgement · depends on NET-26

A note about a part that does not point at it makes the reader match references by eye. Candidates: a note box
whose text names a reference on its sheet (or a section heading) with no leader line starting at the box and ending
at that part or its block's rectangle.

## `DRAW-38` Leader line crossing a wire, a part, a label or text <a id="draw-38"></a>

💡 suggestion · needs: the schematic drawing (geometry), graphic lines · [catalogue entry](../checks.md#draw-38)

**Impl.** hard · depends on NET-26

A leader drawn through things reads as a wire or hides what it crosses. Found as leader segments (dotted lines in
the leader colour) against the item boxes at the top of this page, minus its own target and box.

## `DRAW-46` Leader into a small part off its centre, not diagonal, or clipped by the outline <a id="draw-46"></a>

💡 suggestion · needs: the schematic drawing (geometry), graphic lines · [catalogue entry](../checks.md#draw-46)

**Impl.** mid · depends on NET-26

Rule: [a note about a part points at it](../drawing-guide.md#a-note-about-a-part-points-at-it). For a leader ending
at a small part (within `drawing.leader.reach`; R, C, diode, TVS, up to `DRAW-46.max_pins` pins): the last segment
must be a 45° diagonal within `drawing.leader.angle_slack`, its line must pass within `drawing.leader.aim` of the
centre of the body, and the tip must stop `drawing.leader.clear` from the outline, not on or inside it. The gap is
measured along the leader's line, not straight to the box: a tip 0.449 mm off on both axes is 0.635 mm. Leaders to a
block's rectangle and to larger parts are out of scope.

## `DRAW-47` Run-on note text <a id="draw-47"></a>

💡 suggestion · needs: text boxes · [catalogue entry](../checks.md#draw-47)

**Impl.** easy · depends on NET-26

Rule: [note boxes are lists and tables](../drawing-guide.md#note-boxes-are-lists-and-tables-not-paragraphs). In a note
box, a sentence longer than `drawing.note.item_words` words, or with more than `drawing.note.item_marks` of `;`, `:`
and `(`. A sentence runs over line ends until a full stop or a new item. Skipped: SPICE directives, the explanation
box beside them (any box flush right of a directive box, within `drawing.clearance.text`), and table cells.

## `DRAW-39` Group of related nets labelled in many places, with no bus <a id="draw-39"></a>

💡 suggestion · needs: labels, wires and buses (drawing) · [catalogue entry](../checks.md#draw-39)

**Impl.** mid · depends on NET-21, NET-26

Rule: [buses for groups of signals that go to many places](../drawing-guide.md#buses-for-groups-of-signals-that-go-to-many-places).
A dozen labels of one group scattered over a sheet make the reader collect the group by name; a bus says it once.
Found as nets whose names share a stem with indices (`D0`..`D7`, `P0_3`, `DQ[n]`) or one prefix (`I2C1_SDA`,
`I2C1_SCL`), at least `drawing.bus_hint.members` of them, each with labels or pins in at least
`drawing.bus_hint.places` places (parts or label positions), none of them on a bus. Only a hint: a group whose
members go to different places each is not a bus.

## `DRAW-40` Power or tie wiring much longer than it needs, with a cheaper drawing at hand <a id="draw-40"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-40)

**Impl.** hard · depends on NET-26

Rule: [routing is a weighed compromise](../drawing-guide.md#routing-is-a-weighed-compromise).

**What it catches.** A tie (the wires of one power net, or of a few pins tied together, between its pins and its
power symbols) whose drawn length is more than `drawing.route.detour_max` times its Manhattan length (the
half-perimeter of the box around its pins and symbols), where a cheaper drawing exists by the routing cost.

**How to check.** Score the drawn tie with the `drawing.route.*` weights (length in grid steps, bends, crossings
with other nets, crossings within one grid step of a pin end or junction, extra symbols, detour ratio). Score the
candidates: each pin group dropped straight along its pin axis to a symbol of its own, and the pin groups joined
by the shortest L-shaped path to the existing symbol, counting the crossings each would make with the wires
already drawn. Power and ground ties weigh their bends and detours `drawing.route.k_power` / `k_ground` times; ties
are read where a power symbol ends them, or among pins of one part tied without a label; `PWR_FLAG` stubs are not
part of the tie. Candidates are drawn the way the guide asks: each starts with the pin lead (`drawing.pin_lead`,
its bend counted) and enters the symbol along its axis with a lead; a straight drop ends level with the tie's own
symbol, so it stays on the section's power or ground row; a candidate touching another net's wire is dropped. The
drawn tie and every candidate count their bends the same way: a corner where exactly two wires meet is a bend, and a
point where three meet is a junction. Report the drawn tie and the cheapest candidate in words: the drawn tie's
bends and wire length, then what to move where and the bends and length that gives ("wire of GND at x 86.36 y 72.39
has 1 bend and 31.75 mm of wire; moving GND to x 88.9 y 92.71, straight below U1.5,6,7, takes 1 bend and 27.94 mm").
A suggestion only: the candidates ignore parts that would have to move.

A power or ground symbol that shares a row or a column with another power symbol near it is lined up, as `DRAW-36`
compares them: within `drawing.align.window`, or tied to the same side of a part, and never farther apart than
`drawing.align.reach`. Wire that only brings a symbol onto that line is no detour, so a lined-up symbol stays where
it is and only the wires to it are drawn again. For example, U401's GND pins run down to a GND on the row of
C404's GND: no straight drop moves that symbol.

A power or ground stub, one pin wired to one symbol, may bend once right where the wire into its symbol starts.
That bend often lifts the symbol clear of a pin name or a field, so it is not counted. For example, a wire that
leaves U905.2 to the right and turns up into the `+VIO` symbol has no counted bend and is no finding.
A shared rail wire (several parts joined on one power wire with one symbol, as on a clamp or LDO rail) is weighed
against a straight drop per part like any other tie: both drawings are fine, the cheaper wins (Roman, 31 Oct 2026).

## `DRAW-41` Wire bending right at a pin or a power symbol <a id="draw-41"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-41)

**Impl.** mid · depends on NET-26

A wire leaves a pin, and enters a pin or a power symbol's pin, along that pin's axis for at least
`drawing.pin_lead` (default 1.27 mm, 50 mil) before it bends: the pin's direction stays readable and
the corner is not mistaken for a junction. Found from the wire segment that ends at the pin: shorter than the
setting, or perpendicular to the pin's axis (the pin's direction after the symbol's rotation and mirror). The pin's
end point decides, whatever its length; a pin ending on the middle of a wire is a tee, not a bend (no finding),
but a tee right at the pin tip counts. A test point (part class from its library symbol) is not checked across its
axis: its tip may touch a wire from any side, since it marks a place on the net and leads nowhere. Mounting holes,
antenna feeds and other one-pin parts are checked like any part; a wire through a one-pin symbol's body is `DRAW-7`.

## `DRAW-42` Touching items too close in colour <a id="draw-42"></a>

💡 suggestion · needs: the schematic drawing, the project's net class colours, the colour theme · [catalogue entry](../checks.md#draw-42)

**Impl.** mid · depends on NET-26

Rule: [neighbours in different colours](../drawing-guide.md#neighbours-in-different-colours). For each touching
pair (a wire end on a pin, a wire on a power symbol's pin, a label on its wire), the effective colours (the item's
own, else its net class colour, else the theme's) on the light and the dark theme, and their CIEDE2000 difference;
below `drawing.colour.pair_min` (default 20) is a finding, reported per sheet and per theme, once per colour pair
with a place count. A power symbol's colour is its library stroke colour, else the theme's `component_outline`.

**Scope.** The themes are not in the project: give KiCad's `colors/*.json` with a repeatable `berc check --theme PATH`.
Without one the check is reported as not run (`need colour-theme`). A label taking its net class colour is left out:
KiCad draws it in its wire's class colour, so that pair is always ΔE 0 and only a hand-set colour would part them,
which `DRAW-27` advises against.

## `DRAW-43` Sentence starting with a lower-case letter <a id="draw-43"></a>

💡 suggestion · needs: text, text boxes, table cells · [catalogue entry](../checks.md#draw-43)

**Impl.** easy · depends on NET-26

The first word of a text item, text box or table cell, of each paragraph in it, and of each sentence after a full
stop starts lower case (a line that continues a sentence from the line before is not a start). Skipped: lines starting with a net name or reference known on the sheet, a unit or value (`mA`, `20u`,
`nX`), code (a `.` directive, `i(`, `v(`) or a parameter name followed by `:` or `=`.

**Scope.** A single word (a table value, a case name) is no sentence.

## `DRAW-44` Two sections of a sheet closer than the section gap <a id="draw-44"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-44)

**Impl.** hard · depends on NET-26

A section is a heading (bold text of `drawing.heading_size`), its grouped parameter box, and the parts, power symbols
and labels nearest below and right of that heading, up to `drawing.section.reach` left of it; wires run between
sections and are left out. Two section boxes less than `drawing.section_gap` apart are a finding.

## `DRAW-45` Section headings just off a shared row or column <a id="draw-45"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-45)

**Impl.** mid · depends on NET-26

Section tops line up on one row and left edges on one column. Heading positions closer than `drawing.section.snap`,
and not equal, form one line; the finding names the line and the headings off it.

## `DRAW-48` Functional block with no note on its sheet <a id="draw-48"></a>

💡 suggestion · needs: the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-48)

**Impl.** mid · depends on NET-26

A functional block is a set of parts whose `Block` field holds the same name, such as `AUX charge pump`. Its heading
is a text on the sheet whose first line is that name, case ignored. A reviewer who meets a block needs a note that
says what it does and why it is drawn this way: an Information box, a list of facts, or a pointer such as `See N13`
to a note in the board's notes file. The check reports each block that has no such note.

A note is a text box or a table cell with text, or a free text that is neither a heading nor a cost line. A heading
is bold, or at least `drawing.heading_size` tall. A cost line starts with a price, after an optional label:
`$0.19 @25 · $0.12 @1k` or `Sheet: $1.29 @25`. Each note on a sheet belongs to blocks in this order:

1. Every block on the sheet that has a part the note names by its reference, as a whole word (`R901`).
2. Otherwise the nearest block, measured from the note's box to the nearest part body, pin or heading of the block,
   when that gap is at most `drawing.block.reach` (25.4 mm). Every other block at most `drawing.block.tie` (2.54 mm)
   farther away gets the note too: a note between two blocks, such as one about a capacitor of each, serves both.

The finding points at the block's heading, or at its first part when the sheet has no heading for it (the message
then says so). Parts of a block drawn on another sheet than its heading, such as a regulator's decoupling
capacitors placed at their load, are left to the sheet with the heading. A block without a heading on any sheet is
checked on every sheet that holds its parts.

## `DRAW-49` Placeholder left in a note, a text or a field <a id="draw-49"></a>

⚠️ warning · needs: the schematic drawing (geometry), fields · [catalogue entry](../checks.md#draw-49)

**Impl.** easy · depends on NET-26

A note copied from a template keeps its blanks until someone fills them in: `Unregulated, x V .. y V` followed by an
empty `Max current:` reads as a fact on a printed sheet. The check reads every text, text box and table cell of each
sheet, and every field of each part except its Reference and its Value (`BOM-5` checks the value, `NAME-12` an
unannotated reference). It reports a text or field that holds one of these:

- the word `TBD`, `TBC`, `TODO`, `FIXME` or `CALC`, case ignored, the same words `BOM-5` looks for in a value;
- a word made of question marks alone (`?`, `???`); a question such as `Why?` is not one;
- a letter `x`, `y` or `z` (either case) where a number belongs: before a unit (`x V`, `y mA`) or with the unit
  joined to it (`xV`);
- a label left empty: a line that ends with a colon and has nothing after it but blank lines, `--` rules or other
  empty labels (`Max current:` as the last line).

A field value is also a placeholder by the value rule of `BOM-5`: it starts or ends with `?`.

A note headed by one of those words is open itself. The heading is the first word of a bold free text, such as the
one grouped with a note box (`DRAW-32`), or the first word of a text or box when a colon ends it (`TODO:`). Each such
note is reported once:

- its body (the rest of the text, and any text box or table grouped with the heading) holds a placeholder: the body is
  reported, the heading word is not;
- its body holds none (`TODO` over `Fit the test points`): the heading is reported.

A heading without such a word (`Information`) is never reported for itself.

## `DRAW-50` Note reference to a note the notes file does not have <a id="draw-50"></a>

⚠️ warning · needs: the schematic drawing (geometry), the setting `drawing.notes` · [catalogue entry](../checks.md#draw-50)

**Impl.** mid · depends on NET-26, CFG-2

Long explanations belong in a Markdown notes file kept with the board, one heading per note: `## N13 · AUX supply`.
The sheet then points at them with `See N13` or `See N12, N14`. A reference to a note that was renumbered or never
written sends the reader nowhere.

The setting `drawing.notes` names the notes files, as paths relative to the project directory, separated by commas:
`berc check hw/board --set drawing.notes=../doc/notes.md`. A note id is a Markdown heading of any level whose text
starts with `N` and a number. A reference is a word `N` plus a number in a text, text box or table cell, following
the word `See` (any case) in a list joined by commas, `and`, `&` or `/`: `See N3`, `see N12, N14 and N20`. Without the
setting the check does not run; a file that cannot be read stops the run with an error.

## `DRAW-51` Block name that contradicts its parts <a id="draw-51"></a>

ℹ️ info · needs: part classes, the schematic drawing (geometry) · [catalogue entry](../checks.md#draw-51)

**Impl.** mid · depends on NET-26

A block's name is the first thing a reviewer reads, and a name copied from another block keeps telling the wrong
story. The check compares the words of a block name (the `Block` field, see `DRAW-48`) with the classes of the parts
that carry it, on the whole board:

| The name has a word | The block holds | Finding |
|---|---|---|
| `DC-DC`, `DCDC`, `buck`, `boost`, `converter`, `SMPS`, `switcher` | a linear regulator and no inductor | a converter name on a linear regulator |
| `LDO`, `linear` | an inductor | a linear-regulator name on a block with an inductor |

Words are matched whole and case ignored; a ferrite bead is no inductor. The finding points at the block's heading
where a sheet has one. It is a hint only: a block may hold both kinds of regulator on purpose.
