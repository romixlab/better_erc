# `CLK-13` Oscillator or clock buffer output-enable / standby pin floating

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-7 |

<!-- berc:facts-end -->

**Looks at.** OE/ST pin roles of oscillators and buffers.

**What it catches.** The OE, ~ST or EN pin of a crystal oscillator or clock buffer left unconnected where the part needs it driven or pulled.

**Why it matters.** Many oscillators share pin 1 between output-enable, standby and no-connect, chosen by the ordering code. The SiT8008 in OE or standby mode asks for a pull-up of 10 kΩ or less if the pin is not driven; only the NC variant may float (SiT8008 Table 2). A floating OE gives a clock that stops at random or never starts.

**Example.** A SiT8008 ordered as the standby variant on a footprint that left pin 1 open (drawn for an NC-pin oscillator): the clock sleeps on some boards.

**How to check.** OE/ST pins of oscillator and buffer parts (`NET-7`) with no driver and no pull; read the variant from the MPN where the pin's mode depends on it.

**Fix.** Tie or pull to the enabling level, or order the NC variant.

**References.** SiT8008 Table 2; Johnson & Graham chapter 12.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
