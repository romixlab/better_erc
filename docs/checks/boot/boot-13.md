# `BOOT-13` Reset button or watchdog resets only the processor

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-in-progress">◐</span> in progress | mid, depends on `NET-7`, `CFG-5` |

**Missing:** processors and power managers other than the i.MX 93 and the PCA9451A; a power manager that is reset by a reset IC or a load switch.

**Data it needs:** graph, part classes, rails, signal following, part data.

<!-- berc:facts-end -->

**Looks at.** The reset input and the watchdog output of a processor, and the reset inputs of the power manager on the same reset line with which it switches the supplies off and on again, all by the part data (`restart`); the push buttons on these nets.

**What it catches.** A reset button on the processor's reset input and none on the power manager's, and a watchdog output that leads to the reset input of the processor itself, or nowhere.

**Why it matters.** Only the processor starts again. An SD card stays at 1.8 V signalling, the boot flash in its 4-byte mode, and a DRAM or a hung peripheral in whatever state it had, so the ROM does not find what it expects. The button is pressed and the watchdog fires just when something hangs, and then the board stays dead until somebody takes the power away.

**Example.** An i.MX 93 with the button on POR_B. NXP wants the button on PMIC_RST_B of the PCA9451A, and WDOG_ANY wired to the power manager or to a reset IC.

**How to check.** Compare the board with the hardware design guide of the processor. better_erc judges only processors and power managers whose part data names these pins, at present the i.MX 93 with the PCA9451A, and only a pair that shares the reset line. A button on the power manager's input too makes the one on the processor right. A watchdog output that leads to another chip is not judged: it may be a GPIO on this board, or go through a reset IC.

**Fix.** The button on the power manager's reset input. The watchdog output on the power manager's watchdog input, or on a reset IC that acts on it.

**References.** NXP IMX93HDG rev. 1, table 6 items 1 and 3; NXP PCA9451A rev. 2.1, section 7.4 (WDOG_B, PMIC_RST_B, cold reset).

<!-- berc:generated (written by `just book`) -->

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BOOT-13` reports on it.

### `boot-13_processor_only_reset`

```text
  warning    BOOT-13 #rqc   SW1 resets only the processor, at U1.3 (POR_B): no button acts on U2.8 (PMIC_RST_B), which would switch the supplies off and on, so memories, cards and peripherals keep their state, and the board may not start again
                            part SW1, pin U1.3
                            related: pin U2.8
                            U1.3 = IMX93CEC p. 93, no internal pull p. 12; IMX93HDG table 6 p. 7: a reset button belongs to PMIC_RST_B of the PMIC (partdb builtin:nxp/imx93.toml i.MX 93)
                            fix: the button on U2.8 (PMIC_RST_B) in place of the processor's reset input
  warning    BOOT-13 #xe7   U1.4 (WDOG_ANY) leads to the reset input of the processor itself, and nothing takes it to U2.28 (WDOG_B): a reset by the watchdog leaves the supplies on, so memories, cards and peripherals keep their state, and the board may not start again
                            pin U1.4
                            related: pin U2.28
                            U1.4 = IMX93CEC p. 95; IMX93HDG table 6 p. 7: to the PMIC or a reset IC (partdb builtin:nxp/imx93.toml i.MX 93)
                            fix: the watchdog output on U2.28 (WDOG_B)
  warning    BOOT-13 #5n9   U3.4 (WDOG_ANY) is open, and nothing takes it to U4.28 (WDOG_B): a reset by the watchdog leaves the supplies on, so memories, cards and peripherals keep their state, and the board may not start again
                            pin U3.4
                            related: pin U4.28
                            U3.4 = IMX93CEC p. 95; IMX93HDG table 6 p. 7: to the PMIC or a reset IC (partdb builtin:nxp/imx93.toml i.MX 93)
                            fix: the watchdog output on U4.28 (WDOG_B)
```

<!-- berc:generated-end -->
