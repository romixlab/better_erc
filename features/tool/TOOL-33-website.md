---
id: TOOL-33
title: Website beside the book
status: done
summary: "The front page of berc.vhrd.tech, a board with eight mistakes to find, written by `erc_site` around the book ([docs/interactive-checks.md](docs/interactive-checks.md))."
code:
  - erc_site/src/pages.rs
  - erc_site/src/moved.rs
  - erc_site/src/record.rs
  - website/pages/index.html
tests:
  - erc_site/tests/it/main.rs
related: [TOOL-34, TOOL-35]
---

`just docs-build` runs it after Zensical, which builds the book into `site/book/`. Counts, severities and findings come from the catalogue and from runs of the
checker. The book was in the root of the site until 0.39.0, and berc printed links to its pages: each old address has a
page that leads to the new one and keeps the anchor. A test compares them with the addresses of 0.39.0.
The book has the header, the colours and the fonts of the website; a test compares the links of the two headers.
`just site-preview OUT` makes a copy that opens without a server.
