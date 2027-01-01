//! Overboard's controls. The game keeps one key or one pad button for each control of a player; the first player has both here.
//! Codes: a key's DirectInput number, or 2000000h + n for the pad: 0 to 3 the stick or D-pad, 8 on the buttons.

use crate::game::{code, jump};
use crate::{get, log, put};
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyNameTextW;

const FILE: &str = "enhancedkeys.ini";
/// The players' sets, 14 controls each, and how many play.
const SETS: [usize; 2] = [0x4b6d3c, 0x4b6d74];
const PLAYERS: usize = 0x4b8498;
/// The set of the player being asked for; the first player's.
const ASKED: usize = 0x4b6e54;
const FIRST: usize = 0x4b6e58;
type Set = [u32; 14];

const fn button(n: u32) -> u32 {
    0x2000007 + n
}
const STICK: u32 = 0x2000000;
/// Pause, boost, slow down, left, right, fire left, fire right, (unused), weapon, map, sail, next weapon, one back, view.
const KEYS: Set = [0x1c, 0x9d, 0xd0, 0xcb, 0xcd, 0x33, 0x34, 0x0e, 0x24, 0x39, 0xc8, 0x25, 0x26, 0x0f];
const PAD: Set = [button(8), button(1), STICK + 1, STICK + 2, STICK + 3, button(11), button(12), 0x0e, button(3), button(10), STICK, button(6), button(5), button(4)];
/// In the menu's order.
pub const NAMES: [(usize, &str); 13] = [
    (10, "Sail"), (2, "Slow down"), (3, "Turn left"), (4, "Turn right"), (1, "Boost"), (5, "Fire left"), (6, "Fire right"),
    (8, "Weapon select"), (11, "Next weapon"), (12, "Previous weapon"), (9, "Map"), (13, "Change view"), (0, "Pause"),
];
/// Where the game asks whether a control is used, and which one it is.
const SITES: [(usize, usize); 14] = [
    (0x403a5a, 13), (0x418f94, 9), (0x422574, 0), (0x424529, 1), (0x42453f, 2), (0x424553, 3), (0x424567, 4),
    (0x42457b, 5), (0x42458f, 6), (0x4245a3, 10), (0x4245b7, 11), (0x4245cb, 12), (0x4245df, 8), (0x43e7fd, 9),
];

/// What the first player uses.
pub const BOTH: i32 = 0;
pub const KEYBOARD: i32 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    Pad(usize),
    Key(usize),
}

pub struct Controls {
    pub pad: Set,
    pub keys: Set,
    /// What we last gave the game.
    given: Option<(Set, bool)>,
}

fn list(s: &Set) -> String {
    s.map(|c| format!("{c:x}")).join(" ")
}
fn is_pad(c: u32) -> bool {
    c >> 24 == 2
}

impl Controls {
    pub fn load() -> Controls {
        let mut c = Controls { pad: PAD, keys: KEYS, given: None };
        for line in std::fs::read_to_string(FILE).unwrap_or_default().lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v: Vec<u32> = v.split_whitespace().filter_map(|x| u32::from_str_radix(x, 16).ok()).collect();
            let Ok(v) = Set::try_from(v) else { continue };
            match k.trim() {
                "pad" if (0..14).all(|i| i == 7 || is_pad(v[i])) => c.pad = v,
                "keys" if v.iter().all(|k| *k < 256) => c.keys = v,
                _ => {}
            }
        }
        c
    }
    pub fn save(&self) -> bool {
        std::fs::write(FILE, format!("pad = {}\r\nkeys = {}\r\n", list(&self.pad), list(&self.keys))).is_ok()
    }
    pub fn rows(&self) -> Vec<(Ask, &'static str, String)> {
        let pad = NAMES.iter().map(|(i, n)| (Ask::Pad(*i), *n, name(self.pad[*i])));
        pad.chain(NAMES.iter().map(|(i, n)| (Ask::Key(*i), *n, name(self.keys[*i])))).collect()
    }
    pub fn reset(&mut self, pad: bool) {
        if pad { self.pad = PAD } else { self.keys = KEYS }
    }
    /// The new button or key; what it did before gets the old one.
    pub fn bind(&mut self, ask: Ask, c: u32) {
        let (set, i) = match ask {
            Ask::Pad(i) => (&mut self.pad, i),
            Ask::Key(i) => (&mut self.keys, i),
        };
        let old = set[i];
        if let Some(j) = (0..14).find(|j| *j != i && set[*j] == c) {
            set[j] = old;
        }
        set[i] = c;
    }
    /// Between two pictures: the first player's set as chosen; what the game's own page has changed is taken over.
    pub unsafe fn give(&mut self, with: i32) {
        let now = get::<Set>(SETS[0]);
        let keys = with == KEYBOARD;
        if let Some((given, _)) = self.given.filter(|g| g.0 != now) {
            for i in (0..14).filter(|i| now[*i] != given[*i]) {
                if is_pad(now[i]) { self.pad[i] = now[i] } else if now[i] < 256 { self.keys[i] = now[i] }
            }
            log(&format!("the game's own page: {}", list(&now)));
            self.save();
        }
        let want = if keys { self.keys } else { self.pad };
        if want != now {
            put(SETS[0], want);
        }
        // the second player has what the first has not
        if self.given.map_or(keys, |g| g.1 != keys) {
            put(SETS[1], if keys { self.pad } else { self.keys });
        }
        self.given = Some((want, keys));
    }
    pub unsafe fn install() {
        for (at, control) in SITES {
            let old = (at + 5).wrapping_add(get::<usize>(at + 1));
            if get::<u8>(at) != 0xe8 || ![0x40a104, 0x40a768].contains(&old) {
                log(&format!("not what was expected at {at:x}"));
                continue;
            }
            let mut was = PAGE_PROTECTION_FLAGS(0);
            let _ = VirtualProtect(at as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
            // push ecx; push edx; push control; push old; push eax; call used; add esp, 12; pop edx; pop ecx; ret
            let new = code(64);
            put(new, [0x51u8, 0x52, 0x6a, control as u8, 0x68]);
            put(new + 5, old);
            put(new + 9, 0x50u8);
            jump(new + 10, 0xe8, used as *const () as usize);
            put(new + 15, [0x83u8, 0xc4, 12, 0x5a, 0x59, 0xc3]);
            jump(at, 0xe8, new);
        }
    }
}

/// One of the game's routines: what it is given and what it answers are in eax.
pub unsafe fn call(routine: usize, c: u32) -> u32 {
    let mut r = c;
    std::arch::asm!("call {f}", f = in(reg) routine, inout("eax") r, out("ecx") _, out("edx") _, out("st(0)") _, out("st(1)") _, out("st(2)") _, out("st(3)") _, out("st(4)") _, out("st(5)") _, out("st(6)") _, out("st(7)") _);
    r
}
unsafe extern "C" fn used(c: u32, routine: usize, control: usize) -> u32 {
    let s = crate::state();
    let mut r = call(routine, c);
    // (pause, map: only ever the first player's)
    let first = [0, 9].contains(&control) || get::<usize>(ASKED) == get::<usize>(FIRST);
    let alone = get::<u8>(PLAYERS) <= 1;
    if first && s.set.play_with != KEYBOARD && (alone && s.set.play_with == BOTH || control == 0) {
        r |= call(routine, s.controls.keys[control]);
    }
    r
}

/// What a button or key is called.
pub fn name(c: u32) -> String {
    if is_pad(c) {
        const B: [&str; 20] = [
            "Stick / D-pad up", "Stick / D-pad down", "Stick / D-pad left", "Stick / D-pad right", "", "", "", "",
            "A", "B", "X", "Y", "LB", "RB", "Select", "Start", "L3", "R3", "LT", "RT",
        ];
        return B.get((c & 0xffff) as usize).filter(|n| !n.is_empty()).map_or(format!("Button {:x}", c & 0xffff), |n| n.to_string());
    }
    match c {
        0x33 => return "Comma".into(),
        0x34 => return "Full stop".into(),
        _ => {}
    }
    let mut t = [0u16; 40];
    let n = unsafe { GetKeyNameTextW(((c & 0x7f) << 16 | (c >> 7 & 1) << 24) as i32, &mut t) };
    if n > 0 { String::from_utf16_lossy(&t[..n as usize]) } else { format!("Key {c:x}") }
}
