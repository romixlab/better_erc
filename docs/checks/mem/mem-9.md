# `MEM-9` DDR VREF not at VDD/2, or VTT termination missing on a fly-by topology

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, RPT-6 |

<!-- berc:facts-end -->

**Looks at.** VREF dividers, DRAMs per address net, terminations.

**What it catches.** A VREFCA or VREFDQ pin whose divider is not VDDQ/2 (unequal resistors, 5 % parts, a divider from the wrong rail), and a fly-by address/command bus with several DRAMs but no termination resistors to VTT at the far end, or VTT without its supply.

**Why it matters.** DDR inputs are compared against VREF: every millivolt off-centre eats into the eye on one side. The VREF tolerance is about ±1 % of VDD/2, which a divider of 5 % resistors cannot meet, and a divider from another rail does not track VDDQ. On a fly-by bus the address and command lines run past every DRAM to the last one; left unterminated, the stub end reflects and corrupts commands. Point-to-point with a single DRAM can go without VTT, but two or more chips on the same address lines cannot. DDR4 differs: VREFDQ is generated inside the DRAM and only VREFCA is a board pin.

**Example.** Two DDR3L chips in fly-by on an STM32MP135 with the address lines going from the MP13 to the first and second chip and stopping there: AN5692 §4.3 asks for 56 Ω to VTT (= VDD_DDR / 2) on every A/C line. Or a VREF made of 1 kΩ / 1.2 kΩ "because that was in the BOM": 0.61 V instead of 0.675 V at VDD_DDR = 1.35 V.

**How to check.** VREF pins: find the divider (`RPT-6`), compute its ratio and source rail (`NET-5`); expect 0.5 ± 1 % from VDDQ, 1 % resistors, a decoupling cap. Topology: count DRAMs sharing each address net; with more than one, expect a resistor (39-56 Ω) from each A/C line to a VTT rail.

**Fix.** VREF from two equal 1 % resistors from VDDQ with 100 nF at the pin, or from a DDR termination regulator's VREF output; VTT from a sink/source regulator (TPS51200 class or the PMIC), 39-56 Ω at the last DRAM.

**References.** SPRABI1 §4.7.4 (VREF ±1 %), §6.2.1 (39-42 Ω to VTT at the end of the fly-by, VTT tracks VDDQ/2), §3.1.2 (fly-by topology); AN5692 §4.2 (single DRAM point-to-point without VTT), §4.3 (fly-by, 56 Ω to VTT), §4.5 (VREF from two 1 kΩ 1 % with 100 nF); Wikipedia, DDR4 SDRAM (VrefDQ internal, VrefCA external); Bogatin, chapter 8.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
