# The importers

better_erc checks designs from more tools than KiCad: Altium and OrCAD netlists, pick-and-place files, ODB++ board files, IPC-2581 board files (recognised, not read yet), and Altium Smart PDFs of vendor boards that come as nothing else. This page is for anyone who adds an importer or needs to know what an import of a given file keeps. Every importer fills the same [board model](model.md), so the checks never know which tool a design came from.

## Picking the importer for a file

The crate `erc_import` holds every importer behind one `Registry`. `berc check`, `Project::open` and the app all go through it: given a file, each importer sniffs it and the surest one reads it.

```rust
use better_erc::import::Registry;

let registry = Registry::default();
for importer in registry.importers() {
    println!("{}", importer.name());
}
```

The registry's calls:

- `Registry::default()` registers KiCad's importers (the project and the netlist), Altium, OrCAD, pick-and-place, PDF, IPC-2581 and ODB++; `register` adds others.
- `pick` asks each importer to sniff the main file and takes the surest one, the earlier one on a tie.
- `import` imports with the picked importer.
- `scan` lists every file of a directory or file set that some importer reads.

`Importer` is the one trait every importer implements. `sniff` says how sure it is that it reads a `Source`: a main file among a set of `Files`, which can be a directory on disk, files in memory or a browser's dropped files. `is_board_only` says that its files hold a board without a schematic: in a directory such a file is taken only where no schematic or netlist is. `import` returns `Imported { design, notes }`, where the notes record what the importer read past.

The trait lives in `erc_model`, so the KiCad reader stands alone. Each importer is a cargo feature of `erc_import` (`kicad`, `altium`, `orcad`, `pnp`, `pdf`, `ipc2581`, `odb`, all on by default), so a KiCad-only tool or a browser build leaves the rest out.

## What each importer reads

### Altium: EDIF and WireList

Altium's "EDIF for PCB" netlist and its WireList are read together: either one is the main file, and the other is found beside it (the same name first, then the only file of its kind in the directory).

- EDIF gives the library symbols with their ports, the sheets, the parts with all their properties and the nets. A part's value comes from `Value`, else `Comment`.
- The WireList gives pin names, pin types and footprints.

Both files state a pin's type. EDIF's port direction is `INOUT` for nearly everything, so it ranks one below the design rank and the WireList's type is the one a check sees. Altium's `POWER` type is read as `power_in`, with a note that the direction is not given. A pin that the two files put on different nets is a note.

### OrCAD Capture

OrCAD Capture's pstxnet, pstxprt and pstchip files are read together, any of them as the main file and the others found by name.

- The primitives of pstchip are the symbols. Their body properties become the parts' fields, `VALUE` as `Value` and `JEDEC_TYPE` as `Footprint`.
- The part list's sections are the units, named by their section letters, on the sheet of their page (`/page3/`). A multi-section pin number such as `(A3,0,0)` gives one pin per section it is in.
- Pin types come from the pin properties (`BIDIRECTIONAL`, `PINUSE`, `OUTPUT_LOAD`, `INPUT_LOAD`), which the fact's note names.

Nets named `N` plus digits are Capture's automatic names.

### Pick-and-place files

A pick-and-place CSV from KiCad, Altium or Allegro becomes a board with a layout only: one footprint per row with reference, position, rotation, side, value and package, and the other columns as its fields.

The header row is the first row that names five of the known columns, and the separator is the one the file uses most. Positions are millimetres unless the header or the file information says mil or inch, and are kept as the file writes them.

### IPC-2581 and ODB++

Altium, Allegro, Xpedition and KiCad all write both formats, and both state the copper, the layers and their order, the drills and the nets of a board. IPC-2581 is one XML file, alone or in a zip archive. An ODB++ job is a directory of text files in a zip, tar or gzipped tar archive.

The two importers recognise their files by contents. Reading IPC-2581 is planned (IMP-23), and until then an import ends with an error that names the format and the feature.

The test `erc_import/tests/exchange.rs` compares a board read from each format with the same board from its KiCad file: layers, stackup, parts, nets, drills, tracks and filled areas. Its fixtures are kicad-cli's exports of a test board, written again by `just exchange-fixtures`. The comparison starts by itself once an importer returns a board.

Archives are unpacked in memory by `erc_import::archive`, never on disk. The limits on the archive, on each file and on all files together count the bytes that come out, not the sizes the archive states. Links and names that point out of the archive are left out.

#### What an ODB++ job gives

Versions 7 and 8 are read, after the published descriptions of [version 8.1](https://odbplusplus.com/wp-content/uploads/sites/2/2024/08/odb_spec_user.pdf) and [version 7](https://odbplusplus.com/wp-content/uploads/sites/2/2020/03/ODB_Format_Description_v7.pdf). `berc check` takes the archive or the directory of the job. Files that are packed with `compress` (`features.Z`) are unpacked too. An archive with two jobs gives the first one.

| In the job | In the board |
|---|---|
| `matrix/matrix` | the layers and what each is for: by type and order, never by name |
| `steps/<step>/profile` | the edge of the board and its cutouts |
| `eda/data` | the nets, and which copper belongs to which net and pin |
| `components` of each side | the parts: place, angle, side, value and other properties, `.no_pop` as not placed |
| `features` of copper layers | pads, tracks, arcs, and filled areas with their holes |
| `features` of drill layers | vias with the layers they join, holes of pads, slots, holes of the board itself |
| `features` of masks and stencils | the openings of each pad, and whether a via is covered |
| `attrlist` of each layer | the stackup: thickness, dielectric constant, material |

- **Steps.** A job can hold the board and panels of it. The board is the step that repeats no other, and it is read once. A note tells how often a panel repeats it.
- **Units.** A file states its own unit. One that does not has the unit of `misc/info`, else inches. Y goes up in the format and down in the model, and angles go clockwise in the format.
- **Pads and pins.** `eda/data` says which feature belongs to which pin. Where a job has no such links, a pad belongs to the pin at the same place.
- **Negative layers.** The copper is the board inside its outline less the features of the layer. A piece of it has the net of the pins and vias whose middle it has. When these are of several nets, the layer is not read and a note names them.
- **Features that take copper away** are taken from the areas drawn before them, in the order of the file.
- **Vias.** A hole is a via where the job says so. Without a word on it, it is the hole of the pin at its place, or a via where it has copper around it.

What the job leaves open stays unstated, so a check that needs it says "not run":

- **Zones** as they were drawn, **courtyards**, the **fabrication drawing**, the **silkscreen of each part** and **library data** are not in the format. Silkscreen and drawings are read as shapes of the board, because a job does not say which part a shape belongs to.
- **Pads and tracks that a later feature cuts** are read as they were drawn. The board then does not state its copper.
- **Negative masks and stencils** are not read, so the mask or paste is not stated.
- **Symbols without a known shape** leave the pads or the copper unstated, and a note names them. These are the standard symbols whose shape the specification leaves open, such as thermals with open corners, and plates with rounded corners.
- **Backdrills and panels** have no place in the board model. A note tells that they are there.

`erc_import/tests/odb.rs` compares the pads, parts, vias and masks of a job with those of the KiCad board it was exported from.

### How unknown input is handled

The Altium and OrCAD readers are pest grammars (`erc_import/grammar`). They take any unknown element or line as such and report it, instead of failing the file. Files in an unknown 8-bit encoding, as Altium and OrCAD write the Windows code page, are decoded by detection.

The tests in `erc_import/tests` import every fixture through the registry against a committed dump and notes (`BLESS=1` rewrites them). They also feed truncated and garbled copies of every fixture to every importer: an import fails with an error or gives a design that dumps and reads back, and never panics.

## Checking a board from a schematic PDF

An Altium Smart PDF is the schematic print that Altium writes with its netlist in the PDF's bookmarks. The PDF importer reads it as a board with parts, pins, nets, sheets, labels and ports (tool `altium-pdf`), so a vendor's board that comes as nothing but a PDF can still be checked.

### What a Smart PDF holds

Per schematic sheet, the PDF has a bookmark `File.SchDoc(Name)` with three groups:

- `Components`: each unit (`U1A`) with its pin bookmarks (`U1-C5`);
- `Nets`: each net with its `Pins`, `NetLabels` and `Ports`;
- `Ports`.

Every pin, label and port bookmark runs a script `_FindWord(page, "PIU10C5")` that names a hidden search word drawn at that spot.

### How the importer reads it

1. **Sheets** come from the bookmarks, nested as the bookmarks nest. A bookmark with Components but no `.SchDoc`, such as the Top Assembly print of a PCB, is left out with a note.
2. **Parts and pins** come from Components, and the pins of each net from Nets. These rank as a design file: they are Altium's netlist. Labels get the position of their search word when there is one.
3. **Nets across sheets** are joined. Altium names a net per sheet, so one net can be `NetR87_1` on one sheet and `NetSB45_2` on another. Nets join by name only where no label names them (power ports), and through ports of one name among sibling sheets and with the parent's net of that name.
4. **Part properties** come from the popup each part's link opens (`app.popUpMenu("Value: 10k", ...)`), bound to the part by the hidden words inside the link's rectangle. A property bound by position ranks 750, so a finding resting on one is an estimate. A popup that no part can be tied to is a note.

The wires between sheet entries on a parent sheet are not in the bookmarks. The importer takes same-named entries as wired, and a note says how many nets that joined.

What a PDF cannot give is listed in the report's not-run checks: there is no layout, no wires and no no-connect flags. Values are there when the popups are.

### A PDF is untrusted input

The PDF is parsed by `hayro-syntax`, in pure Rust, which returns nothing instead of panicking on a broken file. Every walk is bounded: file size, bookmarks, nesting, links, chained actions, script length, content operations, form drawings and words. A walk that hits a bound is cut and gives a note.

Scripts are read as text for their string and number literals and are never run. A file encrypted with an owner password only reads as a plain one; a user password is an error.

### PDFs that are not read yet

An Allegro (Design Publisher) PDF carries part attributes and label positions in its link scripts, but no netlist. Its connectivity would have to be traced from the drawing (wire segments, junction dots, pin stubs), which the importer does not do yet. Such a PDF is offered as a maybe, and its import says why it is not read.

Some PDF producers draw every search word at one point, so their popups cannot be bound by position. Binding by the drawn designator text is not done yet either.

### How the PDF importer is tested

The tests (`erc_import/tests/pdf.rs`, `erc_import/src/pdf/hostile.rs`) read a synthetic Smart PDF written by a generator in the tests (`tests/common/smart_pdf.rs`). It has sheets in sheets, units on two sheets, a bus, ports across siblings and to the parent, popups inside a form, and a UTF-16 title. The same tests read its encrypted copies and hostile files: loops in bookmarks and actions, a 10 000-deep outline, 100 000 bookmarks, forms that draw each other 10^9 times, a 5 MB script.

Where real Smart PDFs are on the PC (`BERC_PDF_DIR`, default `~/sync`), the tests read those too and compare one against a hand-made netlist. Vendor PDFs and their dumps stay out of the repository.
