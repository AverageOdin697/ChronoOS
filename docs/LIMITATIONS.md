# Limitations

- The guest runs one built-in bytecode program at a time. Native process
  rollback, user-supplied executables, privilege separation, and preemption
  are outside this release.
- Trace and checkpoint storage is volatile and bounded to 8,192 completed
  instructions, eight snapshots, and 256 read inputs per load. The audit
  ring retains 64 records. Loading a program starts a fresh session.
- Replay follows one timeline. Editing prior inputs, branching, saving to
  disk, and importing snapshots are outside this release.
- Only inputs submitted with the serial shell's `input` command enter
  the replay stream. Wall time, CPU state, serial output, and other device
  effects are outside the VM rollback boundary.
- The kernel uses polled COM1. Its framebuffer displays a boot banner.
  Exception handling is diagnostic and fatal, with no separate emergency
  exception stack. A severely damaged CPU stack can prevent diagnostics.
- QEMU validates x86-64 BIOS and UEFI optical boot. USB boot, Secure Boot,
  and physical machines are outside the verification matrix.
- The release has no networking, filesystem, native userspace, or SMP.
  Builds have pinned inputs. ISO timestamps and ELF debug paths can vary
  across invocations or locations.
