---
id: VIEW-61
title: Harnesses between blocks
status: wip
summary: "The nets between two blocks as one line with its name and count: interfaces, buses, supplies, links, other signals."
code:
  - better_erc/src/workspace/query/blocks/harness.rs
  - better_erc/src/workspace/query/blocks/harness/known.rs
  - erc_analysis/src/bundle.rs
  - erc_diagram/src/lib.rs
  - better_erc_app/src/panels/inspector/harness.rs
tests:
  - better_erc/tests/it/blocks.rs
  - better_erc/tests/it/blocks_harness.rs
  - better_erc_app/tests/it/blocks.rs
  - better_erc_app/tests/it/blocks_inspector.rs
  - better_erc_app/tests/it/blocks_page.rs
related: [VIEW-9, VIEW-10, NET-29]
---

A harness is an interface that the analyses know (SPI, I2C, UART, USB, CAN, SWD), a bus by its names, the supplies, or
the rest as "N signals". Its direction is given where the pins say it. A net between more than two blocks goes out from
its controller or driver. A connector pair of two linked boards is a harness too. Links of one contact each, as the
needles of a fixture, are one harness per two blocks, named by what they carry.

Supplies are tags on the blocks; a switch in the panel draws them as lines.

A click on a harness selects its nets. The inspector lists them with their pins at both blocks.

Missing:

- the name of an interface behind a plain logic buffer: the analyses have no channel through one
- one set of signal names for a bus by number on both sides of a translator
- the direction of I2S, DDR and MIPI from the controller
- the name of a harness on its line, beside its rows at both blocks
