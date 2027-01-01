---
id: TOOL-34
title: Atlas of checks
status: done
summary: "Every check of the catalogue on one page of the website, with small circuits, a search and a panel of fixed size ([docs/interactive-checks.md](docs/interactive-checks.md))."
code:
  - erc_site/src/atlas.rs
  - website/pages/atlas.html
  - website/assets/atlas.js
  - website/assets/specimens.js
tests:
  - erc_site/tests/it/main.rs
related: [TOOL-33]
---

The panel shows what a check catches, one of its findings and the whole fix, for the pointer, the keyboard focus and a
tap. `website/specimens.toml` picks the finding that the small circuit of a check shows.
