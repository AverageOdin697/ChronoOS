# Architecture

## Boot and memory ownership

Limine 9.5.0 loads a statically linked higher-half x86-64 ELF and calls
`kmain` in long mode using Limine protocol base revision 3. The kernel
requests a 1 MiB stack, a memory map, the higher-half direct map, and a
framebuffer. It initializes COM1 at 115200 baud and uses polled I/O on the
bootstrap CPU with hardware IRQs disabled.

The kernel installs its own IDT for vectors 0–31. Assembly stubs normalize
the CPU error-code frame, align the stack for the System V calling convention,
and pass the vector, error code, and instruction address to Rust. Page faults
also report CR2. Both exceptions and Rust panics report to COM1 and halt.
A compatible 32-bit RGB framebuffer shows a small boot banner.

The frame allocator draws contiguous, page-aligned runs from Limine
`USABLE` entries. It excludes page zero and leaves firmware, bootloader
structures, kernel segments, and video memory reserved. The kernel allocates
the engine in these frames through the direct map. It initializes the
allocation before yielding a mutable reference to the shell. Frames are
owned until reboot. Allocation is monotonic. The kernel uses static
storage and owned frames for its data.

## Interpreter and replay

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

Built-in programs are immutable typed instruction arrays. The interpreter
checks operands and stack operations. Instructions commit one at a time,
and addition wraps modulo 2⁶⁴. A program's instruction clock advances only
when an instruction commits. The kernel has no background VM scheduler.

See [Time travel](TIME_TRAVEL.md) for state layout, event rules, and the shell
interface. The [pinned Limine 9.5.0 configuration reference](https://github.com/limine-bootloader/limine/blob/v9.5.0/CONFIG.md)
documents the boot entry format.
