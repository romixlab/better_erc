# `RATE-5` MOSFET power dissipation estimate

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | hard, depends on CFG-2, CFG-5, RPT-4 |

<!-- berc:facts-end -->

**Looks at.** Drain current, Rds(on) at the gate drive and temperature, switching losses, the package's thermal resistance.

**What it catches.** A MOSFET whose estimated dissipation (conduction I²·Rds(on), plus switching losses in a converter) raises its junction above the rated temperature with its package and copper.

**Why it matters.** Rds(on) is quoted at 10 V gate drive and 25 °C; at 3.3 V drive and a hot junction it can be several times higher, and dissipation rises with it. A small SOT-23 FET that switches 2 A "easily" on the datasheet's front page runs at well above 100 °C on a real board. The FET then fails, or its Rds(on) runs away.

**Example.** An SOT-23 load switch with 50 mΩ at 4.5 V gate drive carrying 2 A: 0.2 W, and with Rds(on) rising about 1.5× at a hot junction, 0.3 W; at a junction-to-ambient resistance around 200 °C/W (typical for SOT-23 on modest copper, compare SPRA953) that is 60 °C above ambient.

**How to check.** Needs the path current (project), the gate drive voltage (from the driving net, through `NET-10`), Rds(on) at that drive from the part data, and for switching FETs the frequency and transition times (`RPT-4`). Then P × RθJA against the maximum junction temperature at the board's ambient.

**Fix.** A FET with lower Rds(on) at the actual gate drive, more gate drive, a larger package or more copper.

**References.** SPRA953 §1 (RθJA depends strongly on the PCB); SLVA477 §2 (peak switch current in a buck converter); AoE3 chapter 3 (FET switches) and chapter 9.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
