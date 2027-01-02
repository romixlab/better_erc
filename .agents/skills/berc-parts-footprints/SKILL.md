---
name: berc-parts-footprints
description: Use when a better_erc check needs parts.lock.toml, when refreshing it from a part source or mx3, syncing Voltage/Power/Dielectric/Package fields, or running footprint review and 3D model checks with `berc fp`.
---
# Parts snapshot and footprint review

<!-- Blocks between `berc:from` lines are written by `just skills-text` from the code and the book; edit their source, not this file. -->

Checks read part facts and footprint reviews from `parts.lock.toml` beside the project, never from a server.

## Rules

- `berc fp accept` states that a person compared the footprint with the datasheet. Run it only on that person's word, with their name in `--by`.
- Change the part source, not `parts.lock.toml`: a refresh overwrites it.
- Never print the token of a part source.

## The parts snapshot

<!-- berc:from command parts refresh -->

Write parts.lock.toml again from a part source: the facts of every MPN on the board, the footprint reviews.

Every MPN field (Mpn1, MPN_2, ...) of the parts fitted in the base design or any variant, and each pair of a board footprint's review hash with the MPNs placed on it. The file goes beside the project, or where the project file's [parts] lock says; it is sorted, so its git diff shows what changed in the source. The checks read only this file.

```sh
berc parts refresh [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one design in it, or a design file; default `.`
- `--from <FILE>`: Take part data from this file, in the shape of parts.lock.toml (hand-filled facts, another board's lock), instead of the mx3 part store
- `--symbols <DIR>`: A symbol library (.kicad_sym, .kicad_symdir) or a folder of them, searched before the sym-lib-table, each by its file name; repeatable
- `--footprints <DIR>`: A footprint library (.pretty) or a folder of them, searched before the fp-lib-table, each by its folder name; repeatable
- `--check`: Write nothing; exit 1 when the snapshot is out of date (for CI)
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 written or unchanged; 1 out of date (--check); 2 the design, the source or the file failed.

```sh
berc parts refresh boards/sensor --from parts.toml
berc parts refresh --check --from parts.toml
```

Part source: --from FILE. Without it, a berc built with the cargo feature mx3 asks the mx3 part store.

<!-- berc:from-end -->

<!-- berc:from section parts.md#keeping-the-snapshot-current -->

An MPN on the board that the snapshot lacks is a finding, [BOM-20](https://berc.vhrd.tech/book/checks/bom/bom-20/), until the next refresh. A new part cannot reach the BOM unchecked:

```console
$ berc check . --only BOM-20
board (kicad: 1 sheets, 7 parts, 7 nets, layout)

BOM - BOM hygiene
  warning    BOM-20 #r80    MPN A-2 on U1, U5 is not in the parts snapshot: its facts and footprint reviews are not checked
                            part U1, part U5
                            fix: run `berc parts refresh` and commit parts.lock.toml
```

In CI, `--check` writes nothing and exits 1 when the snapshot is out of date:

```console
$ berc parts refresh --check --from parts.toml
./parts.lock.toml: 6 MPNs (1 not found), 6 footprint pairs (3 covered) from file parts.toml: out of date (not written)
```

The project file can put the snapshot elsewhere, inside the project directory: `[parts] lock = "data/parts.lock.toml"` (see [the project file](https://berc.vhrd.tech/book/project-file/)).

<!-- berc:from-end -->

## Display fields from the snapshot

<!-- berc:from command fields sync -->

Write Voltage, Power, Dielectric and Package from parts.lock.toml: the worst over each part's MPNs.

Voltage and Power state the lowest rating over all MPNs of a part, Dielectric the worst code, Package the case they share (mW below 1 W, V). A rating text may round at most drawing.fields.rating_rounding_max percent (default 1). A field equal to the board default (the DEFAULT_C_PACKAGE, DEFAULT_C_VOLTAGE, DEFAULT_C_DIELECTRIC, DEFAULT_R_PACKAGE, DEFAULT_R_POWER text variables) is taken off the part; a part without the field and off the default gets one, placed as place-fields places fields. Only these fields change. An MPN without the fact leaves the field alone; it is listed. A dry run by default.

```sh
berc fields sync [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The design: a directory with one .kicad_pro, or the .kicad_pro; default `.`
- `--write`: Edit the .kicad_sch files in place; without it nothing is written
- `--set <NAME=VALUE>`: A setting over its default, repeatable: `drawing.fields.rating_rounding_max=0.5`, or one for placing new fields (`drawing.fields.pitch=2.54`)

Exit codes: 0 planned (or written), 2 usage, read or write error, no parts.lock.toml; nothing is written when any file fails to edit or is open in KiCad.

Close the schematic in KiCad before --write: a sheet that KiCad has open, by its own lock file or that of the root schematic, is refused. Run `berc parts refresh` first.

```sh
berc fields sync
berc fields sync hw/board
berc fields sync hw/board --write
```

<!-- berc:from-end -->

## Footprint review

<!-- berc:from command fp todo -->

List what a board's footprints need reviewed: one line per footprint and family or MPN.

Each board footprint hash with the MPNs of the parts placed with it, grouped by what one review covers: a family (an MPN scheme and its package segments, `yageo.rc case_eia=0402`) or an MPN alone. A review is of the footprint against the family's datasheet, recorded in the part store, so every board using the footprint with parts of that family gains from it.

```sh
berc fp todo [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The KiCad project: a directory, its .kicad_pro, .kicad_sch or .kicad_pcb; default `.`
- `--symbols <DIR>`: A symbol library (.kicad_sym, .kicad_symdir) or a folder of them, searched before the sym-lib-table, each by its file name; repeatable
- `--footprints <DIR>`: A footprint library (.pretty) or a folder of them, searched before the fp-lib-table, each by its folder name; repeatable
- `--allow <NICKNAME>`: A library nickname symbols and their footprints may be in, repeatable: an exact name, or a prefix with a trailing `*` (`VHRD_*`). With --lib or in `berc fp todo`: any other library named is reported. None (the default): no rule
- `--all`: Also list the footprints and families reviewed
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 nothing to review, 1 footprints to review or that can't be reviewed, 2 usage or read error.

One line per board footprint hash and family (or MPN reviewed alone), with the MPNs and references it stands for. Order: changed first (reviewed before, the footprint moved on), then other version, uncovered; then not in lock (refresh the snapshot), unknown MPN (the part source has no part of it) and no MPN, which need fixing before a review. --all lists the reviewed ones too; --format json always has every entry, with the hash, what a review covers and the datasheet.

```sh
berc fp todo
berc fp todo hw/board --format json
berc fp todo hw/board --all
```

<!-- berc:from-end -->

<!-- berc:from command fp accept -->

Record a footprint review in the part source and refresh the parts snapshot.

The board footprints given were checked against a datasheet: their review hash now (one for all of them) is recorded as reviewed for their parts' MPNs, by family or alone, with where the review was made (document, PDF, page) and who made it. The project's parts.lock.toml is then written again from the source, so `berc fp check` finds them ok. Nothing is written into the schematic or the libraries, except the symbol's Footprint with --footprint.

```sh
berc fp accept [OPTIONS] <REFERENCES|--hash <HASH>> [PROJECT]
```

- `[PROJECT]`: The KiCad project: a directory, its .kicad_pro, .kicad_sch or .kicad_pcb; default `.`
- `[REFERENCES]...`: The board footprints reviewed, by reference: the review is of their library footprint
- `--symbols <DIR>`: A symbol library (.kicad_sym, .kicad_symdir) or a folder of them, searched before the sym-lib-table, each by its file name; repeatable
- `--footprints <DIR>`: A footprint library (.pretty) or a folder of them, searched before the fp-lib-table, each by its folder name; repeatable
- `--from <FILE>`: Record the review in this file, in the shape of parts.lock.toml, instead of the mx3 part store
- `--hash <HASH>`: A footprint by its review hash instead of board footprints (a library footprint, as `berc fp hash` prints it); needs --mpn or --family-of
- `--footprint-id <LIB:NAME>`: The `Lib:Name` of the footprint --hash names, for display
- `--mpn <MPN>`: Cover this MPN alone (one part), repeatable
- `--family-of <MPN>`: Cover this MPN's family (its scheme and package segments), repeatable
- `--footprint <LIB:NAME>`: Also set the symbol's Footprint to this (`Lib:Name`), in its library and every schematic copy: offered by `berc fp check` as the placed footprint, when it differs from what the symbol itself names. Nothing is recorded or written while KiCad has one of these files open
- `--doc <NO@REV>`: The datasheet's document number and revision, `DS30154@Rev16`
- `--pdf <b3:HEX>`: The datasheet PDF by the document library's content hash: `b3:` and its blake3 hex
- `--page <N>`: The datasheet page the land pattern is on, 1-based
- `--by <NAME>`: Who reviewed it; default the login name
- `--note <TEXT>`: A note kept with the review
- `--dry-run`: Show what would be recorded, record nothing
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 recorded (or a dry run), 2 usage, read or source error; nothing is recorded when anything before the record fails.

Covers: every MPN of the references, each by its family where its MPN decodes into one (scheme and package, as `berc fp todo` lists it), else alone. --mpn and --family-of pick MPNs instead.

```sh
berc fp accept hw/board R1 R7 --from parts.toml --doc RC_Series@rev12 --page 4
berc fp accept hw/board U3 --from parts.toml --mpn TPS62840DLCR --dry-run
berc fp accept --hash fp1:0123456789abcdef --footprint-id Resistor_SMD:R_0402 --family-of RC0402FR-0710KL --from parts.toml
```

Part source: --from FILE. Without it, a berc built with the cargo feature mx3 asks the mx3 part store.

<!-- berc:from-end -->

<!-- berc:from command fp check -->

Check every footprint of a board against the footprint reviews of its parts snapshot, or every symbol of a library.

Each board footprint's review hash (as `berc fp hash` prints it) and each MPN of its part (`Mpn1`, `Mpn2`, ..., in every variant it is fitted in) make a pair; parts.lock.toml (`berc parts refresh`) holds the reviews covering each pair. Ok when a review of the hash covers every MPN, by the MPN or by its family. A board copy that differs from its library footprint is reported too (the board was not updated from the library), and a footprint placed under another Lib:Name than its symbol's Footprint field names.

With --lib, the symbols of a symbol library instead: each symbol's MPNs against the reviews a part source (--from) holds for the library footprint its Footprint field names, so a library is checked before any board uses it.

```sh
berc fp check [OPTIONS] [PROJECT]
```

- `[PROJECT]`: The KiCad project: a directory, its .kicad_pro, .kicad_sch or .kicad_pcb. With --lib, the directory whose sym-lib-table and fp-lib-table are read besides the global ones; default `.`
- `--lib <LIB>`: Check every symbol of this symbol library instead of a board, repeatable: a .kicad_sym, a .kicad_symdir, a folder of them, or a nickname in the sym-lib-table
- `--from <FILE>`: With --lib: the part source whose reviews the symbols' MPNs are judged against, a file in the shape of parts.lock.toml
- `--symbols <DIR>`: A symbol library (.kicad_sym, .kicad_symdir) or a folder of them, searched before the sym-lib-table, each by its file name; repeatable
- `--footprints <DIR>`: A footprint library (.pretty) or a folder of them, searched before the fp-lib-table, each by its folder name; repeatable
- `--allow <NICKNAME>`: A library nickname symbols and their footprints may be in, repeatable: an exact name, or a prefix with a trailing `*` (`VHRD_*`). With --lib or in `berc fp todo`: any other library named is reported. None (the default): no rule
- `--details`: Also print the covered MPNs under each footprint or symbol, with the reviews that cover them
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 every footprint ok (with --lib: every symbol ok, without an MPN or without a footprint), 1 any other status, a board copy that differs from its library footprint or a footprint placed under another Lib:Name than its symbol names, 2 usage or read error.

Statuses: ok (a review of the footprint's hash covers every MPN of its part), changed (an MPN is covered only by a review of another hash: the footprint differs from the one reviewed), other version, not in lock (run `berc parts refresh`), partial (some MPNs covered), uncovered, no MPN, no symbol (a footprint without a schematic symbol, not marked board-only). Board-only footprints and parts fitted in no variant don't fail the run.

With --lib, each symbol that names its MPNs is judged against the reviews --from holds for the footprint its Footprint field names: ok, changed, other version, partial, uncovered, missing (the footprint is not found), unjudged (no --from); symbols without an MPN or a footprint don't fail the run.

```sh
berc fp check
berc fp check hw/board --format json --details
berc fp check hw/board --footprints ~/kicad-library/footprints
berc fp check --lib symbols/Lib.kicad_symdir --footprints footprints --from parts.toml
```

<!-- berc:from-end -->

<!-- berc:from command fp hash -->

Print the review hash of a footprint: a library file, or a footprint on a board by its reference.

The hash (`fp1:` and 16 hex digits) covers what a footprint review checks against the datasheet: pads, copper, mask, paste, courtyard and board-edge graphics, zones and keepouts, clearance and mask settings. Silk, fab, texts, the 3D model and the footprint's place on the board don't count, so a board copy has the hash of its library file. `berc fp accept` records a review of it.

```sh
berc fp hash [OPTIONS] <FILE> [REFERENCE]
```

- `<FILE>`: A library footprint (.kicad_mod) or a board (.kicad_pcb)
- `[REFERENCE]`: The footprint's reference, for a board
- `--canonical`: Also print the canonical text the hash is taken over, one line per pad, graphic and zone
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 hashed, 2 usage or read error.

```sh
berc fp hash Lib.pretty/SOT-23.kicad_mod
berc fp hash board.kicad_pcb U3 --canonical
```

<!-- berc:from-end -->

<!-- berc:from command fp model -->

Read each footprint's 3D models and measure them against the footprint.

Each `(model ...)` entry's file is found as KiCad finds it (`${VAR}` from the environment, kicad_common.json and a stock KiCad; a `.wrl` tries `.step` and `.stp` beside it), read (STEP only) and placed as KiCad places it: scale, rotation, offset. Then per model: the file's unit, parts and faces and what failed to read; the extents in x, y and z; the height above the board and the depth below it; the middle of the model against the middle of the pads; how far it reaches out of the courtyard; and whether the leads land on the pads (the model's bottom 0.2 mm seen from below, against each pad's copper).

Coordinates are KiCad's 3D frame of the footprint, mm: x right, y up (the footprint editor's y negated, as the model offset is written), z up from the board surface.

```sh
berc fp model [OPTIONS] [TARGET] [NAMES]...
```

- `[TARGET]`: A KiCad project (a directory, its .kicad_pro, .kicad_sch or .kicad_pcb), a footprint library (.pretty) or one footprint (.kicad_mod); default `.`
- `[NAMES]...`: Only these footprints: references on a board, footprint names in a library
- `--project <DIR>`: The project directory model paths and KIPRJMOD are resolved against; default the board's directory, or the directory a library is in
- `--details`: Also print each pad's share under a lead and every warning of the STEP reader
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 no warning, 1 a warning on any model (not found or not read, out of the courtyard, a pad without a lead, scaled, turned by an odd angle), 2 usage or read error. Suggestions (no model, not in mm) don't fail the run.

Findings: LIB-22 model file missing or unreadable, LIB-23 model out of the courtyard, LIB-24 a pad without a lead, LIB-25 model scaled, LIB-26 model not in mm, LIB-27 model turned by an angle that is not a multiple of 90°, LIB-28 no model shown (berc explain LIB-24).

```sh
berc fp model hw/board
berc fp model hw/board U3 J1 --details
berc fp model ~/kicad-library/footprints/VHRD_Package_SO.pretty --format json
berc fp model Lib.pretty/SOT-23.kicad_mod
```

<!-- berc:from-end -->

## More

- [references/footprint-review.md](references/footprint-review.md): a first review step by step, what a hash covers
- [references/parts.md](references/parts.md): what the snapshot holds and where part data comes from

<!-- berc:covers TOOL-8 TOOL-9 TOOL-10 TOOL-11 TOOL-12 TOOL-14 TOOL-17 -->
