# Building ChronoOS

## Windows 10 x64

1. Install [Git for Windows](https://gitforwindows.org/) and
   [Python 3.10+](https://www.python.org/downloads/windows/). Enable the
   installers' PATH options. Python needs its `venv` and `pip` modules.
2. Install [rustup](https://rustup.rs/) with the x86-64 MSVC host. For
   `test.ps1`, install Microsoft's [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/)
   with **Desktop development with C++** and a Windows SDK. Rust can
   discover the MSVC linker even in an ordinary PowerShell terminal.
3. Install [QEMU for x86-64](https://www.qemu.org/download/#windows).
   The [Windows QEMU 10.2.0 build](https://qemu.weilnetz.de/w64/2025/)
   dated 2025-12-24 was used for local validation. If using a portable
   extraction, keep its DLLs and `share` directory with the executable.

Open a new PowerShell terminal from the checkout. Windows PowerShell 5.1
supports these commands. Path arguments may contain spaces.

```powershell
.\scripts\setup.ps1
.\scripts\build.ps1
.\scripts\run.ps1
.\scripts\test.ps1
```

Exit the guest after `run.ps1` with **Ctrl+A**, then **X**, so that
`test.ps1` can rebuild and boot the image. If PowerShell blocks scripts
extracted from a downloaded archive, unblock the project archive before
extracting it or use a Git checkout.

Setup uses your user-level rustup installation, checks the pinned Limine
binary revision, and installs the pinned image builder in a project-local
Python virtual environment. It does not elevate privileges. Paths to host
tools are located at runtime. QEMU is looked up through `CHRONO_QEMU`, PATH,
the project-local `.tools/qemu` directory, then Program Files.

```powershell
$env:CHRONO_QEMU = 'C:\path to QEMU\qemu-system-x86_64.exe'
.\scripts\run.ps1
```

The Windows build is native and works without WSL2. If using an installed
WSL2 Ubuntu environment instead, use the Linux instructions below from a
checkout inside the Linux filesystem. Keep each host's `.tools` and
`target` directories with that host's checkout. The native Windows path
is also available on hosts that have only WSL1.

## QEMU, UEFI, and debugging

The default image path is `dist/ChronoOS-v0.1.0-x86_64.iso`. The scripts
boot it as a CD-ROM with software emulation and a serial terminal.
Pass `-Iso` to boot an existing image from another directory.
`-ShowDisplay` also shows the framebuffer window. **Ctrl+A**, then **C**
switches between the serial console and QEMU monitor.

For UEFI use matching EDK II or OVMF code and variable-store images.
The tested Windows QEMU 10.2.0 package contains the following files under
its `share` directory. The VM uses a temporary overlay for variables.

```powershell
$firmware = 'C:\path to QEMU\share'
$code = Join-Path $firmware 'edk2-x86_64-code.fd'
$vars = Join-Path $firmware 'edk2-i386-vars.fd'
.\scripts\run.ps1 -UefiFirmware $code -UefiVars $vars
.\scripts\test.ps1 -UefiFirmware $code -UefiVars $vars
```

With the tested UEFI firmware, Limine may report that it could not match
the optical boot handle to a volume. It then finds `limine.conf` on the
ISO and continues. The BIOS image installer may report that it marked a
partition active. Boot validation is performed through QEMU.

Run `.\scripts\run.ps1 -DebugGdb` to pause the VM at startup and open
the GDB stub on loopback. Use an x86-64-capable GDB to load the symbols
and set a hardware breakpoint before continuing.

```text
file target/x86_64-unknown-none/release/chrono-kernel
target remote 127.0.0.1:1234
hbreak kmain
continue
```

## Linux and CI

The Linux path uses PowerShell 7 (`pwsh`), rustup, Git, Python with
`venv`, a native C compiler for the Limine installer, and QEMU.
For Ubuntu, install the packages and [PowerShell](https://learn.microsoft.com/powershell/scripting/install/install-ubuntu)
if required.

```bash
sudo apt-get update
sudo apt-get install --no-install-recommends build-essential git python3 python3-venv qemu-system-x86
pwsh -NoProfile -File ./scripts/setup.ps1
pwsh -NoProfile -File ./scripts/build.ps1
pwsh -NoProfile -File ./scripts/test.ps1
```

GitHub Actions uses an Ubuntu 24.04 runner. It runs the same test script
and uploads the ISO and BIOS serial log after the tests pass.

## Versions, outputs, and cleanup

- Rust 1.94.0 targets `x86_64-unknown-none` using Rust's bundled ELF linker.
- Limine bootloader 9.5.0 binary commit `0765b5db055680471cea3180e8277dcf701847dc`
  uses protocol base revision 3 with the `limine` 0.5.0 crate.
  `Cargo.lock` pins the transitive dependency.
- PyCdlib 1.22.0 creates the BIOS and UEFI El Torito entries. The wheel
  SHA-256 is locked in `scripts/requirements.txt`.
- `target/x86_64-unknown-none/release/chrono-kernel` is the kernel ELF
  with debug symbols. `dist` contains the ISO and guest transcripts.
- `clean.ps1` clears `target` and `dist`. `clean.ps1 -Tools` also clears
  `.tools`, including any portable QEMU you placed there. Both accept
  `-WhatIf`.

A clean checkout can rebuild and test the release with the documented
tools. ISO timestamps and ELF debug paths can vary across builds.
