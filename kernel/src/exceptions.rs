use core::{
    arch::{asm, global_asm},
    mem::size_of,
    ptr::addr_of,
};

use crate::{halt, serial};

global_asm!(include_str!("exceptions.S"));

#[derive(Clone, Copy)]
#[repr(C, packed)]
struct Gate {
    offset_low: u16,
    selector: u16,
    options: u16,
    offset_middle: u16,
    offset_high: u32,
    reserved: u32,
}

impl Gate {
    const EMPTY: Self = Self {
        offset_low: 0,
        selector: 0,
        options: 0,
        offset_middle: 0,
        offset_high: 0,
        reserved: 0,
    };

    fn exception(address: u64, selector: u16) -> Self {
        Self {
            offset_low: address as u16,
            selector,
            options: 0x8e00,
            offset_middle: (address >> 16) as u16,
            offset_high: (address >> 32) as u32,
            reserved: 0,
        }
    }
}

#[repr(C, packed)]
struct Descriptor {
    limit: u16,
    base: u64,
}

static mut TABLE: [Gate; 256] = [Gate::EMPTY; 256];

unsafe extern "C" {
    static chrono_exception_vectors: [u64; 32];
}

pub fn init() {
    // The bootstrap CPU initializes the table once, with hardware IRQs disabled.
    unsafe {
        let selector: u16;
        asm!("mov {0:x}, cs", out(reg) selector, options(nomem, nostack, preserves_flags));
        let table = (&raw mut TABLE).cast::<Gate>();
        for (index, address) in chrono_exception_vectors.into_iter().enumerate() {
            table.add(index).write(Gate::exception(address, selector));
        }
        let descriptor = Descriptor {
            limit: (size_of::<[Gate; 256]>() - 1) as u16,
            base: addr_of!(TABLE) as u64,
        };
        asm!("lidt [{}]", in(reg) &descriptor, options(readonly, nostack, preserves_flags));
    }
}

#[unsafe(no_mangle)]
extern "C" fn chrono_exception(vector: u64, error: u64, rip: u64, cr2: u64) -> ! {
    let name = match vector {
        0 => "divide error",
        2 => "non-maskable interrupt",
        3 => "breakpoint",
        6 => "invalid opcode",
        8 => "double fault",
        13 => "general protection fault",
        14 => "page fault",
        18 => "machine check",
        _ => "CPU exception",
    };
    serial::print(format_args!(
        "KERNEL EXCEPTION: {name} vector={vector} error={error:#x} rip={rip:#018x}"
    ));
    if vector == 14 {
        serial::print(format_args!(" cr2={cr2:#018x}"));
    }
    serial::print(format_args!("\n"));
    halt()
}
