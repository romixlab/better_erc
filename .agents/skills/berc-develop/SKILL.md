---
name: berc-develop
description: Use when changing better_erc's own code in this repo, above all adding or changing a check (catalogue, page, erc_checks file, test schematic, BLESS, book); also for analyses, the KiCad reader, importers, signal levels and these skills. Not for running berc on a board.
---
# Develop better_erc

<!-- Blocks between `berc:from` lines are written by `just skills-text` from the code and the book; edit their source, not this file. -->

Read `AGENTS.md` first: the rules for `features/`, CHANGELOG.md and versions.

Commits use Conventional Commits with the crate or category as scope and the feature or check ID, such as `feat(usb): flag UCPD dead-battery straps (USB-20)`.

## Build and test

<!-- berc:from section development.md#building-and-testing -->

Every common task is a `just` recipe. A first session in a fresh clone:

```sh
just test       # every test in the workspace
just lint       # clippy with warnings as errors, the format check, the book's check pages up to date
just run        # start the desktop app from this checkout
```

The tests need [cargo-nextest](https://nexte.st) (`cargo install cargo-nextest --locked`). It runs each test in a process of its own: tests of the apps on parallel threads crash the Vulkan loader, so `cargo test` does not replace it for the whole workspace. The Python prototypes in `proto/` are uv projects of their own, tested with `uv run pytest` inside each; `just test` does not run them.

`just jobs=N RECIPE` caps build and test parallelism for that run; without it the tools use every CPU.

The recipes, by what they are for:

| Recipe | What it does |
|---|---|
| `test` | every test, then the crates with the `mx3` part source against a fake mx3 backend; `just test --changed` tests only the crates changed against main and their dependents |
| `test-full` | the same with the full KiCad differential over every hardware board, for CI and before landing |
| `lint` | clippy with `-D warnings`, `cargo fmt --check`, and `erc_book --check` |
| `fmt` | formats all code |
| `run` | starts the app (`better_erc_app`) in release mode |
| `check` | `berc check` on the test schematics against `test_schematics/berc-baseline.json` |
| `check-baseline` | rewrites that baseline after a change in what the checks find |
| `netlists` | exports the test schematics to netlists and to light and dark SVG pictures with kicad-cli, cached by content hash |
| `book` | writes the check pages and the checks' nav of the book from the catalogue and a run of every test schematic |
| `skills-text` | writes the agent skills alone, which takes a second |
| `docs`, `docs-build` | serves the book at `http://localhost:8000`, or builds it strict into `site/book/` with the [website](https://berc.vhrd.tech/book/interactive-checks/) around it in `site/` |
| `site-preview OUT` | copies the built site to a folder, where it opens without a server |
| `kicad-fixtures`, `netlist-fixtures` | exports the KiCad test fixtures again with kicad-cli 8, 9 and 10 from KiCad's container images (podman) |
| `install`, `deploy` | builds and installs `berc` and the two apps on this PC; `deploy` first pulls main |

`just` alone lists every recipe with its description.

<!-- berc:from-end -->

## The crates

<!-- berc:from section development.md#the-crates-of-the-workspace -->

The core is a chain of crates, each building on the one before: the model, the readers, the analyses, the checks. The library `better_erc` re-exports the core in one dependency, and the binaries sit on top of it.

| Crate | What it is |
|---|---|
| `erc_model` | the [board model](https://berc.vhrd.tech/book/model/): parts, pins, nets, sheets, variants and layout, every fact with its source; values; the canonical dump; net and placement comparisons |
| `erc_kicad` | the KiCad 8, 9 and 10 reader: schematics with KiCad's connectivity rules, project file, board, netlist |
| `erc_import` | the [importer registry](https://berc.vhrd.tech/book/importers/) with Altium, OrCAD, pick-and-place and Smart PDF importers |
| `erc_analysis` | analyses over the model: part classes, values, rails and grounds, I2C buses, pin names, pulls |
| `erc_checks` | the [check engine](https://berc.vhrd.tech/book/engine/), one file per check, the embedded catalogue, the reports |
| `erc_calc` | the [calculations](https://berc.vhrd.tech/book/calculations/): one file per calculation, each gives the figures of the circuits it finds |
| `erc_parts` | the [parts snapshot](https://berc.vhrd.tech/book/parts/) the checks read, and the part sources a refresh asks; the [part database](https://berc.vhrd.tech/book/part-database/) |
| `erc_step` | the STEP reader behind the 3D model checks of [footprint review](https://berc.vhrd.tech/book/footprint-review/) |
| `erc_diagram` | the block diagram as a picture, for the Blocks page of the app |
| `erc_levels` | the [signal-level database](https://berc.vhrd.tech/book/signal-levels/) |
| `better_erc` | the library: all of the above, plus diff, footprint review, probe access and field placement |
| `berc` | the command line tool |
| `better_erc_app` | the egui desktop app, binary `better_erc` |
| `better_erc_review` | the footprint review app, binary `berc-footprints`: a footprint drawn over its datasheet, with its 3D model |
| `erc_puck` | the 3D mouse of both apps: spacenavd's client, at rest while the window is not in front |
| `better_erc_cxx` | the C++ bridge that the KiCad fork's schematic editor calls |
| `paint_list` | a drawing as data: shapes, texts and placed fragments, and the index to find them; it knows nothing of electronics |
| `paint_vello` | draws a `paint_list` with Vello, on the GPU or on the CPU |
| `paint_canvas` | the egui widget that shows a `paint_list`, with pan, zoom and fit |
| `erc_book` | writes the book's check pages, and the [agent skills](https://berc.vhrd.tech/book/development/#agent-skills) |
| `erc_site` | writes the website around the book: the front page, the atlas and the [interactive checks](https://berc.vhrd.tech/book/interactive-checks/) |
| `erc_fake_mx3` | a fake mx3 backend for the tests of the mx3 part source |
| `erc_cases`, `generate_netlists` | the test schematics as test cases, and their export (in `test_schematics/`) |

The dependency chain is `erc_model`, then `erc_kicad`, then `erc_import`, `erc_analysis` and `erc_checks`. The importer trait lives in the model, so `erc_kicad` stands alone, and each importer is a cargo feature of `erc_import`.

<!-- berc:from-end -->

## Add a check

<!-- berc:from section development.md#adding-a-check -->

A check is one Rust file with its catalogue entry, its page and its test schematic. The steps:

1. **Catalogue line and page.** Add the check's line to [checks.md](https://berc.vhrd.tech/book/checks/), with the next free number of its category. The title names the fault in at most 60 characters, which a test checks, and is also the heading of the page; everything else goes on the page. Write its page `docs/checks/<category>/<id>.md` by copying a sibling page: keep its `<!-- berc:... -->` marker lines, which `just book` fills, and write the `**Looks at.**` paragraph, which the not-run hint quotes.
2. **The code.** Write `erc_checks/src/<category>/<id>.rs` (`i2c/i2c_10.rs`) and add the module to the category's `mod.rs`. The file holds a `static META: CheckMeta`, an `impl Check` and a registration; see the example below.
3. **Missing analyses.** A missing analysis goes into `erc_analysis` with its test, a lazy accessor on `Ctx` and, when it is new data, a `Need` with its availability. A missing accessor of the model goes into `erc_model` with its test.
4. **Test schematic.** Draw `test_schematics/sources/<id>_<slug>.kicad_sch` with the failing and the correct case. Run the spec test with `BLESS=1` to write its `.expect.toml`, and add a `[[not_run]]` block by hand only where the page says the check must not run without a need.
5. **Other schematics.** A new check usually fires on other test schematics too: review those new findings in the `BLESS=1` diff.
6. **Pictures and page.** Run `just netlists` for the schematic's pictures and `just book` for the page's generated parts.
7. **Records.** Add the check's file to `features/`, run `spl features index`, and add a line to CHANGELOG.md. When the findings on the test schematics changed, run `just check-baseline`.

A complete check, `I2C-10`, which reports SCL and SDA pull-ups of different values:

```rust
//! `I2C-10` SCL and SDA pull-ups of different value

use super::{lines, ohms, shown};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct I2c10;

static META: CheckMeta = CheckMeta {
    id: "I2C-10",
    category: "I2C",
    severity: Severity::Warning,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses, Need::Values],
    overlaps: &[],
    params: &[],
};

impl Check for I2c10 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let b = cx.board();
        let mut out = Vec::new();
        for bus in &cx.i2c().buses {
            let Some(pu) = bus.pull_up else { continue };
            let (scl, sda) = (ohms(cx, pu.scl), ohms(cx, pu.sda));
            let (Some(a), Some(c)) = (scl.value, sda.value) else {
                continue;
            };
            if a == c {
                continue;
            }
            let mut f = cx
                .finding(&META)
                .nets(lines(bus))
                .parts([pu.scl, pu.sda])
                .message(format!(
                    "I2C bus {}: SCL pull-up {} is {}, SDA pull-up {} is {}",
                    bus.name,
                    b.part(pu.scl).designator,
                    shown(&scl),
                    b.part(pu.sda).designator,
                    shown(&sda)
                ));
            for (p, v) in [(pu.scl, &scl), (pu.sda, &sda)] {
                if let Some(src) = &v.source {
                    f = f.fact(&b.part(p).designator, shown(v), src.clone());
                }
            }
            out.push(f.fix("the same value on both lines").build());
        }
        out
    }
}

inventory::submit!(Registered(&I2c10));

#[cfg(test)]
mod tests {
    #[test]
    fn different_values() {
        assert_eq!(
            crate::testing::fingerprints(&super::I2c10, "i2c-10_non_equal_pull_ups"),
            ["I2C-10:net /SCL|net /SDA|part R601|part R602"]
        );
    }
}
```

The `CheckMeta` must match the catalogue line: the catalogue test fails when the id, category, severity or tier differ. `needs` decides when the check runs, and `params` declares its [thresholds](https://berc.vhrd.tech/book/engine/#thresholds-and-settings). The unit test runs the check on its test schematic and compares fingerprints. A check that judges values also names its [inputs](https://berc.vhrd.tech/book/engine/#input-hashes-keeping-waivers-honest).

<!-- berc:from-end -->

## Write a finding

<!-- berc:from section development.md#writing-a-finding -->

A finding is built from its subjects, a message, the facts it rests on and a fix:

```rust
cx.finding(&META)
    .nets(lines(bus))
    .parts([pu.scl, pu.sda])
    .message(format!("I2C bus {}: ...", bus.name))
    .fact("R601", shown(&value), source.clone())
    .input("C4.Vworking", working_voltage)
    .fix("the same value on both lines")
    .build()
```

- **Subjects** form the fingerprint. The message names no net or part that is not a subject or related.
- **Facts** are the values the verdict rests on, each with its source. A fact with `Provenance::Assumed` makes the finding an `estimate`.
- **Inputs** are for checks that judge values: every value the verdict depends on, and no other. One input too many makes waivers go stale for nothing.
- Values come from the model and the analyses (`cx.values()`, `Part::value`), never from a schematic field by its name.
- What is fitted comes from `cx.view()`, so variants and DNP flags apply.

<!-- berc:from-end -->

## Test schematics

<!-- berc:from section development.md#the-test-schematics -->

The test schematics in `test_schematics/sources` are the specification of the checks. Each is a small KiCad sheet named after the check it is for, `<id>_<slug>.kicad_sch` (`i2c-7_segments.kicad_sch`). It holds failing cases next to correct ones that must not fire.

Beside each schematic is a sidecar `<id>_<slug>.expect.toml` with every finding the engine must report on it:

```toml
[[finding]]
check = "BOM-6"
subjects = ["part R3"]
also = ["BOM-5"]          # optional
confidence = "estimate"   # optional, "certain" by default

[[finding]]
check = "SHORT-6"
subjects = ["net +3V3", "pin U1.21"]
cause = "WIRE-5"          # optional, the check whose finding it is folded under

[[not_run]]                # written by hand, only where a check page says so
check = "LAY-1"
need = "layout"
```

A schematic can have other sidecars too: a `.parts.lock.toml` parts snapshot, a `.theme.json` KiCad colour theme, and a `.settings` file of `KEY=VALUE` lines as `--set` takes them. A case that needs a KiCad project of its own lives in a directory `<id>_<slug>/`.

### What the spec test compares

`test_schematics/cases/tests/schematics.rs` imports each schematic, runs every registered check and compares the result with the sidecar:

- The findings must match exactly, in both directions.
- The `[[not_run]]` entries are a subset: each must be reported as not run with its need, while other checks not running is fine. Every check runs on every schematic, so listing them all would make each new check rewrite every sidecar.
- `DRAW` findings are compared on the `draw-*` schematics only, since the others were drawn for their circuit, not for style.

The test also fails on a schematic without a sidecar (or the other way round), on a name that does not start with a catalogue id, and on a registered check that no schematic shows firing.

To accept what the engine now finds, run the test with `BLESS=1` and review the diff:

```sh
BLESS=1 cargo test -p erc_cases --test schematics
```

`BLESS=1` rewrites the findings and keeps the `[[not_run]]` blocks as they are; it never adds any.

The analyses have test schematics of their own in `test_schematics/analyses` (`power`, `parts` with a KiCad 10 variant, `drawing` with a sub-sheet), each with an `.expect.toml` of what the analyses find, one line per fact. They are run by `erc_analysis/tests/analyses.rs`, and `BLESS=1` rewrites them too.

`just check` runs `berc check` on all test schematics against the committed baseline, since they have findings on purpose. `just netlists` exports the pictures that the check pages show.

<!-- berc:from-end -->

## Compare with an older berc

Do this after every change of a check or an analysis: the tests do not show side effects on real designs.

<!-- berc:from command checks compare -->

Compare the findings of another berc version with this one's, over one or more designs.

Runs `check` of the berc that --against names and this berc's own checks on each design, with the design's project file, and lists the findings gone and added per design, then their counts per check. Findings match by board and fingerprint, as with `berc check --baseline`: a new message or severity alone is no difference. For what a change to the checks does on real designs.

```sh
berc checks compare [OPTIONS] --against <BERC> [PROJECTS]...
```

- `[PROJECTS]...`: The designs: each a directory with one design in it, or a design file; default `.`
- `--against <BERC>`: The berc binary to compare with, usually an older version: a path, or a name on PATH
- `--variant <V>`: Check this variant instead of the base design
- `--only <CAT,ID>`: Compare only the findings of these check ids and categories, comma-separated (`I2C,BOM-5`); every check still runs
- `--jobs <N>`: How many designs to work on at a time; default `4`
- `--format <FORMAT>` (`text`, `json`); default `text`

Exit codes: 0 the same findings on every design, 1 findings gone or added, 2 usage error, or a design that one of the versions could not check (the others are still compared).

```sh
berc checks compare --against ~/old/berc hw/board
berc checks compare --against ~/old/berc hw/*/*.kicad_pro --format json
berc checks compare --against ~/old/berc hw/a hw/b --only I2C,BOM-5
```

<!-- berc:from-end -->

## More

- [references/areas.md](references/areas.md): the KiCad reader, importers, analyses, signal levels, and the agent skills
- [references/engine.md](references/engine.md): needs, settings, values, input hashes, reports

<!-- berc:covers TOOL-28 TOOL-30 -->
