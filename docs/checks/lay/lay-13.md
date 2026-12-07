# `LAY-13` Track barely touching a via or pad

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | hard, depends on TOOL-3 |

<!-- berc:facts-end -->

**Looks at.** Track, via and pad geometry.

**What it catches.** A track that connects to a via or pad only by a sliver: its end overlaps the copper by a small fraction of its width, so the connectivity check passes but the real connection is thin.

**Why it matters.** DRC asks only whether two copper items touch. A track end that clips the edge of a via ring by 0.02 mm passes, and after etch tolerance and drill wander the connection may be broken or a hairline that opens under current or thermal cycling. It happens when a track is dragged and snaps to the wrong point, or when a via is moved after routing.

**Example.** A 0.2 mm track ending at the edge of a via's 0.6 mm annular ring, overlapping it by 0.03 mm after the via was nudged to make room: DRC clean, the board works on some units and not on others.

**How to check.** For each track end on a via or pad, compute the overlap of the track's end cap with the copper; report overlaps below a fraction of the track width (for example under half), and track ends that touch without reaching the pad or via centre region.

**Fix.** Re-route the track to the centre of the via or pad; teardrops add margin at the junction.

**References.** KiCad PCB "Teardrops" ([docs.kicad.org/9.0/en/pcbnew](https://docs.kicad.org/9.0/en/pcbnew/pcbnew.html#editing-teardrops)); IPC-2221B (annular ring and conductor geometry), by title.

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
