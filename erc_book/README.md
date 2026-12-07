# erc_book

Writes the generated parts of the better_erc book's check pages. Each page `docs/checks/<category>/<id>.md` is written by hand; between its `<!-- berc:NAME -->` marker lines erc_book writes the severity, status and data needs from the catalogue and the check's metadata, its settings, and the test schematics named for it with their pictures from `docs/assets/schematics` (`just netlists`) and what better_erc reports there. It also writes each category's list of checks on its `index.md`. It also writes the book's check navigation in `zensical.toml`. In the catalogue, `docs/checks.md`, it marks each check done, in progress or planned, from the registered checks, the test schematics and the partial items of FEATURES.md, and counts the statuses per tier and category.

```sh
cargo run -p erc_book -- docs
```

`just book` runs it; `just docs` and `just docs-build` run `just book` first. The pages are committed; `--check` writes nothing and fails when a page is stale, and `just lint` runs it.
