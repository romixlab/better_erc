# The better_erc app

`better_erc` is the desktop app. It shows what a design is made of and what the checks say about it: the parts, the nets, the rails, the buses, and the findings. It reads the same files as `berc`, and it reads them again when you save them in KiCad.

## Open a design

Start the app with a design, such as `better_erc board.kicad_pro`, or choose *File → Open*. A `berc.toml` opens the design that it belongs to. The app also reads netlists of Altium and OrCAD.

Each open design is a **project** with a tab at the top of the window. A click on a tab brings its project to the front. The app opens the same projects again at the next start.

### Tabs for the linked boards

When you open a design that links other boards, each of these boards opens as a project of its own, behind the design. So you can look at a board with its links, and at the same board alone. A board that is linked through another board gets a tab too.

Each board opens this way once. A tab that you close stays closed, also after a restart. To open the closed ones again, choose "Open linked boards" in the menu of the design's tab, which a right click shows. A board that you link later gets its tab then.

- The hover text of such a tab names the design that opened it.
- Its own links open no further tabs, until you open its file yourself.
- When you close the design, the tabs of its boards stay.

To open no tabs for linked boards, turn off "Open linked boards as projects" on the page "Projects" of the settings.

## Pages and their panels

A **page** shows one side of the design. The icons at the left edge of the window choose the page. Many pages have a **panel** beside the icons. It lists the groups of the page with their counts, such as the findings of each check. A click on a group filters the page, and a second click shows everything again.

A dash in place of a count means that the count is not known. The hover text gives the reason. The app never shows an unknown value as zero.

When a design has linked boards, or several projects are open, each board has a colour of its own. A small square of that colour is beside the name of the board on every page, and the tab of a project has it too. A board keeps its colour in every project that links it and when you open it by itself. With more than eight boards the colours repeat, so go by the name.

A part or net that you select on one page is selected on all of them. The inspector at the right shows its details and where each value comes from.

| Page | What it shows | Groups in its panel |
|---|---|---|
| Findings | what the checks report | severity, check, and sheet |
| Parts | every part with its value and order code | kinds of parts, and the parts that are not fitted |
| Nets | every net with its pins and its class | rails and grounds, nets with one pin, unnamed nets, and net classes |
| Blocks | the whole design as blocks with the nets between them | the level, the kinds of harness, and the blocks by kind |
| Power | sources, converters, rails, and loads as a diagram | the rails with their voltage and state |
| Boards | the boards and how their connectors join | the boards with the number of their links |
| Buses | I2C buses and other interfaces | the I2C buses by name, the other interfaces by kind |
| Sheets | each schematic sheet as a drawing | the tree of sheets with their page numbers |
| MCU pins | each pin of a controller with its function and its conflicts | the controllers with the number of their conflicts |
| Calculations | the figures of circuits, as [Calculations](calculations.md) describes them | none |
| Compare | what changed since an older revision | nets, parts, and BOM lines |
| Review | the nets and parts that a person has approved or rejected | the verdicts |
| Agent | a coding agent, a shell, or a command in the folder of the design | none |

A finding about several sheets counts on each of them. The panel does not count waived findings, but a line under the groups says how many there are.

### Findings that belong together

One mistake often causes several findings. The Findings page shows such a consequence under its cause, on a line that starts with "leads to". The cause takes the highest severity among them, and the open finding states its own severity as well. A consequence is not counted a second time. [When one mistake causes several findings](start.md#when-one-mistake-causes-several-findings) explains the rule.

Similar findings are one entry that names every part and net concerned. A click on one of them selects that finding.

### Findings of linked boards

What a linked board has [by itself](part-internals.md#findings-a-linked-board-has-by-itself) is not in the list and not in its counts. When there is any, the toolbar has "Linked boards" with their number, which shows them beside the others. The Findings panel names each board with what it has. The other filters work on them as on any finding.

### Groups of nets and controllers

The group of nets with one pin counts pins over all linked boards. It has the pins that are left open and the nets that go nowhere. The unnamed nets are those that no label and no power symbol names.

In the panel of the MCU pins page, a conflict is a finding about the boot pins or about the function of a pin. A click on a controller shows its pins, also when it has no conflicts. When a reload takes that controller away, the page says so, and "Clear the filter" shows the first controller again.

## Run a coding agent beside the design

The Agent page runs Claude Code, Codex, your shell, or a command that you type. The program runs in a terminal, in the folder of the project in front. The page shows that folder before anything starts.

A program that the app cannot find stays in the list, and the page names the folders searched. After an install, choose "Search again".

While you type in the terminal, the program gets the keys first. To use a shortcut of the app there, add Shift: Ctrl+Shift+K opens the search as Ctrl+K does elsewhere. Ctrl+Shift+O stays "Open folder…", so choose "Open…" in the File menu. On macOS, the shortcuts with Command stay with the app.

The program goes on while you look at another page or project. When you close its project or the app, the app asks first. Then it hangs up, as closing a terminal does, and kills the program after 3 seconds if it still runs.

When a program has ended, its text stays on the page. "Resume" goes on with the agent's last conversation, and "Start again" begins a new one. After a restart of the app, "Resume Claude…" and "Resume Codex…" show the agent's own list of conversations.

The app saves nothing of a program: not its command line, its environment, or its text. It does not change what an agent may do. The agent itself asks for your permission, as it does in any terminal.

### What the agent sees of the open design

Claude Code and Codex can ask the app about the open projects: their findings, parts, nets, power tree, and calculations, and what you have selected. They can also select items, show a page, and set the scope or the state. So you can ask "what is wrong with the net I selected?" or "show me the converter that feeds this part".

The agent cannot change the design, the project file, waivers, or reviews through the app. When it edits the files in the folder, the app reads them again.

Only an agent that the app started gets this access, and only while it runs. A shell or a command that you type gets none. The access is local to your computer, and other users of the computer cannot use it. Programs that the agent starts can use it too.

This access does not work on Windows yet. The agent runs there without it.

## Choose a state

A **state** says which switches of the product are not in their usual position. Every project has two states: "Off", where every source is absent, and "All on", where nothing is changed. There are three kinds of switch:

- A **board** that is linked can be attached or detached.
- A **source**, such as a connector or a battery, can be present or absent.
- A **supply** can be on or off. One switch turns all rails that go together: those that one signal switches, and those that a switched rail feeds through converters without an enable of their own.

You can change any switches together. The bottom bar shows the state of the project, and all pages follow it. Click it to turn a switch, to choose a named state, or to go back to "All on".

The **States** page shows more: what each switch takes down, and every rail with the reason why it is off. Below them, a table compares the rails in "Off", in "All on", and in each named state.

The checks run only in "Off", in "All on", and in the named states. The switches are for looking: a combination comes to the checks when you save it as a state.

To name a state, set the switches, and choose "Save as a state…" on the States page. In the dialog you can also state a rail that firmware switches off, or a voltage that differs, for example in sleep. The app writes the state to the [project file](project-file.md), where you can also edit it. The button "Edit" with the name of a state changes or removes that state. "Off" and "All on" cannot be changed or removed.

A click on a switch in the Power page turns that switch too, and the other switches stay as they are.

## Change the project file from the app

The app never changes the schematic. Some of its controls write to the project file, and they keep the comments and the order of that file:

- The inspector sets the voltage of a net.
- The Findings page [waives a finding](waivers.md#waive-a-finding-in-the-app).
- The States page names a state.
- The panel of the Boards page links a connector to one of another open project.

When the project file changed on the disk in the meantime, the app writes nothing and says so. It then reads the file again.

### Find the links of one board

The Boards page draws every board in scope with its links. Click a board in the panel to bring it out with its links and the boards at their ends. The page dims the others and keeps them in the picture, so a board behind an adapter stays in sight. A click on a dimmed link still shows its pins. Click the board again to dim nothing.

### Link two open projects

A carrier board and the module that plugs into it are often two KiCad projects. Link them to follow a net from one board to the other:

1. Open both projects, and bring the host board to the front. The link goes into its project file.
2. Go to the Boards page. In its panel, choose the other project and one connector of each board.
3. Choose "Link boards". The hover text of the button shows what it writes.

A connector that already has a link is off, and its hover text says why.

## Interfaces on the Buses page

The I2C buses have a view with their addresses, pull-ups, and devices. The other view lists the interfaces of 16 more kinds, among them SPI, UART, CAN, USB, and the debug port.

better_erc recognises an interface by the names of nets and pins, by the kind of its parts, and by what the ports of a controller are after a reset. Each line says which of them it was. A line continues through series resistors, ferrite beads, chokes, fuses, and closed jumpers. It stops at level translators, isolators, buffers, and analog switches.

Signals are named from the side of the controller, so the `TXD` pin of a GPS module is on the line `RX`. The page states the termination of CAN and RS-485 buses. A termination behind a switch, an open jumper, a transistor, or a relay is unknown, and the reason names the parts.

A group of nets with too few lines for an interface, such as a lone reference clock, becomes a note instead.

## Follow a signal

The Signal trace page shows the way of a signal from a net or a pin through resistors, switches, level translators, and connectors to the pins at its ends, also on linked boards. Its panel lists every net, by name and group: a click starts the trace there.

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

Each way shows its two pins, its elements, and its condition. For a diode, the first pin is the one that the current enters. A badge says what the way does in [the state shown](#choose-a-state):

- **conducts**: a current can pass.
- **open**: no current passes. The line below says what keeps the way open, such as `EN is not high`.
- **not known**: the line below names the reason. The way may conduct, so treat it as a possible path.

Each way names the page of the datasheet that states it. If a field of the part names an order code, a click on the page opens the datasheet from the mx3 library, at its first page. Without an order code, the page is plain text. A way that only a block diagram shows is marked as an estimate.

A line that starts with "Not known:" names an element that better_erc cannot follow. Nothing is concluded from it. The last line names the part file that holds the circuit.

If nobody has described the circuit of a chip, the inspector says that the circuit inside is not known. Hover over that line to see which file would hold it. [The inside of a chip](part-circuits.md) explains how to add it.

## Look at a schematic sheet

The Sheets page draws each sheet as it is in the schematic. Its panel lists the sheets as a tree. When the design has several boards, each has a row over its sheets with the name of the board; click it to fold the sheets away. Drag to move the sheet, turn the wheel to zoom at the pointer, and choose "Fit" to see all of it. A double click on a sheet symbol opens that sheet.

A click selects anything drawn: a part, a pin, a net, also a text, a table cell, or a graphic. On a wire or a label it selects the whole net, and the inspector says which segment or label it was. Where several lie on each other, click again to select the next one; the tooltip says which it is. Drag with Shift to select in a frame: to the right it takes what is whole in it, to the left also what it touches. Escape clears the selection. While the inspector is closed, the bottom bar names what is selected, and a click there opens the inspector. A selected net is lit on every sheet, and the tree marks the sheets that show the selection. A part, pin, or net that you select on another page comes into view on its sheet.

- Each finding has a mark at the items it is about. The text shows under the pointer, and a click selects the items.
- A part without power in the state now is grey. A part for which the app cannot tell has a dotted frame. The text under the pointer gives the reason.
- A net that is on in the state now glows. One for which the app cannot tell has a dashed line, and one that is off has nothing.
- Dots move along the wires of a net that is on, from its source to its loads. Their speed says nothing about the current. Where the way is not known, as in a loop or between two sources, the net glows and nothing moves. "Power on the sheets" in the settings turns the glow and the movement off, each on its own.
- A double click on a pin of a linked connector opens the other board with the paired pin selected.

The Move tool moves the fields of a symbol, such as its reference, in the `.kicad_sch` file. It is off until you turn on "Tools that change sheets" in the settings. Each change is written at once, and "Undo" takes it back. The app does not write a sheet while KiCad has it open.

## Move the drawings with a 3D mouse

A 3Dconnexion device moves and zooms the sheets, the circuit of a chip, and the diagrams of the Blocks, Power, Boards, Buses, and Trace pages. On Linux the app reads it through [spacenavd](https://spacenav.sourceforge.net/), the free driver. Install the package of your distribution and enable its service.

The puck moves the drawing under the pointer, or the last one that the pointer was on. It stays with that drawing until you let go. Pull the puck towards you to zoom in at the pointer, and push it away to zoom out. A twist does nothing.

| Button | A tap | Held |
|---|---|---|
| Left | goes back | a pie menu with the most used pages |
| Right | goes forward | a pie menu with "Fit", the tools of the page, and the panels |
| Both | nothing | a pie menu with the other pages |

Move the pointer out across the circle of the menu to do the action there. An action that cannot be used now is muted, and the menu gives the reason.

The page "3D mouse" of the settings says whether the device is there, or why not. "Calibrate…" on that page finds which way the puck reads and which button is which. The file `spacemouse.toml` holds the mapping, and every app that reads the device through the same library uses it.

## Compare with an older revision

The Compare page shows what changed in the design since another revision: the nets, the parts, and the lines of the bill of materials (BOM). Use it before you order boards again, to see that only the intended changes are in.

Type a commit, a branch, or a tag of the design's git repository, and press Enter. The "Last commit" button compares your files with the last commit. "File…" and "Folder…" compare with another design. The app reads a git revision from the repository and does not touch your files.

| Change | What it means |
|---|---|
| Added, removed | Only one of the revisions has it. |
| Renamed | The net has the same pins under another name. |
| Changed | The name is the same, but the pins or fields differ. |

A BOM line shows only when the number of its parts changed. A part whose designator changed shows as one part removed and one added. "Read again" reads both revisions again, for example after a branch has moved.

The page compares the project's own board, not the boards linked to it.

## Review a design

The Review page takes you through a design net by net or part by part. Open an item to see its interfaces, its findings, and its pins. Then approve it, reject it, or leave a comment for a colleague. The page then opens the next item.

A verdict holds only for what you looked at. When the pins of a net change, the net loses its verdict and moves to the group "Changed since". The same happens to a part when its value or the net of one of its pins changes. The page still shows the old verdict with its day.

The verdicts are in the file `NAME.review.toml` beside the project file. Commit it with the design, so that everyone sees the state of the review.
