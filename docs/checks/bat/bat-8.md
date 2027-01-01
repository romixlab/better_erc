# `BAT-8` No way to restart a device with a fixed battery

<!-- berc:facts (written by `just book`) -->

| Severity | Status | Implementation |
|---|---|---|
| suggestion | <span class="berc-dot berc-done">●</span> done | judgement, depends on NET-5, NET-7 |

**Data it needs:** graph, part classes, values, rails, pin roles, signal following.

<!-- berc:facts-end -->

**Looks at.** Batteries that stay in the device, the controllers they supply, and everything on the way that could take the supply away or reset the controller. The setting `battery` says whether the battery can be taken out. Without it, only a battery whose texts name a Li-ion, LiPo or LiFePO4 type counts as fixed.

**What it catches.** A controller that a fixed battery supplies, with no button, switch or other part that restarts it. These count as a way to restart: a switch in the supply, a button at the reset, at the enable or at any other pin of a converter, charger or load switch on the way, a button at the manual reset of a supervisor, a watchdog IC that the board kicks, and any other part that drives the reset or an enable.

**What it leaves out.** A battery in a holder or on a connector, a coin cell, a cell of a standard round size such as 18650, and a battery of no stated type, unless the project sets `battery = "fixed"`. A battery at the backup supply alone (`VBAT` beside another supply), because the other supply can be taken away. Whether a button is reached from outside the case, and whether a button that only wakes the device can also turn it off. A connector at the reset is no way to restart, because a debug connector is inside the case. The watchdog inside the controller is not seen: it covers the faults that the firmware was written for.

**Why it matters.** Any other device is restarted by pulling its plug. One with a battery inside that locks up stays so until the battery is empty, which takes days at a low current. Its user sends it back.

**Example.** A module for a bicycle locked up in the field. It had no button and its battery could not be removed, so its users waited four days until it was empty.

**How to check.** Take the firmware as stuck with every pin at the worst level. Name the action of the user that brings the device back.

**Fix.** A button that resets the controller when held for some seconds, by a reset IC with a long delay. A charger or load switch with such a function at its button pin. A magnet switch where the case has no opening.

**References.** Memfault Interrupt, Schematic review checklist for firmware engineers (https://interrupt.memfault.com/blog/schematic-review-checklist).

<!-- berc:generated (written by `just book`) -->

## Settings

Set them in the project file under `[checks."BAT-8"]`, or for one run with `--set BAT-8.NAME=VALUE`.

| Setting | Default | Meaning |
|---|---|---|
| `BAT-8.battery` | `unstated` | removable: the user can take the battery out; fixed: nobody can, also where it plugs in or sits in a holder; unstated: only a lithium pack (Li-ion, LiPo, LiFePO4) on the board counts as fixed, not a holder, a coin cell or a cell of a standard round size |

## Test schematics

Each schematic below is in `test_schematics/sources`. The block under it is what `berc check --only BAT-8` reports on it.

### `bat-8_fixed_battery`

```text
  suggestion BAT-8 #5f5     nothing can restart U1 while BT1 supplies it: no button or other part acts on its reset or on the supply, so a device that hangs stays so until the battery is empty
                            part BT1
                            related: part U1
                            fix: a button held for some seconds that resets the controller or opens the load switch, a charger with such a function, or the setting `battery` where the battery can be taken out
                            input in1:d611edca5fd3e3c9
  suggestion BAT-8 #vgz     nothing can restart U3 while BT2 supplies it: no button or other part acts on its reset or on the supply, so a device that hangs stays so until the battery is empty
                            part BT2
                            related: part U3
                            fix: a button held for some seconds that resets the controller or opens the load switch, a charger with such a function, or the setting `battery` where the battery can be taken out
                            input in1:bd51dd1e58c6f2ea
```

BAT-8 also fires on the test schematics of other checks: `leak-7_battery_dividers`, `seq-10_product_states`.

<!-- berc:generated-end -->
