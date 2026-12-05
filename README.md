# ChronoOS

*An operating system where execution can be rewound.*

[Русская версия](README.ru.md) · [![Build and test workflow](https://github.com/AverageOdin697/ChronoOS/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/AverageOdin697/ChronoOS/actions/workflows/build.yml) · [v0.1.0 release notes](docs/RELEASE-v0.1.0.md)

ChronoOS is an experimental, independently bootable x86-64 operating system.
Its Rust kernel runs a deterministic bytecode interpreter. The kernel can
capture a program's state, advance it, restore a checkpoint, and reproduce
earlier execution using the original input events. QEMU provides the machine
and serial terminal. ChronoOS implements the checkpoints and replay in the
guest kernel.

## Features

- Limine boot via BIOS or UEFI optical media, with a COM1 shell and a boot
  banner on compatible framebuffers.
- A boot memory map, physical page allocation, and serial CPU exception and
  panic diagnostics.
- One controlled program with a program counter, four registers, stack,
  word-addressed memory, and a virtual clock.
- Named checkpoints, per-instruction state hashes, replay to a relative or
  absolute tick, and a structured audit log.
- A counter, a Fibonacci sequence, an input accumulator, and an intentional
  memory bounds fault.
- Native Windows PowerShell scripts, Rust unit tests, and an automated QEMU
  integration test that drives the actual guest shell.

## Build and run on Windows 10 x64

Install [Git for Windows](https://gitforwindows.org/),
[rustup](https://rustup.rs/), [Python 3.10 or later](https://www.python.org/downloads/windows/),
and [x86-64 QEMU](https://www.qemu.org/download/#windows). Add Git, Python,
and rustup to PATH. For native Rust tests, install the Visual Studio Build Tools
**Desktop development with C++** workload and a Windows SDK. The bare-metal
kernel uses the linker bundled with Rust. WSL is optional.

Open Windows PowerShell in the repository and run the setup, build, and run scripts.

```powershell
.\scripts\setup.ps1
.\scripts\build.ps1
.\scripts\run.ps1
```

The boot image is `dist/ChronoOS-v0.1.0-x86_64.iso`. The console appears in
the terminal. To quit QEMU, press **Ctrl+A**, then **X**. Use
`-ShowDisplay` on `run.ps1` to open the framebuffer window alongside the
serial console. See [Building](docs/BUILDING.md) for tool detection, UEFI,
Linux, and GDB instructions.

## Rewind and replay

Enter these commands at the `chrono>` prompt.

```text
programs
load counter
step 7
checkpoint alpha
step 12
state
rewind alpha
replay 12
verify
history
```

At tick 7 the counter's first register and memory word both contain 2.
At tick 19 both contain 6. Rewind restores tick 7, and replay recomputes
tick 19 with the same state hash as the first run. `replay 12` advances
12 recorded instructions from the current tick. `replay-to 19` selects
an absolute tick. See [Examples](examples/README.md) for Fibonacci and input
replay, and [Time travel](docs/TIME_TRAVEL.md) for command and hash details.

## Testing

Exit the interactive QEMU session, then run the test script.

```powershell
.\scripts\test.ps1
```

The script runs the runtime unit tests, rebuilds the ISO, boots QEMU, and
compares guest state and replay hashes. It writes the guest transcript to
`dist/qemu-bios.log`. Use `cargo test --locked -p chrono-runtime` to run
the host tests alone. Use `.\scripts\clean.ps1` to remove build outputs.

## Architecture and scope

Limine loads the `no_std` kernel. The kernel owns the UART, page allocator,
and shell. The independent `chrono-runtime` crate owns the interpreter,
checkpoints, input stream, and replay validation. See
[Architecture](docs/ARCHITECTURE.md).

The experimental rollback boundary is one bytecode program. A load or reboot
discards its trace and checkpoints. Each session holds eight checkpoints,
8,192 completed instructions, 256 inputs, and the most recent 64 audit
records. The 64-bit state hash detects accidental divergence. Native process
rollback, persistence, branching, and hardware rollback are future work.
See [Limitations](docs/LIMITATIONS.md).

## Research goals and roadmap

ChronoOS studies what a runtime must capture to replay execution through an
input boundary and how early it can detect divergence. Next steps are
persistent, branchable traces, explicit replay handling for additional device
inputs, and differential tests. Later work can explore multiple deterministic
tasks, copy-on-write memory, and isolated native processes.

Original code is [MIT-licensed](LICENSE). See [third-party notices](NOTICE.md)
and the [changelog](CHANGELOG.md).
