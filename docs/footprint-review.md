# Footprint review

A footprint that was checked once against its datasheet should not need checking again on the next board, unless it changed. `berc fp` keeps that record: a footprint review says that one footprint, identified by its review hash, fits the parts of one datasheet. Use it before a board goes to layout or to the assembler, to see which footprints nobody has compared with a datasheet yet.

This page covers the `berc fp` commands. The comparison itself, the footprint drawn over the datasheet's land pattern, happens in the app: see [Reviewing footprints in berc-footprints](footprint-review-app.md). [Footprint review in detail](footprint-review-reference.md) has what a review covers, where it is kept, and every status and exit code.

## A first review, step by step

The examples below run on a small KiCad project with one board, its schematic and a part source `parts.toml`. The part source is where reviews are recorded; [Where reviews are kept](footprint-review-reference.md#where-reviews-are-kept) explains it.

### 1. See what needs a review

`berc fp todo` lists the board's footprints that no review covers yet, in the order to work through them:

```console
$ berc fp todo
changed       Asym_SOT   fp1:34265c0d8697c34e  3 of 5 to review
                changed       B-1                            on U3
                              reviewed as #3 fp1:0000000000000000
                other version E-1                            on U6
                              reviewed as #4 fp2:00000000000000000000
                uncovered     family yageo.rc case_eia=0603  MPNs RC0603FR-0710KL RC0603FR-071KL  on U4 U5
can't be reviewed until fixed (1):
no MPN        Mixed_Pads fp1:f460b103cd5189b2
                no MPN        Rev:NoMpn                      on U7
2 reviewed, not listed: --all lists them
./board.kicad_pcb: 2 footprints, 1 to review; 6 footprint pairs: 1 changed, 1 other version, 1 uncovered, 1 no MPN, 2 ok
```

Each footprint line names the library footprint and its review hash. Each line under it is one thing a review can cover: a family of parts (here, every Yageo RC resistor in an 0603 case) or a single MPN, with the references it stands for. One review of the footprint against the family's datasheet covers both U4 and U5.

### 2. Compare the footprint with the datasheet

Open the board in `berc-footprints`, lay the footprint over the datasheet's land pattern and check that the pads match. The app can record the review itself with its Accept button. The rest of this walkthrough records it from the command line instead.

### 3. Record the review

`berc fp accept` records the review for the references you compared, with where it was made:

```console
$ berc fp accept . U4 --from parts.toml --doc RC_Series@rev12 --page 4 --by "Jane Doe"
review #5 in file parts.toml: Test:Asym_SOT fp1:34265c0d8697c34e on U4
  covers family yageo.rc case_eia=0603
  ./parts.lock.toml: 6 MPNs (0 not found), 6 footprint pairs (4 covered) from file parts.toml: written
```

The review covers U4's whole family, so U5 is covered too. The command then refreshes the project's parts snapshot, `parts.lock.toml`, from the part source. Run it with `--dry-run` first to see what it would record.

### 4. Check the board

`berc fp check` checks every footprint of the board against the parts snapshot:

```console
$ berc fp check
ok            U1  Asym_SOT
ok            U2  Asym_SOT
changed       U3  Asym_SOT    hash now fp1:34265c0d8697c34e
                  changed B-1 reviewed as #3 fp1:0000000000000000
ok            U4  Asym_SOT
ok            U5  Asym_SOT
other version U6  Asym_SOT    hash now fp1:34265c0d8697c34e
                  other version E-1 reviewed as #4 fp2:00000000000000000000
...
```

U4 and U5 are now ok. U3 still fails: its MPN was reviewed with a footprint whose hash differs from the one the board uses now, so the footprint changed after its review. The exit code is 0 only when every footprint passes, so the command can gate a CI job.

## Planning the reviews of a board

`berc fp todo` lists one line per library footprint hash, and under it one line per family or MPN with its references. The order is the order to work in: changed footprints first, each with the review it was reviewed as, then other version, then uncovered.

Below them, under their own heading, are the footprints that cannot be reviewed until something is fixed:

- not in lock: refresh the snapshot with `berc parts refresh`;
- unknown MPN: the part source has no part of that MPN, so add it there first;
- no MPN: the part needs an MPN to review against.

When the parts of one footprint differ in some fact of the snapshot, the footprint's line is followed by the facts they differ in. Each line also names the references whose board places a different footprint than their symbol's own `Footprint` field.

`--all` lists the reviewed families and MPNs too. `--format json` always holds every entry: its hash, what it covers, its MPNs and references, the reviews that cover it (`covered_by`) or that it was reviewed as (`other`), the symbol's `Datasheet` field, the library footprint file and its current hash (`library_hash`), every review the entries name (`reviews`), and the files the list was made from (`files`).

## Recording a review

`berc fp accept` records one review of board footprints, then refreshes the parts snapshot:

```sh
berc fp accept hw/board R1 R7 --from parts.toml --doc RC_Series@rev12 --page 4
berc fp accept hw/board U3 --from parts.toml --mpn TPS62840DLCR --dry-run
```

The references must share one review hash, since one review is of one footprint. By default the review covers every MPN of their parts, each by its family where it decodes into one, else alone. An MPN that the source has no part of and that decodes into no family is left out and named.

### Choosing what the review covers

- `--mpn MPN` covers that MPN alone, and `--family-of MPN` covers its family. Both can be repeated, and they replace the default cover.
- `--hash HASH` with `--footprint-id LIB:NAME` reviews a library footprint by its hash, before any board uses it. It needs `--mpn` or `--family-of`, and no snapshot is refreshed.

```sh
berc fp accept --hash fp1:0123456789abcdef --footprint-id Resistor_SMD:R_0402 --family-of RC0402FR-0710KL --from parts.toml
```

### Saying where the review was made

`--doc NO@REV` gives the datasheet's document number and revision, `--pdf b3:HEX` the PDF by the document library's content hash, and `--page N` the page with the land pattern (1-based). `--by NAME` names the reviewer (default: the login name) and `--note TEXT` keeps a note. The date is today's. [The review record](footprint-review-reference.md#the-review-record) lists the fields a review stores.

### Fixing the symbol's Footprint field at the same time

`--footprint LIB:NAME` also sets the library symbol's `Footprint` field to that name, normally the placed footprint that `berc fp check` reported:

```sh
berc fp accept hw/board U1 --from parts.toml --footprint VHRD_Package_QFP:LQFP-48
```

berc writes the field into the library's `.kicad_sym` (or the symbol's file in a `.kicad_symdir`), found through the project's or the global `sym-lib-table`, and into the copy of the symbol in every sheet's `lib_symbols`. Only the field changes; every other byte stays. KiCad 8, 9 and 10 files are written; an older file is refused until KiCad 8 or newer has saved it.

The `sym-lib-table` lookup follows the library wherever it lives, even for a copied project. To try the option without touching the library in place, copy the library too and point the copied project's `sym-lib-table` at the copy.

### When nothing is recorded

With `--footprint`, KiCad must have none of the files to change open, nor the root schematic of the design: else the review is not recorded either, and the message names the locked file and who has it open.

`berc fp accept` records nothing when anything is wrong: references whose footprints differ, a footprint without a schematic symbol, a part without an MPN, an MPN to cover that no reference carries, a family asked of an MPN that decodes into none, or a hash that is not `fp1:` and 16 hex digits. `--format json` shows the covers, the MPNs left out, the review as the source stored it and the snapshot refreshed.

## Checking a symbol library before a board uses it

`berc fp check --lib` checks a symbol library itself. Each symbol that names its MPNs is paired with the hash of the footprint its `Footprint` field names, and judged against the reviews in the part source given with `--from`:

```console
$ berc fp check --lib Rev.kicad_sym --footprints Test.pretty --from parts.toml
changed       Rev:Changed Test:Asym_SOT    hash now fp1:34265c0d8697c34e
                          changed B-1 reviewed as #3 fp1:0000000000000000
ok            Rev:Fam     Test:Asym_SOT
other version Rev:Future  Test:Asym_SOT    hash now fp1:34265c0d8697c34e
                          other version E-1 reviewed as #4 fp2:00000000000000000000
no MPN        Rev:NoMpn   Test:Mixed_Pads  no Mpn field: reviewed on each board with its instances' MPNs
ok            Rev:Ok      Test:Asym_SOT
ok            Rev:Partial Test:Asym_SOT
ok            Rev:Unc     Test:Asym_SOT
Rev.kicad_sym: 7 symbols: 4 ok, 1 changed, 1 other version, 1 no MPN
```

`--lib` takes a `.kicad_sym` file, a `.kicad_symdir` directory, a folder of them, or a nickname from the `sym-lib-table`, and can be repeated. A library given as a path is named by its file name, so `Lib.kicad_symdir` is `Lib`. Footprints are found through `--footprints` first, then the project's and the global `fp-lib-table`; the project is the directory given, `.` by default.

A derived symbol (`extends`) takes its parent's fields unless it sets its own. A symbol without an MPN is a generic symbol: it is reviewed on each board with the MPNs its instances carry, and does not fail the run.

### Keeping symbols and footprints in allowed libraries

`--allow NICKNAME` lists the library nicknames a symbol and its footprint may come from, for `--lib` and for `berc fp todo`. It takes an exact name or a prefix ending in `*` (`--allow 'VHRD_*'`) and can be repeated. A symbol whose own library, or whose footprint's library, matches none of them is reported. Without `--allow` there is no rule.

## Checking 3D models against the footprint

`berc fp model` reads each footprint's 3D models (STEP files) and measures them against the footprint. It is a third source of truth beside the datasheet drawing and the footprint itself:

```console
$ berc fp model Lib.pretty SOT-23-5
SOT-23-5  Lib.pretty/SOT-23-5.kicad_mod
  model ${MODELS}/SOT-23-5.step
    file      /libraries/3d/SOT-23-5.step  through MODELS
    read      mm, 1 part, 102 faces (102 meshed), 424 triangles
    size      2.800 x 2.900 x 1.550 mm  x -1.400..1.400  y -1.450..1.450  z 0.000..1.550 (y up)
    height    1.550 mm above the board
    centre    0.000, 0.000  the pads' 0.000, 0.000: off by 0.000, 0.000
    courtyard inside
    leads     5 of 5 pads under a lead, 3.273 of 4.899 mm² off the pads  (the bottom 0.20 mm, z 0.000..0.200)
```

The target is a KiCad project, a footprint library (`.pretty`) or one `.kicad_mod` file. Names after it pick references on a board or footprints in a library. For each model the command prints:

- the file and the variables that found it, or why it was not found;
- the file's unit, its parts and faces, and what the reader could not read (`--details` lists every warning);
- the extents in x, y and z, the height above the board and the depth below it (for through-hole leads);
- the middle of the model against the middle of the pads;
- how far the model reaches out of the courtyard;
- whether the leads land on the pads: the model's bottom 0.2 mm seen from below, against each pad's copper (`--details` shows each pad's share).

Model files are found as KiCad finds them: `${VAR}` from the environment, KiCad's `kicad_common.json`, `KIPRJMOD` (the board's directory or the library's; `--project DIR` sets it) and a stock KiCad's `KICADn_3DMODEL_DIR`. A `.wrl` entry tries a `.step` or `.stp` file beside it. The model is placed as KiCad places it: scale, then rotation about x, y and z, then offset.

Coordinates are KiCad's 3D frame of the footprint in millimetres: x right, y up (the footprint editor's y negated), z up from the board surface.

The problems it finds are catalogue checks, each with its page: [LIB-22](checks/lib/lib-22.md) model missing or unreadable, [LIB-23](checks/lib/lib-23.md) out of the courtyard, [LIB-24](checks/lib/lib-24.md) a pad without a lead, [LIB-25](checks/lib/lib-25.md) scaled, [LIB-26](checks/lib/lib-26.md) not in millimetres, [LIB-27](checks/lib/lib-27.md) turned by an angle that is not a multiple of 90°, and [LIB-28](checks/lib/lib-28.md) no model.
