# Your first check

better_erc reads a KiCad project and reports mistakes in its circuit. In this part of the book you install it, check a small demo board, understand what the report says, and answer three findings: one by a correction, one by a fact that the schematic lacks, and one by a waiver. After that you do the same with a board of your own.

There are two ways to work with better_erc, and both give the same findings. The command line tool `berc` prints a report, and fits scripts and continuous integration (CI). The [desktop app](app/index.md) shows the findings beside the sheets, the parts, and the rails. This part uses `berc`.

## Install berc

You need a Rust toolchain, 1.99 or newer, from [rustup](https://rustup.rs). KiCad does not need to be installed. This command builds `berc` from the repository, which takes some minutes:

```sh
cargo install --locked --git https://github.com/romixlab/better_erc berc
```

Check that the shell finds it:

```sh
berc --version
```

The answer names the version, the git commit that the program was built from, and the time of that commit. If the shell does not find `berc`, add `~/.cargo/bin` to your `PATH`. [Installation](install.md) covers the app, the other tools, and shell completion.

## Get the demo boards

The demo boards are two KiCad projects in the folder `examples` of the repository. Clone it and go to that folder:

```sh
git clone https://github.com/romixlab/better_erc
cd better_erc/examples
```

The first one, `sensor_node`, measures light. A USB-C connector feeds it with 5 V, a step-down converter makes 3.3 V from that, and an STM32 microcontroller reads a light sensor. A second connector leads to a display board, which comes later in the book. The drawing has some mistakes in it on purpose.

## Check a design

Give `berc check` the folder of a project, its `.kicad_pro` file, or its root `.kicad_sch` file. Without a path, it checks the design in the current folder. Here is the start of what it says about the demo board:

<!-- berc:run drawn | berc check sensor_node | to PIN - -->

```console
$ berc check sensor_node
sensor_node (kicad: 4 sheets, 29 parts, 45 nets)

RAIL - Rails and regulators
  error      RAIL-2 #3y9    +3V3 is named for 3.3 V but the divider R3 and R4 sets U2 to 3.933 V
                            net +3V3, part R3, part R4, part U2
                            U2 feedback reference = 800 mV (datasheet SLVSAG7F table 7.5 p. 5, PWM mode)
                            R3 = 470 kΩ (sch power.kicad_sch)
                            R4 = 120 kΩ (sch power.kicad_sch)
                            U2 output = 3.933 V (derived the reference of U2 (partdb builtin:ti/tps62130.toml TPS6213x) through its divider R3, R4)
                            +3V3 voltage by name = 3.3 V (derived voltage from the net name)
                            fix: resistors for the voltage the rail is meant to have, or a net name with the voltage they set
                            input in1:08019a4e3ef1a280
                            leads to error RATE-11 #89a: U3 (STM32G0B1KBT6) VDD/VDDA gets up to 4.069 V from +3V3, above its absolute maximum of 4 V
                            leads to warning RATE-11 #4x6: U4 (OPT4060DTSR) VDD gets up to 4.069 V from +3V3, above its operating maximum of 3.6 V
...
```

<!-- berc:run-end -->

The first line says what was read: 4 sheets with 29 parts and 45 nets. Then come the findings, the worst first. A *finding* is one thing that a check has to say about your design.

This one is a real mistake, and KiCad's own electrical rules check does not see it, because every pin is connected to something allowed. Two resistors tell the converter U2 which voltage to make. With the values in the schematic it makes 3.9 V on a net that is called `+3V3`, and the board would damage its microcontroller at the first power-up.

Go on with [the report](first/report.md), which explains what each line of a finding means, or go straight to [the answers](first/answer.md) and correct it.
