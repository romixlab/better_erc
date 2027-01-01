# Footprint review in detail

This page is the reference for [footprint review](footprint-review.md): what a review hash and a review cover, where reviews are kept, what `berc fp check` reports, and the exit codes.

## What a review hash covers

A review is of a footprint as its review hash identifies it. `berc fp hash` prints the hash, `fp1:` followed by 16 hex digits, for a library file or for a footprint placed on a board:

```console
$ berc fp hash Test.pretty/Asym_SOT.kicad_mod
fp1:34265c0d8697c34e
$ berc fp hash board.kicad_pcb U1
fp1:34265c0d8697c34e
```

The hash covers what a review checks against the datasheet:

- every pad: number, type, shape, size, position, rotation, drill and its offset, layers, mask, paste, clearance and thermal settings, corner and chamfer ratios, custom pad shapes;
- the footprint's own clearance, mask and paste settings;
- graphics on the copper, mask, paste, courtyard and `Edge.Cuts` layers, zones and keepouts.

Silk, fab and user layers, texts, the 3D model and the footprint's place on the board do not count. A board copy is first brought back into the footprint's own frame, so it has the same hash as its library file, as the two commands above show.

A re-save in another KiCad version or a different item order never changes the hash: lengths are compared on a 100 nm grid and items are sorted. `--canonical` prints the text the hash is taken over, one line per pad, graphic and zone; the hex digits are the first 8 bytes of its SHA-256. The hash is a fingerprint that tells a footprint unchanged, not a signature.

The `fp1:` prefix is the version of these rules. If the rules change, new hashes start with `fp2:`, and a review of an `fp1:` hash then shows as "other version" instead of as a changed footprint.

## What one review covers

A review is made against one datasheet, and a datasheet usually covers many part numbers. So a review covers a set of MPNs, each either alone or as a family.

A family is an MPN decoding scheme and the package segments its parts share. For example, a review of an 0402 resistor footprint against Yageo's RC series datasheet covers every RC0402 resistor, whatever its value. The part source decodes each MPN; an MPN that decodes into no family is covered alone.

The review signs the library footprint. A board copy that differs from its library file is reported by `berc fp check`, never signed.

## Where reviews are kept

Reviews live in a part source. Nothing is stored on the symbols or in the footprint files.

- `--from FILE` names a part source file in the shape of `parts.lock.toml`; `berc fp accept` adds the review to its `[[review]]` list.
- Without `--from`, a berc built with the `mx3` feature uses the mx3 part store, found as [Part facts](parts.md#where-part-data-comes-from) describes.

The checks never ask the part source directly. `berc parts refresh` copies the reviews into the project's parts snapshot, `parts.lock.toml`, which is committed with the board. For each library footprint hash and each MPN placed with it, the snapshot holds the reviews that cover the pair, so `berc fp check` runs offline and gives the same answer on every PC. [Part facts](parts.md) describes the snapshot itself.

A review is never edited or deleted. A wrong one is retracted, and a retracted review covers nothing. The snapshot's git diff after a refresh shows each new or retracted review.

## Reading the result of berc fp check

Each board footprint is checked as the library footprint it names. berc finds the library file through `--footprints` and the project's and global `fp-lib-table`; for a footprint without a library nickname it uses the symbol's `Footprint` field. Each MPN of the part (`Mpn1`, `MPN_2` and so on, in every variant the part is fitted in) makes one pair with that footprint's hash.

A footprint whose library file is not found is checked as placed on the board, including its local edits, and its line says `reviewed as placed`. [Statuses of berc fp check](#statuses-of-berc-fp-check) lists every status.

### A board copy that differs from its library

A board copy that differs from its library footprint is reported apart from the review. Either the board was not updated from the library, or the copy overrides a setting. The line names each difference, for example `paste on pad 1: library none, board -0.05`, and then counts the pads, graphics and zones that differ beyond their settings.

The board setup's own mask and paste margins apply to every footprint alike, so they are not reported per footprint; the report states them once below the list.

### A footprint placed under another name

A board footprint placed under a different `Lib:Name` than its symbol's `Footprint` field is reported too, with both names. This usually means a library migration left half done, or a board edited by hand without updating the schematic. `berc fp accept --footprint` can set the symbol's field to the placed name ([Recording a review](footprint-review.md#recording-a-review)).

### Libraries on a PC without KiCad's tables

`--symbols DIR` adds symbol libraries and `--footprints DIR` adds footprint libraries, searched before the library tables. Both take a library or a folder of them and can be repeated:

```sh
berc fp check hw/board --symbols ~/kicad-library/symbols --footprints ~/kicad-library/footprints
```

`--details` also lists each MPN under its footprint with the reviews that cover it. `--format json` gives the board copy's hash (`board_hash`) and its differences (`differences`).

## Statuses of berc fp check

| Status | Meaning | Fails the run |
|---|---|---|
| ok | a review of the footprint's hash covers every MPN of its part | no |
| changed | an MPN is covered only by a review of another hash: review the footprint again | yes |
| other version | an MPN is covered only by reviews of another hash version (`fp2:` against `fp1:`) | yes |
| not in lock | the parts snapshot lacks a pair: run `berc parts refresh` | yes |
| partial | some MPNs are covered; the others are named | yes |
| uncovered | no MPN is covered | yes |
| no MPN | the part has no MPN to review the footprint against | yes |
| no symbol | the footprint has no schematic symbol and is not marked board-only | yes |
| not fitted | the part is fitted in no variant | no |
| board-only | no symbol, marked board-only in KiCad (logos, mounting holes); listed last | no |

## Statuses of berc fp check --lib

| Status | Meaning | Fails the run |
|---|---|---|
| ok | a review of the footprint's hash covers every MPN of the symbol | no |
| changed | an MPN is covered only by a review of another hash | yes |
| other version | an MPN is covered only by reviews of another hash version | yes |
| partial | some MPNs are covered | yes |
| uncovered | no MPN is covered | yes |
| missing | the footprint the symbol names is not found; the line says why | yes |
| unjudged | no `--from`: the footprint is read and hashed, the MPNs are not judged | yes |
| no MPN | a footprint but no MPN: a generic symbol | no |
| no footprint | the symbol sets no footprint (a generic part, a power symbol); listed last | no |

## The review record

| Field | What it holds |
|---|---|
| `hash`, `footprint` | the footprint's review hash and its `Lib:Name` |
| `covers` | the MPNs it covers, each alone or as a family: a decoding scheme and the package segments (such as `case_eia`) its parts share |
| `doc`, `doc_rev` | the document number and revision, which survive a new download of the same document |
| `pdf_blake3` | the PDF by the document library's content hash |
| `page` | the page the land pattern is on, 1-based |
| `scale` | the drawing's scale on that page, in mm per PDF point |
| `at` | where the footprint lay on the page: origin in page points from the top left, rotation in degrees, `mirror` when seen from below |
| `reviewer`, `reviewed_on`, `note` | who reviewed it, the day, a note |
| `retracted` | who withdrew the review, when and why; a retracted review covers nothing |

## Exit codes

| Command | 0 | 1 | 2 |
|---|---|---|---|
| `berc fp hash` | hashed | | usage or read error |
| `berc fp check` | every footprint passes and every board copy matches its library | a failing status, a differing board copy, or a footprint placed under another name | usage or read error, or no parts snapshot |
| `berc fp todo` | nothing to review or fix | footprints to review or to fix first | usage or read error |
| `berc fp accept` | recorded, or a dry run | | usage, read or source error; nothing is recorded |
| `berc fp model` | no warning | a warning on any model | usage or read error |

For `berc fp model`, the suggestions (no model, not in millimetres) do not fail the run.
