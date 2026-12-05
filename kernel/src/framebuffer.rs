use limine::framebuffer::{Framebuffer, MemoryModel};

const C: [u8; 7] = [14, 17, 16, 16, 16, 17, 14];
const H: [u8; 7] = [17, 17, 17, 31, 17, 17, 17];
const R: [u8; 7] = [30, 17, 17, 30, 20, 18, 17];
const O: [u8; 7] = [14, 17, 17, 17, 17, 17, 14];
const N: [u8; 7] = [17, 25, 21, 19, 17, 17, 17];
const S: [u8; 7] = [15, 16, 16, 14, 1, 1, 30];
const BANNER: [[u8; 7]; 8] = [C, H, R, O, N, O, O, S];

pub fn draw_banner(fb: &Framebuffer<'_>) -> bool {
    const SCALE: usize = 3;
    const MARGIN: usize = 12;
    let base = fb.addr();
    let pitch = fb.pitch() as usize;
    let width = fb.width() as usize;
    let height = fb.height() as usize;
    if fb.memory_model() != MemoryModel::RGB
        || fb.bpp() != 32
        || base.is_null()
        || base.addr() % 4 != 0
        || pitch % 4 != 0
        || width < MARGIN + BANNER.len() * 6 * SCALE
        || height < MARGIN + 7 * SCALE
        || width > pitch / 4
        || pitch
            .checked_mul(height)
            .is_none_or(|length| base.addr().checked_add(length).is_none())
    {
        return false;
    }
    let rgb = [
        (fb.red_mask_size(), fb.red_mask_shift()),
        (fb.green_mask_size(), fb.green_mask_shift()),
        (fb.blue_mask_size(), fb.blue_mask_shift()),
    ];
    let mut white = 0;
    for (size, shift) in rgb {
        if size != 8 || shift > 24 {
            return false;
        }
        white |= 0xff_u32 << shift;
    }
    for (letter, glyph) in BANNER.iter().enumerate() {
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..6 {
                let color = if col < 5 && bits & (1 << (4 - col)) != 0 {
                    white
                } else {
                    0
                };
                let x = MARGIN + (letter * 6 + col) * SCALE;
                let y = MARGIN + row * SCALE;
                for dy in 0..SCALE {
                    for dx in 0..SCALE {
                        let offset = (y + dy) * pitch + (x + dx) * 4;
                        // The boot framebuffer is writable device memory, owned by this CPU.
                        unsafe {
                            base.wrapping_add(offset)
                                .cast::<u32>()
                                .write_volatile(color)
                        };
                    }
                }
            }
        }
    }
    true
}
