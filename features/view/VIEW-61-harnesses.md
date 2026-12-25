---
id: VIEW-61
title: Harnesses between blocks
status: wip
summary: "The nets between two blocks as one line with its name and count: interfaces, buses, supplies, links, other signals."
code:
  - better_erc/src/workspace/query/blocks/harness.rs
  - erc_analysis/src/bundle.rs
  - erc_diagram/src/lib.rs
  - better_erc_app/src/panels/inspector/harness.rs
tests:
  - better_erc/tests/it/blocks.rs
  - better_erc_app/tests/it/blocks.rs
related: [VIEW-9, VIEW-10, NET-29]
---

A harness is an interface that the analyses know (SPI, I2C, UART, USB, CAN, SWD), a bus by its names, the supplies, or
the rest as "N signals". Its direction is given where the pins say it. A net between more than two blocks goes out from
its controller or driver. A connector pair of two linked boards is a harness too.

Supplies are tags on the blocks; a switch in the panel draws them as lines.

A click on a harness selects its nets. The inspector lists them with their pins at both blocks.

Missing:

- the inspector's section for a harness of one net
- the name of a harness on its line, beside its rows at both blocks
