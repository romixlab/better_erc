# What better_erc does

This page lists the tools of better_erc by what you want to do, with the page that explains each. [FEATURES.md](https://github.com/romixlab/better_erc/blob/main/FEATURES.md) tracks every feature with its status, also the planned ones.

## Find mistakes in a design

| You want to | Use | More |
|---|---|---|
| Check a schematic, and a board when there is one | `berc check` | [Your first check](start.md) |
| Know what a check is about | `berc explain`, `berc checks list` | [The check catalogue](checks.md) |
| Look at the findings beside the sheets, parts, and rails | `better_erc`, the desktop app | [The app](app/index.md) |
| Check at every commit, and fail only on new findings | `berc check` with a baseline | [Checks in CI](ci.md) |
| Accept a finding with a reason | `berc waive`, or the app | [Waivers](waivers.md) |
| Check two boards that plug into each other as one design | A link in the project file | [Linked boards](linked-boards.md) |
| Check a product with a board unplugged or a source missing | `berc states`, `berc check --state` | [States of the product](project-file.md#states-of-the-product) |

The checks cover power inputs, rails, decoupling, ratings, interfaces such as I2C, USB, and CAN, connectors, the bill of materials (BOM), symbols and footprints, the layout, and how a sheet is drawn. `berc checks list` prints all of them.

## Understand a design

| You want to | Use | More |
|---|---|---|
| See a whole design as blocks with the connections between them | `berc blocks`, or the app | [Block diagram](blocks.md) |
| See what a net connects, or where the pins of a part go | `berc net`, `berc part` | [Where a net goes](net-lookup.md) |
| Know what a divider, a filter, or a converter does in figures | `berc calc`, or the app | [Calculations](calculations.md) |
| Know where a hand probe reaches each net | `berc probe-access` | [Probe access](probe-access.md) |
| List every part with its order codes and pins | `berc parts list` | [Listing every part](net-lookup.md#listing-every-part) |

## See what changed

| You want to | Use | More |
|---|---|---|
| Know which findings, nets, parts, and BOM lines changed since a revision | `berc diff` | [Compare two revisions](compare-revisions.md) |
| Compare the nets of two designs, whatever their names | `berc diff --nets` | [Compare two revisions](compare-revisions.md) |
| Compare a board with its pick-and-place file | `berc diff --pnp` | [Compare two revisions](compare-revisions.md) |
| Read `git diff` of KiCad files as text | `berc textconv` | [Readable git diffs](git-diffs.md) |

## Keep parts and footprints right

| You want to | Use | More |
|---|---|---|
| Get ratings and lifecycle of the parts you order | `berc parts refresh` | [Part facts](parts.md) |
| Know which footprints nobody has compared with the datasheet | `berc fp check`, `berc fp todo` | [Footprint review](footprint-review.md) |
| Compare a footprint with its datasheet drawing | `berc-footprints` | [Reviewing footprints](footprint-review-app.md) |
| Measure a footprint against its 3D model | `berc fp model` | [Footprint review](footprint-review.md) |

## Draw sheets that are easy to read

| You want to | Use | More |
|---|---|---|
| Learn how to draw a sheet that reads at a glance | The drawing guide | [Drawing guide](drawing-guide.md) |
| Move fields of symbols that overlap something | `berc place-fields` | [Placing fields](place-fields.md) |
| Plan the blocks of a sheet | `berc arrange` | [Arranging a sheet](arrange.md) |

## Which files it reads

- KiCad projects, schematics, boards, and netlists of KiCad 8, 9, and 10. better_erc reads them itself, without KiCad.
- OrCAD Capture netlists, and EDIF netlists with a WireList from Altium
- Altium Smart PDFs: the netlist in their bookmarks, for boards of which there is only a PDF
- Pick-and-place files from KiCad, Altium, and Allegro
- SPICE netlists, for `berc circuit` ([the circuit format](circuit-format.md))

[The importers](importers.md) says what each format holds.

## Use it from Rust code

The crate `better_erc` has all of the above in one dependency. The crate `erc_levels` has the signal levels of logic families, buses, and differential standards, each number with its document and page. [Developing better_erc](development.md) describes the crates.
