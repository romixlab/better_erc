# Settings of the drawing checks

Set them in the project file or with `--set NAME=VALUE`.

<!-- berc:from settings drawing. -->

| Setting | Default | Meaning |
|---|---|---|
| `drawing.align.reach` | 0.5 | farthest apart two items may be and still be compared, as a share of the page's longer side |
| `drawing.align.snap` | 5.08 mm | offsets below this (and above zero) are near misses |
| `drawing.align.window` | 20.32 mm | neighbourhood within which items must align exactly |
| `drawing.arrange.bus_members` | 3 | fewest nets travelling between the same blocks that make a bus |
| `drawing.arrange.passes` | 12 | rounds of moving single blocks between columns from each start |
| `drawing.arrange.places_max` | 4 | most places (parts, sheet symbols, ports) a net may reach on its sheet and still be drawn as a wire or a bus between blocks; a net to more places keeps its labels |
| `drawing.arrange.starts` | 8 | placements a sheet's arrangement starts from: the drawing, the signal flow, the busiest block, then shuffles of the drawing |
| `drawing.block.reach` | 25.4 mm | how far from a block's nearest part or heading a note may stand and still belong to it |
| `drawing.block.tie` | 2.54 mm | blocks this much farther from a note than the nearest one get the note too |
| `drawing.clearance.packed` | 0.127 mm | margin around a part's body, pins and fields against another part's, in tight spacing |
| `drawing.clearance.part` | 1.27 mm | margin around a symbol's body and its pins |
| `drawing.clearance.power` | 1.27 mm | margin around a power or ground symbol and its name |
| `drawing.clearance.spacing` | `tight` | tight: two parts' bodies, pins and fields need only the packed margin between them; sparse: their own margins |
| `drawing.clearance.text` | 0.635 mm | margin around a field, a label, a pin name or number, a note box |
| `drawing.colour.pair_min` | 20 CIEDE2000 | least difference between touching items |
| `drawing.fields.body_gap` | 0.635 mm | space between a field column (or a packed part's Reference and Value) and the body and pins |
| `drawing.fields.ends_raise` | 1.27 mm | how far above a horizontal packed part's pin line its Reference and Value sit |
| `drawing.fields.gap_max` | 2 mm | fields farther than this from their body are placed again |
| `drawing.fields.hide_defaults` | `in_the_way` | in_the_way: a rating at its default is hidden only where the fields need room; always: wherever it is shown |
| `drawing.fields.pitch` | 2 mm | baseline-to-baseline distance between the lines of a field column, the same on every part |
| `drawing.fields.rating_rounding_max` | 1 % | most a rounded Voltage or Power text may differ from the lowest rating of a part's MPNs, in percent of it (BOM-12, berc fields sync) |
| `drawing.fields.step` | 0.25 mm | grid field anchors are placed on, and the step a column slides or moves out by |
| `drawing.font` | unset | font family a text that names none is measured in, as KiCad draws it (`KiCad Font`: the stroke font); unset: KiCad's own default font (eeschema `appearance.default_font`) |
| `drawing.frame.margin` | 12 mm | from the edge of the paper to the inner line of the frame, KiCad's default drawing sheet by default |
| `drawing.frame.title_height` | 32 mm | height of the title block in the bottom right corner of the frame |
| `drawing.frame.title_width` | 108 mm | width of the title block in the bottom right corner of the frame |
| `drawing.group_heading_size` | 1.905 mm | height of a group heading inside a section |
| `drawing.heading_size` | 2.54 mm | height of a section heading; larger bold text is a title |
| `drawing.label.stub_extra` | 1.27 mm | wire a label's stub has beyond its text |
| `drawing.leader.aim` | 2.54 mm | how far from the body's centre the line of a leader's last segment may pass |
| `drawing.leader.angle_slack` | 3 degrees | how far a leader's last segment may be off 45 degrees |
| `drawing.leader.clear` | 0.635 mm | gap from a leader's tip to the part's outline |
| `drawing.leader.reach` | 5.08 mm | how far from a leader's tip a part counts as what it points at |
| `drawing.note.colour.caution` | unset | stroke colour of a Caution note box; unset: a legend box's, else rgb(167, 118, 1) |
| `drawing.note.colour.cost` | unset | stroke colour of a Cost note box; unset: a legend box's, else none |
| `drawing.note.colour.critical` | unset | stroke colour of a Critical note box; unset: a legend box's, else rgb(210, 40, 70) |
| `drawing.note.colour.debug` | unset | stroke colour of a Debug note box; unset: a legend box's, else rgb(232, 113, 10) |
| `drawing.note.colour.information` | unset | stroke colour of an Information note box; unset: a legend box's, else rgb(110, 110, 110) |
| `drawing.note.colour.layout` | unset | stroke colour of a Layout note box; unset: a legend box's, else rgb(21, 101, 192) |
| `drawing.note.colour.ref` | unset | stroke colour of a Ref note box (a pointer to notes elsewhere); unset: a legend box's, else rgb(230, 0, 160) |
| `drawing.note.colour.spec` | unset | stroke colour of a Spec note box (a section's design values); unset: a legend box's, else rgb(56, 142, 60) |
| `drawing.note.colour.todo` | unset | stroke colour of a TODO note box; unset: a legend box's, else rgb(0, 131, 143) |
| `drawing.note.colour_slack` | 8 counts | difference per colour channel a note box's or leader's stroke may have from its colour |
| `drawing.note.item_marks` | 3 marks | most `;`, `:` and `(` in one sentence of a note |
| `drawing.note.item_words` | 15 words | most words in a sentence of a note item |
| `drawing.notes` | unset | the board's notes files (Markdown, one `## N<number>` heading per note), relative to the project directory |
| `drawing.pin_lead` | 1.27 mm | straight wire at a pin or power symbol before the first bend |
| `drawing.print` | `colour` | how the schematic is printed; black_and_white reports colours set by hand |
| `drawing.route.detour_max` | 1.5 | drawn length over Manhattan length above which a cheaper drawing is looked for |
| `drawing.route.k_ground` | 2 | bends and detours of a ground tie count this many times, and a bent one is looked at whatever its detour |
| `drawing.route.k_power` | 2 | bends and detours of a power tie count this many times, and a bent one is looked at whatever its detour |
| `drawing.route.k_signal` | 1 | bends and detours of a signal tie count this many times |
| `drawing.route.min_saving` | 2 | cost a redraw must save to be worth a finding |
| `drawing.route.step` | 2.54 mm | the grid step wire is counted in |
| `drawing.route.w_bend` | 2 | cost per bend |
| `drawing.route.w_cross` | 4 | cost per crossing with another net |
| `drawing.route.w_cross_near` | 8 | cost of a crossing within one step of a pin end or a junction |
| `drawing.route.w_detour` | 4 | cost per unit of drawn length over Manhattan length, less one |
| `drawing.route.w_len` | 1 | cost per step of wire |
| `drawing.route.w_symbol` | 6 | cost per power or ground symbol beyond the first of that rail |
| `drawing.section.reach` | 5.08 mm | how far left of its heading a section's parts may stand |
| `drawing.section.snap` | 10.16 mm | offsets of section tops or left edges below this (and above zero) are near misses |
| `drawing.section_gap` | 10 mm | gap that separates two sections |

<!-- berc:from-end -->
