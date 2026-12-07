# `BAT-3` Charger without power path while the system load sits on the battery

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Charger class (power path or not), what is on the battery net.

**What it catches.** A linear or switching charger without power path whose battery pin also feeds the system load directly, so charge current and load current share the same pin.

**Why it matters.** The charger ends the charge when its current falls below the termination threshold. With the load on the battery it measures charge plus load current, which never falls that low: the cell is held at 4.2 V indefinitely (shorter life), or the charger terminates, the load pulls the cell down, and it starts again in a loop. The safety timer may also expire on a cell that was never full.

**Example.** An MCP73831 with the MCU's LDO on its VBAT pin, the MCU drawing 30 mA while the charger's termination is set at a few tens of milliamperes: the charge never terminates. Microchip's AN1149 recommends a PMOS and diode that move the load to the input while it is present; a BQ24075 with power path does it internally.

**How to check.** A part classed as charger (`NET-7`) without the power-path attribute; the net on its battery pin (`NET-5`) has loads other than the cell, its divider and its gauge.

**Fix.** A charger with power path (BQ2407x class), a load-sharing PMOS and Schottky (AN1149), or a charger without automatic termination for designs that accept the trade-off.

**References.** AN1149 "Connecting the system load to the battery" (the charge may never end); SLUA376 §3 (design considerations of a load on the battery); BQ2407x §9.3.4 (dynamic power path management).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
