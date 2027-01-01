---
id: TOOL-33
title: Website beside the book
status: done
summary: "The front page of berc.vhrd.tech, a board with eight mistakes to find, written by `erc_site` beside the book ([docs/interactive-checks.md](docs/interactive-checks.md))."
code:
  - erc_site/src/pages.rs
  - erc_site/src/record.rs
  - website/pages/index.html
tests:
  - erc_site/tests/it/main.rs
related: [TOOL-34, TOOL-35]
---

`just docs-build` runs it after Zensical. Counts, severities and findings come from the catalogue and from runs of the
checker. The build refuses to write over a page of the book, and checks that every page of the book is there.
The book has the header, the colours and the fonts of the website; a test compares the links of the two headers.
`just site-preview OUT` makes a copy that opens without a server.
