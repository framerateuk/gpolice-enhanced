//! Direct3D's first interfaces: a device that runs execute buffers, textures, viewports.

use crate::dd::*;
use crate::{f, log};
use windows::core::GUID;

const HAL: GUID = GUID::from_u128(0x84E63DE0_46AA_11CF_816F_0000C020156E);
pub fn is_device(id: &GUID) -> bool {
    *id == HAL
}
pub fn direct3d() -> *const std::ffi::c_void { (&raw const D3D).cast() }
pub fn device() -> *const std::ffi::c_void { (&raw const DEVICE).cast() }
pub fn texture() -> *const std::ffi::c_void { (&raw const TEXTURE).cast() }

static D3D: Table<9> = Table([f!(no3), f!(add_ref), f!(release), f!(ok2), f!(enum_devices), f!(no3), f!(material), f!(viewport), f!(no3)]);
static DEVICE: Table<22> = Table([
    f!(no3), f!(add_ref), f!(release), f!(ok4), f!(get_caps), f!(no3), f!(create_buffer), f!(ok2), f!(execute), f!(ok2), f!(ok2), f!(no4), f!(no4), f!(no3), f!(enum_formats),
    f!(matrix), f!(ok3), f!(no3), f!(ok2), f!(ok1), f!(ok1), f!(no2),
]);
static TEXTURE: Table<8> = Table([f!(no3), f!(add_ref), f!(release), f!(ok3), f!(get_handle), f!(ok3), f!(load), f!(ok1)]);
static VIEWPORT: Table<16> = Table([
    f!(no3), f!(add_ref), f!(release), f!(ok2), f!(no2), f!(ok2), f!(no5), f!(no3), f!(ok2), f!(no3), f!(ok2), f!(no3), f!(clear), f!(ok2), f!(ok2), f!(no4),
]);
static MATERIAL: Table<9> = Table([f!(no3), f!(add_ref), f!(release), f!(ok2), f!(ok2), f!(ok2), f!(get_handle_any), f!(ok1), f!(ok1)]);
static BUFFER: Table<10> = Table([f!(no3), f!(add_ref), f!(buffer_release), f!(ok3), f!(buffer_lock), f!(ok1), f!(set_data), f!(get_data), f!(no5), f!(ok2)]);

/// D3DDEVICEDESC: what a good card of 1997 could do.
unsafe fn describe(d: Ptr) {
    for i in (4..0xac).step_by(4) {
        set(d, i, 0);
    }
    set(d, 4, 0x7ff);
    set(d, 8, 2); // RGB
    set(d, 0xc, 0x1 | 0x10 | 0x40 | 0x100 | 0x200);
    set(d, 0x10, 8);
    set(d, 0x14, 1);
    set(d, 0x18, 1);
    set(d, 0x1c, 16);
    for at in [0x2c, 0x64] {
        for (i, v) in [56, 0x72, 0x1b1, 0xff, 0x1fff, 0x1fff, 0xff, 0xc528a, 0xf, 0x3, 0xff, 0x7, 32, 32].into_iter().enumerate() {
            set(d, at + i * 4, v);
        }
    }
    set(d, 0x9c, 0x400 | 0x100); // 16 or 32 bits
    set(d, 0xa0, 0x400);
    set(d, 0xa4, 0);
    set(d, 0xa8, 65535);
}
type DeviceFn = unsafe extern "system" fn(*const GUID, *const u8, *const u8, Ptr, Ptr, Ptr) -> i32;
unsafe extern "system" fn enum_devices(_: Ptr, f: DeviceFn, ctx: Ptr) -> i32 {
    let (mut hal, mut hel) = ([0u32; 51], [0u32; 51]);
    (hal[0], hel[0]) = (0xac, 0xac);
    describe(hal.as_mut_ptr().cast());
    f(&HAL, c"Modern Renderer".as_ptr().cast(), c"Direct3D HAL".as_ptr().cast(), hal.as_mut_ptr().cast(), hel.as_mut_ptr().cast(), ctx);
    OK
}
unsafe extern "system" fn get_caps(_: Ptr, a: Ptr, _: Ptr) -> i32 {
    if !a.is_null() {
        describe(a);
    }
    OK
}
unsafe extern "system" fn viewport(_: Ptr, out: *mut Ptr, _: Ptr) -> i32 {
    *out = object((&raw const VIEWPORT).cast(), std::ptr::null_mut());
    OK
}
unsafe extern "system" fn material(_: Ptr, out: *mut Ptr, _: Ptr) -> i32 {
    *out = object((&raw const MATERIAL).cast(), std::ptr::null_mut());
    OK
}
unsafe extern "system" fn matrix(_: Ptr, out: *mut u32) -> i32 {
    *out = 1;
    OK
}
/// The viewport's background: black.
unsafe extern "system" fn clear(_: Ptr, _: u32, _: Ptr, flags: u32) -> i32 {
    if flags & 1 != 0 {
        let (w, h) = MODE;
        crate::state().fill(Role::Back, [0, 0, w as i32, h as i32], 0);
    }
    OK
}
type FormatFn = unsafe extern "system" fn(Ptr, Ptr) -> i32;
unsafe extern "system" fn enum_formats(_: Ptr, f: FormatFn, ctx: Ptr) -> i32 {
    for m in [[0x7c00, 0x3e0, 0x1f, 0], M565, [0x7c00, 0x3e0, 0x1f, 0x8000], [0xf00, 0xf0, 0xf, 0xf000]] {
        let mut d = [0u32; 27];
        (d[0], d[1], d[26]) = (0x6c, 0x1001, 0x1000);
        format(d.as_mut_ptr().cast(), 0x48, m);
        if f(d.as_mut_ptr().cast(), ctx) == 0 {
            break;
        }
    }
    OK
}

// textures

unsafe extern "system" fn get_handle(t: *mut Object, _: Ptr, out: *mut u32) -> i32 {
    *out = crate::state().handle((*t).of) as u32;
    OK
}
unsafe extern "system" fn get_handle_any(_: Ptr, _: Ptr, out: *mut u32) -> i32 {
    *out = 1;
    OK
}
unsafe extern "system" fn load(t: *mut Object, from: *mut Object) -> i32 {
    let (d, s) = (&mut *(*t).of, &*(*from).of);
    if (d.w, d.h) != (s.w, s.h) || d.masks != s.masks {
        crate::once(&format!("load {}x{} {:x?} into {}x{} {:x?}", s.w, s.h, s.masks, d.w, d.h, d.masks));
    }
    if (d.w, d.h) == (s.w, s.h) {
        d.pixels.copy_from_slice(&s.pixels);
        d.dirty = true;
        if s.key.is_some() {
            d.key = s.key;
        }
    }
    OK
}

// execute buffers

#[repr(C)]
struct Buffer {
    vt: *const std::ffi::c_void,
    refs: u32,
    data: Vec<u32>,
    /// D3DEXECUTEDATA.
    about: [u32; 12],
}
unsafe extern "system" fn create_buffer(_: Ptr, desc: Ptr, out: *mut Ptr, _: Ptr) -> i32 {
    // D3DEXECUTEBUFFERDESC: size, flags, caps, buffer size, data
    let size = u32_at(desc, 0xc);
    log(&format!("execute buffer of {size} bytes"));
    *out = Box::into_raw(Box::new(Buffer { vt: (&raw const BUFFER).cast(), refs: 1, data: vec![0; size as usize / 4 + 1024], about: [0; 12] })).cast();
    OK
}
unsafe extern "system" fn buffer_release(b: *mut Buffer) -> u32 {
    (*b).refs -= 1;
    let left = (*b).refs;
    if left == 0 {
        drop(Box::from_raw(b));
    }
    left
}
unsafe extern "system" fn buffer_lock(b: *mut Buffer, d: Ptr) -> i32 {
    set(d, 4, 7);
    set(d, 0xc, ((*b).data.len() * 4) as u32 - 4096);
    set(d, 0x10, (*b).data.as_mut_ptr() as u32);
    OK
}
unsafe extern "system" fn set_data(b: *mut Buffer, d: *const [u32; 12]) -> i32 {
    (*b).about = d.read_unaligned();
    OK
}
unsafe extern "system" fn get_data(b: *mut Buffer, d: *mut [u32; 12]) -> i32 {
    d.write_unaligned((*b).about);
    OK
}

/// D3DTLVERTEX
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
    pub colour: u32,
    pub more: u32,
    pub u: f32,
    pub v: f32,
}

unsafe extern "system" fn execute(_: Ptr, b: *mut Buffer, _: Ptr, _: u32) -> i32 {
    let b = &*b;
    let base = b.data.as_ptr() as usize;
    let [_, first, count, at, len, ..] = b.about;
    let corners = std::slice::from_raw_parts((base + first as usize) as *const Corner, count as usize);
    let s = crate::state();
    let (mut p, end) = (base + at as usize, base + (at + len) as usize);
    let half = |p: usize| (p as *const u16).read_unaligned();
    let word = |p: usize| (p as *const u32).read_unaligned();
    let get = |i: u16| corners.get(i as usize);
    while p + 4 <= end {
        let (op, size, n) = (*(p as *const u8), *((p + 1) as *const u8) as usize, half(p + 2));
        p += 4;
        if p + size * n as usize > end + 64 {
            crate::once(&format!("execute buffer: {op} of {size} x {n} beyond its end"));
            break;
        }
        match op {
            1 => {
                for i in 0..n as usize {
                    let (m, a) = (half(p + i * size), half(p + i * size + 2));
                    (a..a.saturating_add(m)).filter_map(get).for_each(|c| s.point(c));
                }
            }
            2 => {
                for i in 0..n as usize {
                    if let (Some(a), Some(b)) = (get(half(p + i * size)), get(half(p + i * size + 2))) {
                        s.line(a, b);
                    }
                }
            }
            3 => {
                for i in 0..n as usize {
                    let q = p + i * size;
                    if let (Some(a), Some(b), Some(c)) = (get(half(q)), get(half(q + 2)), get(half(q + 4))) {
                        s.triangle([a, b, c]);
                    }
                }
            }
            8 => {
                for i in 0..n as usize {
                    s.render_state(word(p + i * size), word(p + i * size + 4));
                }
            }
            // (corners are finished ones, always: nothing to work out)
            9 => {}
            11 => break,
            _ => crate::once(&format!("execute buffer: instruction {op}")),
        }
        p += size * n as usize;
    }
    OK
}
