#![no_std]
#![no_main]

mod serial;

use core::{arch::asm, panic::PanicInfo};
use limine::{
    BaseRevision,
    request::{RequestsEndMarker, RequestsStartMarker, StackSizeRequest},
};

#[used]
#[unsafe(link_section = ".limine_requests_start")]
static START: RequestsStartMarker = RequestsStartMarker::new();
#[used]
#[unsafe(link_section = ".limine_requests")]
static BASE: BaseRevision = BaseRevision::with_revision(3);
#[used]
#[unsafe(link_section = ".limine_requests")]
static STACK: StackSizeRequest = StackSizeRequest::new().with_size(1024 * 1024);
#[used]
#[unsafe(link_section = ".limine_requests_end")]
static END: RequestsEndMarker = RequestsEndMarker::new();

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    serial::init();
    assert!(BASE.is_supported(), "Limine base revision 3 is required");
    serial::print(format_args!(
        "ChronoOS {} x86_64 boot OK\n",
        env!("CARGO_PKG_VERSION")
    ));
    let mut state = chrono_runtime::State::new(chrono_runtime::Program::Counter);
    for _ in 0..7 {
        state = state.advance(None).expect("counter demo instruction");
    }
    serial::print(format_args!(
        "counter demo tick={} r0={} memory[0]={}\n",
        state.tick, state.registers[0], state.memory[0]
    ));
    halt()
}

#[panic_handler]
fn panic(info: &PanicInfo<'_>) -> ! {
    serial::print(format_args!("KERNEL PANIC: {info}\n"));
    halt()
}

fn halt() -> ! {
    loop {
        // Interrupts are deliberately disabled. The kernel polls its UART.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}
