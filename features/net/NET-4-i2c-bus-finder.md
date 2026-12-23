---
id: NET-4
title: I2C bus finder
status: done
summary: "I2C bus finder: segments, translators, isolators, pull-ups per segment, buses over a link between boards."
code:
  - erc_analysis/src/i2c.rs
  - erc_analysis/src/i2c/by_name.rs
  - erc_analysis/src/i2c/by_pins.rs
---

Buses are found by net names in any case and by the pins on the nets. A pair that is not sure is a note (DIAG-1).
