---
id: USB-2
title: No overvoltage protection on Type-C CC or SBU
status: done
summary: No overvoltage protection on Type-C CC or SBU.
code:
  - erc_checks/src/usb/usb_2.rs
  - erc_checks/src/conn/circuit_protect.rs
---

A port protector whose circuit is known protects a pin only where it opens below the highest VBUS and has no diode from the port to the pin. Where its circuit does not say, the finding is an estimate.

Missing: a protector without a circuit is taken to protect, whatever its voltage.
