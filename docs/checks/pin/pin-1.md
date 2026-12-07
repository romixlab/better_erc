# `PIN-1` No reverse polarity protection on a power input

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| warning | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, NET-7 |

<!-- berc:facts-end -->

**Looks at.** Power inputs (connector pins on rails), the parts in series with them.

**What it catches.** A supply that enters the board on a connector a person can wire or plug the wrong way round (terminal block, barrel jack, battery holder, pin header) and reaches the first regulator or load with no series diode, PMOS, ideal-diode controller or eFuse with reverse blocking in between.

**Why it matters.** Reversed, every IC on the rail sees its ground above its supply: the ESD and body diodes of the regulator conduct and the only current limit is the source. Electrolytic and tantalum capacitors on the input are reverse biased and can vent. One swapped field wire destroys the board.

**Example.** A 24 V terminal-block input wired straight to a buck regulator and a 100 µF electrolytic. Swapped on site, the regulator's VIN-to-GND diode carries the supply's full short-circuit current and the capacitor sees −24 V. Our B200A (USB-C only, so no reversal through the receptacle) has "reverse power: add a check and document it" on its rev B change list: the case is common enough to want a rule.

**How to check.** Find the inputs: connector pins on a rail of the power structure (`NET-5`) that are a source, not an output. Walk from the pin to the first powered part; accept a diode with its anode towards the connector, a PMOS with its body diode in the forward direction, an NMOS in the return, or a part the library marks as ideal-diode, eFuse or reverse-blocking (`NET-7`). Keyed connectors that cannot be reversed (USB, a polarised locking header with a matching cable) are exempt by library class or project setting.

**Fix.** A series Schottky for small currents; a PMOS (or a low-side NMOS) for anything over about an ampere (`PIN-13`, `PIN-17`); an ideal-diode controller (LM74700-Q1 class) or an eFuse with reverse protection where the drop or the dissipation matters.

**References.** SLVA139 (Figures 1-3: diode, NMOS, PMOS); SLVAE57 §2 (reverse battery protection), §4 (with MOSFETs); SLVA862A §3.8 (input reverse polarity protection).

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
