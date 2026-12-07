# `LIB-12` Footprint without a courtyard

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-planned">○</span> planned | mid, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Footprint graphics (courtyard layer).

**What it catches.** A footprint with nothing on the courtyard layers (`F.CrtYd`/`B.CrtYd`), or an open outline that does not enclose the part.

**Why it matters.** The courtyard is what keeps parts apart: KiCad's DRC checks overlapping courtyards, and the assembler relies on the spacing for placement nozzles, rework and inspection. A footprint without one never triggers the overlap check, so a part can be placed touching or under its neighbour and nobody notices until assembly. Imported footprints (from vendors' download portals or older libraries) are the usual source.

**Example.** A footprint downloaded for a 5x5 mm inductor has copper and silk but no courtyard; a 0402 capacitor ends up 0.1 mm from the inductor body. DRC is clean, the pick-and-place nozzle hits the inductor.

**How to check.** For each footprint in the board file, look for courtyard graphics and check that they form a closed outline. A presence check, no geometry analysis needed beyond that; `LAY-3` checks the size of the courtyard.

**Fix.** Add a closed courtyard per KLC F5.3: 0.25 mm around body and pads by default, 0.15 mm for parts under 1.5 mm, 0.5 mm for connectors, canned capacitors and crystals, 1.0 mm for BGAs.

**References.** KLC F5.3 (courtyard layer requirements); IPC-7351B (courtyard excess); KiCad PCB "Checking footprints" and "Design rules checking".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
