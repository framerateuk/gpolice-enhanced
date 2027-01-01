//! G-Police's controls: our own reading of the pad, with a choice of layouts, and the game's keys beside it at any time.
//! The game's flight routine ends with what is wanted as bits and, for stick and throttle, as numbers; we give it both.

use crate::controls::Ask;
use crate::game::{code, jump};
use crate::{get, log, put};
use windows::Win32::System::Memory::*;

const FILE: &str = "enhancedkeys.ini";
/// The game's way of control (keyboard, mouse, joystick), now and as its options page has it.
const METHOD: usize = 0x5324b8;
const CHOSEN: usize = 0x506d14;
const KEYBOARD: u32 = 0xe0;
const JOYSTICK: u32 = 0xe2;
/// The keyboard's 14 keys; the page's copy; where those in use are.
const KEYS_AT: usize = 0x52cd80;
const PAGE: usize = 0x52cdb8;
const IN_USE: usize = 0x500980;
/// By key: bit 0 held, bit 1 pressed and not yet seen to.
const STATE: usize = 0x53bd08;
/// 2: back from the pause menu, its button still held.
const PAUSED: usize = 0x50afb4;
const BEFORE: usize = 0x50aff4;
const X: usize = 0x50afb8;
const Y: usize = 0x50afbc;
const THROTTLE: usize = 0x50afc0;
/// 1: steer by X and Y; 4, 8, 16, 32: look up, right, down, left.
const STICK: usize = 0x50afd0;
/// 1: thrust by THROTTLE.
const ANALOGUE: usize = 0x5324bc;
const REST: usize = 0x5052d0;

const FIRE: u32 = 0x10;
const PAUSE: u32 = 0x800;
const AHEAD: u32 = 0x100;
const BACK: u32 = 0x20;
const BRAKE: u32 = 4;
/// What the 14 keys do: nose down, up, left, right, fire, thrust, back, airbrake, scan, climb, descend, view, weapon, weapon.
const BITS: [u32; 14] = [0x400, 0x1000, 1, 2, FIRE, AHEAD, BACK, BRAKE, 0x80, 0x40, 8, 0x2000, 0x8000, 0x10000];
/// Those the game itself reports as pressed.
const TOLD: [usize; 9] = [0, 1, 2, 3, 4, 6, 7, 8, 11];
pub const KEY_NAMES: [&str; 14] = [
    "Nose down", "Nose up", "Turn left", "Turn right", "Fire", "Thrust forward", "Thrust back", "Airbrake", "Scan", "Climb", "Descend",
    "Change view", "Next weapon", "Previous weapon",
];
/// The pad's buttons: thrust, back, then the keys' from fire on, then looking.
pub const BUTTON_NAMES: [&str; 14] = [
    "Thrust forward", "Thrust back", "Fire", "Airbrake", "Scan", "Climb", "Descend", "Change view", "Next weapon", "Previous weapon",
    "Look up", "Look down", "Look left", "Look right",
];
const BUTTON_BITS: [u32; 10] = [0, 0, FIRE, BRAKE, 0x80, 0x40, 8, 0x2000, 0x8000, 0x10000];
type Buttons = [u32; 14];

const UP: u32 = 1;
const DOWN: u32 = 2;
const LEFT: u32 = 4;
const RIGHT: u32 = 8;
const LB: u32 = 0x100;
const RB: u32 = 0x200;
const A: u32 = 0x1000;
const B: u32 = 0x2000;
const XB: u32 = 0x4000;
const YB: u32 = 0x8000;
const LT: u32 = 0x10000;
const RT: u32 = 0x20000;

/// Name, buttons, the stick that flies (1: right), what the other one does, and about it.
pub const SCHEMES: [(&str, Buttons, i32, i32, &str); 4] = [
    ("Standard", [RT, LT, A, B, RB, 0, 0, YB, LB, XB, UP, DOWN, LEFT, RIGHT], 0, 0, "Left stick flies, right stick climbs and descends, RT and LT are the thrust, A fires."),
    ("Trigger fire", [RB, LB, RT, LT, B, 0, 0, YB, XB, A, UP, DOWN, LEFT, RIGHT], 0, 0, "Left stick flies, right stick climbs and descends, RT fires, LT is the airbrake, RB and LB are the thrust."),
    ("Twin stick", [0, 0, RT, LT, B, RB, LB, YB, XB, A, UP, DOWN, LEFT, RIGHT], 1, 1, "Right stick flies and aims, left stick is the thrust, RT fires, LT is the airbrake, RB and LB climb and descend."),
    ("Twin stick, left-handed", [0, 0, RT, LT, B, RB, LB, YB, XB, A, UP, DOWN, LEFT, RIGHT], 0, 1, "Left stick flies and aims, right stick is the thrust, RT fires, LT is the airbrake, RB and LB climb and descend."),
];
pub const OWN: i32 = SCHEMES.len() as i32;
pub const STICKS: [&str; 2] = ["Left stick", "Right stick"];
pub const OTHER: [&str; 4] = ["Climb and descend", "Thrust", "Look around", "Nothing"];

pub struct Flight {
    own: Buttons,
    keys: [u32; 14],
    /// The file had keys.
    kept: bool,
    /// The game's table as we last saw it.
    seen: Option<[u32; 14]>,
    /// The stick, the triggers were used last, not the keys.
    steers: bool,
    thrusts: bool,
    /// Fire and pause count again once they have been let go.
    wait: bool,
}

pub fn about(scheme: i32) -> &'static str {
    SCHEMES.get(scheme as usize).map_or("Your own sticks and buttons, as set below.", |s| s.4)
}
pub fn name(buttons: u32) -> String {
    const N: [(u32, &str); 14] = [
        (A, "A"), (B, "B"), (XB, "X"), (YB, "Y"), (LB, "LB"), (RB, "RB"), (LT, "LT"), (RT, "RT"), (UP, "D-pad up"), (DOWN, "D-pad down"),
        (LEFT, "D-pad left"), (RIGHT, "D-pad right"), (0x40, "L3"), (0x80, "R3"),
    ];
    let all: Vec<&str> = N.iter().filter(|n| buttons & n.0 != 0).map(|n| n.1).collect();
    if all.is_empty() { "None".into() } else { all.join(", ") }
}

impl Flight {
    pub fn load() -> Flight {
        let mut f = Flight { own: SCHEMES[0].1, keys: [0; 14], kept: false, seen: None, steers: true, thrusts: true, wait: false };
        for line in std::fs::read_to_string(FILE).unwrap_or_default().lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v: Vec<u32> = v.split_whitespace().filter_map(|x| u32::from_str_radix(x, 16).ok()).collect();
            let Ok(v) = <[u32; 14]>::try_from(v) else { continue };
            match k.trim() {
                "buttons" => f.own = v,
                "keys" if v.iter().all(|k| (1..256).contains(k)) => (f.keys, f.kept) = (v, true),
                _ => {}
            }
        }
        f
    }
    pub fn save(&self) -> bool {
        let list = |s: &[u32; 14]| s.map(|c| format!("{c:x}")).join(" ");
        let mut t = format!("buttons = {}\r\n", list(&self.own));
        if self.seen.is_some() || self.kept {
            t += &format!("keys = {}\r\n", list(&self.keys));
        }
        std::fs::write(FILE, t).is_ok()
    }
    fn buttons(&self, scheme: i32) -> &Buttons {
        SCHEMES.get(scheme as usize).map_or(&self.own, |s| &s.1)
    }
    pub fn rows(&self, scheme: i32) -> Vec<(Ask, &'static str, String)> {
        let b = self.buttons(scheme);
        let pad = (0..14).map(|i| (Ask::Pad(i), BUTTON_NAMES[i], name(b[i])));
        pad.chain((0..14).map(|i| (Ask::Key(i), KEY_NAMES[i], crate::controls::name(self.keys[i])))).collect()
    }
    /// The layout in use becomes the player's own.
    pub fn take(&mut self, scheme: i32) {
        self.own = *self.buttons(scheme);
    }
    /// What it did before gets the old one.
    pub unsafe fn bind(&mut self, ask: Ask, c: u32) {
        let (set, i) = match ask {
            Ask::Pad(i) => (&mut self.own, i),
            Ask::Key(i) => (&mut self.keys, i),
        };
        let old = set[i];
        if let Some(j) = (0..14).find(|j| *j != i && set[*j] == c) {
            set[j] = old;
        }
        set[i] = c;
        if let Ask::Key(_) = ask {
            self.write();
        }
    }
    /// The keys README.TXT of 1997 has.
    pub unsafe fn usual_keys(&mut self) {
        self.keys = [0xc8, 0xd0, 0xcb, 0xcd, 0x1d, 0x36, 0x9d, 0x38, 0x2e, 0x1f, 0x2d, 0x39, 0x1e, 0x2c];
        self.write();
    }
    unsafe fn write(&mut self) {
        put(KEYS_AT, self.keys);
        if get::<u32>(CHOSEN) == KEYBOARD {
            put(PAGE, self.keys);
            put(get::<usize>(IN_USE), self.keys);
        }
        self.seen = Some(self.keys);
    }
    /// Between two pictures: our keys to the game, or those its own page has changed to us.
    pub unsafe fn give(&mut self) {
        let now = get::<[u32; 14]>(KEYS_AT);
        if now.contains(&0) || self.seen == Some(now) {
            return;
        }
        if self.seen.is_none() && self.kept {
            return self.write();
        }
        log(&format!("the game's keys: {now:x?}"));
        let changed = self.seen.is_some();
        (self.keys, self.seen) = (now, Some(now));
        if changed {
            self.save();
        }
    }
    pub unsafe fn install() {
        let (read, end) = (0x468825, 0x468d6e);
        if get::<u8>(read) != 0xe8 || get::<[u8; 5]>(end) != [0xf6, 0xc5, 1, 0x74, 8] {
            return log("not the flight controls that were expected");
        }
        let mut was = PAGE_PROTECTION_FLAGS(0);
        let _ = VirtualProtect(read as *const _, 0x600, PAGE_EXECUTE_READWRITE, &mut was);
        // the game's own reading: nothing (pushad; push edx; call nothing; pop edx; popad; xor eax, eax; ret)
        let new = code(64);
        put(new, [0x60u8, 0x52]);
        jump(new + 2, 0xe8, nothing as *const () as usize);
        put(new + 7, [0x5au8, 0x61, 0x31, 0xc0, 0xc3]);
        jump(read, 0xe8, new);
        // pushfd; pushad; push ecx; call fly; add esp, 4; mov [esp+18h], eax (ecx); popad; popfd; jmp on
        let new = code(64);
        put(new, [0x9cu8, 0x60, 0x51]);
        jump(new + 3, 0xe8, fly as *const () as usize);
        put(new + 8, [0x83u8, 0xc4, 4, 0x89, 0x44, 0x24, 0x18, 0x61, 0x9d]);
        jump(new + 17, 0xe9, 0x468d7b);
        jump(end, 0xe9, new);
    }
}

/// A stick at rest.
unsafe extern "C" fn nothing(at: *mut u32) {
    std::ptr::write_bytes(at, 0, 7);
    *at.add(7) = 0xffff;
    // (with no button the game forgets this at once)
    if get::<u32>(PAUSED) == 2 {
        crate::state().flight.wait = true;
    }
}

unsafe extern "C" fn fly(game: u32) -> u32 {
    let s = crate::state();
    let (b, [lx, ly, rx, ry], triggers) = s.pads.state();
    let f = &mut s.flight;
    let l = *f.buttons(s.set.scheme);
    let method = get::<u32>(METHOD);

    // the keys: the game has read them itself, unless it believes in a joystick
    let mut keys = game;
    if method == JOYSTICK {
        keys &= PAUSE;
        for (k, bit) in f.keys.iter().zip(BITS) {
            if get::<u8>(STATE + (*k & 0xff) as usize) & 1 != 0 {
                keys |= bit;
            }
        }
    }
    if keys & AHEAD != 0 && keys & BACK != 0 {
        keys |= BRAKE;
    }

    // the pad
    let rest = s.set.rest_zone.clamp(0, 90) as f32 / 100.0;
    let bent = |v: f32| ((v.abs() - rest) / (1.0 - rest)).clamp(0.0, 1.0).copysign(v);
    let (fx, fy, ox, oy) = if s.set.fly_right != 0 { (rx, ry, lx, ly) } else { (lx, ly, rx, ry) };
    let held = |i: usize| b & l[i] != 0;
    let pulled = |i: usize| {
        let mut v = if b & l[i] & 0xffff != 0 { 1f32 } else { 0.0 };
        for (bit, t) in [(LT, triggers[0]), (RT, triggers[1])] {
            if l[i] & bit != 0 {
                v = v.max((t as f32 - 8.0) / 247.0);
            }
        }
        v
    };
    let (mut x, mut y) = (bent(fx), -bent(fy));
    if s.set.invert != 0 {
        y = -y;
    }
    let mut ahead = pulled(0) - pulled(1);
    let mut pad = if b & 0x10 != 0 { PAUSE } else { 0 };
    for i in 2..10 {
        if held(i) {
            pad |= BUTTON_BITS[i];
        }
    }
    let mut look = [held(10), held(13), held(11), held(12)];
    match s.set.fly_other {
        0 if oy > 0.5 => pad |= 0x40,
        0 if oy < -0.5 => pad |= 8,
        1 => ahead += bent(oy),
        2 => {
            for (l, on) in look.iter_mut().zip([oy > 0.5, ox > 0.5, oy < -0.5, ox < -0.5]) {
                *l |= on;
            }
        }
        _ => {}
    }
    let mut ahead = ahead.clamp(-1.0, 1.0);
    // the pause menu: always A, and the D-pad or the left stick
    if get::<u32>(PAUSED) == 1 {
        let on = |v: bool, bit: u32| if v { bit } else { 0 };
        pad = pad & PAUSE | on(b & A != 0, FIRE);
        (x, y) = (bent(lx), -bent(ly));
        x = if b & LEFT != 0 { -1.0 } else if b & RIGHT != 0 { 1.0 } else { x };
        y = if b & UP != 0 { -1.0 } else if b & DOWN != 0 { 1.0 } else { y };
        ahead = 0.0;
        look = [false; 4];
    }
    if x < 0.0 { pad |= 1 }
    if x > 0.0 { pad |= 2 }
    if y < 0.0 { pad |= 0x400 }
    if y > 0.0 { pad |= 0x1000 }

    // whichever was used last steers and sets the thrust
    if x != 0.0 || y != 0.0 {
        f.steers = true;
    } else if keys & 0x1403 != 0 {
        f.steers = false;
    }
    if ahead != 0.0 {
        f.thrusts = true;
    } else if keys & (AHEAD | BACK) != 0 {
        f.thrusts = false;
    }
    put(THROTTLE, -ahead);
    put(ANALOGUE, f.thrusts as u32);
    let look = look.iter().enumerate().map(|(i, on)| (*on as u32) << (i + 2)).sum::<u32>();
    if [KEYBOARD, JOYSTICK].contains(&method) || x != 0.0 || y != 0.0 {
        if !f.steers {
            let way = |less: u32, more: u32| (keys & more != 0) as i32 as f32 - (keys & less != 0) as i32 as f32;
            (x, y) = (way(1, 2), way(0x400, 0x1000));
        }
        // (the game takes its own dead zone off again)
        let zone = get::<f32>(REST);
        let out = |v: f32| if v == 0.0 { 0.0 } else { (zone + v.abs() * (1.0 - zone)).copysign(v) };
        put(X, out(x));
        put(Y, out(y));
        put(STICK, f.steers as u32 | look);
    } else {
        put(STICK, get::<u32>(STICK) | look);
    }

    let mut all = keys | pad;
    f.wait |= get::<u32>(PAUSED) == 2;
    if f.wait {
        f.wait = all & (FIRE | PAUSE) != 0 || b & A != 0;
        // (nor does A do anything else)
        all = (keys | pad & 0x1403) & !(FIRE | PAUSE);
    }
    // what the game has not noticed by itself
    let new = all & !get::<u32>(BEFORE) & if method == JOYSTICK { !0 } else { !game };
    for i in TOLD {
        if new & BITS[i] != 0 {
            let key = STATE + get::<u8>(get::<usize>(IN_USE) + i * 4) as usize;
            put(key, get::<u8>(key) | 2);
        }
    }
    if new & PAUSE != 0 {
        put(STATE + 1, get::<u8>(STATE + 1) | 2);
    }
    all
}
