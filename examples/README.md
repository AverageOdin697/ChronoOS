# Guest console examples

Run `scripts/run.ps1` and enter these commands at `chrono>`.

## Counter

```text
load counter
step 7
checkpoint alpha
step 12
state
rewind alpha
replay 12
verify
```

`rewind alpha` restores tick 7 with `r0 = 2` and `memory[0] = 2`.
Replay reaches tick 19 with both values equal to 6 and the original tick-19
hash `d354977937120eb4`.

## Fibonacci with a live stack

```text
load fibonacci
step 3
checkpoint stacked
state
step 23
state
rewind stacked
state
replay-to 26
verify
```

At tick 3 the stack contains 1. At tick 26 the stack is empty, the first two
registers contain 5 and 8, and `memory[0]` contains 5. Rewind restores the
live stack word. Replay reproduces the later hash `446a5cdf70aec85e`.

## Input accumulator

```text
load events
checkpoint start
step 1
input 7
step 4
input 11
step 4
state
rewind start
replay-to 4
replay-to 8
verify
history
```

The first `step 1` reports that the VM is waiting for input. Two recorded
input values produce `r1 = 18` and `memory[0] = 18` at tick 8. Replay reads
the original values from the input log and yields hash `60e30da4c0d91614`.

## VM bounds fault

```text
load fault
step 3
state
history
```

The third instruction attempts to write VM address 16 and fails. The VM
stays at tick 2, PC 2, with 42 still on its stack. The shell prints a
diagnostic and the audit log records the instruction error.
