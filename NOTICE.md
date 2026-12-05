# Third-party notices

| Component | License and provenance |
|---|---|
| Limine bootloader 9.5.0 | BSD-2-Clause, with bundled component notices. See [Limine notices](licenses/limine.txt), the [LLVM runtime terms](licenses/llvm.txt), and the [EFI patent license](licenses/bsd-patent.txt). The boot files come from the [pinned binary revision](https://github.com/limine-bootloader/limine/tree/0765b5db055680471cea3180e8277dcf701847dc). The [matching source release](https://github.com/limine-bootloader/limine/releases/tag/v9.5.0) provides component source and notices. |
| `limine` 0.5.0 Rust bindings | MIT or Apache-2.0. This release retains the [MIT notice](licenses/limine-rust.txt) from the locked crate. |
| `bitflags` 2.13.2 | MIT or Apache-2.0. This release retains the [MIT notice](licenses/bitflags.txt) from the locked crate. |
| Rust 1.94.0 target libraries | The kernel links Rust's bare-metal `core` and compiler builtins. See the [toolchain's library notices](licenses/rust-library.html). |
| PyCdlib 1.22.0 | LGPL-2.1-only. The [pinned host tool](https://github.com/clalancette/pycdlib/tree/v1.22.0) is installed separately by setup. It is absent from the source archive and boot image. |
| QEMU and firmware | Host tools installed separately. Consult the license notices shipped with your QEMU and firmware downloads. |

The ISO carries the ChronoOS MIT license, this notice, and the linked
component texts. Image assembly builds the optical boot catalog and
installs the Limine BIOS stages.
