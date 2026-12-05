# ChronoOS v0.1.0

ChronoOS boots a small Rust kernel that can checkpoint, rewind, and replay
one managed bytecode program. The serial shell exposes the VM state and
checks restored execution against previously recorded hashes.

## Assets

- `ChronoOS-v0.1.0-x86_64.iso` boots as QEMU optical media in BIOS or UEFI mode.
- `ChronoOS-v0.1.0-source.zip` contains the tagged source tree and build instructions.
- `SHA256SUMS` contains the hashes for these exact assets.

See [Building](BUILDING.md), [Time travel](TIME_TRAVEL.md), and
[Limitations](LIMITATIONS.md) for supported hosts, commands, and scope.

## Local verification

On Windows 10 x64, Windows PowerShell 5.1 ran the setup, native build, and
10 host tests. QEMU 10.2.0 ran the guest shell integration suite in BIOS and
UEFI modes. The interactive launcher was also exercised through the serial
terminal. Both firmware modes produced the following replay results.

| Program | Tick | State hash |
|---|---:|---|
| Counter | 19 | `d354977937120eb4` |
| Fibonacci | 26 | `446a5cdf70aec85e` |
| Input accumulator | 8 | `60e30da4c0d91614` |

These are deterministic state checks for the documented examples.
The early bytecode milestone also booted its counter directly and reached
tick 7 with register `r0` and memory word 0 both equal to 2.

## Publish to GitHub

Run the following from the local `main` branch with the `v0.1.0` tag
and release assets in `dist`.

```powershell
gh auth login --hostname github.com
gh repo create ChronoOS --public --source . --remote origin
git push -u origin main
git push origin v0.1.0
gh run list --workflow build.yml --branch main --limit 1
# Use the run ID from the previous command and wait for CI to pass.
gh run watch RUN_ID --exit-status
gh release create v0.1.0 --verify-tag --title 'ChronoOS v0.1.0' --notes-file docs/RELEASE-v0.1.0.md dist/ChronoOS-v0.1.0-x86_64.iso dist/ChronoOS-v0.1.0-source.zip dist/SHA256SUMS
```

Once the remote exists, GitHub Actions can generate a status badge for
`build.yml` on `main`. Use the badge from that workflow in both READMEs.
[GitHub workflow badge instructions](https://docs.github.com/en/actions/how-tos/monitor-workflows/add-a-status-badge).
