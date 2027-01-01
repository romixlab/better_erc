# The app

`better_erc` is the desktop app. It shows what a design is made of and what the checks say about it: the findings, the parts, the nets, the rails, the buses, and the sheets. It reads the same files as `berc` and gives the same findings. When you save a file in KiCad, the app reads it again.

![The app with the findings of the demo board: the pages at the left, the list in the middle, the inspector at the right](../assets/app/findings-light.png#only-light)
![The app with the findings of the demo board: the pages at the left, the list in the middle, the inspector at the right](../assets/app/findings-dark.png#only-dark)

The pictures in this part show the two [demo boards](../start.md#get-the-demo-boards), so you can follow each page on your own screen.

## Start the app

[Installation](../install.md) says how to install it. Then start it with a design, such as the demo board:

```sh
better_erc examples/sensor_node
```

Without a design, choose *File → Open…*. A `berc.toml` opens the design that it belongs to. The app also reads [netlists of Altium and OrCAD](../importers.md).

Each open design is a *project* with a tab at the top of the window. A click on a tab brings its project to the front. The app opens the same projects again at the next start.

## Find your way around the window

The window has three parts:

- **The pages.** A *page* shows one side of the design. The icons at the left edge choose the page, and the button under them shows their names.
- **The panel of the page.** Many pages have a *panel* beside the icons. It lists the groups of the page with their counts, such as the findings of each check. A click on a group filters the page, and a second click shows everything again. Ctrl+B hides the panel.
- **The inspector.** The panel at the right shows the details of what you select, and where each value comes from.

A part or net that you select on one page is selected on all of them. So you can select a part in a finding, and then look at it on its sheet, or follow its supply on the Power page. Alt+Left goes back to the page and the selection before.

A dash in place of a count means that the count is not known. The hover text gives the reason. The app never shows an unknown value as zero.

## Which page answers which question

| Question | Page | Groups in its panel |
|---|---|---|
| What is wrong, and how do I fix it? | [Findings](findings.md) | Severity, check, and sheet |
| What is on this board, and what talks to what? | [Blocks](../blocks.md) | The level, the kinds of harness, and the blocks by kind |
| Which parts are on it, and with which order code? | [Parts](parts-nets.md) | Kinds of parts, and the parts that are not fitted |
| Which nets are there, and at which voltage? | [Nets](parts-nets.md#the-nets-page) | Rails and grounds, nets with one pin, unnamed nets, and net classes |
| Where does the power come from, and where does it go? | [Power](power-states.md) | The rails with their voltage and state |
| What still works when a source or a board is missing? | [States](power-states.md#choose-a-state) | None |
| Do the connectors of two boards fit? | [Boards](boards.md) | The boards with the number of their links |
| Which device is on which bus, at which address? | [Buses](buses-mcu.md) | The I2C buses by name, the other interfaces by kind |
| How is it drawn? | [Sheets](sheets.md) | The tree of sheets with their page numbers |
| Where does this signal end? | [Trace](trace.md) | Every net, by name and group |
| What does each pin of the controller do? | [MCU pins](buses-mcu.md#the-mcu-pins-page) | The controllers with the number of their conflicts |
| What do the circuits do in figures? | [Calculations](../calculations.md) | None |
| What changed since the last order? | [Compare](compare-review.md) | Nets, parts, and BOM lines |
| Which parts and nets has a person looked at? | [Review](compare-review.md#review-a-design) | The verdicts |
| Can an agent or a script help? | [Agent](agent.md) | None |

[Keys, 3D mouse, and settings](settings.md) lists the shortcuts.

## Colours of the boards

When a design has linked boards, or several projects are open, each board has a colour of its own. A small square of that colour is beside the name of the board on every page, and the tab of a project has it too. A board keeps its colour in every project that links it and when you open it by itself. With more than eight boards the colours repeat, so go by the name.

## Tabs for the linked boards

When you open a design that links other boards, each of these boards opens as a project of its own, behind the design. So you can look at a board with its links, and at the same board alone. A board that is linked through another board gets a tab too.

Each board opens this way once. A tab that you close stays closed, also after a restart. To open the closed ones again, choose "Open linked boards" in the menu of the design's tab, which a right click shows. A board that you link later gets its tab then.

- The hover text of such a tab names the design that opened it.
- Its own links open no further tabs, until you open its file yourself.
- When you close the design, the tabs of its boards stay.

To open no tabs for linked boards, turn off "Open linked boards as projects" on the page "Projects" of the settings.

## What the app writes

The app never changes the schematic. Some of its controls write to the project file, and they keep the comments and the order of that file:

- The inspector sets the voltage of a net.
- The Findings page [waives a finding](../waivers.md#waive-a-finding-in-the-app).
- The States page names a state.
- The panel of the Boards page links a connector to one of another open project.

When the project file changed on the disk in the meantime, the app writes nothing and says so. It then reads the file again.
