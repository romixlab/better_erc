# `LIB-10` Exposed pad connected wrongly

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7, CFG-5 |

<!-- berc:facts-end -->

**Looks at.** The exposed pad pin, its required connection from part data.

**What it catches.** An exposed pad (`EP`, `PAD`, the pin numbered one above the package's count) left unconnected although the part needs it on ground or another net, or connected to ground although the datasheet asks to leave it floating or tie it to another supply.

**Why it matters.** On many QFN and PowerPAD parts the exposed pad is a real electrical connection: the only ground, or the power ground, or the substrate. Unconnected, the part does not work or works with ground through its bond wires only, and overheats because the pad is also the thermal path. The opposite fault hurts too: on parts whose pad is the negative supply or a separate substrate, a ground connection shorts that supply.

**Example.** The TPS62130 (3 A buck in a 16-pin VQFN) requires the exposed thermal pad to be connected to AGND, PGND and the ground plane, and to be soldered for heat and mechanical strength. A symbol without pin 17 leaves the pad floating on the board: the converter switches its 3 A with no proper ground return and runs hot. The other way round: the TMP117 precision temperature sensor asks not to solder its thermal pad at all on a rigid board, and if it is soldered, to leave it floating or on ground, never on another net.

**How to check.** From the netlist: pins named like an exposed pad (or numbered above the package count) that are unconnected are candidates (`easy` part). The rest needs part data: the required net of the pad per MPN (ground, a supply, floating) compared with what it is connected to.

**Fix.** Give the symbol a pin for the pad (KLC S3.7 numbers it one above the pin count) and connect it as the datasheet says; add thermal vias where the datasheet asks (KLC F4.4).

**References.** TPS6213x datasheet (SLVSAG7F) §6 "Pin Configuration and Functions" ([ti.com/lit/ds/symlink/tps62130](https://www.ti.com/lit/ds/symlink/tps62130.pdf)); TMP117 datasheet (SNOSD82D) §10.1 "Layout Guidelines" ([ti.com/lit/ds/symlink/tmp117](https://www.ti.com/lit/ds/symlink/tmp117.pdf)); SLUA271 §3.4 (exposed pad PCB design), §4.4 ("the exposed die must be soldered to the PCB"); SLMA002 §2; KLC S3.7, F4.4.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
