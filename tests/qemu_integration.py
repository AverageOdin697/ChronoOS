"""Drive the real kernel through its serial console and check guest state."""

import argparse
from dataclasses import dataclass
from pathlib import Path
import re
import socket
import struct
import subprocess
import tempfile
import time

PROMPT = b"chrono> "
STATE = re.compile(
    r"(?m)^state program=(\w+) tick=(\d+) head=(\d+) pc=(\d+) "
    r"cursor=(\d+) halted=(true|false) hash=([0-9a-f]{16})$"
)


def require(condition, message):
    if not condition:
        raise AssertionError(message)


@dataclass(frozen=True)
class State:
    program: str
    tick: int
    pc: int
    cursor: int
    halted: bool
    hash: str
    registers: tuple
    stack: tuple
    memory: tuple

    def canonical_hash(self):
        program_ids = {"counter": 1, "fibonacci": 2, "events": 3, "fault": 4}
        require(len(self.registers) == 4 and len(self.stack) <= 16 and len(self.memory) == 16,
                f"invalid register, stack, or memory cardinality: {self}")
        stack = self.stack + (0,) * (16 - len(self.stack))
        data = struct.pack("<BBHIBBH36Q", 1, program_ids[self.program], self.pc, self.tick,
                           self.halted, len(self.stack), self.cursor,
                           *self.registers, *stack, *self.memory)
        digest = 0xCBF29CE484222325
        for byte in data:
            digest = ((digest ^ byte) * 0x100000001B3) & ((1 << 64) - 1)
        return f"{digest:016x}"


class Guest:
    def __init__(self, process, deadline):
        self.process = process
        self.deadline = deadline
        self.pending = bytearray()
        self.transcript = bytearray()

    def check_alive(self):
        result = self.process.poll()
        if result is not None:
            raise RuntimeError(f"QEMU exited unexpectedly with status {result}")
        if time.monotonic() >= self.deadline:
            raise TimeoutError("timed out waiting for the ChronoOS console")

    def connect(self, listener):
        listener.settimeout(0.2)
        while True:
            self.check_alive()
            try:
                return listener.accept()[0]
            except TimeoutError:
                continue

    def read_prompt(self, serial):
        while (end := self.pending.find(PROMPT)) < 0:
            self.check_alive()
            try:
                chunk = serial.recv(4096)
            except TimeoutError:
                continue
            if not chunk:
                raise RuntimeError("QEMU closed its serial connection")
            self.pending.extend(chunk)
            self.transcript.extend(chunk)
            require(len(self.transcript) < 128 * 1024, "unexpected volume of serial output")
        raw = bytes(self.pending[:end])
        del self.pending[:end + len(PROMPT)]
        output = raw.decode("ascii", errors="replace").replace("\r", "")
        require("KERNEL PANIC:" not in output and "KERNEL EXCEPTION:" not in output, output)
        return output

    def command(self, serial, command, expected=None, *, error=False):
        self.check_alive()
        serial.sendall(command.encode("ascii") + b"\n")
        output = self.read_prompt(serial)
        require(output.startswith(command + "\n"), f"unexpected command echo: {output!r}")
        output = output.removeprefix(command + "\n")
        require(output.startswith("error: ") == error, f"{command!r}: {output!r}")
        if expected is not None:
            require(expected in output, f"{command!r}: expected {expected!r}, got {output!r}")
        return output

    def state(self, serial):
        output = self.command(serial, "state")
        match = STATE.search(output)
        require(match is not None, f"invalid state header: {output!r}")
        program, tick, head, pc, cursor, halted, digest = match.groups()
        require(int(head) >= int(tick), f"history head predates current tick: {output!r}")

        def words(name):
            field = re.search(rf"(?m)^{name}=\[([0-9, ]*)\]$", output)
            require(field is not None, f"missing {name}: {output!r}")
            return tuple(map(int, field[1].split(", "))) if field[1] else ()

        state = State(
            program, int(tick), int(pc), int(cursor), halted == "true", digest,
            words("registers"), words("stack"), words("memory"),
        )
        require(state.hash == state.canonical_hash(), f"incorrect guest state hash: {state}")
        return state


def exercise(guest, serial):
    def command(line, expected=None, *, error=False):
        return guest.command(serial, line, expected, error=error)

    def state():
        return guest.state(serial)

    command("help", "replay-to TICK")
    require(command("programs").splitlines() == ["counter", "fibonacci", "events", "fault"],
            "unexpected program catalog")
    command("verify", "load a program first", error=True)
    command("load missing", "unknown program", error=True)

    command("load counter", "loaded counter")
    command("step 7", "stepped tick=7")
    alpha = state()
    require((alpha.tick, alpha.pc, alpha.registers[0], alpha.memory[0]) == (7, 1, 2, 2),
            f"incorrect counter checkpoint: {alpha}")
    command("checkpoint alpha", f"tick=7 hash={alpha.hash}")
    command("step 12", "stepped tick=19")
    beta = state()
    require((beta.tick, beta.pc, beta.registers[0], beta.memory[0]) == (19, 1, 6, 6),
            f"incorrect final counter state: {beta}")
    require(beta.hash != alpha.hash, "counter state did not change")
    command("checkpoint beta", f"tick=19 hash={beta.hash}")
    command("rewind alpha", f"tick=7 hash={alpha.hash}")
    require(state() == alpha, "counter checkpoint did not restore")
    command("replay 13", "invalid execution range", error=True)
    require(state() == alpha, "invalid replay mutated the counter state")
    command("replay 12", f"tick=19 hash={beta.hash}")
    require(state() == beta, "counter replay changed the final state")
    command("verify", f"verified tick=19 hash={beta.hash}")
    command("rewind beta", f"tick=19 hash={beta.hash}")
    command("checkpoint bad?", "checkpoint name must be", error=True)
    command("rewind missing", "checkpoint not found", error=True)
    for name in "c d e f g h".split():
        command(f"checkpoint {name}", f"checkpoint {name} tick=19")
    command("checkpoint overflow", "checkpoint storage full (8)", error=True)

    command("load fibonacci", "loaded fibonacci")
    command("step 3", "stepped tick=3")
    stacked = state()
    require(stacked.stack == (1,), f"Fibonacci stack was not populated: {stacked}")
    command("checkpoint stacked", f"tick=3 hash={stacked.hash}")
    command("step 23", "stepped tick=26")
    fib = state()
    require((fib.registers, fib.stack, fib.memory[0]) == ((5, 8, 0, 0), (), 5),
            f"incorrect Fibonacci result: {fib}")
    command("rewind stacked", f"tick=3 hash={stacked.hash}")
    require(state() == stacked, "Fibonacci stack was not restored")
    command("replay-to 26", f"tick=26 hash={fib.hash}")
    require(state() == fib, "Fibonacci replay diverged")

    command("load events", "loaded events")
    command("checkpoint start", "checkpoint start tick=0")
    command("step 1", "waiting for input (tick=0 pc=0)", error=True)
    command("input 7", "recorded input value=7 tick=0")
    command("step 4", "stepped tick=4")
    middle = state()
    require((middle.cursor, middle.memory[0]) == (1, 7), f"incorrect first input result: {middle}")
    command("input 11", "recorded input value=11 tick=4")
    command("step 4", "stepped tick=8")
    final = state()
    require((final.cursor, final.registers, final.memory[0]) == (2, (11, 18, 0, 0), 18),
            f"incorrect sum: {final}")
    command("rewind start", "rewound tick=0")
    command("input 99", "input requires the head", error=True)
    command("replay 4", f"tick=4 hash={middle.hash}")
    require(state() == middle, "intermediate input state diverged")
    command("replay-to 8", f"tick=8 hash={final.hash}")
    require(state() == final, "event replay diverged")
    history = command("history").splitlines()
    expected = ["tick=0 input value=7", "tick=4 input value=11",
                "tick=0 rewind start from=8", "tick=4 replay from=0", "tick=8 replay from=4"]
    require(all(history.count(event) == 1 for event in expected), f"incorrect audit log: {history}")
    require([history.index(event) for event in expected] == sorted(history.index(event) for event in expected),
            f"audit log is out of order: {history}")

    command("load fault", "loaded fault")
    command("step 3", "invalid memory address 16 (tick=2 pc=2)", error=True)
    fault = state()
    require((fault.tick, fault.pc, fault.stack, fault.memory[0]) == (2, 2, (42,), 0),
            f"fault mutated the last known state: {fault}")
    command("history", "tick=2 execution-error pc=2: invalid memory address 16")
    print(f"Counter tick 19 {beta.hash}, Fibonacci tick 26 {fib.hash}, events tick 8 {final.hash}")


def flash_args(code, variables):
    if code is None:
        return []
    code = str(code.resolve(strict=True)).replace(",", ",,")
    variables = str(variables.resolve(strict=True)).replace(",", ",,")
    return ["-drive", f"if=pflash,unit=0,format=raw,readonly=on,file={code}",
            "-drive", f"if=pflash,unit=1,format=raw,snapshot=on,file={variables}"]


def run(args):
    mode = "UEFI" if args.uefi_code else "BIOS"
    with socket.socket() as listener, tempfile.TemporaryFile() as qemu_log:
        listener.bind(("127.0.0.1", 0))
        listener.listen()
        port = listener.getsockname()[1]
        command = [
            str(args.qemu.resolve(strict=True)), "-machine", "pc,accel=tcg", "-cpu", "qemu64",
            "-m", "128M", "-boot", "d", "-cdrom", str(args.iso.resolve(strict=True)),
            "-display", "none", "-serial", f"tcp:127.0.0.1:{port},server=off",
            "-monitor", "none", "-nic", "none", "-no-reboot",
            *flash_args(args.uefi_code, args.uefi_vars),
        ]
        process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=qemu_log, stderr=qemu_log)
        guest = Guest(process, time.monotonic() + args.timeout)
        try:
            with guest.connect(listener) as serial:
                serial.settimeout(0.2)
                boot = guest.read_prompt(serial)
                require("ChronoOS 0.1.0 x86_64 boot OK" in boot, f"boot banner missing: {boot}")
                require(re.search(r"memory entries=[1-9]\d* usable=[1-9]\d* bytes", boot),
                        f"missing memory-map initialization: {boot}")
                exercise(guest, serial)
                guest.check_alive()
        except Exception:
            qemu_log.seek(0)
            print("QEMU output:", qemu_log.read().decode(errors="replace")[-2000:])
            print("Guest serial tail:", guest.transcript.decode(errors="replace")[-4000:])
            raise
        finally:
            if process.poll() is None:
                process.kill()
            process.wait(timeout=5)
            if args.log:
                args.log.write_bytes(guest.transcript)
    print(f"QEMU {mode}: boot, checkpoint/rewind/replay, and fault checks passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--qemu", type=Path, required=True)
    parser.add_argument("--iso", type=Path, required=True)
    parser.add_argument("--uefi-code", type=Path)
    parser.add_argument("--uefi-vars", type=Path)
    parser.add_argument("--log", type=Path)
    parser.add_argument("--timeout", type=int, default=45)
    args = parser.parse_args()
    if bool(args.uefi_code) != bool(args.uefi_vars):
        parser.error("--uefi-code and --uefi-vars must be supplied together")
    if args.timeout <= 0:
        parser.error("--timeout must be positive")
    run(args)


if __name__ == "__main__":
    main()
