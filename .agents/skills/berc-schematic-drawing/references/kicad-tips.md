# KiCad settings and shortcuts

<!-- berc:from page kicad-tips.md -->

The [drawing guide](https://berc.vhrd.tech/book/drawing-guide/) says how a sheet should look. This page lists the KiCad commands and settings that get it there quickly, and what other tools automate. Command names and default hotkeys are those of KiCad 10.0, taken from its source; 9.0 has the same except where marked.

## Commands for the drawing rules

| Want | In KiCad 10 |
|---|---|
| Snap a group to the grid | select, right-click > **Align Items to Grid** (no default hotkey: assign one in Preferences > Hotkeys) |
| Line up labels or parts | select several, right-click > **Align** > Left, Right, Top, Bottom, Horizontal Center or Vertical Center (new in 10, no hotkeys, no distribute) |
| Put fields back in place, horizontal | **Autoplace Fields** `O` |
| Set a label's side | label properties > justification: left side left, right side right; the angle no longer sets the side |
| Change the grid | `N` / `Shift+N` next and previous grid, `Alt+1` / `Alt+2` fast grids |
| Rotate, mirror | `R` counter-clockwise, `Shift+R` clockwise, `X` mirror left-right, `Y` mirror top-bottom |
| Move or drag | `M` moves (breaks connections), `G` drags (keeps them) |
| Draw straight wires | line mode 90°; `Shift+Space` cycles free, 90° and 45° |
| Place labels in a column | `L` for a label, then `Insert` repeats the last item one step down with its number incremented (`SDA0`, `SDA1`, ...) |
| No-connect, junction | `Q`, `J` |
| Note box, table | Place > Text Box; Place > Table (KiCad 8 and later) |
| Group a heading with its box | select both, right-click > Grouping > Group (KiCad 10) |
| Edit fields | `E` properties, `U` reference, `V` value, `F` footprint |
| Follow a net | `` ` `` highlights the net |
| Mark a part DNP | right-click > Attributes > Do not Populate; variants in Schematic Setup (KiCad 10) |

## Settings worth changing

| Setting | Where | Value |
|---|---|---|
| Grid | grid settings, `Ctrl+Shift+G` | 50 mil (1.27 mm), the default; grid overrides: connected items and wires 50 mil, text 10 mil |
| Field placement | Preferences > Editing Options | "Automatically place symbol fields" and "Always align autoplaced fields to the 50 mil grid", both on by default |
| Formatting | Schematic Setup > Formatting | text size 50 mil, junction dot size, label offsets, and a **hop-over size** (KiCad 10, default none) |
| 4-way junction check | Schematic Setup > Electrical Rules > Violation Severity | "Four connection points are joined together" (`four_way_junction`) is off by default: set it to warning |
| Title block | File > Page Settings, or double-click the frame | "Export to other sheets"; text variables `${REVISION}`, `${#}`, `${##}`, `${COMMENT1}` |
| Default font | Preferences > Schematic Editor > Display Options > Default font | stored per user in `eeschema.json` (`appearance.default_font`); `kicad-cli` reads it too |
| Plot | File > Plot | PDF or SVG, colour or black and white, with or without the drawing sheet |

## A shared library setup

Projects that share one KiCad library repository keep the drawing conventions in it rather than in each project:

- **The drawing sheet.** Reference the library's drawing sheet (for example `${KICAD_USER_TEMPLATE_DIR}/vhrd_a3.kicad_wks`) instead of copying it. Paper is stored per sheet file, so one project may mix sizes, such as an index on A2 and the rest on A3; a sheet whose frame and title block follow the page serves both.
- **Title block fields.** Such a sheet reads the title and date, and the comments as fixed roles: comment 1 as Drawn, 2 as Checked, 4 as Status. Project text variables (a product name, a board number, a build stamp) fill the rest. KiCad does not expand a variable inside another, so a stamp made from `git describe` is passed at plot time (`-D NAME=value`).
- **Power symbols.** One power library holds the ground symbol and the supply symbols, each with its colour set in the library, and a KiCad 10 local power symbol for per-sheet rails.
- **Colour themes.** A light and a dark theme (`vhrd.json` and `vhrd_dark.json` for VHRD projects) set the wire and pin colours that the drawing guide's [colour set](https://berc.vhrd.tech/book/drawing-guide/#a-colour-set-that-passes) uses. `berc check --theme` takes them for [DRAW-42](https://berc.vhrd.tech/book/checks/draw/draw-42/).

## What other tools automate

- **Altium Designer** aligns left, right, top and bottom (`Shift+Ctrl+L`, `R`, `T`, `B`), spaces equally (`Shift+Ctrl+H`), aligns to the grid (`Shift+Ctrl+D`), and has an "Off-Grid Object" compile check. [Shortcuts](https://altium.com/documentation/node/304627/printable/print), [Off-Grid Object](https://www.altium.com/documentation/altium-designer/workspacemanager-err-offgridobjectoff-grid-object-ad)
- **OrCAD X Capture** has an Align toolbar with Distribute Horizontally and Vertically. [cadence.com](https://resources.pcb.cadence.com/orcad-x-capture-user-guide/20-managing-toolbars)
- **KiCad's ERC** catches off-grid ends, dangling labels, labels on several wires and 4-way junctions (when enabled). Nothing in KiCad checks orientation, spacing, fill or text overlaps.
- **Third-party KiCad tools** (KiBot, kicad-happy, kicad-tools, kicad-skip) run ERC or electrical reviews, or edit schematics from Python. None checks drawing style; that is what the `DRAW` checks are for.

<!-- berc:from-end -->
