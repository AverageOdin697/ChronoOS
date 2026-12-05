#![no_std]
#![no_main]

mod exceptions;
mod framebuffer;
mod memory;
mod serial;
mod shell;

use chrono_runtime::Engine;
use core::{arch::asm, panic::PanicInfo};
use limine::{
    BaseRevision,
    request::{
        FramebufferRequest, HhdmRequest, MemoryMapRequest, RequestsEndMarker, RequestsStartMarker,
        StackSizeRequest,
    },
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
#[unsafe(link_section = ".limine_requests")]
static MEMORY_MAP: MemoryMapRequest = MemoryMapRequest::new();
#[used]
#[unsafe(link_section = ".limine_requests")]
static HHDM: HhdmRequest = HhdmRequest::new();
#[used]
#[unsafe(link_section = ".limine_requests")]
static FRAMEBUFFER: FramebufferRequest = FramebufferRequest::new();
#[used]
#[unsafe(link_section = ".limine_requests_end")]
static END: RequestsEndMarker = RequestsEndMarker::new();

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    // The kernel has no IRQ-driven devices. CPU exceptions still use the IDT.
    unsafe { asm!("cli", options(nomem, nostack)) };
    serial::init();
    assert!(BASE.is_supported(), "Limine base revision 3 is required");
    exceptions::init();
    let map = MEMORY_MAP
        .get_response()
        .expect("Limine memory map missing");
    let hhdm = HHDM.get_response().expect("Limine direct map missing");
    // This is the only owner of Limine's usable ranges. Bootloader-reclaimable and
    // other reserved ranges stay mapped and are never handed out by the allocator.
    let mut frames = unsafe { memory::Frames::new(map.entries(), hhdm.offset()) };
    serial::print(format_args!(
        "memory entries={} usable={} bytes\n",
        map.entries().len(),
        frames.usable_bytes()
    ));
    let engine = frames
        .place(Engine::new())
        .expect("no usable physical range for execution engine");
    if let Some(fb) = FRAMEBUFFER
        .get_response()
        .and_then(|response| response.framebuffers().next())
    {
        if framebuffer::draw_banner(&fb) {
            serial::print(format_args!(
                "framebuffer {}x{} ready\n",
                fb.width(),
                fb.height()
            ));
        }
    }
    serial::print(format_args!(
        "ChronoOS {} x86_64 boot OK\n",
        env!("CARGO_PKG_VERSION")
    ));
    shell::run(engine)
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
