# `DEC-14` Capacitor bank whose common node has no ground

<!-- berc:facts (written by `just book`) -->
<!-- berc:facts-end -->

**Looks at.** The nets that carry nothing but capacitors, and the rails on the capacitors' other ends.

**What it catches.** Several capacitors with one end on their supply and the other end on one common net that goes nowhere else: the ground symbol was forgotten.

**Why it matters.** The bank is there on the schematic and on the board, and it does nothing. The chip beside it runs without decoupling, which shows as resets and noise that come and go. Every pin is wired, so an electrical rules check finds no open pin, and in a review the row of capacitors looks complete.

**Example.** C10 to C13 from `+3V3` to one wire below them, and no `GND` symbol on that wire.

**How to check.** Look for nets that are neither a rail nor a ground and have only capacitors (and test points) on them. better_erc reports such a net in two cases:

- two or more capacitors, all from the same rail: both ends of each are joined to the other's, so they can do nothing;
- three or more capacitors from several rails, each of a known positive voltage.

It is quiet where the net can be meant: a string of capacitors in series, which ends on a ground or on a negative rail, and the star of a three-phase filter, whose lines have no known voltage. It is quiet too when any other part is on the net, also an unfitted one: an unfitted link to ground is an option somebody drew on purpose.

**Fix.** Put the missing ground symbol on the common net. `DEC-1` on the same rail goes away with it, and `SHORT-2` on two capacitors of one rail.

**References.** Siemens, *How can I catch schematic errors more easily?* (22 June 2020), third example ([blogs.sw.siemens.com](https://blogs.sw.siemens.com/electronic-systems-design/2020/06/22/how-can-i-catch-schematic-errors-more-easily/)); catalogue `DEC-1` (rail without a capacitor), `WIRE-1` (net with a single pin), `RATE-31` (capacitors in series).

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
