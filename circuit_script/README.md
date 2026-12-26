# circuit_script

The scripts of a part's circuit: what a `scripted` element says of its pins, worked out once as a table when the part
file is read, so that no analysis runs a script. `Limits` bound the steps, the memory and the number of pins. This build
has no engine: a script gives an error, and the reduction names the element as not known.
