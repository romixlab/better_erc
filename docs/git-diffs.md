# Readable git diffs

A `git diff` of a KiCad file is mostly noise: UUIDs, instance paths, coordinates, items written in a new order on every save. `berc textconv` turns a KiCad file into sorted, line-oriented text, one fact per line, and git diffs that text instead. Set it up once, and `git diff`, `git log -p`, `git show` and lazygit all show which parts, values, nets and settings changed.

To see what changed in the circuit instead, such as nets, parts, and findings between two commits, use [`berc diff`](compare-revisions.md).

## Set it up

1. Tell git how to convert KiCad files, once per computer:

    ```sh
    git config --global diff.kicad.textconv "berc textconv"
    ```

2. Tell git which files to convert, in each repository with KiCad files or [circuit files](circuit-format.md). Commit this as `.gitattributes`, or put it in `.git/info/attributes` for yourself only:

    ```gitattributes
    *.kicad_sch diff=kicad
    *.kicad_pcb diff=kicad
    *.kicad_pro diff=kicad
    *.circuit   diff=kicad
    ```

The stored files do not change: only what git shows you does. [Getting started](start.md) covers installing `berc`.

## What a diff looks like

Changing one resistor's value from 1K to 2.2K gives this diff:

```diff
@@ -2,7 +2,7 @@ kicad_sch version 20231120, eeschema 8.0
 paper A5
 
 # symbols (4)
-R301 1K  lib=Device:R
+R301 2.2K  lib=Device:R
   Description=Resistor
 R302 1K  lib=Device:R
   Description=Resistor
```

Moving parts around a sheet gives no diff at all, and neither does a save that only reorders items: positions and the order of items are not in the text. To see the raw diff once, pass `--no-textconv`.

## What the text shows

**Schematics.** The title block; sub-sheets with their file, page and pins; and every symbol on one line, with its fields under it:

```text
R104 10k  lib=Device:R  fp=Resistor_SMD:R_0402_1005Metric  dnp  no_bom
```

Units of one part are grouped, and pin alternates and variant overrides are shown where they differ from the symbol. Power symbols, labels, wires, junctions and graphics are counted. No-connects are listed by the pin they sit on (`nc U201.5 PA3`). Text and text boxes are shown in full, with newlines as `\n`, and tables as rows.

**Library symbols in a schematic.** Each cached library symbol prints its fields (`Datasheet`, `Footprint`, `Mpn1`, ...) as `Name=value` lines, and a short hash for the rest (pins, graphics, units). An edited symbol shows as one changed line. So when [`berc fp accept --footprint`](footprint-review.md#recording-a-review) writes the `Footprint` field into every sheet's copy of a symbol, the diff shows the field, not a changed hash taken on faith.

**Boards.** The stackup, design rules and plot settings, one per line; every footprint with its fields, 3D model, variant overrides and the net of each pad:

```text
C206 100nF  fp=Capacitor_SMD:C_0402_1005Metric  side=top  rot=90  smd
```

Nets are listed with their pad, track and via counts. Tracks and zones are counted per layer, vias by size, and zones with their settings, together with the board outline size, texts and dimensions.

**Project files.** Every setting is a dotted path:

```text
board.design_settings.defaults.zones.min_clearance = 0.3
```

Net classes, the sheet list and other named lists are keyed by name, so adding one shows as one line.

**Anything else.** An element `berc textconv` does not know is printed as a one-line s-expression under `# other`, so nothing is silently dropped. A file that is not a KiCad s-expression comes out as it is.

## Why a newer KiCad adds no noise

Opening an older project in a newer KiCad and saving it can add dozens of settings to the `.kicad_pro`, all at their defaults. `berc textconv` folds them away: a setting equal to KiCad 10.0.6's own default, or to JSON's "nothing here" value (`false`, `0`, `""`, `[]`, `{}`), is not printed. One summary line per top-level section counts what was folded.

The table of KiCad defaults covers the zone and rule-severity defaults, the ERC pin conflict matrix and `reuse_designators`. Every other setting gets only the "nothing here" test, which can hide a setting that is meaningfully zero. `berc textconv --all FILE` shows every line.

## Options

| Option | What it adds |
|---|---|
| `--with-geometry` | positions (footprints rounded to 0.1 mm), rotations, wires and tracks, for when placement is what you are reviewing |
| `--all` | `.kicad_pro` only: the settings folded away as KiCad's defaults |

## Why there is no cache

git can cache converted text with `diff.kicad.cachetextconv`, but it is not worth it here. `berc textconv` takes 0.12 s on a 17 MB `.kicad_pcb` and 8 ms on a large `.kicad_sch`.

A cache also goes stale. git keeps it in notes (`refs/notes/textconv/kicad`) and drops it only when the configured command changes. A `berc` upgrade keeps the same command, so old blobs would keep their old text after an upgrade that changes the output. If you turn the cache on anyway, for a very large repository or a slow disk, clear it after each such upgrade:

```sh
git update-ref -d refs/notes/textconv/kicad
```

`git diff --stat` and `--numstat` count the raw lines, whatever textconv shows.
