//! Just enough CoreGraphics for the Airplay loader's software surface (RE:D).
//!
//! With `Rasterisation=SW` the loader renders every frame into a
//! CGBitmapContext, makes a CGImage of it, and `-[MainView drawRect:]` draws
//! that with `[[UIImage alloc] initWithCGImage:] drawInRect:`. Here a bitmap
//! context is its guest pixel buffer, a CGImage is a host copy of the pixels
//! (as RGBA8), and drawing a UIImage presents it in the window.

use crate::{Cpu, Host};
use std::collections::HashMap;

pub struct Bitmap {
    pub data: u32,
    pub w: u32,
    pub h: u32,
    pub bits_per_component: u32,
    pub bytes_per_row: u32,
    pub info: u32,
}

pub struct Image {
    pub w: u32,
    pub h: u32,
    /// RGBA8, rows top to bottom.
    pub rgba: Vec<u8>,
    refs: u32,
}

#[derive(Default)]
pub struct Cg {
    pub contexts: HashMap<u32, Bitmap>,
    pub images: HashMap<u32, Image>,
    /// UIImage object -> CGImage handle.
    pub ui_images: HashMap<u32, u32>,
    next: u32,
    logged: bool,
}

/// Handles live in a range no guest pointer uses.
const HANDLE_BASE: u32 = 0xE800_0000;

impl Cg {
    fn handle(&mut self) -> u32 {
        self.next += 16;
        HANDLE_BASE + self.next
    }
}

/// Bitmap pixels -> RGBA8, per its CGBitmapInfo (alpha info in the low 5 bits,
/// byte order in bits 12-14).
fn to_rgba(h: &Host, b: &Bitmap) -> Vec<u8> {
    let mut out = vec![0u8; (b.w * b.h * 4) as usize];
    let alpha = b.info & 0x1F;
    let order = (b.info >> 12) & 7;
    let bpp = if b.bits_per_component == 5 { 16 } else { 32 };
    for y in 0..b.h {
        let row = b.data + y * b.bytes_per_row;
        for x in 0..b.w {
            let o = ((y * b.w + x) * 4) as usize;
            let (r, g, bl) = if bpp == 16 {
                let p = if order == 3 { (h.rd16(row + x * 2)).swap_bytes() } else { h.rd16(row + x * 2) } as u32;
                // xRGB1555
                let (r, g, bl) = ((p >> 10) & 31, (p >> 5) & 31, p & 31);
                (((r << 3) | (r >> 2)) as u8, ((g << 3) | (g >> 2)) as u8, ((bl << 3) | (bl >> 2)) as u8)
            } else {
                let w = h.rd32(row + x * 4);
                // As a 32-bit value: little-endian order (2) reverses the bytes.
                let v = if order == 2 { w } else { w.swap_bytes() };
                // v is now the pixel with its first component in the top byte.
                match alpha {
                    // First = alpha/skip first: ARGB / xRGB
                    2 | 4 | 6 => ((v >> 16) as u8, (v >> 8) as u8, v as u8),
                    // Last / skip last / none: RGBA / RGBx
                    _ => ((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8),
                }
            };
            out[o] = r;
            out[o + 1] = g;
            out[o + 2] = bl;
            out[o + 3] = 255;
        }
    }
    out
}

/// Draws a CGImage over the whole window and shows it.
pub fn present(h: &mut Host, img: u32) {
    let Some(i) = h.cg.images.get(&img) else { return };
    if h.gfx.is_none() {
        // Portrait 320 x 480 surface shown in the landscape window.
        let rot = if i.w < i.h { 90.0 } else { 0.0 };
        match crate::gfx::Gfx::new(rot) {
            Ok(g) => h.gfx = Some(g),
            Err(e) => {
                h.ui.log.push(format!("could not open the window: {e}"));
                return;
            }
        }
    }
    if h.gfx.as_ref().is_some_and(|g| g.movie_on) {
        // Under a movie the game's frames are neither shown nor counted.
        crate::threads::sleep(h, 0.01);
        return;
    }
    let (w, hh) = (i.w, i.h);
    let rgba = std::mem::take(&mut h.cg.images.get_mut(&img).unwrap().rgba);
    if let Some(g) = h.gfx.as_mut() {
        unsafe { g.present_pixels(&rgba, w, hh) };
    }
    if let Some(i) = h.cg.images.get_mut(&img) {
        i.rgba = rgba;
    }
    crate::uikit::after_present(h);
    // The game thread may never block (s3eDeviceYield(0)): let the main
    // thread poll window events once a frame.
    crate::threads::yield_now(h);
}

pub fn call(h: &mut Host, c: &mut Cpu, name: &str) -> bool {
    let a = c.r;
    let r0 = match name {
        "CGColorSpaceCreateDeviceRGB" => HANDLE_BASE,
        "CGColorSpaceRelease" | "CGContextRelease" | "CGDataProviderRelease" => {
            if name == "CGContextRelease" {
                h.cg.contexts.remove(&a[0]);
            }
            0
        }
        // (data, width, height, bitsPerComponent, bytesPerRow, space, info)
        "CGBitmapContextCreate" => {
            let sp = c.r[13];
            let (bpr, info) = (h.rd32(sp), h.rd32(sp + 8));
            let (w, hh, bpc) = (a[1], a[2], a[3]);
            let bpr = if bpr == 0 { w * if bpc == 5 { 2 } else { 4 } } else { bpr };
            let mut data = a[0];
            if data == 0 {
                let mut heap = std::mem::replace(&mut h.heap, crate::os::Heap::new(0, 0));
                data = heap.alloc(h, bpr * hh);
                h.heap = heap;
            }
            let id = h.cg.handle();
            if !h.cg.logged {
                h.cg.logged = true;
                h.ui.log.push(format!("CGBitmapContext {w}x{hh}, {bpc} bits per component, {bpr} bytes per row, info {info:#x}"));
            }
            h.cg.contexts.insert(id, Bitmap { data, w, h: hh, bits_per_component: bpc, bytes_per_row: bpr, info });
            id
        }
        "CGBitmapContextCreateImage" => match h.cg.contexts.get(&a[0]) {
            Some(b) => {
                let rgba = to_rgba(h, b);
                let (w, hh) = (b.w, b.h);
                let id = h.cg.handle();
                h.cg.images.insert(id, Image { w, h: hh, rgba, refs: 1 });
                id
            }
            None => 0,
        },
        "CGImageRelease" => {
            if let Some(i) = h.cg.images.get_mut(&a[0]) {
                i.refs = i.refs.saturating_sub(1);
                if i.refs == 0 {
                    h.cg.images.remove(&a[0]);
                }
            }
            0
        }
        "CGImageGetWidth" => h.cg.images.get(&a[0]).map_or(0, |i| i.w),
        "CGImageGetHeight" => h.cg.images.get(&a[0]).map_or(0, |i| i.h),
        _ => return false,
    };
    c.r[0] = r0;
    true
}

pub const NATIVE: &[&str] = &[
    "CGColorSpaceCreateDeviceRGB", "CGColorSpaceRelease", "CGContextRelease", "CGDataProviderRelease",
    "CGBitmapContextCreate", "CGBitmapContextCreateImage", "CGImageRelease", "CGImageGetWidth", "CGImageGetHeight",
];

/// A UIImage made from a CGImage keeps it alive.
pub fn retain_image(h: &mut Host, img: u32) {
    if let Some(i) = h.cg.images.get_mut(&img) {
        i.refs += 1;
    }
}
