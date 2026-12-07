# `RF-1` RF port without tuning network

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** RF pin roles of the radio (library), parts on the RF net.

**What it catches.** The RF pin of a radio chip (ANT, RF_P/RF_N, LNA_IN, RFIO) wired straight to a trace, an antenna or a connector with no matching network next to the pin: no series inductor or capacitor and no shunt footprints between the pin and the rest of the RF path.

**Why it matters.** A radio's RF port is rarely 50 Ω. Its optimum load is a complex impedance set by the PA and LNA and the package, and the vendor's reference design gets there with a small LC network that also filters the harmonics. Without it the transmitter sees a mismatch: less output power, more harmonics (a failed emissions test), worse sensitivity. The values depend on the board, so even a correct network needs footprints to tune. Modules have the network inside; chip-down designs copied from a module's pinout lose it.

**Example.** An ESP32-C3 chip-down design routes LNA_IN over a 50 Ω trace straight to a 2450AT18A100 chip antenna. Espressif asks for a CLC network close to the chip (C11 1.2-1.8 pF, L2 2.0-3.0 nH, C12 in 0201) tuned until S11 sits near the chip's conjugate point 35+j0 and S21 is below −35 dB at the second and third harmonics (4.8 and 7.2 GHz). Without it there is nothing to tune and nothing that suppresses the harmonics.

**How to check.** Find the pins with an RF role (`NET-7`); on each RF net, the first parts from the pin must be series and shunt L/C (or 0 Ω and DNP footprints for them) before any connector, antenna or other RF part. A balun or integrated passive device listed as the radio's matching part counts.

**Fix.** Copy the vendor's matching topology with its footprints next to the pin, even if some start as 0 Ω or DNP, and tune it on the real board with a network analyser.

**References.** ESP32-C3 HDG §1.3.6 "RF Circuit" and "RF Tuning", Table 2, §1.4.4; Wikipedia, Impedance matching.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
