# The Parts and Nets pages

These two pages are the lists of the design. Use them to find a part or a net, and to look at one kind of thing all at once: every capacitor, every part without an order code, every net with a single pin.

## The Parts page

Each line is a part with its findings, value, order code, footprint, sheet, and supply. Ctrl+2 shows the page.

![The Parts page with the converter U2 selected](../assets/app/parts-light.png#only-light)
![The Parts page with the converter U2 selected](../assets/app/parts-dark.png#only-dark)

To see what the demo board has for connectors, click "Connectors" in the panel. A click on the head of a column orders the list by it, and the field above the list filters by any text of a part, such as a value or a piece of an order code.

The column of the supply follows [the state](power-states.md#choose-a-state): a part whose rail is off in the state shown says so, with the reason in its hover text. "The rail is not known" is a different answer from "off".

## The Nets page

Each line is a net with its voltage, its supply, its class, and the number of its pins. Ctrl+3 shows the page.

![The Nets page with the net +3V3 selected, and its voltage in the inspector](../assets/app/nets-light.png#only-light)
![The Nets page with the net +3V3 selected, and its voltage in the inspector](../assets/app/nets-dark.png#only-dark)

Select `+3V3` to see in the inspector where its voltage comes from, here from the divider of the converter. If the app does not know the voltage of a net, or takes a wrong one, type the right one in the inspector. The app writes it to the [project file](../project-file.md), and every check uses it from then on.

Two groups in the panel are worth a look on every new design:

- **One pin** has the pins that are left open and the nets that go nowhere, over all linked boards. A misspelled label makes such a net.
- **Unnamed** has the nets that no label and no power symbol names.
