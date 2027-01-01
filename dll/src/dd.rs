//! As much of DirectDraw 1 and 2 as the two games use: 16-bit surfaces in memory. What is drawn on the back buffer goes to our renderer.

use crate::d3d;
use crate::log;
use std::ffi::c_void;
use windows::Win32::Foundation::HWND;
use windows::core::GUID;

pub type Ptr = *mut c_void;
pub const OK: i32 = 0;
pub const NOT_SUPPORTED: i32 = 0x80004001u32 as i32;
const NO_INTERFACE: i32 = 0x80004002u32 as i32;
const NO_ATTACHED: i32 = 0x887600ffu32 as i32;

const CAPS_PRIMARY: u32 = 0x200;
const CAPS_COMPLEX: u32 = 8;
const CAPS_TEXTURE: u32 = 0x1000;

/// Stands where nothing was written by hand on the back buffer.
pub const KEY: u16 = 0xf81f;

#[repr(C)]
pub struct Surface {
    vt: *const c_void,
    pub refs: u32,
    pub caps: u32,
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u16>,
    /// Masks: red, green, blue, alpha.
    pub masks: [u32; 4],
    pub key: Option<u16>,
    back: *mut Surface,
    /// Of our renderer: 0 = none yet.
    pub texture: i32,
    pub dirty: bool,
    role: Role,
    read_only: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Role {
    Front,
    Back,
    Other,
}

#[repr(C)]
pub struct Object {
    pub vt: *const c_void,
    pub refs: u32,
    /// The surface a texture belongs to.
    pub of: *mut Surface,
}
pub fn object(vt: *const c_void, of: *mut Surface) -> Ptr {
    Box::into_raw(Box::new(Object { vt, refs: 1, of })).cast()
}

pub static mut HWND_: HWND = HWND(std::ptr::null_mut());
/// The game's own screen.
pub static mut MODE: (u32, u32) = (640, 480);

pub unsafe fn u32_at(p: Ptr, off: usize) -> u32 {
    ((p as usize + off) as *const u32).read_unaligned()
}
pub unsafe fn set(p: Ptr, off: usize, v: u32) {
    ((p as usize + off) as *mut u32).write_unaligned(v)
}

pub const M565: [u32; 4] = [0xf800, 0x7e0, 0x1f, 0];
pub unsafe fn format(d: Ptr, at: usize, m: [u32; 4]) {
    for (i, v) in [32, if m[3] != 0 { 0x41 } else { 0x40 }, 0, 16, m[0], m[1], m[2], m[3]].into_iter().enumerate() {
        set(d, at + i * 4, v);
    }
}
unsafe fn describe(d: Ptr, (w, h): (u32, u32), pixels: u32, caps: u32, masks: [u32; 4]) {
    for i in (4..0x6c).step_by(4) {
        set(d, i, 0);
    }
    set(d, 4, 0x100f); // caps, height, width, pitch, pixel format
    set(d, 8, h);
    set(d, 0xc, w);
    set(d, 0x10, w * 2);
    set(d, 0x24, pixels);
    format(d, 0x48, masks);
    set(d, 0x68, caps);
}

fn surface(w: u32, h: u32, caps: u32, masks: [u32; 4], role: Role) -> *mut Surface {
    // (some room below: the game may write a little too far)
    let pixels = vec![0u16; (w * (h + 8)) as usize];
    Box::into_raw(Box::new(Surface { vt: (&raw const SURFACE).cast(), refs: 1, caps, w, h, pixels, masks, key: None, back: std::ptr::null_mut(), texture: 0, dirty: true, role, read_only: false }))
}

// Every method that is not listed: a stub that takes the right number of arguments (they clean the stack) and leaves its name in the log.
#[macro_export]
macro_rules! stubs {
    ($($name:ident($($a:ident),*) = $v:expr;)*) => { $(pub unsafe extern "system" fn $name($($a: usize),*) -> i32 { $(let _ = $a;)* $crate::once(stringify!($name)); $v })* };
}
stubs! {
    no1(a) = NOT_SUPPORTED; no2(a, b) = NOT_SUPPORTED; no3(a, b, c) = NOT_SUPPORTED; no4(a, b, c, d) = NOT_SUPPORTED;
    no5(a, b, c, d, e) = NOT_SUPPORTED; no6(a, b, c, d, e, f) = NOT_SUPPORTED;
}
pub unsafe extern "system" fn ok1(_: usize) -> i32 { OK }
pub unsafe extern "system" fn ok2(_: usize, _: usize) -> i32 { OK }
pub unsafe extern "system" fn ok3(_: usize, _: usize, _: usize) -> i32 { OK }
pub unsafe extern "system" fn ok4(_: usize, _: usize, _: usize, _: usize) -> i32 { OK }
#[macro_export]
macro_rules! f { ($x:expr) => { $x as *const () }; }
#[repr(transparent)]
pub struct Table<const N: usize>(pub [*const (); N]);
unsafe impl<const N: usize> Sync for Table<N> {}

pub unsafe extern "system" fn add_ref(o: *mut Object) -> u32 {
    (*o).refs += 1;
    (*o).refs
}
pub unsafe extern "system" fn release(o: *mut Object) -> u32 {
    (*o).refs -= 1;
    let left = (*o).refs;
    if left == 0 {
        if !(*o).of.is_null() {
            surface_release((*o).of);
        }
        drop(Box::from_raw(o));
    }
    left
}

// IDirectDraw, IDirectDraw2 (its mode has two more arguments)

static DRAW: Table<23> = Table([
    f!(draw_query), f!(add_ref), f!(release), f!(ok1), f!(create_clipper), f!(create_palette), f!(create_surface), f!(no3), f!(enum_modes), f!(no5),
    f!(ok1), f!(get_caps), f!(get_mode), f!(no3), f!(no2), f!(ok2), f!(no2), f!(ok2), f!(no2), f!(restore_mode), f!(set_level), f!(set_mode), f!(ok3),
]);
static DRAW_2: Table<24> = Table([
    f!(draw_query), f!(add_ref), f!(release), f!(ok1), f!(create_clipper), f!(create_palette), f!(create_surface), f!(no3), f!(enum_modes), f!(no5),
    f!(ok1), f!(get_caps), f!(get_mode), f!(no3), f!(no2), f!(ok2), f!(no2), f!(ok2), f!(no2), f!(restore_mode), f!(set_level), f!(set_mode_2), f!(ok3), f!(memory),
]);

const DRAW_2_ID: GUID = GUID::from_u128(0xB3A6F3E0_2B43_11CF_A2DE_00AA00B93356);
const D3D_ID: GUID = GUID::from_u128(0x3BBA0080_2421_11CF_A31A_00AA00B93356);
const TEXTURE_ID: GUID = GUID::from_u128(0x2CDCD9E0_25A0_11CF_A31A_00AA00B93356);

unsafe extern "system" fn draw_query(o: *mut Object, id: *const GUID, out: *mut Ptr) -> i32 {
    *out = match *id {
        DRAW_2_ID => object((&raw const DRAW_2).cast(), std::ptr::null_mut()),
        D3D_ID => object(d3d::direct3d(), std::ptr::null_mut()),
        other => {
            log(&format!("DirectDraw: no interface {other:?}"));
            let _ = o;
            *out = std::ptr::null_mut();
            return NO_INTERFACE;
        }
    };
    OK
}
unsafe extern "system" fn create_clipper(_: Ptr, _: u32, out: *mut Ptr, _: Ptr) -> i32 {
    *out = object((&raw const CLIPPER).cast(), std::ptr::null_mut());
    OK
}
unsafe extern "system" fn create_palette(_: Ptr, _: u32, _: Ptr, out: *mut Ptr, _: Ptr) -> i32 {
    *out = object((&raw const PALETTE).cast(), std::ptr::null_mut());
    OK
}
unsafe extern "system" fn create_surface(_: Ptr, desc: Ptr, out: *mut *mut Surface, _: Ptr) -> i32 {
    let (flags, caps) = (u32_at(desc, 4), u32_at(desc, 0x68));
    let (mw, mh) = MODE;
    if caps & CAPS_PRIMARY != 0 {
        let s = surface(mw, mh, caps, M565, Role::Front);
        if caps & CAPS_COMPLEX != 0 {
            (*s).back = surface(mw, mh, 0x2004, M565, Role::Back);
            (&mut (*(*s).back).pixels).fill(KEY);
            log(&format!("screen {mw}x{mh}, {} buffer(s) behind it", u32_at(desc, 0x14)));
        }
        *out = s;
        return OK;
    }
    let (w, h) = (u32_at(desc, 0xc), u32_at(desc, 8));
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return 0x80070057u32 as i32;
    }
    let mut masks = M565;
    if flags & 0x1000 != 0 {
        masks = [0x58, 0x5c, 0x60, 0x64].map(|o| u32_at(desc, o));
        if u32_at(desc, 0x4c) & 1 == 0 {
            masks[3] = 0;
        }
        if u32_at(desc, 0x54) != 16 {
            crate::once(&format!("surface {w}x{h} of {} bits, flags {:x}", u32_at(desc, 0x54), u32_at(desc, 0x4c)));
        }
    }
    crate::once(&format!("surface {w}x{h}, caps {caps:x}, {masks:x?}"));
    *out = surface(w, h, caps, masks, Role::Other);
    OK
}
type ModeFn = unsafe extern "system" fn(Ptr, Ptr) -> i32;
unsafe extern "system" fn enum_modes(_: Ptr, _: u32, _: Ptr, ctx: Ptr, f: ModeFn) -> i32 {
    // ours first: a resolution of the game's settings that is not in the list is the first one
    for size in [crate::state().play_mode(), (640, 480), (320, 240)] {
        let mut d = [0u32; 27];
        d[0] = 0x6c;
        describe(d.as_mut_ptr().cast(), size, 0, 0, M565);
        if f(d.as_mut_ptr().cast(), ctx) == 0 {
            break;
        }
    }
    OK
}
unsafe extern "system" fn get_caps(_: Ptr, a: Ptr, b: Ptr) -> i32 {
    for p in [a, b] {
        if p.is_null() {
            continue;
        }
        let size = u32_at(p, 0).min(0x17c) as usize;
        for i in (4..size).step_by(4) {
            set(p, i, 0);
        }
        // 3D, blt, colour fill, colour key, flip, stretch...; windowed 3D, no mip-mapped ones
        set(p, 4, 0x1 | 0x40 | 0x200 | 0x400000 | 0x4000000 | 0x10000000);
        set(p, 8, 0x80000 | 0x200000);
        set(p, 0xc, 0x200 | 0x2000);
        set(p, 0x3c, 64 << 20);
        set(p, 0x40, 64 << 20);
        set(p, 0x5c, 0);
        set(p, 0x64, 0x1000 | 0x8000000 | 0x4000000 | 0x200 | 0x10 | 0x8 | 0x40 | 0x2000 | 0x4000);
    }
    OK
}
unsafe extern "system" fn memory(_: Ptr, _: Ptr, total: *mut u32, free: *mut u32) -> i32 {
    for p in [total, free] {
        if !p.is_null() {
            *p = 64 << 20;
        }
    }
    OK
}
unsafe extern "system" fn get_mode(_: Ptr, d: Ptr) -> i32 {
    describe(d, MODE, 0, 0, M565);
    OK
}
unsafe extern "system" fn set_level(_: Ptr, hwnd: HWND, flags: u32) -> i32 {
    log(&format!("window {:x}, level {flags:x}", hwnd.0 as usize));
    HWND_ = hwnd;
    if flags & 0x10 != 0 {
        crate::take_window(hwnd);
    }
    OK
}
unsafe extern "system" fn set_mode(_: Ptr, w: u32, h: u32, bits: u32) -> i32 {
    log(&format!("mode {w}x{h}, {bits} bits"));
    MODE = (w, h);
    crate::state().new_mode();
    OK
}
unsafe extern "system" fn set_mode_2(d: Ptr, w: u32, h: u32, bits: u32, _: u32, _: u32) -> i32 {
    set_mode(d, w, h, bits)
}
unsafe extern "system" fn restore_mode(_: Ptr) -> i32 {
    OK
}

// IDirectDrawSurface

static SURFACE: Table<36> = Table([
    f!(surface_query), f!(surface_add_ref), f!(surface_release), f!(ok2), f!(ok2), f!(blt), f!(no4), f!(blt_fast), f!(ok3), f!(no3), f!(no4), f!(flip), f!(attached), f!(ok2),
    f!(get_surface_caps), f!(no2), f!(no3), f!(get_dc), f!(ok2), f!(no3), f!(no2), f!(get_format), f!(get_desc), f!(no3), f!(ok1), f!(lock), f!(no2), f!(ok1), f!(ok2), f!(set_key),
    f!(no3), f!(ok2), f!(unlock), f!(no6), f!(no2), f!(no3),
]);

unsafe extern "system" fn surface_query(s: *mut Surface, id: *const GUID, out: *mut Ptr) -> i32 {
    if *id == TEXTURE_ID {
        (*s).refs += 1;
        *out = object(d3d::texture(), s);
    } else if d3d::is_device(&*id) {
        *out = object(d3d::device(), std::ptr::null_mut());
    } else {
        log(&format!("surface: no interface {:?}", *id));
        *out = std::ptr::null_mut();
        return NO_INTERFACE;
    }
    OK
}
unsafe extern "system" fn surface_add_ref(s: *mut Surface) -> u32 {
    (*s).refs += 1;
    (*s).refs
}
pub unsafe extern "system" fn surface_release(s: *mut Surface) -> u32 {
    (*s).refs -= 1;
    let left = (*s).refs;
    if left == 0 {
        if !(*s).back.is_null() {
            surface_release((*s).back);
        }
        if (*s).texture != 0 {
            crate::state().forget(s);
        }
        drop(Box::from_raw(s));
    }
    left
}
unsafe extern "system" fn attached(s: *mut Surface, _: Ptr, out: *mut *mut Surface) -> i32 {
    if (*s).back.is_null() {
        return NO_ATTACHED;
    }
    (*(*s).back).refs += 1;
    *out = (*s).back;
    OK
}
unsafe extern "system" fn get_surface_caps(s: *mut Surface, out: *mut u32) -> i32 {
    *out = (*s).caps;
    OK
}
unsafe extern "system" fn get_desc(s: *mut Surface, d: Ptr) -> i32 {
    describe(d, ((*s).w, (*s).h), 0, (*s).caps, (*s).masks);
    OK
}
unsafe extern "system" fn get_dc(_: *mut Surface, _: Ptr) -> i32 {
    crate::once("GetDC");
    NOT_SUPPORTED
}
unsafe extern "system" fn lock(s: *mut Surface, _: Ptr, d: Ptr, flags: u32, _: Ptr) -> i32 {
    let s = &mut *s;
    if s.role != Role::Other {
        crate::once(&format!("{:?} locked, flags {flags:x}", s.role));
        s.read_only = flags & 0x10 != 0;
        // (the game sees what is there, and what it changes is laid over; films write all of the front one)
        if s.role == Role::Back {
            crate::state().read_back(s);
        }
    }
    describe(d, (s.w, s.h), s.pixels.as_mut_ptr() as u32, s.caps, s.masks);
    OK
}
unsafe extern "system" fn unlock(s: *mut Surface, _: Ptr) -> i32 {
    let s = &mut *s;
    s.dirty = true;
    if s.role != Role::Other && !s.read_only {
        crate::state().by_hand(s, None);
    }
    OK
}
unsafe extern "system" fn flip(s: *mut Surface, _: Ptr, _: u32) -> i32 {
    if (*s).role == Role::Front {
        crate::state().show();
    }
    OK
}
unsafe extern "system" fn blt(d: *mut Surface, to: *const [i32; 4], from: *mut Surface, part: *const [i32; 4], flags: u32, fx: Ptr) -> i32 {
    let d = &mut *d;
    let (dw, dh) = (d.w as i32, d.h as i32);
    let to = to.as_ref().copied().unwrap_or([0, 0, dw, dh]);
    if flags & 0x400 != 0 {
        let to = [to[0].max(0), to[1].max(0), to[2].min(dw), to[3].min(dh)];
        let colour = u32_at(fx, 0x50) as u16;
        if d.role != Role::Other {
            crate::state().fill(d.role, to, colour);
            return OK;
        }
        for y in to[1]..to[3] {
            let row = (y * dw) as usize;
            if to[0] < to[2] {
                d.pixels[row + to[0] as usize..row + to[2] as usize].fill(colour);
            }
        }
        d.dirty = true;
        return OK;
    }
    if from.is_null() {
        crate::once(&format!("blt, flags {flags:x}"));
        return NOT_SUPPORTED;
    }
    let s = &mut *from;
    if s.role != Role::Other {
        crate::once(&format!("from {:?} to {:?}", s.role, d.role));
        crate::state().read_back(s);
    }
    let key = if flags & 0x8000 != 0 { s.key } else { None };
    let part = part.as_ref().copied().unwrap_or([0, 0, s.w as i32, s.h as i32]);
    let (tw, th) = (to[2] - to[0], to[3] - to[1]);
    if tw <= 0 || th <= 0 {
        return OK;
    }
    if d.role != Role::Other {
        d.pixels.fill(KEY);
    }
    for y in to[1].max(0)..to[3].min(dh) {
        let sy = part[1] + (y - to[1]) * (part[3] - part[1]) / th;
        if sy < 0 || sy >= s.h as i32 {
            continue;
        }
        for x in to[0].max(0)..to[2].min(dw) {
            let sx = part[0] + (x - to[0]) * (part[2] - part[0]) / tw;
            if sx >= 0 && sx < s.w as i32 {
                let p = s.pixels[(sy as u32 * s.w + sx as u32) as usize];
                if key != Some(p) {
                    d.pixels[(y * dw + x) as usize] = p;
                }
            }
        }
    }
    d.dirty = true;
    if d.role != Role::Other {
        crate::state().by_hand(d, Some(to));
    }
    OK
}
unsafe extern "system" fn blt_fast(d: *mut Surface, x: u32, y: u32, from: *mut Surface, part: *const [i32; 4], flags: u32) -> i32 {
    let Some(s) = from.as_ref() else { return NOT_SUPPORTED };
    let p = part.as_ref().copied().unwrap_or([0, 0, s.w as i32, s.h as i32]);
    let to = [x as i32, y as i32, x as i32 + p[2] - p[0], y as i32 + p[3] - p[1]];
    blt(d, &to, from, &p, if flags & 1 != 0 { 0x8000 } else { 0 }, std::ptr::null_mut())
}
unsafe extern "system" fn get_format(s: *mut Surface, f: Ptr) -> i32 {
    format(f, 0, (*s).masks);
    OK
}
unsafe extern "system" fn set_key(s: *mut Surface, flags: u32, key: Ptr) -> i32 {
    if flags & 8 != 0 {
        (*s).key = (!key.is_null()).then(|| u32_at(key, 0) as u16);
        (*s).dirty = true;
        if (*s).caps & CAPS_TEXTURE != 0 {
            crate::once(&format!("textures' key {:x?}", (*s).key));
        }
    }
    OK
}

// IDirectDrawPalette, IDirectDrawClipper

static PALETTE: Table<7> = Table([f!(no3), f!(add_ref), f!(release), f!(ok2), f!(no5), f!(ok4), f!(no5)]);
static CLIPPER: Table<9> = Table([f!(no3), f!(add_ref), f!(release), f!(no4), f!(no2), f!(ok3), f!(no2), f!(ok3), f!(ok3)]);

#[unsafe(no_mangle)]
unsafe extern "system" fn DirectDrawCreate(_: Ptr, out: *mut Ptr, _: Ptr) -> i32 {
    *out = object((&raw const DRAW).cast(), std::ptr::null_mut());
    OK
}
type DriverFn = unsafe extern "system" fn(Ptr, *const u8, *const u8, Ptr) -> i32;
#[unsafe(no_mangle)]
unsafe extern "system" fn DirectDrawEnumerateA(f: DriverFn, ctx: Ptr) -> i32 {
    f(std::ptr::null_mut(), c"Modern Renderer".as_ptr().cast(), c"display".as_ptr().cast(), ctx);
    OK
}
