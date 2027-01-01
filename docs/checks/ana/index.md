# ANA checks

The `ANA` checks of the [check catalogue](../../checks.md). Each check has a page of its own: what it catches, why it matters, an example, how better_erc finds it, the usual fix and where to read more, with the test schematics that show it firing.

References used throughout:

- **AN2834** · ST, *How to optimize the ADC accuracy in the STM32 MCUs*, AN2834 Rev 10 (October 2024). Section numbers below refer to it (fetched 22 Oct 2026 through a headless browser, st.com refuses plain HTTP clients). [st.com/resource/en/application_note/an2834](https://www.st.com/resource/en/application_note/an2834-how-to-get-the-best-adc-accuracy-in-stm32-microcontrollers-stmicroelectronics.pdf)
- **DS13560** · ST, *STM32G0B1xB/xC/xE* datasheet, DS13560 Rev 6 (February 2026). [st.com/resource/en/datasheet/stm32g0b1ce.pdf](https://www.st.com/resource/en/datasheet/stm32g0b1ce.pdf)
- **RP2350** · Raspberry Pi, *RP2350 Datasheet*. [datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf](https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf)
- **INA181** · TI, *INAx181 Bidirectional, Low- and High-Side Voltage Output, Current-Sense Amplifiers*, SBOS793H (November 2023). [ti.com/lit/ds/symlink/ina181.pdf](https://www.ti.com/lit/ds/symlink/ina181.pdf)
- **TLV9004** · TI, *TLV900x Low-Power, RRIO, 1-MHz Operational Amplifier*, SBOS833R (November 2021). [ti.com/lit/ds/symlink/tlv9004.pdf](https://www.ti.com/lit/ds/symlink/tlv9004.pdf)
- **LM358** · TI, *LMx58, LM2904x* datasheet, SLOS068AB (October 2024): the classic non-rail-to-rail op-amp. [ti.com/lit/ds/symlink/lm358.pdf](https://www.ti.com/lit/ds/symlink/lm358.pdf)
- **TS3USB221A** · TI, *TS3USB221A ESD Protected, High-Speed USB 2.0 (480Mbps) 1:2 Multiplexer and Demultiplexer Switch*, SCDS277C (October 2024): a USB data switch with 5.5 V tolerant I/O. [ti.com/lit/ds/symlink/ts3usb221a.pdf](https://www.ti.com/lit/ds/symlink/ts3usb221a.pdf)
- **Kitchin** · Charles Kitchin (ADI), *Avoid Common Problems When Designing Amplifier Circuits*, Analog Dialogue 41-08 (August 2007). DC return paths, in-amp and op-amp references, dividers, decoupling of bias points. [analog.com/media/en/analog-dialogue/volume-41/number-3](https://www.analog.com/media/en/analog-dialogue/volume-41/number-3/articles/common-problems-when-designing-amplifier-circuits.pdf)
- **MT-xxx** · Walt Kester (ADI) tutorials, Rev. 0 / Rev. A (October 2008): MT-002 *What the Nyquist Criterion Means to Your Sampled Data System Design*, MT-031 *Grounding Data Converters and Solving the Mystery of "AGND" and "DGND"*, MT-035 *Op Amp Inputs, Outputs, Single-Supply, and Rail-to-Rail Issues*, MT-036 *Op Amp Output Phase-Reversal and Input Over-Voltage Protection*, MT-038 *Op Amp Input Bias Current*, MT-068 *Difference and Current Sense Amplifiers*. URLs follow one pattern, [analog.com/media/en/training-seminars/tutorials/MT-035.pdf](https://www.analog.com/media/en/training-seminars/tutorials/MT-035.pdf) (each fetched through a headless browser): [MT-002](https://www.analog.com/media/en/training-seminars/tutorials/MT-002.pdf), [MT-031](https://www.analog.com/media/en/training-seminars/tutorials/MT-031.pdf), [MT-036](https://www.analog.com/media/en/training-seminars/tutorials/MT-036.pdf), [MT-038](https://www.analog.com/media/en/training-seminars/tutorials/MT-038.pdf), [MT-068](https://www.analog.com/media/en/training-seminars/tutorials/MT-068.pdf).
- **SBOA204** · TI, *How to Properly Configure Unused Operational Amplifiers*, SBOA204A (2018). [ti.com/lit/an/sboa204](https://www.ti.com/lit/an/sboa204/sboa204.pdf)
- **SBOA313** · TI, *Non-Inverting Comparator with Hysteresis Circuit*, SBOA313A (2019). [ti.com/lit/an/sboa313](https://www.ti.com/lit/an/sboa313/sboa313.pdf)
- **SBOA418** · TI, *Determine Optimal Isolation Resistance for Driving Capacitive Load*, SBOA418 (July 2023). [ti.com/lit/an/sboa418](https://www.ti.com/lit/an/sboa418/sboa418.pdf)
- **SLOA020** · TI, *Stability Analysis of Voltage-Feedback Op Amps Including Compensation Techniques*, SLOA020A (March 2001). [ti.com/lit/an/sloa020a](https://www.ti.com/lit/an/sloa020a/sloa020a.pdf)
- **SBAA275** · TI, *A Basic Guide to RTD Measurements*, SBAA275A (2023). [ti.com/lit/an/sbaa275](https://www.ti.com/lit/an/sbaa275/sbaa275.pdf)
- **Wikipedia** · readable overviews: [Operational amplifier](https://en.wikipedia.org/wiki/Operational_amplifier), [Schmitt trigger](https://en.wikipedia.org/wiki/Schmitt_trigger), [Anti-aliasing filter](https://en.wikipedia.org/wiki/Anti-aliasing_filter), [Four-terminal sensing](https://en.wikipedia.org/wiki/Four-terminal_sensing), [Electrical resistivity and conductivity](https://en.wikipedia.org/wiki/Electrical_resistivity_and_conductivity).
- **AoE3** · Horowitz & Hill, *The Art of Electronics*, 3rd ed. (Cambridge, 2015), chapter 4 (operational amplifiers), chapter 5 (precision circuits), chapter 13 (digital meets analog: ADCs and DACs).

## Checks

<!-- berc:checks (written by `just book`) -->

| Check | Severity | Status |
|---|---|---|
| [`ANA-1` ADC input from a high-impedance source without a buffer](ana-1.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ANA-2` Sensitive pin next to a high-speed pin on a part](ana-2.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-3` Shunt lines to the amplifier without a filter](ana-3.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-4` Current sense resistor straight to ground or power](ana-4.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-5` Reference or bias input fed from a divider](ana-5.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ANA-6` Signal outside the op-amp's input common-mode range](ana-6.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-7` Op-amp output swing short of what the next stage needs](ana-7.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-8` Op-amp input beyond its supply without series resistance](ana-8.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-9` Op-amp on a capacitive load without an isolation resistor](ana-9.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ANA-10` Op-amp without feedback, or with positive feedback](ana-10.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ANA-11` Unused op-amp channel left floating](ana-11.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ANA-12` Comparator on a slow or noisy signal without hysteresis](ana-12.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-13` ADC input range exceeded without scaling](ana-13.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ANA-14` Current sense amplifier rated below its bus voltage](ana-14.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ANA-15` Current sense gain saturates or wastes the ADC range](ana-15.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ANA-16` Op-amp gain or filter resistor far out of range](ana-16.md) | warning | <span class="berc-dot berc-done">●</span> done |
| [`ANA-17` Sensor divider and ADC on different references](ana-17.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-18` No anti-aliasing filter before an ADC](ana-18.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-19` DAC output into a load it cannot drive](ana-19.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-20` Analog input above VDDA + 0.3 V](ana-20.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ANA-21` AC-coupled input with no DC return path](ana-21.md) | error | <span class="berc-dot berc-done">●</span> done |
| [`ANA-22` Mid-rail bias divider without a capacitor](ana-22.md) | suggestion | <span class="berc-dot berc-done">●</span> done |
| [`ANA-23` Shunt sensed through copper or not at Kelvin points](ana-23.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-24` Weakest link wastes a precise part of its chain](ana-24.md) | warning | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-25` Over-specified part a chain cannot use](ana-25.md) | suggestion | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-26` Signal beyond the supply of an analog switch or mux](ana-26.md) | error | <span class="berc-dot berc-in-progress">◐</span> in progress |
| [`ANA-27` Two-way current read in one direction only](ana-27.md) | warning | <span class="berc-dot berc-done">●</span> done |

<!-- berc:checks-end -->
