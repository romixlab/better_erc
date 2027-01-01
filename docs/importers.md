# The importers

better_erc checks designs from more tools than KiCad: Altium and OrCAD netlists, pick-and-place files, IPC-2581 board files, ODB++ board files (recognised, not read yet), and Altium Smart PDFs of vendor boards that come as nothing else. This page is for anyone who adds an importer or needs to know what an import of a given file keeps. Every importer fills the same [board model](model.md), so the checks never know which tool a design came from.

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

The two importers recognise their files by contents. Reading ODB++ is planned (IMP-24), and until then an import ends with an error that names the format and the feature.

An IPC-2581 file of revision A, B or C, or of the drafts before A, becomes a board with its layout:

- **Layers.** The role of a layer comes from its function and its side, never from its name. The order of the copper comes from the stackup, else from the list of layers. Thickness, material and dielectric constant are kept where the file states them.
- **Parts.** Position, rotation, side, package, mounting type and pins, and from the bill of material the value, the other characteristics as fields, "do not populate", and the approved part numbers as `Mpn1`, `Mfg1` and so on.
- **Pads.** The file draws each layer on its own. What lies at one place on copper, mask and paste is one pad, with the hole there. Its number comes from the file, or from the pin of the package that lies on it. A shape that is no rectangle, oval or circle is kept as a pad of its own shape.
- **Vias.** A plated hole without a pin is a via, with the copper layers it joins. Tenting comes from the openings in the mask, and plugging, filling and capping from the layers that the file has for them.
- **Tracks, arcs and pours.** Lines and arcs on copper are tracks, filled areas are zones that are poured already. The settings of the zones are not in the file.
- **Edge.** The profile of the board with its cutouts.

Coordinates have y upwards in the file and downwards in the layout. Lengths are in millimetres, microns or inches, and each dictionary of shapes names its own unit. A file in another unit, or in none, is refused.

`Layout::states` names only what the file gives: a copper layer, a mask or a stencil that is not exported is unknown, not empty. KiCad is the one exception, as it lists the layers it exports and leaves out the drawing of an empty one. Copper that is drawn as what is taken away is not read, and the fills then count as unknown. Each thing that is left out has an import note.

The test `erc_import/tests/exchange.rs` compares a board read from each format with the same board from its KiCad file: layers, stackup, parts, nets, drills, tracks and filled areas. Its fixtures are kicad-cli's exports of a test board, written again by `just exchange-fixtures`. The comparison with ODB++ starts by itself once its importer returns a board.

Archives are unpacked in memory by `erc_import::archive`, never on disk. The limits on the archive, on each file and on all files together count the bytes that come out, not the sizes the archive states. Links and names that point out of the archive are left out.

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
