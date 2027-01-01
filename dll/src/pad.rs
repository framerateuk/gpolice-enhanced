//! The pad for our menu: its buttons become the menu's keys. The game reads the pad itself.

use windows::core::{s, w};
use windows::Win32::System::LibraryLoader::*;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Pad {
    packet: u32,
    buttons: u16,
    triggers: [u8; 2],
    sticks: [i16; 4],
}
type Read = unsafe extern "system" fn(u32, *mut Pad) -> u32;

/// XInput's buttons (10000h, 20000h: the triggers) as Overboard numbers them; Select is our menu's.
const CODES: [(u32, u32); 15] = [
    (1, 0), (2, 1), (4, 2), (8, 3), (0x1000, 8), (0x2000, 9), (0x4000, 10), (0x8000, 11), (0x100, 12), (0x200, 13), (0x10, 15),
    (0x40, 16), (0x80, 17), (0x10000, 18), (0x20000, 19),
];
/// Buttons and the keys they are. (Up, down, left and right repeat while held.)
const KEYS: [(u32, u16); 9] = [
    (1, 0x148), (2, 0x150), (4, 0x14b), (8, 0x14d), (0x1000, 0x1c), (0x2000, 1), (0x100, 0x149), (0x200, 0x151), (0x20, 0x44),
];

pub struct Pads {
    /// None: not looked for yet (never while this DLL is being loaded).
    read: Option<Option<Read>>,
    /// Pictures until an empty place is asked again: asking is slow.
    rest: u32,
    at: u32,
    was: u32,
    again: Option<std::time::Instant>,
    /// (test) buttons held
    pub held: Option<u32>,
    pub sticks: [f32; 4],
}

impl Pads {
    pub fn new() -> Pads {
        Pads { read: None, rest: 0, at: 0, was: 0, again: None, held: None, sticks: [0.0; 4] }
    }
    unsafe fn find() -> Option<Read> {
        let m = LoadLibraryW(w!("xinput1_4.dll")).or_else(|_| LoadLibraryW(w!("xinput1_3.dll"))).ok()?;
        GetProcAddress(m, s!("XInputGetState")).map(|f| std::mem::transmute(f))
    }
    /// Buttons, sticks (-1 to 1, up and right are more), triggers.
    pub unsafe fn state(&mut self) -> (u32, [f32; 4], [u8; 2]) {
        const NONE: (u32, [f32; 4], [u8; 2]) = (0, [0.0; 4], [0; 2]);
        if let Some(b) = self.held {
            return (b, self.sticks, [0x10000, 0x20000].map(|t| if b & t != 0 { 255 } else { 0 }));
        }
        let Some(read) = *self.read.get_or_insert_with(|| Self::find()) else { return NONE };
        if self.rest > 0 {
            self.rest -= 1;
            return NONE;
        }
        let mut p = Pad::default();
        if read(self.at, &mut p) != 0 {
            self.at = (self.at + 1) % 4;
            self.rest = 30;
            return NONE;
        }
        let b = |on: bool, bit: u32| if on { bit } else { 0 };
        let buttons = p.buttons as u32 | b(p.triggers[0] > 60, 0x10000) | b(p.triggers[1] > 60, 0x20000);
        (buttons, p.sticks.map(|v| (v as f32 / 32767.0).max(-1.0)), p.triggers)
    }
    /// The buttons held now; the left stick counts as the D-pad.
    pub unsafe fn buttons(&mut self) -> u32 {
        let (buttons, [x, y, ..], _) = self.state();
        let b = |on: bool, bit: u32| if on { bit } else { 0 };
        buttons | b(y > 0.55, 1) | b(y < -0.55, 2) | b(x < -0.55, 4) | b(x > 0.55, 8)
    }
    /// A button pressed since the last picture, and as Overboard numbers it; Some(None): Select. `stick`: the left one counts as the D-pad.
    pub unsafe fn button(&mut self, stick: bool) -> Option<Option<(u32, u32)>> {
        let now = if stick { self.buttons() } else { self.state().0 };
        let new = now & !std::mem::replace(&mut self.was, now);
        if new & 0x20 != 0 {
            return Some(None);
        }
        CODES.iter().find(|(b, _)| new & b != 0).map(|(b, n)| Some((*b, 0x2000000 + n)))
    }
    /// What has been pressed since the last picture.
    pub unsafe fn pressed(&mut self) -> Vec<u16> {
        let now = self.buttons();
        let mut new = now & !self.was;
        let arrows = now & 15;
        if new & 15 != 0 {
            self.again = Some(std::time::Instant::now() + std::time::Duration::from_millis(400));
        } else if arrows != 0 && self.again.is_some_and(|t| std::time::Instant::now() >= t) {
            new |= arrows;
            self.again = Some(std::time::Instant::now() + std::time::Duration::from_millis(80));
        }
        self.was = now;
        KEYS.iter().filter(|(b, _)| new & b != 0).map(|(_, k)| *k).collect()
    }
}
