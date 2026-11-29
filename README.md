# better_erc

Electrical rule checks for schematics that go further than the ERC built into an EDA tool: checks that know
what an I2C bus, a pull-up, a MOSFET or a power rail is, read from the netlist your EDA tool exports. Plus
`berc textconv`, which makes `git diff` of KiCad files readable.

For hardware engineers who review schematics (their own or someone else's) and want the repetitive part of a
review done by a tool, and for teams that keep KiCad projects in git.

The project is early. The KiCad diff tool is ready for daily use; the checks run from the shell and in CI with
`berc check` and as a Rust library; the desktop app is a first prototype.

## Documentation

- [docs/checks.md](docs/checks.md): the check catalogue, everything better_erc should catch on a schematic or
  netlist, by ID (`PIN-1`, `I2C-3`) and severity.
- [docs/engine.md](docs/engine.md): the check engine: checks and their data needs, findings, the report, the test
  schematics with their expectations, how to add a check.
- [docs/model.md](docs/model.md): the board model, the importers and the crates.
- [docs/project-file.md](docs/project-file.md): the project file `<name>.berc.toml`: net voltages, derating
  factors, check settings and waivers, and `berc waive`.
- [docs/drawing-guide.md](docs/drawing-guide.md): how to draw a sheet that reads at a glance (signal flow, power and
  ground, grid, labels, text, title block, KiCad shortcuts), each rule with its reason and source, and our own sheets
  measured against it; the `DRAW` checks automate part of it.
- [docs/signal-levels.md](docs/signal-levels.md): the signal-level database: its format, where each number comes
  from, what `verified` means, and how to add a family.
- [docs/probe-access.md](docs/probe-access.md): `berc probe-access`, where a probe reaches each net per side, and
  its JSON.
- [docs/review-checklist.md](docs/review-checklist.md): a condensed schematic review checklist that groups those
  IDs for a review pass.
- [FEATURES.md](FEATURES.md): what the code does today and what is planned, item by item.
- [CHANGELOG.md](CHANGELOG.md): what changed in each version.

## Install

You need a Rust toolchain (1.86 or newer, from [rustup](https://rustup.rs)). From a clone of this repository, with
[just](https://github.com/casey/just): `just install` works anywhere and builds both binaries; with our release
tool on PATH it uses that (one copy kept on PATH), otherwise `cargo install`. Or by hand:

```sh
cargo install --locked --path berc             # the berc command line tool
cargo install --locked --path better_erc_app   # the desktop app (binary better_erc)
```

`berc --version` shows the version,
the git commit it was built from and that commit's time.

The mx3 part store as a part source (`berc parts refresh` and `berc fp accept` without `--from`) is the cargo
feature `mx3`, off by default: `cargo install --locked --path berc --features mx3`. It adds an HTTP client (reqwest
with rustls); the default build has no network code.

## Quick start

Readable diffs of a KiCad project in git, once per machine and once per repository:

```sh
git config --global diff.kicad.textconv "berc textconv"
printf '*.kicad_sch diff=kicad\n*.kicad_pcb diff=kicad\n*.kicad_pro diff=kicad\n' >> .gitattributes
git diff   # changed parts, values, nets and settings instead of raw s-expressions
```

Run the checks on a KiCad project (its directory, or the `.kicad_pro` / `.kicad_sch`):

```sh
berc check hw/board                  # findings worst first, the checks that could not run and why
berc explain I2C-3                   # what a check catches, why it matters, how to fix it
berc checks list --project hw/board  # every catalogue check: ran, not run (and why), planned
```

From Rust, the same run is `erc_checks::check_path` (or `erc_checks::Project::open` and `check`), see
[docs/engine.md](docs/engine.md).

Start the app with `just run` (or `better_erc` once installed).

Shell completion for `berc`: add `source <(COMPLETE=bash berc)` to `~/.bashrc`, `source <(COMPLETE=zsh berc)`
to `~/.zshrc`, or `COMPLETE=fish berc | source` to `~/.config/fish/config.fish`.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option.
