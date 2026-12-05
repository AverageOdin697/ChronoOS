"""Package the kernel as optical media with BIOS and UEFI El Torito entries."""

import argparse
from pathlib import Path
import subprocess
import tempfile

import pycdlib


def make_iso(limine: Path, installer: Path, kernel: Path, output: Path) -> None:
    repo = Path(__file__).resolve().parents[1]
    config = repo / "kernel" / "limine.conf"
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        image = Path(temp) / output.name
        iso = pycdlib.PyCdlib()
        iso.new(interchange_level=3, rock_ridge="1.09", vol_ident="CHRONOOS")
        try:
            iso.add_directory("/BOOT", rr_name="boot")
            iso.add_directory("/EFI", rr_name="EFI")
            iso.add_directory("/EFI/BOOT", rr_name="BOOT")
            for source, name, rr_name in (
                (kernel, "/BOOT/CHRONO.;1", "chrono-kernel"),
                (config, "/BOOT/LIMINE.CNF;1", "limine.conf"),
                (limine / "limine-bios.sys", "/BOOT/BIOS.SYS;1", "limine-bios.sys"),
                (limine / "limine-bios-cd.bin", "/BOOT/BIOS.BIN;1", "limine-bios-cd.bin"),
                (limine / "limine-uefi-cd.bin", "/BOOT/UEFI.BIN;1", "limine-uefi-cd.bin"),
                (limine / "BOOTX64.EFI", "/EFI/BOOT/BOOTX64.EFI;1", "BOOTX64.EFI"),
                (repo / "LICENSE", "/LICENSE.TXT;1", "LICENSE"),
                (repo / "NOTICE.md", "/NOTICE.MD;1", "NOTICE.md"),
            ):
                iso.add_file(str(source), iso_path=name, rr_name=rr_name)
            iso.add_directory("/LICENSES", rr_name="licenses")
            for source in sorted((repo / "licenses").iterdir()):
                name = source.name.upper().replace("-", "_")
                iso.add_file(str(source), iso_path=f"/LICENSES/{name};1", rr_name=source.name)
            iso.add_eltorito("/BOOT/BIOS.BIN;1", boot_load_size=4, boot_info_table=True)
            iso.add_eltorito("/BOOT/UEFI.BIN;1", efi=True)
            iso.write(str(image))
        finally:
            iso.close()
        subprocess.run([str(installer), "bios-install", str(image)], check=True)
        image.replace(output)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("limine", "installer", "kernel", "output"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    make_iso(args.limine, args.installer, args.kernel, args.output)


if __name__ == "__main__":
    main()
