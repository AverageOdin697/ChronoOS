# Time travel

## Execution and clocks

One loaded program starts at logical tick 0 and PC 0. A completed instruction
advances the tick by one. An instruction fault or missing input leaves the
faulting instruction's state unchanged. A `step` command may complete earlier
instructions before it reaches that stop. `state` shows the current tick,
recorded head, PC, input cursor, registers, active stack, and word memory.

A checkpoint clones the current program identity, PC, four registers, all
sixteen stack words and stack depth, all sixteen memory words, virtual clock,
halt flag, and input cursor. The shell synchronously schedules a single VM,
so its halt flag and tick cover scheduling state in this version. All operands
are managed values. Kernel, allocator, firmware, and device state stay outside
the checkpoint.

Names are case-sensitive and accept 1–16 ASCII letters, digits, underscores,
or hyphens. The engine rejects duplicates and reports exhaustion after eight
saved states. Rewind checks the saved hash and the retained hash at that tick
before assigning the snapshot to the live VM.

## Timeline and events

`input VALUE` accepts an unsigned decimal 64-bit word when the next
instruction is a read at the recorded head. It appends one event with the
pre-instruction tick. A read consumes that event and advances the input
cursor. A restored cursor also restores whether the event is pending. A
missing event at the head pauses execution until input arrives.

The recorded head is the furthest committed tick. A rewind keeps the prior
timeline. `step` from an earlier tick validates retained states and appends
new execution only once it reaches the head. Input can extend the head.
Changing earlier inputs requires loading a new session.

`replay COUNT` is relative to the current tick and `replay-to TICK`
is absolute. A valid target is strictly after the current tick and at or
before the head. Replay executes the original instructions on a working copy
of the state and compares every resulting state hash against the trace.
It commits the copied state only after the entire range succeeds.

The audit log retains 64 records in arrival order, each with a logical
timestamp. Loads, input submissions, checkpoints, rewinds, completed steps,
replays, and execution errors produce records. A rewind record has the
restored tick and the previous tick, so audit timestamps can go backward.
Audit eviction leaves the instruction hashes and input stream intact. The
input stream and hashes are the sources for replay. Serial output and
historical audit records remain visible when the VM rolls back. The bytecode
has no instruction for performing a device side effect.

## State hash

The engine applies 64-bit FNV-1a to the following byte stream in order.
Multibyte values use little-endian encoding without Rust layout padding.

| Field | Bytes |
|---|---:|
| Schema version (1), program ID (counter 1, Fibonacci 2, events 3, fault 4) | 2 |
| Program counter | 2 |
| Logical tick | 4 |
| Halt flag (0 or 1), stack depth | 2 |
| Consumed input count | 2 |
| Registers r0–r3 | 32 |
| All sixteen stack words, including zeroed unused words | 128 |
| All sixteen memory words | 128 |

The hash excludes checkpoint names, the head, pending events, the audit log,
and external device state. Program IDs refer to the immutable instruction
arrays in this release. `verify` recalculates the current hash and checks it
against the recorded hash for the current tick. A checkpoint stores its own
hash as well. FNV-1a is a non-cryptographic integrity check. Identical
hashes are evidence of replay consistency, with the usual possibility of
a 64-bit hash collision.

## Commands

| Command | Effect |
|---|---|
| `help`, `programs` | List commands or built-in programs. |
| `load PROGRAM` | Start a new session. `demo` is an alias for `counter`. |
| `step COUNT` | Execute up to COUNT instructions (1–8,192). |
| `input VALUE` | Record the next input at the head. |
| `state` | Inspect current program state. |
| `checkpoint NAME` | Save the current state. |
| `rewind NAME` | Restore a checkpoint. |
| `replay COUNT`, `replay-to TICK` | Re-execute through the selected recorded tick. |
| `history` | Print the retained audit log. |
| `verify` | Verify the current state and print its hash. |
