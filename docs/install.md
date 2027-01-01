# Installation

better_erc consists of three programs. `berc` is the command line tool, `better_erc` is the [desktop app](app/index.md), and `berc-footprints` is the [footprint review](footprint-review-app.md). You need a Rust toolchain, 1.99 or newer, from [rustup](https://rustup.rs). None of them needs KiCad.

## Install from the repository

Each of these commands builds and installs one program:

```sh
cargo install --locked --git https://github.com/romixlab/better_erc berc
cargo install --locked --git https://github.com/romixlab/better_erc better_erc_app
cargo install --locked --git https://github.com/romixlab/better_erc better_erc_review
```

The same command installs a newer version later. `berc --version` names the version and the git commit that a program was built from.

## Install from a clone

If you have a clone of the repository and the command runner [just](https://github.com/casey/just), `just install` builds and installs all three. Without `just`, use cargo in the clone:

```sh
cargo install --locked --path berc
cargo install --locked --path better_erc_app
cargo install --locked --path better_erc_review
```

`just run` starts the app from the clone without installing it.

## Complete commands in the shell

Shell completion offers commands, check IDs, categories, and the variants of the design in the current folder. Add one line to the start file of your shell:

- bash, in `~/.bashrc`: `source <(COMPLETE=bash berc)`
- zsh, in `~/.zshrc`: `source <(COMPLETE=zsh berc)`
- fish, in `~/.config/fish/config.fish`: `COMPLETE=fish berc | source`

## Use the mx3 part store

The default build of `berc` has no network code. The cargo feature `mx3` adds the mx3 part store as a source of [part facts](parts.md) for `berc parts refresh` and `berc fp accept`, through an HTTP client:

```sh
cargo install --locked --path berc --features mx3
```

## Check inside KiCad

A fork of KiCad links better_erc into the schematic editor. Its Electrical Rules Checker runs the better_erc checks beside KiCad's own, on the open sheets including unsaved edits, and lists the drawing findings in a group of their own. The fork is the `vhrd/10.0` branch of [romixlab/kicad-source-mirror](https://github.com/romixlab/kicad-source-mirror/tree/vhrd/10.0).
