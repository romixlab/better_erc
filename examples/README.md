# Demo boards

Two small KiCad projects that the [book](https://berc.vhrd.tech/book/) uses from its first page to its last. They are drawings for practice, not boards to build.

- `sensor_node` measures light and is fed over USB-C. It has a step-down converter, an STM32 microcontroller, a light sensor, and a connector for the display board.
- `display_board` plugs into the sensor node. It has a display, a memory, and a monitor of the backlight current.

Both have mistakes in them on purpose, and the book finds and answers them one by one. `Demo.kicad_sym` holds the symbols of both.

```sh
berc check examples/sensor_node
```
