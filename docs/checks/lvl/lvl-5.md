# `LVL-5` Bidirectional level shifter used for unidirectional signals

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, NET-12 |

<!-- berc:facts-end -->

**Looks at.** Translator class, signal direction per pin.

**What it catches.** An auto-direction translator (TXS, TXB, BSS138 pair) carrying signals that only ever go one way: UART TX/RX, SPI, an enable, a boot-mode strap.

**Why it matters.** Auto-direction parts guess the direction from which side moves first. They need strong push-pull drivers and hold a static level only weakly: a TXB through a 4 kΩ output buffer, so any pull-up or pull-down well below 50 kΩ forms a divider with it (SCEA043 §3); a TXS only through its 10 kΩ pull-up after the one-shot (SCEA044 §4). A strap pin behind one is not at a defined level until both rails and OE are up. A fixed-direction translator has none of these problems.

**Example.** A USART plus a BOOT0 strap to a target processor through one TXB0104: the 10 kΩ BOOT0 pull-down on the target holds the TXB's B side, the output never quite reaches the high level, and the boot mode is random.

**How to check.** For each auto-direction translator, look up what drives each channel on both sides (`NET-7`, pin functions from `NET-12`); a channel whose two ends are an output and an input, or that carries a strap or has a resistor to a rail, is unidirectional.

**Fix.** A fixed-direction translator (TXU0204 class with per-channel directions, or 2T45/1T45 with DIR tied), keeping the auto-direction part only for true bidirectional lines (I2C, 1-Wire, SDIO data).

**References.** SCEA043 §2-3; SCEA044 §3-4; SCEA035A §2.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
