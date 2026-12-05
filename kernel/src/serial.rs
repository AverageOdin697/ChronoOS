use core::{
    arch::asm,
    fmt::{self, Write},
};

const COM1: u16 = 0x3f8;

unsafe fn out(port: u16, value: u8) {
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags))
    }
}

unsafe fn input(port: u16) -> u8 {
    let value;
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags))
    }
    value
}

pub fn init() {
    // COM1 is exclusively owned by the kernel on the bootstrap CPU.
    unsafe {
        out(COM1 + 1, 0);
        out(COM1 + 3, 0x80);
        out(COM1, 1);
        out(COM1 + 1, 0);
        out(COM1 + 3, 3);
        out(COM1 + 2, 0xc7);
        out(COM1 + 4, 3);
    }
}

pub fn write_byte(byte: u8) {
    // Bound the poll so a broken UART cannot trap panic reporting forever.
    for _ in 0..100_000 {
        if unsafe { input(COM1 + 5) } & 0x20 != 0 {
            unsafe { out(COM1, byte) };
            break;
        }
        core::hint::spin_loop();
    }
}

pub fn read_byte() -> Option<u8> {
    unsafe {
        let status = input(COM1 + 5);
        if status & 1 == 0 {
            None
        } else {
            Some(input(COM1))
        }
    }
}

struct Writer;

impl Write for Writer {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        for byte in value.bytes() {
            if byte == b'\n' {
                write_byte(b'\r');
            }
            write_byte(byte);
        }
        Ok(())
    }
}

pub fn print(args: fmt::Arguments<'_>) {
    let _ = Writer.write_fmt(args);
}
