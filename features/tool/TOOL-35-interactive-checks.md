---
id: TOOL-35
title: Interactive check pages
status: done
summary: "Pages of the website where a changed value, switch or part changes the finding, recorded from the checker ([docs/interactive-checks.md](docs/interactive-checks.md))."
code:
  - erc_site/src/demo.rs
  - erc_site/src/sheet.rs
  - erc_site/src/record.rs
  - website/assets/try.js
  - erc_book/src/page.rs
tests:
  - erc_site/tests/it/main.rs
  - erc_book/src/page.rs
related: [TOOL-33]
---

Nine pages: an I2C pull-up, a feedback divider, an LED resistor, a relay coil, a level mismatch, a regulator's input, a
crystal's load, the USB-C resistors and a rail that is off. The atlas and the check's page in the book link to them.
