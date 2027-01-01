//! DirectInput's keyboard, as the game reads it: a test run's keys go in here, and keys that closed our menu stay out.

use crate::dd::Ptr;
use crate::{get, log, put};
use windows::Win32::System::Memory::*;
use windows::core::GUID;

const KEYBOARD: GUID = GUID::from_u128(0x6F1D2B61_D5A0_11CF_BFC7_444553540000);
type Create = unsafe extern "system" fn(usize, u32, *mut usize, usize) -> i32;
type Device = unsafe extern "system" fn(usize, *const GUID, *mut usize, usize) -> i32;
type State = unsafe extern "system" fn(usize, u32, *mut u8) -> i32;
type Data = unsafe extern "system" fn(usize, u32, *mut [u32; 4], *mut u32, u32) -> i32;

static mut OLD: [usize; 5] = [0; 5];
static mut BOARD: usize = 0;
/// Scancodes a test run holds down, and the changes the game has not been told of.
static mut HELD: [bool; 256] = [false; 256];
static mut NEWS: Vec<(u8, bool)> = Vec::new();
/// Until then keys are not the game's.
static mut BLOCK: Option<std::time::Instant> = None;

pub unsafe fn press(scan: u8, down: bool) {
    HELD[scan as usize] = down;
    NEWS.push((scan, down));
}
pub unsafe fn block() {
    BLOCK = Some(std::time::Instant::now() + std::time::Duration::from_millis(150));
}

unsafe fn swap(at: usize, to: usize) -> usize {
    let mut was = PAGE_PROTECTION_FLAGS(0);
    let _ = VirtualProtect(at as *const _, 4, PAGE_EXECUTE_READWRITE, &mut was);
    let old = get(at);
    put(at, to);
    let _ = VirtualProtect(at as *const _, 4, was, &mut was);
    old
}
/// `import`: the program's DirectInputCreateA.
pub unsafe fn install(import: usize) {
    OLD[0] = swap(import, create as *const () as usize);
}
unsafe extern "system" fn create(a: usize, b: u32, out: *mut usize, c: usize) -> i32 {
    let r = std::mem::transmute::<usize, Create>(OLD[0])(a, b, out, c);
    if r >= 0 && OLD[1] == 0 {
        OLD[1] = swap(get::<usize>(*out) + 0xc, device as *const () as usize);
    }
    r
}
unsafe extern "system" fn device(this: usize, id: *const GUID, out: *mut usize, outer: usize) -> i32 {
    let r = std::mem::transmute::<usize, Device>(OLD[1])(this, id, out, outer);
    if r >= 0 && *id == KEYBOARD {
        BOARD = *out;
        if OLD[2] == 0 {
            let table = get::<usize>(*out);
            OLD[2] = swap(table + 0x24, state as *const () as usize);
            OLD[3] = swap(table + 0x28, data as *const () as usize);
            OLD[4] = swap(table + 0x1c, acquire as *const () as usize);
            log("keyboard");
        }
    }
    r
}
/// The game gives its keyboard up for good when this fails, as it does while another window is in front.
unsafe extern "system" fn acquire(this: usize) -> i32 {
    let r = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> i32>(OLD[4])(this);
    if this == BOARD { r.max(0) } else { r }
}
unsafe extern "system" fn state(this: usize, n: u32, to: *mut u8) -> i32 {
    let mut r = std::mem::transmute::<usize, State>(OLD[2])(this, n, to);
    if n == 256 {
        let keys = std::slice::from_raw_parts_mut(to, 256);
        if crate::state().testing() {
            (0..256).for_each(|i| keys[i] = if HELD[i] { 0x80 } else { 0 });
            r = 0;
        } else if r >= 0 && BLOCK.is_some_and(|t| std::time::Instant::now() < t) {
            keys.fill(0);
        }
    }
    r
}
unsafe extern "system" fn data(this: usize, size: u32, to: *mut [u32; 4], n: *mut u32, flags: u32) -> i32 {
    let room = *n as usize;
    let mut r = std::mem::transmute::<usize, Data>(OLD[3])(this, size, to, n, flags);
    if this == BOARD {
        if r < 0 && !crate::state().testing() {
            acquire(this);
            *n = room as u32;
            r = std::mem::transmute::<usize, Data>(OLD[3])(this, size, to, n, flags);
        }
        if crate::state().testing() {
            crate::once(&format!("keyboard's data: {size} bytes, {room} at most, flags {flags:x}"));
            let many = NEWS.len().min(room);
            for (i, (k, down)) in NEWS.drain(..many).enumerate() {
                if !to.is_null() {
                    *to.add(i) = [k as u32, if down { 0x80 } else { 0 }, windows::Win32::System::SystemInformation::GetTickCount(), i as u32];
                }
            }
            *n = many as u32;
            r = 0;
        } else if BLOCK.is_some_and(|t| std::time::Instant::now() < t) {
            *n = 0;
        }
    }
    r
}
