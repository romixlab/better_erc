# The Trace page

The Trace page follows a signal from a net or a pin to where it ends: through resistors, switches, level translators, and connectors, also on linked boards. Ctrl+7 shows the page. Its panel lists every net, by name and group: a click starts the trace there.

![The trace of BL_PWM from the microcontroller over the connector to the transistor on the display board](../assets/app/trace-light.png#only-light)
![The trace of BL_PWM from the microcontroller over the connector to the transistor on the display board](../assets/app/trace-dark.png#only-dark)

In the picture, the signal `BL_PWM` starts at a pin of the microcontroller, crosses the connector to the display board, where the resistor R3 pulls it to ground, and ends at the gate of the transistor that switches the backlight.

## Start a trace

The field "Find a net or a pin" starts a trace. It searches every open design as you type:

- A net by its name, such as `scl`
- A part, such as `U3`, for all its pins
- A pin by its number or its name, such as `U3.14` or `sda`; several words narrow the list, as in `u3 sda`

Grounds and unconnected pins are at the end and cannot be chosen, and their hover text says why. A net or pin that you select on another page starts a trace too.

In the diagram, a click selects a net or a pin, and a double click starts the trace there. "Back" returns to the trace before.

A trace from a supply shows where its power comes from and what it feeds. It goes back through ferrites, fuses, switches, and converters to the connectors and batteries, and forward to the supplies made from it. The loads of each supply are in boxes by kind: ICs, connectors, pull-ups, and others. The capacitors are in one box with their total capacitance. A click on the fold mark of a box lists its parts. The page draws a supply that is off in the state now as the Power page does. To start this trace from the trace of a signal, double-click a line that names the supply.

Where the trace passes through a chip whose circuit is known, the step names the element inside it and its condition, such as `switch, 278 mΩ, closed while VPWR has its supply`. It also says whether the way conducts in the state shown, and which page of the datasheet states it.

## Look inside a chip

The way through a load switch or a level translator depends on what the chip does at that moment. Select a chip, and the "Circuit" section of the inspector shows a picture of its inside. The list "Ways inside" below it has every way between two of its pins. Select a single pin to see only the ways at that pin and at other pins on its net, without the picture.

The picture is laid out for the width of the inspector, so that its text is readable without zooming. "Open large" shows it in a tile of its own, "Chip circuit". The tile follows the state shown and the selected chip. While something without a known circuit is selected, it keeps the last chip.

Drag the picture to move it, and use Ctrl with the wheel, or a pinch, to zoom; in the tile the wheel zooms alone. A double click or "Fit" shows the whole circuit again. Equal channels are drawn once for each state they are in, with how many they are and their pins. Click their header to draw each of them. Hover over an element to see its name and what it does in the state shown. Each element has its own state, so an open way shows which of its contacts is open.

Each way shows its two pins, its elements, and its condition. For a diode, the first pin is the one that the current enters. A badge says what the way does in [the state shown](power-states.md#choose-a-state):

- **conducts**: a current can pass.
- **open**: no current passes. The line below says what keeps the way open, such as `EN is not high`.
- **not known**: the line below names the reason. The way may conduct, so treat it as a possible path.

Each way names the page of the datasheet that states it. If a field of the part names an order code, a click on the page opens the datasheet from the mx3 library, at its first page. Without an order code, the page is plain text. A way that only a block diagram shows is marked as an estimate.

A line that starts with "Not known:" names an element that better_erc cannot follow. Nothing is concluded from it. The last line names the part file that holds the circuit.

If nobody has described the circuit of a chip, the inspector says that the circuit inside is not known. Hover over that line to see which file would hold it. [The inside of a chip](../part-circuits.md) explains how to add it.
