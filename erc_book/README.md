# erc_book

Writes the check pages of the better_erc book. Each page holds a check's explanation from `docs/checks/<category>.md`, its severity, data needs and settings from the check's metadata, and the test schematics named for it, with their pictures from `docs/assets/schematics` (`just netlists`) and what better_erc reports there. It also writes the book's check navigation in `zensical.toml`.

```sh
cargo run -p erc_book -- docs --only I2C-1,RAIL-5,USB-1
```

`just book` runs it; `just docs` and `just docs-build` run `just book` first. The pages are committed; `--check` writes nothing and fails when a page is stale, and `just lint` runs it.
