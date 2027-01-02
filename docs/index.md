<div class="berc-hero" markdown>
![better_erc](assets/logo/better_erc-light.svg){ .berc-hero--light } ![better_erc](assets/logo/better_erc-dark.svg){ .berc-hero--dark }
</div>

# The better_erc book { .visually-hidden }

This book explains better_erc, which checks electronics designs for the mistakes a design review catches. It reads a KiCad project, works out what the circuit is, and reports what is wrong with it. You use it through the command line tool `berc` or through the desktop app; both give the same findings.

## Where to begin

**You are new to better_erc.** Read [the first steps](start.md) in order. They take about 20 minutes: you install `berc`, check a demo board, learn to read the report, and answer three findings. Everything else in the book assumes only these three pages.

**You have a report in front of you.** [Read the report](first/report.md) explains each line of it. Every finding also names its check, such as `RAIL-2`, and [the catalogue](checks.md) has a page for each check with what it catches, why it matters, and how to fix it.

**You want to do one certain thing.** [What better_erc does](features.md) lists the tasks, each with the page that explains it.

## What the book holds

| Part | What you find there |
|---|---|
| [First steps](start.md) | From the installation to the first findings answered, on a demo board |
| [The app](app/index.md) | What each page of the desktop app is for, with pictures and a task to try |
| [Guides](describe-board.md) | One task for each page: describe your board, link two boards, waive findings, run in CI, compare revisions, and more |
| [Drawing schematics](drawing-guide.md) | How to draw a sheet that others can read, with the tools that help |
| [Reference](commands.md) | Every command, every key of the project file, the part data, and a [glossary](glossary.md) |
| [Checks](checks.md) | The catalogue, by category |
| [Inside better_erc](development.md) | How it works, for those who change it |

The examples use two small demo boards from the folder `examples` of the repository. They have mistakes in them on purpose. The pictures of the app and the outputs for these boards come from the program itself, so you can repeat those steps and see the same. A few pages use a smaller example of their own.

## How a run works

One picture helps with every page that follows. better_erc reads the sheets, the symbols with their fields, the wires and labels, and the board when there is one. From these it builds one model of the board. It then finds out what the circuit is: which nets are rails and at which voltage, which form a bus, and what kind each part is. Every check runs on that.

```mermaid
flowchart LR
    files["KiCad project<br>or netlist"] --> model["Model of<br>the board"]
    facts["Project file and<br>part data"] --> circuit
    model --> circuit["Rails, buses,<br>kinds of parts"]
    circuit --> checks["Checks"]
    checks --> report["Findings, and<br>what did not run"]
```

A check that needs something the design does not say, such as the current through a net, does not guess. The report lists it as not run, with what would enable it.
