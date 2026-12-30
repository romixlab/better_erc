---
id: BOOT-10
title: FPGA configuration pin floating or without its pull
status: wip
summary: FPGA configuration pin floating or without its pull.
code:
  - erc_checks/src/boot/boot_10.rs
  - erc_checks/src/boot/boot_10_mode.rs
---

Missing: AMD and Intel FPGAs; the mode of an FPGA without a flash on its configuration port, which a controller or a cable loads.
