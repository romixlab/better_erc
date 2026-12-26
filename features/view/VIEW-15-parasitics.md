---
id: VIEW-15
title: The inside of a chip
status: wip
summary: "A part file holds the circuit inside a chip, and the checks, the trace and the inspector use it."
code:
  - erc_model/src/part_circuit.rs
  - erc_parts/src/db/circuit
related:
  - NET-15
  - NET-32
  - NET-33
  - NET-34
  - NET-35
  - NET-36
  - VIEW-63
  - VIEW-64
  - VIEW-65
  - TOOL-32
---

`[part.circuit]` of a part file holds the switches, resistors, diodes and clamps between the pins, each with its condition and the page that states it. A project's `parts/` folder may hold a `.circuit` file. The loader refuses a pin that the entry does not have, a value without its page, and a fact that a key of the entry states too. Format: [docs/part-circuits.md](../../docs/part-circuits.md).

Power and signal switches with a circuit: AOZ1375DI, RT5760, AOZ1376DI, TLV702, TLV702P, AP22652, AP22653, TS3USB221A, TS3A5223, TS5A3160, TS5A3359, CD74HC4067, CD74HCT4067, TMUX1108. A converter or regulator is a box between its pins, because it is no contact. TS3A5223, CD74HC4067, CD74HCT4067 and TMUX1108 state nothing about their switches without a supply, so what passes then is not known.

Level translators with a circuit: LSF0102, SN74LVC1T45, SN74LXC1T45, SN74LXC2T45, SN74LXC8T245, TXS0102, TXU0101, TXU0104, TXU0204, TXU0304, TXUN0104. Analog and interface chips: DPO2036, INA181, LM358, LMV3xxA, TCAN1044V, TLV900x, TLV906x, TPD12S016, TPD6S300A, ULN2002A, ULN2003A, USB3315. What an amplifier drives at its output is not in its circuit.

The circuit of a built-in part is read when a part of the design first matches it, so that a design without such parts pays nothing.

Missing: a switch that opens by itself on reverse current (AOZ1376DI, AP22652A, AP22653A) or limits it (AP22652, AP22653) counts as closed both ways while it is on. The discharge of AP22652 and AP22653 while the input is too low is not in their circuits, nor is that of RT5760 while its input is too low or it is too hot. The control levels of TS5A3160 and TS5A3359 follow the supply in steps, which no key of a pin can say. Diodes to ground are left out of the switches.
