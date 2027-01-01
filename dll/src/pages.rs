//! The games' own option pages open ours; and the options of theirs that ours has: volumes, Overboard's sea.

use crate::controls::call;
use crate::game::{code, jump};
use crate::{get, log, put};
use windows::Win32::System::Memory::*;

/// A volume: its name in the menu, the game's byte, how many steps it has and how much each is there.
pub struct Volume {
    pub id: &'static str,
    pub name: &'static str,
    at: usize,
    pub steps: i32,
    each: u8,
    /// Takes 0 to 255 in eax.
    set: usize,
}
const OVERBOARD: [Volume; 2] = [
    Volume { id: "music", name: "Music", at: 0x4b8496, steps: 9, each: 26, set: 0x45278c },
    Volume { id: "effects", name: "Sound effects", at: 0x4b8495, steps: 9, each: 26, set: 0x452738 },
];
const POLICE: [Volume; 2] = [
    Volume { id: "music", name: "Music", at: 0x504fbc, steps: 8, each: 1, set: 0x4a805c },
    Volume { id: "effects", name: "Sound effects", at: 0x504fbb, steps: 8, each: 1, set: 0x4a9780 },
];
/// G-Police: the effects' volume once more, and what writes GPOLICE.CFG.
const EFFECTS: usize = 0x506fc8;
const SAVE: usize = 0x41e058;
/// Overboard: on or off.
pub const SEA: [(&str, &str, &[usize]); 3] =
    [("sea_surface", "Surface", &[0x4b847c]), ("sea_sky", "Sky in the water", &[0x4b8474, 0x4b8478]), ("sea_under", "Under water", &[0x4b8470])];

pub fn volumes(sails: bool) -> &'static [Volume; 2] {
    if sails { &OVERBOARD } else { &POLICE }
}
impl Volume {
    pub unsafe fn now(&self) -> i32 {
        ((get::<u8>(self.at) / self.each) as i32).min(self.steps)
    }
    pub unsafe fn change(&self, v: i32) {
        let v = v.clamp(0, self.steps);
        put(self.at, v as u8 * self.each);
        if self.each > 1 {
            call(self.set, v as u32 * self.each as u32);
        } else {
            // (as in a mission)
            let loud = v as u32 * 255 / 9;
            if self.id == "effects" {
                put(EFFECTS, loud);
            }
            call(self.set, loud);
        }
    }
}
/// Overboard writes ob.cfg when it ends.
pub unsafe fn save(sails: bool) {
    if !sails {
        call(SAVE, 1);
    }
}

/// G-Police: the screen that comes next, and those we have.
const NEXT: usize = 0x5055e4;
const SCREENS: [(u32, &str); 3] = [(6, "Sound"), (7, "Controls"), (0x14, "Graphics")];
const OPTIONS: u32 = 4;

pub unsafe fn install(sails: bool) {
    // pushfd; pushad; call ours; popad; popfd
    let around = |to: unsafe extern "C" fn()| {
        let new = code(64);
        put(new, [0x9cu8, 0x60]);
        jump(new + 2, 0xe8, to as usize);
        put(new + 7, [0x61u8, 0x9d]);
        new
    };
    let open = |at: usize, now: &[u8]| {
        let ok = std::slice::from_raw_parts(at as *const u8, now.len()) == now;
        if ok {
            let mut was = PAGE_PROTECTION_FLAGS(0);
            let _ = VirtualProtect(at as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
        } else {
            log(&format!("another page than expected at {at:x}"));
        }
        ok
    };
    if sails {
        // the pause menu's Options: ours, then on as if nothing had been chosen
        if open(0x4228b0, &[0xbf, 5, 0, 0, 0, 0x31, 0xc0]) {
            let new = around(paused);
            put(new + 9, [0x31u8, 0xc0]);
            jump(new + 11, 0xe8, 0x40964c);
            jump(new + 16, 0xe8, 0x4501b4);
            jump(new + 21, 0xe9, 0x422f74);
            jump(0x4228b0, 0xe9, new);
        }
        // the page of controls
        if open(0x410f64, &[0x53, 0x51, 0x56, 0x57, 0x55]) {
            let new = around(controls);
            put(new + 9, 0xc3u8);
            jump(0x410f64, 0xe9, new);
        }
    } else if open(0x42c374, &[0xa1, 0xe4, 0x55, 0x50, 0]) {
        let new = around(screen);
        put(new + 9, [0xa1u8, 0xe4, 0x55, 0x50, 0]);
        jump(new + 14, 0xe9, 0x42c379);
        jump(0x42c374, 0xe9, new);
    }
}
unsafe extern "C" fn paused() {
    crate::state().open("Graphics", false);
}
unsafe extern "C" fn controls() {
    crate::state().open("Controls", false);
}
unsafe extern "C" fn screen() {
    let next = get::<u32>(NEXT);
    if let Some((_, tab)) = SCREENS.iter().find(|s| s.0 == next) {
        if !crate::state().open(tab, true) {
            put(NEXT, OPTIONS);
        }
    }
}
