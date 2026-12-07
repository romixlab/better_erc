# `LVL-14` Digital isolator or transceiver channel direction against the signal

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-12 |

<!-- berc:facts-end -->

**Looks at.** Channel directions of the part, signal direction.

**What it catches.** A fixed-direction channel wired backwards: an MCU TX into an isolator's output pin, two outputs facing each other through a transceiver, the wrong variant of a multi-channel isolator.

**Why it matters.** Isolators and fixed-direction translators come in variants that differ only in which channels go which way: the ADuM1200 has both channels side 1 → side 2, the ADuM1201 one each way, on the same footprint (ADuM1201 tables 15 and 16). Swap the variant in the BOM and two outputs drive each other, while the two inputs float.

**Example.** A UART across isolation designed for an ADuM1201 (TX one way, RX back) is built with an ADuM1200 because the BOM line only said "ADuM120x": RX is an output on the MCU side, fighting the MCU's TX.

**How to check.** Per channel, the pin roles of the part (`NET-7`, from the exact MPN) against the functions of the pins on both sides (`NET-12`): every channel input must face a driver and every channel output an input.

**Fix.** The variant with the right channel split, or swap the connections; give the BOM the full MPN.

**References.** ADuM1201 tables 15-16; TXU0304 datasheet (fixed per-channel directions) [ti.com/lit/ds/symlink/txu0304.pdf](https://www.ti.com/lit/ds/symlink/txu0304.pdf).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
