# erc_site

Writes the website of better_erc around the book: the front page, the atlas of all checks, and the pages where a changed part changes the finding. The pages, styles and demo sheets are in `website/`. Counts and checks come from `docs/checks.md` and the check pages, and the findings from runs of the checker on every setting of every demo.

```sh
cargo run -p erc_site -- build site                            # after Zensical built the book into site/book/
cargo run -p erc_site -- preview site /tmp/preview             # a copy that opens without a server
cargo run -p erc_site -- sheet led-resistor r=47 v=12 /tmp/led # a setting of a demo, for KiCad or berc check
```

`just docs-build` runs the first and `just site-preview` the second. The build leaves a redirect at each address that the book had in the root of the site, and fails when a page of the book is missing, a demo and the checker disagree or a page quotes a finding that does not exist. [Adding an interactive check](../docs/interactive-checks.md) explains the files of a demo.
