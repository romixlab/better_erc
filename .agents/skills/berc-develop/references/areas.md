# Working on one area

Read only for the area you touch.

<!-- berc:from section development.md#working-on-one-area -->

### KiCad reader

`erc_kicad` follows the behaviour of KiCad 10. `erc_kicad/tests/differential.rs` compares its connectivity with kicad-cli's netlist, net by net. A known difference of an older release is recorded in the test with the release and its bug. `BERC_DIFF_KICAD=8,9,10` compares with older versions through podman.

The canonical dumps in `erc_kicad/tests/golden` are written again with `BLESS=1`. Two examples help to find a difference:

```sh
cargo run -p erc_kicad --example dump -- board.kicad_sch
cargo run -p erc_kicad --example differential -- board.kicad_sch board.net 10
```

### Importers

Each importer in `erc_import` implements the `Importer` trait of `erc_model` and is a cargo feature. Input it does not know becomes a note, never a panic or a failed file. The tests import every fixture against a committed dump, and feed truncated and garbled copies to every importer. A Smart PDF is untrusted: its walks are bounded and its scripts are read as text, never run.

### Analyses

The analyses in `erc_analysis` have test schematics in `test_schematics/analyses`, with one line per fact in each `.expect.toml`. Every derived fact carries `Provenance::Derived` with its rule, or `Assumed` for a guess.

### Signal levels

The data is `erc_levels/data/signal_levels.toml`. Each number is read from its document, with the PDF page in `loc`. `verified = true` is only for values read there. The [signal levels](https://berc.vhrd.tech/book/signal-levels/) page has the format.

```sh
cargo run -p erc_levels --example validate
```

### Agent skills

The skills in `.agents/skills` teach coding agents to use berc. Each is a few sentences written by hand around blocks that `just skills-text` and `just book` write from the command definitions, the checks, the features and this book:

```markdown
<!-- berc:from section waivers.md#waive-a-finding -->
<!-- berc:from-end -->
```

`erc_book/src/skills.rs` lists the kinds of blocks. To correct the text of a block, change its source and run `just skills-text`. A line `<!-- berc:covers TOOL-4 -->` names a feature that the skill explains without quoting it. `just lint` fails when a block is stale, and when a command or a finished feature of berc is in no skill.

<!-- berc:from-end -->
