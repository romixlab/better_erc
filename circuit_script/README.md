# circuit_script

The scripts of a part's circuit: what a `scripted` element says of its pins, worked out once as a table when the part
file is read, so that no analysis runs a script.

A script has two functions. `reads()` names the pins that decide, each a `"level"` or a `"supply"`. `rest(pin)` says for
one state of them which pins are joined. It is asked once for every state.

The engine is `sw_script_engine` of Scopewright: Rhai with limits, and no files, network or clock. `Limits` bound the
steps, the states, the pins one answer tells of and the size of the table. A script that reaches one gives an error, and
the reduction names the element as not known.

Only the scripts of part files built into berc run (`Origin::BuiltIn`). The engine does not bound the memory that all
values of a script take together, so a script from a file of a project is refused.
