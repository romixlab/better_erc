---
id: I2C-1
title: No pull-ups on an I2C bus
status: done
summary: No pull-ups on a direct bus segment.
code:
  - erc_checks/src/i2c/i2c_1.rs
---

Pull-ups switched line by line from one rail count, and those behind a tie that crosses SCL and SDA.
Quiet on a segment whose lines a translator, buffer or device pulls up inside, by the rule of I2C-18.
