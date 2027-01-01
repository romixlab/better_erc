# The Power and States pages

The Power page shows where the power of a design comes from and where it goes. The States page switches boards, sources, and supplies, and shows what is left.

## The Power page

The diagram has the sources at the left, then the converters and the rails they make, and the loads at the right. Ctrl+4 shows the page.

![The Power page of the sensor board alone: USB, the fuse, the converter, and the 3.3 V rail with its loads](../assets/app/power-light.png#only-light)
![The Power page of the sensor board alone: USB, the fuse, the converter, and the 3.3 V rail with its loads](../assets/app/power-dark.png#only-dark)

The picture shows the sensor board by itself. Power enters at the USB-C connector J1, goes through the fuse F1, and reaches the converter U2, which makes `+3V3`. Click a rail to see its voltage with the lowest and highest value, and what feeds it. The panel lists the same rails, and a click there brings one into sight.

A click on a switch in the diagram turns it, and the page then shows which rails go off with it. That is the start of a state.

## Choose a state

A **state** says which switches of the product are not in their usual position. Every project has two states: "Off", where every source is absent, and "All on", where nothing is changed. There are three kinds of switch:

- A **board** that is linked can be attached or detached.
- A **source**, such as a connector or a battery, can be present or absent.
- A **supply** can be on or off. One switch turns all rails that go together: those that one signal switches, and those that a switched rail feeds through converters without an enable of their own.

You can change any switches together. The bottom bar shows the state of the project, and all pages follow it. Click it to turn a switch, to choose a named state, or to go back to "All on".

The **States** page shows more: what each switch takes down, and every rail with the reason why it is off. Below them, a table compares the rails in "Off", in "All on", and in each named state.

The checks run only in "Off", in "All on", and in the named states. The switches are for looking: a combination comes to the checks when you save it as a state.

To name a state, set the switches, and choose "Save as a state…" on the States page. In the dialog you can also state a rail that firmware switches off, or a voltage that differs, for example in sleep. The app writes the state to the [project file](../project-file.md), where you can also edit it. The button "Edit" with the name of a state changes or removes that state. "Off" and "All on" cannot be changed or removed.

A click on a switch in the Power page turns that switch too, and the other switches stay as they are.

![The States page with the display board detached, and the table that compares the rails](../assets/app/states-light.png#only-light)
![The States page with the display board detached, and the table that compares the rails](../assets/app/states-dark.png#only-dark)

For the demo board, turn the switch of the display board to "detached". The bottom bar names the state now, the Parts page shows the parts of the display board without a supply, and the sheets draw them in grey.
