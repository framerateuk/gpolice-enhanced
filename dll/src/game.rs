//! The two games: the same 3D library, at other places in the program.

use crate::{get, put};
use windows::Win32::System::Memory::*;

#[derive(Clone, Copy)]
enum Play {
    /// Width and height.
    Size(usize),
    /// The place in its list; the list, its length.
    Place(usize, usize, usize),
}

pub struct Game {
    pub name: &'static str,
    pub title: &'static str,
    /// Works out one corner's place on the screen: the two routines.
    project: [usize; 2],
    /// The same inside two loops: what follows once both places are written (EBX: the corner).
    inside: [usize; 2],
    /// G-Police's ground: its own ways. Where (two instructions of four bytes, moved), the code that pushes corner and whole position.
    ground: &'static [(usize, &'static [u8])],
    /// Its instruments that belong at an edge: where each is called, -1 left, 1 right.
    sides: &'static [(usize, i32)],
    /// The corner it works on.
    corner: usize,
    /// Added to the depth; the shifts and factors across and down; what is added before the division.
    bias: usize,
    shift: [usize; 2],
    factor: [usize; 2],
    plus: [usize; 2],
    /// The middle of the view.
    pub middle: [usize; 2],
    /// Its import of DirectInputCreateA.
    pub input: usize,
    /// What it wants to play at.
    play: Play,
    /// Lines of the screen we have it play on.
    pub lines: u32,
}

pub static GAMES: [Game; 2] = [
    Game {
        name: "G-Police",
        title: "G-POLICE ENHANCED",
        project: [0x48b79c, 0x48bf58],
        inside: [0x48884d, 0x489104],
        ground: &[
            (0x476ca3, &[0x50, 0x53]),
            (0x4770fe, &[0x50, 0x53]),
            (0x476d60, &[0x56, 0x8d, 0x44, 0x1d, 0x98, 0x50]),
            (0x4771b3, &[0x56, 0x8d, 0x44, 0x1d, 0xbc, 0x50]),
        ],
        sides: &[
            // the target, height (two), time left, laps
            (0x44c75a, -1),
            (0x44c899, -1),
            (0x44c8a0, -1),
            (0x44c751, -1),
            (0x44c73f, -1),
            // damage, weapons (two)
            (0x44c6ef, 1),
            (0x44c71b, 1),
            (0x44c722, 1),
        ],
        corner: 0x53df00,
        bias: 0x53e010,
        shift: [0x53e064, 0x53e060],
        factor: [0x53e05c, 0x53e05e],
        plus: [0x53dfd8, 0x53dfc8],
        middle: [0x5429d0, 0x5429d4],
        input: 0x4f8580,
        play: Play::Place(0x53268c, 0x588b10, 0x588b90),
        lines: 800,
    },
    Game {
        name: "Overboard!",
        title: "OVERBOARD! ENHANCED",
        project: [0x47a0cc, 0x47a888],
        inside: [0x477261, 0x477b04],
        ground: &[],
        sides: &[],
        corner: 0x539e9c,
        bias: 0x539fac,
        shift: [0x53a000, 0x539ffc],
        factor: [0x539ff8, 0x539ffa],
        plus: [0x539f78, 0x539f6c],
        middle: [0x4ee900, 0x4ee904],
        input: 0x4b1504,
        play: Play::Size(0x4c2f68),
        lines: 480,
    },
];

/// Which one this program is.
pub unsafe fn find() -> Option<&'static Game> {
    let base = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).map_or(0, |m| m.0 as usize);
    if base != 0x400000 {
        return None;
    }
    GAMES.iter().find(|g| {
        let start = |at: usize, more: &[u8]| readable(at) && get::<[u8; 9]>(at) == [0x53, 0x51, 0x52, 0x56, 0x57, 0x55, 0x89, 0xe5, more[0]];
        start(g.project[0], &[0x83]) && start(g.project[1], &[0x8b]) && get::<usize>(g.project[1] + 10) == g.corner
    })
}
pub unsafe fn readable(at: usize) -> bool {
    let mut m = MEMORY_BASIC_INFORMATION::default();
    VirtualQuery(Some(at as *const _), &mut m, size_of_val(&m)) != 0 && m.State == MEM_COMMIT
}

/// Where corners really are, by the whole numbers the game keeps of them.
pub struct Exact {
    places: Vec<([i16; 2], i32, [f32; 2])>,
    pub count: [u32; 3],
}
const ROOM: usize = 1 << 16;
fn slot(p: [i16; 2], z: i32) -> usize {
    let h = (p[0] as u32).wrapping_mul(0x9e37_79b1) ^ (p[1] as u32).wrapping_mul(0x85eb_ca77) ^ (z as u32).wrapping_mul(0xc2b2_ae3d);
    (h ^ h >> 15) as usize % ROOM
}
impl Exact {
    pub fn new() -> Exact {
        Exact { places: vec![([0; 2], i32::MIN, [0.0; 2]); ROOM], count: [0; 3] }
    }
    pub fn find(&mut self, p: [i16; 2], z: i32) -> Option<[f32; 2]> {
        let e = &self.places[slot(p, z)];
        let hit = e.0 == p && e.1 == z;
        self.count[if hit { 0 } else { 1 }] += 1;
        hit.then_some(e.2)
    }
    /// The game has just worked out a corner.
    unsafe fn note(&mut self, g: &Game, c: usize) {
        let p = get::<[i16; 2]>(c);
        let z = get::<i16>(c + 0x1c) as i32 + get::<i32>(g.bias);
        if z <= 0 {
            return;
        }
        let real: [f32; 2] = std::array::from_fn(|i| {
            let one = (1u64 << (get::<u8>(g.shift[i]) & 31)) as f64;
            ((get::<i16>(c + 0x18 + i * 2) as f64 * get::<i16>(g.factor[i]) as f64 / one + get::<i32>(g.plus[i]) as f64) / (z as f64 / one) / 2.0) as f32
        });
        self.keep(p, z, real);
    }
    fn keep(&mut self, p: [i16; 2], z: i32, real: [f32; 2]) {
        // (held to the picture's edge, or so near that whole numbers say nothing: as the game has it)
        if (0..2).all(|i| (real[i] - p[i] as f32).abs() < 1.5) {
            self.places[slot(p, z)] = (p, z, real);
        } else {
            self.count[2] += 1;
        }
    }
}

unsafe extern "C" fn corner() {
    let s = crate::state();
    if let Some(g) = s.game {
        s.exact.note(g, get(g.corner));
    }
}
unsafe extern "C" fn tile(from: usize, c: usize) {
    let s = crate::state();
    if let Some(g) = s.game {
        let [x, y, z] = get::<[i32; 3]>(from);
        let p = get::<[i16; 2]>(c);
        let real = [(x, 0), (y, 1)].map(|(v, i)| (v as f64 * get::<i16>(g.factor[i]) as f64 / z.max(1) as f64 / 2.0) as f32);
        s.exact.keep(p, z, real);
    }
}
unsafe extern "C" fn corner_at(c: usize) {
    let s = crate::state();
    if let Some(g) = s.game {
        s.exact.note(g, c);
    }
}

/// An instrument is about to be drawn, or has been: move what the game adds to everything flat.
unsafe extern "C" fn lean(side: i32) {
    const WIDE: usize = 0x845c54;
    let s = crate::state();
    let by = side * s.leaning * get::<i32>(WIDE);
    let view = get::<usize>(get::<usize>(0x53e0b8) + 0xc) + 8;
    put(view, get::<i32>(view) + by);
    put(0x5429d0, get::<i32>(0x5429d0) + by);
}
/// The outlines that flash where the instruments are going to be, while the cockpit starts: x, y, width, height, time and two more, ten in
/// the one table and ten in the other (Havoc and Venom). Those of the instruments at the edges go there too.
unsafe extern "C" fn outlines(begin: i32) {
    const WIDE: usize = 0x845c54;
    const TABLE: usize = 0x531330;
    static mut OWN: [[i32; 7]; 20] = [[0; 7]; 20];
    if begin < 0 {
        return put(TABLE, OWN);
    }
    OWN = get(TABLE);
    let by = crate::state().leaning * get::<i32>(WIDE);
    let across = get::<i32>(0x509c38);
    let mut moved = OWN;
    for b in moved.iter_mut().filter(|b| b[2] > 0) {
        if b[0] < across / 10 && b[0] + b[2] < across * 3 / 10 {
            b[0] -= by;
        } else if b[0] + b[2] > across * 15 / 16 {
            b[0] += by;
        }
    }
    put(TABLE, moved);
}
/// (test) the game's own list
pub static mut OWN_BLOCKS: bool = false;
/// The blocks of the city (131072 wide) to look at, seen from the one we are in, the furthest first. The game has a list of 6 or 9 for
/// each of four directions, three wide: in a wide picture, buildings at the sides were not in it. Here: all that its tables of the
/// ground hold, 5 x 5 or 3 x 3; what is out of sight is found out for each, as before.
unsafe extern "C" fn blocks() {
    static mut LIST: [[i32; 2]; 25] = [[0; 2]; 25];
    if OWN_BLOCKS {
        return;
    }
    let n = if get::<u32>(0x5256ec) != 0 { 2i32 } else { 1 };
    let mut all: Vec<[i32; 2]> = (-n..=n).flat_map(|z| (-n..=n).map(move |x| [x, z])).collect();
    all.sort_by_key(|b| -(b[0].abs() + b[1].abs()));
    let list = &raw mut LIST;
    for (i, b) in all.iter().enumerate() {
        (*list)[i] = *b;
    }
    put(0x53602c, list as usize);
    put(0x536044, all.len() as u32);
}
/// Where the haze begins and ends, as the game wants it, before it is set up. (EDX end, ESI start, of PUSHAD's.)
unsafe extern "C" fn haze(regs: *mut [u32; 8]) {
    let s = crate::state();
    let r = &mut *regs;
    s.haze = [r[1] as i32, r[5] as i32];
    let [a, b] = further(s.haze, s.set.far);
    (r[1], r[5]) = (a as u32, b as u32);
    crate::log(&format!("haze {:?}, now {a} to {b}", s.haze));
}
/// Overboard!'s loading picture was just shown.
static mut LOADING: Option<std::time::Instant> = None;
unsafe extern "C" fn loading() {
    LOADING = Some(std::time::Instant::now());
}
/// It loads in a moment now: its picture stays long enough to be seen. Before the next picture.
pub unsafe fn hold_loading() {
    if let Some(t) = std::mem::take(&mut *(&raw mut LOADING)) {
        std::thread::sleep(std::time::Duration::from_millis(1200).saturating_sub(t.elapsed()));
    }
}
/// The music fades out in 200 hundredths of a second while the last picture stands still, and only then comes the loading picture: 40.
unsafe fn install_loading() {
    let mut was = PAGE_PROTECTION_FLAGS(0);
    let (from, by, shown) = (0x418b6b, 0x418b8a, 0x416b04);
    let flip = [0xffu8, 0x15, 0x44, 0xa4, 0x4c, 0];
    if get::<[u8; 10]>(from) != [0xc7, 5, 0xf4, 0x3a, 0x4e, 0, 200, 0, 0, 0] || get::<[u8; 5]>(by) != [0xb9, 200, 0, 0, 0] || get::<[u8; 6]>(shown) != flip {
        crate::log("not what was expected where a level is loaded");
        return;
    }
    let _ = VirtualProtect(from as *const _, 64, PAGE_EXECUTE_READWRITE, &mut was);
    put(from + 6, 40u32);
    put(by + 1, 40u32);
    let _ = VirtualProtect(shown as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
    // the old call; pushfd; pushad; call loading; popad; popfd; back
    let new = code(32);
    put(new, flip);
    put(new + 6, [0x9cu8, 0x60]);
    jump(new + 8, 0xe8, loading as *const () as usize);
    put(new + 13, [0x61u8, 0x9d]);
    jump(new + 15, 0xe9, shown + 6);
    jump(shown, 0xe9, new);
}
/// The ground is kept two blocks ahead (262144).
fn further(own: [i32; 2], far: i32) -> [i32; 2] {
    let b = far * 1000;
    if b > own[1] { [(b as f32 * 0.85) as i32, b] } else { own }
}

pub unsafe fn code(len: usize) -> usize {
    VirtualAlloc(None, len, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE) as usize
}
pub unsafe fn jump(from: usize, op: u8, to: usize) {
    put(from, op);
    put(from + 1, to.wrapping_sub(from + 5));
}

impl Game {
    pub unsafe fn install(&self) {
        crate::pages::install(self.sails());
        crate::music::install(self.sails());
        if self.sails() {
            crate::controls::Controls::install();
        } else {
            crate::flight::Flight::install();
        }
        self.install_ground();
        if self.sails() {
            install_loading();
        }
        let lean = lean as *const () as usize;
        let outlines = outlines as *const () as usize;
        let boxes: &[(usize, i32)] = if self.flies() { &[(0x4589ab, 1), (0x4589f3, 1)] } else { &[] };
        for (at, side, to) in self.sides.iter().map(|s| (&s.0, &s.1, lean)).chain(boxes.iter().map(|s| (&s.0, &s.1, outlines))) {
            if get::<u8>(*at) != 0xe8 {
                crate::log(&format!("not what was expected at {at:x}"));
                continue;
            }
            let mut was = PAGE_PROTECTION_FLAGS(0);
            let _ = VirtualProtect(*at as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
            let old = at + 5 + get::<i32>(at + 1) as usize;
            // lean(side) or outlines(1), the routine, lean(-side) or outlines(-1), each with PUSHFD, PUSHAD around it
            let new = code(64);
            let call = |n: usize, side: i32| {
                put(n, [0x9cu8, 0x60, 0x6a, side as u8]);
                jump(n + 4, 0xe8, to);
                put(n + 9, [0x59u8, 0x61, 0x9d]);
            };
            call(new, *side);
            jump(new + 12, 0xe8, old);
            call(new + 17, -*side);
            put(new + 29, 0xc3u8);
            jump(*at, 0xe8, new);
        }
        if let Play::Place(..) = self.play {
            // call the old one; pushfd; pushad; call blocks; popad; popfd; ret
            if get::<u8>(0x4716fa) == 0xe8 && 0x4716ffusize.wrapping_add(get::<usize>(0x4716fb)) == 0x475b4c {
                let mut was = PAGE_PROTECTION_FLAGS(0);
                let _ = VirtualProtect(0x4716fa as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
                let new = code(32);
                jump(new, 0xe8, 0x475b4c);
                put(new + 5, [0x9cu8, 0x60]);
                jump(new + 7, 0xe8, blocks as *const () as usize);
                put(new + 12, [0x61u8, 0x9d, 0xc3]);
                jump(0x4716fa, 0xe8, new);
            } else {
                crate::log("not what was expected where the blocks are chosen");
            }
            // push edx; mov [50a74c], edx
            let at = 0x469d41;
            let old = get::<[u8; 7]>(at);
            if old == [0x52, 0x89, 0x15, 0x4c, 0xa7, 0x50, 0] {
                let mut was = PAGE_PROTECTION_FLAGS(0);
                let _ = VirtualProtect(at as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
                let new = code(64);
                put(new, [0x9cu8, 0x60, 0x54]);
                jump(new + 3, 0xe8, haze as *const () as usize);
                put(new + 8, [0x59u8, 0x61, 0x9d]);
                put(new + 11, old);
                jump(new + 18, 0xe9, at + 7);
                jump(at, 0xe9, new);
            } else {
                crate::log("not what was expected where the haze is set");
            }
        }
        let mut was = PAGE_PROTECTION_FLAGS(0);
        for at in self.project {
            let _ = VirtualProtect(at as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
            // the old routine: its six pushes, then the rest
            let old = code(64);
            put(old, get::<[u8; 6]>(at));
            jump(old + 6, 0xe9, at + 6);
            // ours: call the old one; pushfd; pushad; call corner; popad; popfd; ret
            let new = old + 32;
            jump(new, 0xe8, old);
            put(new + 5, [0x9cu8, 0x60]);
            jump(new + 7, 0xe8, corner as *const () as usize);
            put(new + 12, [0x61u8, 0x9d, 0xc3]);
            jump(at, 0xe9, new);
        }
        for at in self.inside {
            let _ = VirtualProtect(at as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
            // mov eax, [x] or mov edx, [x]: moved behind ours
            let len = match get::<[u8; 2]>(at) {
                [0xa1, _] => 5,
                [0x8b, 0x15] => 6,
                _ => {
                    crate::log(&format!("not what was expected at {at:x}"));
                    continue;
                }
            };
            // pushfd; pushad; push ebx; call corner_at; pop ecx; popad; popfd
            let new = code(64);
            put(new, [0x9cu8, 0x60, 0x53]);
            jump(new + 3, 0xe8, corner_at as *const () as usize);
            put(new + 8, [0x59u8, 0x61, 0x9d]);
            std::ptr::copy_nonoverlapping(at as *const u8, (new + 11) as *mut u8, len);
            jump(new + 11 + len, 0xe9, at + len);
            jump(at, 0xe9, new);
        }
    }
    unsafe fn install_ground(&self) {
        let mut was = PAGE_PROTECTION_FLAGS(0);
        for (at, args) in self.ground {
            // mov byte [corner + 1eh], 0; mov [corner + 2], y
            let old = get::<[u8; 8]>(*at);
            if old[0] != 0xc6 || old[2..4] != [0x1e, 0] || old[4..6] != [0x66, 0x89] {
                crate::log(&format!("not what was expected at {at:x}"));
                continue;
            }
            let _ = VirtualProtect(*at as *const _, 16, PAGE_EXECUTE_READWRITE, &mut was);
            let new = code(64);
            put(new, old);
            put(new + 8, [0x9cu8, 0x60]);
            std::ptr::copy_nonoverlapping(args.as_ptr(), (new + 10) as *mut u8, args.len());
            let n = new + 10 + args.len();
            jump(n, 0xe8, tile as *const () as usize);
            put(n + 5, [0x59u8, 0x59, 0x61, 0x9d]);
            jump(n + 9, 0xe9, at + 8);
            jump(*at, 0xe9, new);
        }
    }
    /// The menu's options, between two pictures.
    pub unsafe fn options(&self, s: &mut crate::State) {
        if self.sails() {
            s.controls.give(s.set.play_with);
        } else {
            s.flight.give();
        }
        if let Play::Place(..) = self.play {
            s.leaning = (s.set.display != 0) as i32;
            if s.haze[1] != 0 {
                let [a, b] = further(s.haze, s.set.far);
                put(0x53dfe8, a);
                put(0x53dfd4, b);
                put(0x50a74c, b);
                put(0x5256ec, (b > 0x20000) as i32);
            }
        }
    }
    /// Overboard's controls are ours.
    pub fn sails(&self) -> bool {
        matches!(self.play, Play::Size(_))
    }
    /// G-Police has more to set.
    pub fn flies(&self) -> bool {
        matches!(self.play, Play::Place(..))
    }
    /// Have it play at this size.
    pub unsafe fn want(&self, size: (u32, u32)) {
        match self.play {
            Play::Size(at) => put(at, size),
            Play::Place(at, list, count) => {
                if let Some(i) = (0..get::<u32>(count).min(16)).find(|i| get::<(u32, u32)>(list + *i as usize * 8) == size) {
                    put(at, i);
                }
            }
        }
    }
}
