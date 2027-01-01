# `BAT-8` No way to restart a device with a fixed battery

<!-- berc:facts (written by `just book`) -->

<!-- berc:facts-end -->

**Looks at.** Batteries that stay in the device, the controllers they supply, and everything on the way that could take the supply away or reset the controller. The setting `battery` says whether the battery can be taken out.

**What it catches.** A controller that a fixed battery supplies, with no button, switch or other part that restarts it. These count as a way to restart: a switch in the supply, a button at the reset, at the enable or at any other pin of a converter, charger or load switch on the way, a button at the manual reset of a supervisor, a watchdog IC that the board kicks, and any other part that drives the reset or an enable.

**What it leaves out.** A battery in a holder or on a connector, unless the project sets `battery = "fixed"`. Whether a button is reached from outside the case, and whether a button that only wakes the device can also turn it off. A connector at the reset is no way to restart, because a debug connector is inside the case. The watchdog inside the controller is not seen: it covers the faults that the firmware was written for.

**Why it matters.** Any other device is restarted by pulling its plug. One with a battery inside that locks up stays so until the battery is empty, which takes days at a low current. Its user sends it back.

**Example.** A module for a bicycle locked up in the field. It had no button and its battery could not be removed, so its users waited four days until it was empty.

**How to check.** Take the firmware as stuck with every pin at the worst level. Name the action of the user that brings the device back.

**Fix.** A button that resets the controller when held for some seconds, by a reset IC with a long delay. A charger or load switch with such a function at its button pin. A magnet switch where the case has no opening.

**References.** Memfault Interrupt, Schematic review checklist for firmware engineers (https://interrupt.memfault.com/blog/schematic-review-checklist).

<!-- berc:generated (written by `just book`) -->

<!-- berc:generated-end -->
