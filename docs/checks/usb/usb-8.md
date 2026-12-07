# `USB-8` CC resistors against the port role

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| error | <span class="berc-dot berc-planned">○</span> planned | mid, depends on NET-5, CFG-2, IMP-6 |

<!-- berc:facts-end -->

**Looks at.** Port role (sink, source, pass-through), CC terminations.

**What it catches.** Rp on a port that only sinks, Rd on a port that only sources, or, on a pass-through between a receptacle and a plug, the termination on the wrong side.

**Why it matters.** CC termination is how the two ends decide who supplies VBUS and who is host. Rp on a sink port makes it look like a source: facing a real source nothing attaches (two Rp), facing another device both wait for the other to drive VBUS. Rd on a source port means it never sees an attach. On a pass-through each side faces a different partner, so a termination meant for the far device must sit on the side that faces it.

**Example.** B153A's debug-accessory Rp (PA15 `CC_DA_EN` → Q201-Q203 → 36 kΩ from 3.3 V on both CC lines, the default-current Rp) sits on the receptacle CC, which faces the user's computer. It was meant for the device under test, on the plug. Enabled, it presents Rp/Rp to a host that itself presents Rp. The traces were cut on rev A; rev B moves it to the plug.

**How to check.** Infer the role per port from the power structure (VBUS only sunk: sink; VBUS switched from a rail: source) or take it from the project; flag Rp on sink-only ports and Rd on source-only ports. Pass-throughs: compare the terminations on each connector with the role that connector faces.

**Fix.** Rd on sinks, Rp on sources (Table 4-27 values for the pull-up voltage used), a DRP controller where the port must do both; on pass-throughs, terminate on the side of the partner that needs it.

**References.** Type-C §4.5.1.3 (CC functional models: source, sink, DRP), Table 4-9 (port interoperability), Table 4-10 (source perspective, Rd/Rd = Debug Accessory), Table 4-27 (Rp values); Wikipedia, USB-C "Debug Accessory Mode".

<!-- berc:generated (written by `just book`) -->
<!-- berc:generated-end -->
