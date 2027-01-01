# RATE checks

The `RATE` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **AVX derating** · T. Zedníček, J. Gill (KYOCERA AVX), *Voltage Derating Rules for Solid Tantalum and Niobium Capacitors*, technical paper (hosted on ethertronics.com, an AVX site). [ethertronics.com/.../voltaged.pdf](https://ethertronics.com/docs/techinfo/Tantalum-NiobiumCapacitors/voltaged.pdf)
- **SLVA477** · TI, *Basic Calculation of a Buck Converter's Power Stage*, Rev. C. [ti.com/lit/an/slva477](https://www.ti.com/lit/an/slva477/slva477.pdf)
- **SLVA118** · TI, *Linear Regulator Design Guide for LDOs* (Digital Designer's Guide to Linear Voltage Regulators and Thermal Management), Rev. A (2008). [ti.com/lit/an/slva118](https://www.ti.com/lit/an/slva118/slva118.pdf)
- **SPRA953** · TI, *Semiconductor and IC Package Thermal Metrics*, Rev. D (2024). [ti.com/lit/an/spra953](https://www.ti.com/lit/an/spra953/spra953.pdf)
- **TLV702** · TI, *TLV702 300-mA, Low-IQ, Low-Dropout Regulator*, datasheet SLVSAG6D. [ti.com/lit/ds/symlink/tlv702](https://www.ti.com/lit/ds/symlink/tlv702.pdf)
- **Wikipedia, Ceramic capacitor** · class 2 temperature codes (X7R, X5R, Y5V) and "Voltage dependence of capacitance". [en.wikipedia.org/wiki/Ceramic_capacitor](https://en.wikipedia.org/wiki/Ceramic_capacitor)
- **Wikipedia, Derating** · a short overview. [en.wikipedia.org/wiki/Derating](https://en.wikipedia.org/wiki/Derating)
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 9 (voltage regulation and power conversion).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`RATE-1` Capacitor voltage rating without margin](rate-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-2` Resistor power above its rating](rate-2.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-3` Shunt power above its rating](rate-3.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-4` MOSFET Vds above its rating](rate-4.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-5` MOSFET dissipation too high](rate-5.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-6` Regulator current above its rating](rate-6.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-7` LED too bright](rate-7.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-8` Temperature ranges that do not fit together](rate-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-9` Resistor voltage above its rating](rate-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-10` LED current above its maximum forward current](rate-10.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-11` Supply pin voltage outside the part's range](rate-11.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RATE-12` Regulator input above its maximum Vin](rate-12.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RATE-13` Diode current or reverse voltage above its rating](rate-13.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-14` TVS clamps above the protected pin's maximum](rate-14.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-15` Inductor saturates below the converter's peak current](rate-15.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`RATE-16` Ceramic capacitor DC-bias derating ignored](rate-16.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-17` Electrolytic or tantalum without derating](rate-17.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-18` Relay, solenoid or motor beyond its driver or coil rating](rate-18.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-19` Parts on a PD-capable VBUS rated below 22 V](rate-19.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-20` Bus termination resistors not rated for a bus fault](rate-20.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-21` Linear regulator dissipation too high for its package](rate-21.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-22` Zener power above its rating](rate-22.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-23` Optocoupler LED current too low for its CTR, or too high](rate-23.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-24` LED reverse voltage exceeded](rate-24.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-25` Capacitor ripple current above its rating](rate-25.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-26` Electrolytic capacitor life below the product's life](rate-26.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-27` Resistor pulse energy above its pulse rating](rate-27.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-28` Inductor RMS current above its thermal rating](rate-28.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-29` Zero-ohm jumper above its current rating](rate-29.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-30` Film capacitor dV/dt rating below the circuit's slew](rate-30.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`RATE-31` Capacitors in series without voltage balancing](rate-31.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`RATE-32` Surge stages without an impedance between them](rate-32.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
