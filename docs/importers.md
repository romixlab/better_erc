# The importers

better_erc checks designs from more tools than KiCad: Altium and OrCAD netlists, KiCad boards without their schematic, pick-and-place files, IPC-2581 and ODB++ board files, and Altium Smart PDFs of vendor boards that come as nothing else. This page is for anyone who adds an importer or needs to know what an import of a given file keeps. Every importer fills the same [board model](model.md), so the checks never know which tool a design came from.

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

- `Registry::default()` registers KiCad's importers (the lone board, the project and the netlist), Altium, OrCAD, pick-and-place, PDF, IPC-2581 and ODB++; `register` adds others.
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

### A KiCad board without its schematic

A `.kicad_pcb` with no `.kicad_sch` of its name beside it is read as a board of its own (importer `kicad-board`). Its footprints are the parts, with their fields, and its pads are the pins, with the net, the pin name and the pin type that the board file states. A `.kicad_pro` of the same name gives the net classes.

- KiCad 10 writes the pad number after the pin name (`IN_3`). The importer takes it off, except where all names of a part are alike without it, as the `Pin_1` and `Pin_2` of a connector are.
- DNP, "exclude from BOM" and "exclude from position files" are kept where they are set. Where they are not set nothing is stated, because files of older versions do not have all of them.
- Footprints with the reference `REF**` are drawings and no parts.

### Pick-and-place files

A pick-and-place file from KiCad (`.csv` or `.pos`), Altium or Allegro becomes a board of parts and their positions: one footprint and one part per row with reference, position, rotation, side, value and package, and the other columns as fields. It has no pads and no nets.

The header row is the first row that names five of the known columns, and the separator is the one the file uses most. KiCad's own format has no separator: its columns start where those of the header do. Positions are millimetres unless the header says mil, or else the file information states mil or inch as the unit (`Units used: mil`), and are kept as the file writes them.

### IPC-2581 and ODB++

Altium, Allegro, Xpedition and KiCad all write both formats, and both state the copper, the layers and their order, the drills and the nets of a board. IPC-2581 is one XML file, alone or in a zip archive. An ODB++ job is a directory of text files in a zip, tar or gzipped tar archive.

The two importers recognise their files by contents.

An IPC-2581 file of revision A, B or C, or of the drafts before A, becomes a board with its layout:

- **Layers.** The role of a layer comes from its function and its side, never from its name. The order of the copper comes from the stackup, else from the list of layers. Thickness, material and dielectric constant are kept where the file states them.
- **Parts.** Position, rotation, side, package, mounting type and pins, and from the bill of material the value, the other characteristics as fields, "do not populate", and the approved part numbers as `Mpn1`, `Mfg1` and so on.
- **Pads.** The file draws each layer on its own. What lies at one place on copper, mask and paste is one pad, with the hole there. Its number comes from the file, or from the pin of the package that lies on it. A shape that is no rectangle, oval or circle is kept as a pad of its own shape.
- **Vias.** A plated hole without a pin is a via, with the copper layers it joins. Tenting comes from the openings in the mask, and plugging, filling and capping from the layers that the file has for them.
- **Tracks, arcs and pours.** Lines and arcs on copper are tracks, filled areas are zones that are poured already. The settings of the zones are not in the file.
- **Second drills.** A backdrill has no place in the board model. A hole without plating at the place of a plated one, or one that ends inside the board, is left out with a note.
- **Texts.** The file gives the box around a text and not the height of its letters. The height is kept where the text has a letter as high as the font and its box is surely wider than high, else it is unknown.
- **Edge.** The profile of the board with its cutouts.

Coordinates have y upwards in the file and downwards in the layout. Lengths are in millimetres, microns or inches, and each dictionary of shapes names its own unit. A file in another unit, or in none, is refused.

`Layout::states` names only what the file gives: a copper layer, a mask or a stencil that is not exported is unknown, not empty. KiCad is the one exception, as it lists the layers it exports and leaves out the drawing of an empty one. Copper that is drawn as what is taken away is not read, and the fills then count as unknown. They do so too where a line around a filled area makes the copper larger than its outline. Each thing that is left out has an import note.

The test `erc_import/tests/exchange.rs` compares a board read from each format with the same board from its KiCad file: layers, stackup, parts, nets, drills, tracks and filled areas. Its fixtures are kicad-cli's exports of a test board, written again by `just exchange-fixtures`. The comparison with ODB++ starts by itself once its importer returns a board.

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
| `features` of the silkscreen and other drawings | shapes of the board, and the texts where their lines name them (`.string`) |
| `attrlist` of each layer | the stackup: thickness, dielectric constant, material |

- **Steps.** A job can hold the board and panels of it. The board is the step that repeats no other, and it is read once. A note tells how often a panel repeats it.
- **Units.** A file states its own unit. One that does not has the unit of `misc/info`, else inches. Y goes up in the format and down in the model, and angles go clockwise in the format.
- **Pads and pins.** `eda/data` says which feature belongs to which pin. Where a job has no such links, a pad belongs to the pin at the same place.
- **Negative layers.** The copper is the board inside its outline less the features of the layer. A piece of it has the net of the pins and vias whose middle it has. When these are of several nets, the layer is not read and a note names them.
- **Features that take copper away** are taken from the areas drawn before them, in the order of the file.
- **Vias.** A hole is a via where the job says so. Without a word on it, it is the hole of the pin at its place, or a via where it has copper around it.

What the job leaves open stays unstated, so a check that needs it says "not run":

- **Zones** as they were drawn, **courtyards**, the **fabrication drawing**, the **silkscreen of each part** and **library data** are not in the format. Silkscreen and drawings are read as shapes of the board, because a job does not say which part a shape belongs to. The silkscreen is stated as a drawing of the board (`Silk`) where each side with parts has one that is read whole. Whose it is stays open (`PartSilk`).
- **Texts** are stated when the silkscreen has at least one as characters. KiCad draws them with lines and names the text on each line, in capitals. A text that is the designator of a part belongs to that part. The height is known only for a text with a digit.
- **Pads and tracks that a later feature cuts** are read as they were drawn. The board then does not state its copper.
- **Negative masks and stencils** are not read, so the mask or paste is not stated.
- **Symbols without a known shape** leave the pads or the copper unstated, and a note names them. These are the standard symbols whose shape the specification leaves open, such as thermals with open corners, and plates with rounded corners.
- **Backdrills and panels** have no place in the board model. A note tells that they are there.

`erc_import/tests/odb.rs` compares the pads, parts, vias and masks of a job with those of the KiCad board it was exported from.

### How unknown input is handled

The Altium and OrCAD readers are pest grammars (`erc_import/grammar`). They take any unknown element or line as such and report it, instead of failing the file. Files in an unknown 8-bit encoding, as Altium and OrCAD write the Windows code page, are decoded by detection.

The tests in `erc_import/tests` import every fixture through the registry against a committed dump and notes (`BLESS=1` rewrites them). They also feed truncated and garbled copies of every fixture to every importer: an import fails with an error or gives a design that dumps and reads back, and never panics.

## Joining a schematic with a board file

An Altium or OrCAD design has its netlist in one file and its board in another. `--board` joins the two:

```sh
berc check design.edf --board placement.csv
```

The design can be any schematic or netlist, and the board any file that holds one: IPC-2581, ODB++, a placement file or a `.kicad_pcb`. It takes the place of the design's own board. Footprints go to the parts by designator, pads to the nets by name. A file with no designator of the design is refused, as it is the board of another one. Nets of the board that the schematic does not name are listed in a note. In the library the option is `OpenOptions::board_file`.

## Which checks run on which board file

A check that lacks data is listed as not run, with what would give it. This table covers the layout, library and test checks:

- **yes**: the file alone is enough.
- **with the schematic**: the check compares the two, or needs nets that the file does not have. Join them with `--board`.
- **no**: the file cannot state what the check looks at.

An exchange file is counted here as one exported with all its layers. Where a layer is missing, the checks that need it do not run. Texts count as stated, because KiCad and others write the words of a text beside its lines. The last column names what the check needs besides, and the settings it runs with. A check that runs judges only the parts whose data is known.

| Check | Placement file | IPC-2581 | ODB++ | Needs besides |
|---|---|---|---|---|
| [`LAY-1`](checks/lay/lay-1.md) | with the schematic | with the schematic | with the schematic |  |
| [`LAY-2`](checks/lay/lay-2.md) | yes | yes | yes |  |
| [`LAY-3`](checks/lay/lay-3.md) | no | no | no | library data, courtyards, KiCad libraries |
| [`LAY-4`](checks/lay/lay-4.md) | no | yes | yes |  |
| [`LAY-5`](checks/lay/lay-5.md) | no | yes | yes | `LAY-5.frequency` |
| [`LAY-6`](checks/lay/lay-6.md) | no | yes | no | fabrication drawing, silkscreen of each part |
| [`LAY-7`](checks/lay/lay-7.md) | no | yes | yes |  |
| [`LAY-8`](checks/lay/lay-8.md) | yes | yes | yes | `LAY-8.assembly` |
| [`LAY-9`](checks/lay/lay-9.md) | no | yes | yes | `LAY-8.assembly` |
| [`LAY-10`](checks/lay/lay-10.md) | no | yes | yes |  |
| [`LAY-11`](checks/lay/lay-11.md) | yes | yes | yes | `LAY-8.assembly` |
| [`LAY-12`](checks/lay/lay-12.md) | no | yes | yes |  |
| [`LAY-13`](checks/lay/lay-13.md) | no | yes | yes |  |
| [`LAY-14`](checks/lay/lay-14.md) | no | yes | yes |  |
| [`LAY-15`](checks/lay/lay-15.md) | no | yes | yes |  |
| [`LAY-16`](checks/lay/lay-16.md) | no | yes | yes | `nets.current` |
| [`LAY-17`](checks/lay/lay-17.md) | no | yes | yes |  |
| [`LAY-18`](checks/lay/lay-18.md) | no | yes | yes |  |
| [`LAY-19`](checks/lay/lay-19.md) | no | yes | yes |  |
| [`LAY-20`](checks/lay/lay-20.md) | no | yes | yes |  |
| [`LAY-21`](checks/lay/lay-21.md) | no | yes | yes |  |
| [`LAY-22`](checks/lay/lay-22.md) | no | yes | yes |  |
| [`LAY-23`](checks/lay/lay-23.md) | no | yes | yes |  |
| [`LAY-24`](checks/lay/lay-24.md) | no | yes | yes | `nets.impedance` |
| [`LAY-25`](checks/lay/lay-25.md) | with the schematic | yes | yes | `nets.current` |
| [`LAY-26`](checks/lay/lay-26.md) | no | yes | yes |  |
| [`LAY-27`](checks/lay/lay-27.md) | no | yes | yes |  |
| [`LAY-28`](checks/lay/lay-28.md) | no | yes | yes |  |
| [`LAY-29`](checks/lay/lay-29.md) | no | yes | yes |  |
| [`LAY-30`](checks/lay/lay-30.md) | no | yes | yes |  |
| [`LAY-31`](checks/lay/lay-31.md) | no | yes | yes |  |
| [`LAY-32`](checks/lay/lay-32.md) | no | yes | yes |  |
| [`LAY-33`](checks/lay/lay-33.md) | no | yes | yes |  |
| [`LAY-34`](checks/lay/lay-34.md) | no | yes | yes |  |
| [`LAY-35`](checks/lay/lay-35.md) | no | yes | yes |  |
| [`LAY-36`](checks/lay/lay-36.md) | no | yes | yes |  |
| [`LAY-37`](checks/lay/lay-37.md) | no | yes | yes | `LAY-37.fab` |
| [`LAY-38`](checks/lay/lay-38.md) | no | yes | yes |  |
| [`LAY-39`](checks/lay/lay-39.md) | no | yes | yes |  |
| [`LAY-40`](checks/lay/lay-40.md) | no | yes | yes | `bends` |
| [`LAY-41`](checks/lay/lay-41.md) | no | yes | yes |  |
| [`LAY-42`](checks/lay/lay-42.md) | no | yes | yes |  |
| [`LAY-43`](checks/lay/lay-43.md) | no | yes | yes |  |
| [`LAY-44`](checks/lay/lay-44.md) | no | yes | yes |  |
| [`LAY-45`](checks/lay/lay-45.md) | no | yes | yes |  |
| [`LAY-46`](checks/lay/lay-46.md) | no | no | no | library data, KiCad libraries |
| [`LAY-47`](checks/lay/lay-47.md) | no | yes | yes |  |
| [`LIB-1`](checks/lib/lib-1.md) | with the schematic | yes | yes |  |
| [`LIB-2`](checks/lib/lib-2.md) | with the schematic | yes | yes |  |
| [`LIB-3`](checks/lib/lib-3.md) | with the schematic | yes | yes |  |
| [`LIB-4`](checks/lib/lib-4.md) | with the schematic | yes | yes |  |
| [`LIB-5`](checks/lib/lib-5.md) | with the schematic | yes | yes |  |
| [`LIB-6`](checks/lib/lib-6.md) | with the schematic | yes | yes |  |
| [`LIB-7`](checks/lib/lib-7.md) | with the schematic | yes | yes |  |
| [`LIB-8`](checks/lib/lib-8.md) | no | yes | yes |  |
| [`LIB-9`](checks/lib/lib-9.md) | no | yes | no | fabrication drawing, silkscreen of each part |
| [`LIB-10`](checks/lib/lib-10.md) | with the schematic | yes | yes |  |
| [`LIB-11`](checks/lib/lib-11.md) | with the schematic | yes | yes |  |
| [`LIB-12`](checks/lib/lib-12.md) | no | yes | no | courtyards |
| [`LIB-13`](checks/lib/lib-13.md) | with the schematic | with the schematic | with the schematic | the drawing of the sheet |
| [`LIB-14`](checks/lib/lib-14.md) | with the schematic | with the schematic | with the schematic |  |
| [`LIB-15`](checks/lib/lib-15.md) | with the schematic | with the schematic | with the schematic |  |
| [`LIB-16`](checks/lib/lib-16.md) | no | yes | yes |  |
| [`LIB-17`](checks/lib/lib-17.md) | with the schematic | with the schematic | with the schematic | KiCad libraries |
| [`LIB-18`](checks/lib/lib-18.md) | no | yes | yes |  |
| [`LIB-19`](checks/lib/lib-19.md) | with the schematic | with the schematic | with the schematic |  |
| [`LIB-20`](checks/lib/lib-20.md) | no | no | no | library data |
| [`LIB-21`](checks/lib/lib-21.md) | with the schematic | yes | yes | `libraries.allowed` |
| [`LIB-22`](checks/lib/lib-22.md) | no | no | no | library data, KiCad libraries |
| [`LIB-23`](checks/lib/lib-23.md) | no | no | no | library data, courtyards, KiCad libraries |
| [`LIB-24`](checks/lib/lib-24.md) | no | no | no | library data, KiCad libraries |
| [`LIB-25`](checks/lib/lib-25.md) | no | no | no | library data |
| [`LIB-26`](checks/lib/lib-26.md) | no | no | no | library data, KiCad libraries |
| [`LIB-27`](checks/lib/lib-27.md) | no | no | no | library data |
| [`LIB-28`](checks/lib/lib-28.md) | no | no | no | library data |
| [`LIB-29`](checks/lib/lib-29.md) | with the schematic | yes | yes |  |
| [`LIB-31`](checks/lib/lib-31.md) | no | no | no | library data |
| [`LIB-32`](checks/lib/lib-32.md) | with the schematic | yes | yes |  |
| [`TEST-1`](checks/test/test-1.md) | with the schematic | yes | yes |  |
| [`TEST-2`](checks/test/test-2.md) | with the schematic | yes | yes |  |
| [`TEST-3`](checks/test/test-3.md) | with the schematic | yes | yes | `connectors.self_test` |
| [`TEST-4`](checks/test/test-4.md) | with the schematic | yes | yes |  |
| [`TEST-5`](checks/test/test-5.md) | with the schematic | yes | yes |  |
| [`TEST-6`](checks/test/test-6.md) | with the schematic | yes | yes |  |
| [`TEST-7`](checks/test/test-7.md) | no | yes | yes |  |
| [`TEST-8`](checks/test/test-8.md) | no | yes | yes | `links` |
| [`TEST-9`](checks/test/test-9.md) | no | yes | yes | `links` |
| [`TEST-10`](checks/test/test-10.md) | no | yes | yes | `links` |
| [`TEST-11`](checks/test/test-11.md) | no | yes | yes | `links` |

A placement file states where the middle of a part is, not how large it is. The distances then count from the body: its size comes from the part data (`body_length`, `body_width`), else from a package name that states it, such as `QFN-16_3x3mm` or `R_0402_1005Metric`. The finding names that source. Where neither gives a size, the check counts from the middle or leaves the part out, whichever cannot give a wrong finding.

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
