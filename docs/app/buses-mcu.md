# The Buses and MCU pins pages

The Buses page shows which devices talk to each other. The MCU pins page shows the same design from the side of its controller, pin by pin.

## The Buses page

The I2C buses have a view with their addresses, pull-ups, and devices. Ctrl+6 shows the page.

![The Buses page with the I2C bus over both demo boards and two devices at the address 0x44](../assets/app/buses-light.png#only-light)
![The Buses page with the I2C bus over both demo boards and two devices at the address 0x44](../assets/app/buses-dark.png#only-dark)

In the demo, the bus starts at the microcontroller, has the light sensor U4, and goes on over the connector to the display board. With both boards linked, two devices answer at the address 0x44: the light sensor and the current monitor on the display board. Neither board alone has this mistake. The address of the current monitor is set by its pins A0 and A1, so connecting A1 to ground instead of 3.3 V corrects it.

## Other interfaces

The other view lists the interfaces of 16 more kinds, among them SPI, UART, CAN, USB, and the debug port. better_erc recognises an interface by the names of nets and pins, by the kind of its parts, and by what the ports of a controller are after a reset. Each line says which of them it was. A line continues through series resistors, ferrite beads, chokes, fuses, and closed jumpers. It stops at level translators, isolators, buffers, and analog switches.

Signals are named from the side of the controller, so the `TXD` pin of a GPS module is on the line `RX`. The page states the termination of CAN and RS-485 buses. A termination behind a switch, an open jumper, a transistor, or a relay is unknown, and the reason names the parts.

A group of nets with too few lines for an interface, such as a lone reference clock, becomes a note instead.

## The MCU pins page

Each line is a pin of a controller with the function the design gives it, its state after a reset, its pulls, its supply, and what is at the other end. Ctrl+8 shows the page.

![The MCU pins page with the pins of the microcontroller](../assets/app/mcu-light.png#only-light)
![The MCU pins page with the pins of the microcontroller](../assets/app/mcu-dark.png#only-dark)

Use it before you write the pin setup of the firmware, and to see which pins have a *conflict*: a finding about the boot pins or about the function of a pin. The state after a reset matters for everything that must be off until the firmware runs, such as the gate of a transistor.

The panel lists the controllers with the number of their conflicts. A click on a controller shows its pins, also when it has no conflicts. When a reload takes that controller away, the page says so, and "Clear the filter" shows the first controller again.
