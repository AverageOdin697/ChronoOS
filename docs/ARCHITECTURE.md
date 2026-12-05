# Architecture

Limine loads a statically linked higher-half x86-64 ELF and enters Rust in
long mode. The kernel initializes COM1, installs fatal exception handlers and
reads the Limine memory map. It owns a physical page allocator and runs one
interactive shell on the bootstrap processor.

The `chrono-runtime` crate is a `no_std` library with no device access.
It interprets fixed programs with a private register file, stack, word
memory and an instruction clock. The shell is the sole scheduler and the
boundary for external input and serial output. The same runtime code runs in
native unit tests and inside the bare-metal kernel.

Named checkpoints copy the controlled program state into bounded storage.
The engine retains a per-instruction state hash and separately records inputs
with their logical timestamps. Rewind restores the selected state. Replay runs
the interpreter again with the original input events and checks the resulting
hashes. The shell and its audit log stay outside the restored state.
