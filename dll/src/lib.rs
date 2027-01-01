//! `ddraw.dll` for G-Police and Overboard! (Psygnosis, 1997): their DirectDraw and Direct3D, drawn at the display's own size.
//! F10: our menu. Ctrl+F6: the original picture / the Modern Renderer.
#![allow(unsafe_op_in_unsafe_fn, static_mut_refs, non_snake_case, clippy::missing_safety_doc)]

#[macro_use]
mod dd;
mod clock;
mod controls;
mod crt_menu;
mod flight;
mod pages;
mod d3d;
mod game;
mod gpu;
mod keys;
mod menu;
mod music;
mod overlay;
mod pad;
mod pixel_font;
mod settings;

use d3d::Corner;
use std::ffi::c_void;
use std::io::Write;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub fn log(text: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("enhanced.log") {
        let _ = writeln!(f, "{text}");
    }
}
/// The same line only once.
pub fn once(text: &str) {
    static mut SEEN: Vec<String> = Vec::new();
    unsafe {
        if SEEN.len() < 200 && !SEEN.iter().any(|s| s == text) {
            SEEN.push(text.into());
            log(text);
        }
    }
}
pub unsafe fn get<T: Copy>(at: usize) -> T {
    (at as *const T).read_unaligned()
}
pub unsafe fn put<T>(at: usize, v: T) {
    (at as *mut T).write_unaligned(v)
}

/// What a test run does at a frame (`PSY_TEST`, `,`-separated): `120:shot:a.bmp`, `310:key:1b:20` (a key's code, hexadecimal, held
/// 20 frames), `400:set:modern=0`, `420:menu:44` (our menu's scancode), `500:dump:a.txt`, `600:quit`.
struct Step {
    frame: u32,
    what: String,
    arg: String,
    more: u32,
}

/// The game's render states we know.
#[derive(Clone, Copy)]
struct Render {
    texture: u32,
    smooth: u32,
    src: u32,
    dst: u32,
    texture_blend: u32,
    flat: bool,
    blend: bool,
    fog: bool,
    added: bool,
    fog_colour: u32,
    key: bool,
}

/// Texture and its places: where the first corner is, how many there are of it.
type Tracks = std::collections::HashMap<(i32, [[u32; 2]; 3]), (f32, f32, u32)>;

pub struct State {
    pub game: Option<&'static game::Game>,
    pub exact: game::Exact,
    /// 1: instruments at the picture's edges.
    pub leaning: i32,
    pads: pad::Pads,
    pub controls: controls::Controls,
    pub flight: flight::Flight,
    /// The button or key our menu waits for.
    ask: Option<controls::Ask>,
    /// The game's own page is wanted; its configuration has to be written.
    own: bool,
    unsaved: bool,
    /// (test) pictures to go; triangles of the last one and of this.
    track: (u32, Tracks, Tracks),
    /// The game's own haze.
    pub haze: [i32; 2],
    gpu: Option<gpu::Gpu>,
    set: settings::Settings,
    crt: crt_menu::Crt,
    r: Render,
    handles: Vec<*mut dd::Surface>,
    /// What a locked screen held before.
    before: Vec<u16>,
    /// This frame is drawn by the Modern Renderer.
    now: bool,
    /// Where the picture stands in the window; its size as drawn.
    part: [f32; 4],
    size: (u32, u32),
    window: HWND,
    menu: overlay::Menu,
    mouse: Option<(i32, i32)>,
    clock: clock::Clock,
    shown: u32,
    triangles: u32,
    dump: Option<String>,
    steps: Vec<Step>,
    testing: bool,
}

static mut STATE: Option<State> = None;
pub fn state() -> &'static mut State {
    unsafe { STATE.as_mut().unwrap() }
}

/// (test) PSY_SIZE=1280x800: as if the display had that size.
fn test_size() -> Option<(i32, i32)> {
    let v = std::env::var("PSY_SIZE").ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}
static mut GAME_PROC: i32 = 0;
/// The game's window is ours to lay out.
pub unsafe fn take_window(hwnd: HWND) {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY), &mut mi);
    let mut r = mi.rcMonitor;
    if let Some((w, h)) = test_size() {
        (r.right, r.bottom) = (r.left + w, r.top + h);
    }
    SetWindowLongW(hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN).0 as i32);
    let _ = SetWindowPos(hwnd, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_SHOWWINDOW);
    if GAME_PROC == 0 {
        GAME_PROC = SetWindowLongA(hwnd, GWL_WNDPROC, window_proc as *const () as i32);
    }
}

impl State {
    /// The size of the game's own screen for play: the display's shape.
    pub fn play_mode(&self) -> (u32, u32) {
        let lines = if self.set.lines > 0 { self.set.lines as u32 } else { self.game.map_or(480, |g| g.lines) };
        let (w, h) = test_size().unwrap_or_else(|| unsafe { (GetSystemMetrics(SM_CXSCREEN).max(1), GetSystemMetrics(SM_CYSCREEN).max(1)) });
        let (w, h) = (w as u32, h as u32);
        let wide = if self.set.wide != 0 { lines * w / h } else { 0 };
        (wide.clamp(lines * 4 / 3, 2048) / 8 * 8, lines)
    }
    pub fn new_mode(&mut self) {
        self.before.clear();
        unsafe { self.lay_out() };
    }
    /// The picture's place and size; true: there is a renderer.
    unsafe fn lay_out(&mut self) -> bool {
        let hwnd = dd::HWND_;
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        let window = (r.right.max(0) as u32, r.bottom.max(0) as u32);
        if window.0 < 8 || window.1 < 8 {
            return false;
        }
        if self.window.is_invalid() || !IsWindow(Some(self.window)).as_bool() {
            self.gpu = None;
            self.window = CreateWindowExW(WS_EX_NOPARENTNOTIFY, w!("STATIC"), w!(""), WS_CHILD | WS_DISABLED | WS_VISIBLE, 0, 0, r.right, r.bottom, Some(hwnd), None, None, None).unwrap_or_default();
        }
        let (mw, mh) = dd::MODE;
        let (sw, sh, shape) = (window.0 as f32, window.1 as f32, mw as f32 / mh as f32);
        let (pw, ph) = if sw / sh > shape { ((sh * shape).round(), sh) } else { (sw, (sw / shape).round()) };
        // (nearly the display's shape: all of it)
        let (pw, ph) = (if sw - pw < sw * 0.012 { sw } else { pw }, if sh - ph < sh * 0.012 { sh } else { ph });
        self.part = [((sw - pw) / 2.0).round(), ((sh - ph) / 2.0).round(), pw, ph];
        self.now = self.set.modern != 0;
        let (size, samples) = if self.now { ((pw as u32, ph as u32), self.set.samples.clamp(1, 8) as u32) } else { (dd::MODE, 1) };
        if self.gpu.is_none() {
            match gpu::Gpu::new(self.window, window, size, samples, self.crt.live.clone()) {
                Ok(g) => self.gpu = Some(g),
                Err(e) => {
                    log(&format!("Direct3D 11: {e}"));
                    return false;
                }
            }
            for s in &self.handles {
                if let Some(s) = s.as_mut() {
                    s.dirty = true;
                }
            }
            self.again_textures();
        }
        if self.size != size || self.gpu.as_ref().is_some_and(|g| g.samples() != samples) {
            log(&format!("window {}x{}, picture {}x{}, {samples} samples", window.0, window.1, size.0, size.1));
            self.gpu.as_mut().unwrap().resize(size, samples);
            self.size = size;
        }
        true
    }
    fn again_textures(&mut self) {
        let g = self.gpu.as_mut().unwrap();
        for _ in 0..self.handles.len() {
            g.new_texture();
        }
    }

    // textures

    pub unsafe fn handle(&mut self, s: *mut dd::Surface) -> i32 {
        if (*s).texture == 0 {
            let at = self.handles.iter().position(|h| h.is_null()).unwrap_or(self.handles.len());
            if at == self.handles.len() {
                self.handles.push(s);
                if let Some(g) = &mut self.gpu {
                    g.new_texture();
                }
            } else {
                self.handles[at] = s;
            }
            ((*s).texture, (*s).dirty) = (at as i32 + 1, true);
        }
        (*s).texture
    }
    pub unsafe fn forget(&mut self, s: *mut dd::Surface) {
        if let Some(h) = self.handles.get_mut((*s).texture as usize - 1) {
            *h = std::ptr::null_mut();
        }
    }
    /// The texture that is set; its size, whether it has holes.
    unsafe fn texture(&mut self) -> Option<(i32, [f32; 4], bool)> {
        let at = (self.r.texture as usize).checked_sub(1)?;
        let s = self.handles.get(at)?.as_mut()?;
        let g = self.gpu.as_mut()?;
        if std::mem::take(&mut s.dirty) || !g.has(at as i32) {
            let n = (s.w * s.h) as usize;
            let parts = s.masks.map(|m| (m.trailing_zeros(), if m == 0 { 0 } else { m >> m.trailing_zeros() }));
            let pixels: Vec<[u8; 4]> = s.pixels[..n]
                .iter()
                .map(|p| {
                    if s.key == Some(*p) {
                        return [0; 4];
                    }
                    parts.map(|(at, most)| if most == 0 { 255 } else { ((*p as u32 >> at & most) * 255 / most) as u8 })
                })
                .collect();
            g.load_texture(at, (s.w as usize, s.h as usize), &pixels);
        }
        Some((at as i32, [s.w as f32, s.h as f32, 1.0, 0.0], s.key.is_some()))
    }

    // what the execute buffers hold

    pub fn render_state(&mut self, which: u32, v: u32) {
        let r = &mut self.r;
        match which {
            1 => r.texture = v,
            9 => r.flat = v == 1,
            17 => r.smooth = (v != 1) as u32,
            19 => r.src = v,
            20 => r.dst = v,
            21 => r.texture_blend = v,
            27 => r.blend = v != 0,
            28 => r.fog = v != 0,
            29 => r.added = v != 0,
            33 => once(&format!("stippled {v}")),
            34 => r.fog_colour = v,
            41 => r.key = v != 0,
            2..=8 | 18 | 22 | 26 | 31 | 32 => {}
            _ => once(&format!("render state {which} = {v:x}")),
        }
    }
    fn vertex(&mut self, c: &Corner) -> gpu::Vertex {
        let (w, h) = unsafe { dd::MODE };
        let (mut x, mut y) = (c.x, c.y);
        if self.now && self.set.exact != 0 {
            if let Some(g) = self.game.filter(|_| !is_flat(c)) {
                let m = g.middle.map(|m| unsafe { get::<i32>(m) } as f32);
                if let Some(p) = self.exact.find([(x - m[0]) as i16, (m[1] - y) as i16], c.z as i32) {
                    (x, y) = (m[0] + p[0], m[1] - p[1]);
                }
            }
        }
        // The games cut off at their last dot's near side (767 of 768) and count on whole dots: up to the picture's real
        // edge, or a line of an older picture stays there.
        if self.now {
            let edge = |c: f32, exact: f32, most: f32| if c <= 0.0 { exact.min(0.0) } else if c >= most - 1.0 { exact.max(most) } else { exact };
            (x, y) = (edge(c.x, x, w as f32), edge(c.y, y, h as f32));
        }
        let far = if c.w > 0.0 && c.w.is_finite() { 1.0 / c.w } else { 1.0 };
        let rgba = |c: u32| [c >> 16 & 255, c >> 8 & 255, c & 255, c >> 24].map(|v| v as f32 / 255.0);
        gpu::Vertex { pos: [(x / w as f32 * 2.0 - 1.0) * far, (1.0 - y / h as f32 * 2.0) * far, 0.0, far], colour: rgba(c.colour), more: rgba(c.more), uv: [c.u, c.v], part: gpu::ALL }
    }
    unsafe fn draw(&mut self, v: &[gpu::Vertex], flat: bool) {
        let t = self.texture();
        let r = self.r;
        let blend = if r.blend { (r.src as u8, r.dst as u8) } else { (0, 0) };
        let holes = t.is_some_and(|t| t.2) && r.key;
        let filter = match (self.now, flat) {
            (false, _) => r.smooth,
            (_, true) => if self.set.smooth_flat != 0 { 1 } else { 2 },
            _ => if self.set.smooth_world != 0 { 1 } else { 2 },
        };
        let cover = if matches!(blend, (0, 0) | (5, _)) { 1 } else { 2 };
        let fog = [r.fog_colour >> 16 & 255, r.fog_colour >> 8 & 255, r.fog_colour & 255, 255].map(|v| v as f32 / 255.0);
        let shade = gpu::Shade { mode: [1, r.texture_blend, filter, cover], more: [holes as u32, r.fog as u32, r.added as u32, 0], size: t.map_or([1.0; 4], |t| t.1), fog };
        if let Some(g) = &mut self.gpu {
            g.add(&gpu::Draw { shade, blend, texture: t.map_or(-1, |t| t.0) }, v);
        }
    }
    pub unsafe fn triangle(&mut self, c: [&Corner; 3]) {
        let tinted = self.tint(c);
        let c = tinted.as_ref().map_or(c, |t| [&t[0], &t[1], &t[2]]);
        self.triangles += 1;
        if self.dump.is_some() {
            self.tell(&c);
        }
        let mut v = c.map(|c| self.vertex(c));
        if self.track.0 > 0 && !is_flat(c[0]) {
            let (w, h) = dd::MODE;
            let key = (self.r.texture as i32, c.map(|c| [c.u.to_bits(), c.v.to_bits()]));
            let e = self.track.2.entry(key).or_insert((0.0, 0.0, 0));
            *e = (v[0].pos[0] / v[0].pos[3] * w as f32 / 2.0, v[0].pos[1] / v[0].pos[3] * h as f32 / 2.0, e.2 + 1);
        }
        if self.r.flat {
            (v[1].colour, v[2].colour) = (v[0].colour, v[0].colour);
        }
        if !self.r.blend {
            v.iter_mut().for_each(|v| v.colour[3] = 1.0);
        }
        let flat = c.iter().all(|c| is_flat(c));
        if flat {
            if let Some((_, size, _)) = self.texture() {
                let part = part(c, [size[0], size[1]]);
                v.iter_mut().for_each(|v| v.part = part);
            }
        }
        self.draw(&v, flat);
    }
    /// G-Police tints the whole picture (glare, fades) only as wide as a 4:3 one.
    unsafe fn tint(&self, c: [&Corner; 3]) -> Option<[Corner; 3]> {
        if self.r.texture != 0 || !self.game.is_some_and(|g| g.flies()) || !c.iter().all(|c| is_flat(c)) {
            return None;
        }
        let (w, h) = dd::MODE;
        let narrow = (h * 4 / 3) as f32;
        if narrow + 8.0 > w as f32 {
            return None;
        }
        let left = ((w as f32 - narrow) / 2.0).floor();
        for from in [0.0, left] {
            let near = |x: f32, to: f32| (x - to).abs() <= 2.0;
            let (a, b) = (c.iter().any(|c| near(c.x, from)), c.iter().any(|c| near(c.x, from + narrow)));
            if a && b && c.iter().all(|c| near(c.x, from) || near(c.x, from + narrow)) {
                return Some(c.map(|c| Corner { x: if near(c.x, from) { 0.0 } else { w as f32 }, ..*c }));
            }
        }
        None
    }
    pub unsafe fn line(&mut self, a: &Corner, b: &Corner) {
        if self.dump.is_some() {
            self.tell(&[a, b]);
        }
        // one of the game's dots wide
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let n = dx.hypot(dy).max(0.01);
        let (sx, sy) = (-dy / n * 0.5, dx / n * 0.5);
        let at = |c: &Corner, s: f32| Corner { x: c.x + 0.5 + sx * s, y: c.y + 0.5 + sy * s, z: 0.0, w: 1.0, ..*c };
        let q = [at(a, 1.0), at(b, 1.0), at(b, -1.0), at(a, -1.0)].map(|c| self.vertex(&c));
        self.draw(&[q[0], q[1], q[2], q[0], q[2], q[3]], true);
    }
    pub unsafe fn point(&mut self, a: &Corner) {
        let at = |x: f32, y: f32| Corner { x: a.x + x, y: a.y + y, z: 0.0, w: 1.0, ..*a };
        let q = [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)].map(|c| self.vertex(&c));
        self.draw(&[q[0], q[1], q[2], q[0], q[2], q[3]], true);
    }
    fn tell(&mut self, c: &[&Corner]) {
        use std::fmt::Write;
        let r = &self.r;
        if let Some(d) = &mut self.dump {
            let _ = write!(d, "tex {} blend {}:{},{} tb {} key {} fog {} |", r.texture, r.blend, r.src, r.dst, r.texture_blend, r.key, r.fog);
            for c in c {
                let hit = self.game.is_some_and(|g| { let m = g.middle.map(|m| unsafe { get::<i32>(m) } as f32); self.exact.find([(c.x - m[0]) as i16, (m[1] - c.y) as i16], c.z as i32).is_some() });
                let _ = write!(d, " {}({},{} z{} w{:.6} {:08x} {:08x} {:.3},{:.3})", if hit { "" } else { "*" }, c.x, c.y, c.z, c.w, c.colour, c.more, c.u, c.v);
            }
            d.push('\n');
        }
    }

    // what the game does to its screen by hand

    fn place([l, t, r, b]: [i32; 4]) -> [f32; 4] {
        let (w, h) = unsafe { dd::MODE };
        [l as f32 / w as f32 * 2.0 - 1.0, 1.0 - t as f32 / h as f32 * 2.0, r as f32 / w as f32 * 2.0 - 1.0, 1.0 - b as f32 / h as f32 * 2.0]
    }
    pub unsafe fn fill(&mut self, role: dd::Role, at: [i32; 4], colour: u16) {
        let Some(g) = &mut self.gpu else { return };
        let c = from_565(colour);
        if at[0] <= 0 && at[1] <= 0 && (at[2] as u32, at[3] as u32) == dd::MODE {
            g.clear([c[0], c[1], c[2]].map(|v| v as f32 / 255.0));
        } else {
            g.picture((1, 1), &[c], Self::place(at), 0);
        }
        if role == dd::Role::Front {
            self.show();
        }
    }
    pub unsafe fn read_back(&mut self, s: &mut dd::Surface) {
        if let Some(g) = &mut self.gpu {
            let n = (s.w * s.h) as usize;
            if let Err(e) = g.read(s.caps & 0x200 != 0, (s.w, s.h), &mut s.pixels[..n], [0.0, 0.0, 1.0, 1.0]) {
                once(&format!("read: {e}"));
            }
        }
        self.before.clone_from(&s.pixels);
    }
    /// `at`: that part was written, KEY where not; None: whatever is not as it was.
    pub unsafe fn by_hand(&mut self, s: &mut dd::Surface, at: Option<[i32; 4]>) {
        let (w, h) = (s.w as i32, s.h as i32);
        let [l, t, r, b] = at.map_or([0, 0, w, h], |a| [a[0].max(0), a[1].max(0), a[2].min(w), a[3].min(h)]);
        if l >= r || t >= b {
            return;
        }
        let known = at.is_none() && s.caps & 0x200 == 0 && self.before.len() == s.pixels.len();
        let mut any = false;
        let mut out = Vec::with_capacity(((r - l) * (b - t)) as usize);
        for y in t..b {
            for i in (y * w + l) as usize..(y * w + r) as usize {
                let p = s.pixels[i];
                let hole = if known { self.before[i] == p } else { at.is_some() && p == dd::KEY };
                any |= !hole;
                out.push(if hole { [0; 4] } else { from_565(p) });
            }
        }
        let filter = if !self.now { 0 } else if self.set.smooth_flat != 0 { 1 } else { 2 };
        if let Some(g) = self.gpu.as_mut().filter(|_| any) {
            g.picture(((r - l) as u32, (b - t) as u32), &out, Self::place([l, t, r, b]), filter);
        }
        if s.caps & 0x200 != 0 {
            self.show();
        }
    }

    /// The back buffer becomes the front one.
    pub unsafe fn show(&mut self) {
        game::hold_loading();
        if let Some(g) = self.game {
            g.want(self.play_mode());
            g.options(self);
        }
        let shot = self.test_steps();
        if self.testing {
            watch();
            static mut LAST: Option<std::time::Instant> = None;
            static mut START: Option<std::time::Instant> = None;
            let now = std::time::Instant::now();
            let gap = LAST.replace(now).map_or(0, |t| (now - t).as_millis());
            let at = (now - *(*(&raw mut START)).get_or_insert(now)).as_millis();
            if std::env::var("PSY_CALLS").is_ok_and(|v| v.split('-').filter_map(|n| n.parse().ok()).collect::<Vec<u32>>().as_slice().windows(2).any(|w| (w[0]..=w[1]).contains(&self.shown))) {
                let here = (&raw const gap) as usize & !3;
                let calls: Vec<u32> = (0..1500).map(|i| here + i * 4).take_while(|a| game::readable(*a)).map(|a| get::<u32>(a)).filter(|v| (0x401000..0x4af000).contains(v)).take(12).collect();
                log(&format!("calls {} at {at}: {calls:x?}", self.shown));
            }
            if gap > 100 || self.shown % 100 == 0 {
                log(&format!("time {at}: picture {} after {gap} ms, {:?}, {} triangles so far", self.shown, dd::MODE, self.triangles));
            }
        }
        self.present(shot, true);
        self.our_menu();
        self.lay_out();
    }

    unsafe fn present(&mut self, shot: Option<String>, new: bool) {
        let hwnd = dd::HWND_;
        if !self.lay_out_now() {
            return;
        }
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        let window = (r.right as u32, r.bottom as u32);
        if let Some(key) = self.crt.hold_key() {
            let held = GetForegroundWindow() == hwnd && GetAsyncKeyState(MapVirtualKeyW(key, MAPVK_VSC_TO_VK_EX) as i32) < 0;
            self.crt.live.hold.store(held, std::sync::atomic::Ordering::Relaxed);
        }
        let mut over = Vec::new();
        if self.menu.open {
            let (c, scale) = overlay::paint(&self.menu, window.0, window.1);
            let (w, h) = (c.w as u32, c.h as u32);
            let (fw, fh) = ((w as f32 * scale as f32).round(), (h as f32 * scale as f32).round());
            over.push(gpu::Over { size: (w, h), pixels: c.px, at: [((window.0 as f32 - fw) / 2.0).round(), ((window.1 as f32 - fh) / 2.0).round(), fw, fh] });
            if let Some((x, y)) = self.mouse {
                let (c, s) = (overlay::pointer(), overlay::ui_scale(window.1) as f32);
                over.push(gpu::Over { size: (c.w as u32, c.h as u32), at: [x as f32, y as f32, c.w as f32 * s, c.h as f32 * s], pixels: c.px });
            }
        }
        let look = gpu::Look { window, part: [0.0, 0.0, 1.0, 1.0], at: self.part, near: self.size == (self.part[2] as u32, self.part[3] as u32) || !self.now, gamma: 1.0 };
        let g = self.gpu.as_mut().unwrap();
        let done = if new { g.show(&look, &over, 1, shot.as_deref()) } else { g.again(&look, &over, 1, shot.as_deref()) };
        self.clock.tick();
        if let Err(e) = done {
            log(&format!("show: {e}"));
            self.gpu = None;
            self.size = (0, 0);
        }
    }
    unsafe fn lay_out_now(&mut self) -> bool {
        self.gpu.is_some() || self.lay_out()
    }

    fn sails(&self) -> bool {
        self.game.is_some_and(|g| g.sails())
    }
    /// The buttons and keys for the menu.
    fn rows(&self) -> Vec<(controls::Ask, &'static str, String)> {
        match self.game {
            Some(g) if g.sails() => self.controls.rows(),
            Some(_) => self.flight.rows(self.set.scheme),
            None => vec![],
        }
    }
    /// The layout in use becomes the player's own, to be changed.
    fn own_layout(&mut self, scheme: i32) {
        if scheme != flight::OWN {
            self.flight.take(scheme);
            self.set.scheme = flight::OWN;
        }
    }
    fn save_controls(&mut self) {
        let saved = if self.sails() { self.controls.save() } else { self.flight.save() };
        self.menu.status = if saved && self.set.save() { "Saved".into() } else { "Could not be saved".into() };
    }
    /// While our menu is open the game stays in here.
    unsafe fn our_menu(&mut self) {
        if std::mem::take(&mut COMPARE) {
            self.set.modern = (self.set.modern == 0) as i32;
        }
        let pressed = self.pads.pressed();
        if !self.menu.open {
            if !std::mem::take(&mut MENU_KEYS).contains(&0x44) && !pressed.contains(&0x44) {
                return;
            }
            self.build_menu(false);
        }
        self.run_menu();
    }
    unsafe fn build_menu(&mut self, own: bool) {
        let rows = self.rows();
        self.menu = menu::build(&self.set, &mut self.crt, self.game.map_or("", |g| g.title), self.game.is_some_and(|g| g.flies()), &rows, own);
        (self.mouse, MOUSE) = (None, vec![]);
        MENU_OPEN = true;
        self.ask = None;
        self.own = false;
    }
    /// From a page of the game's: our menu at this tab. True: the game's own page after all (`own`: it can be asked for).
    pub unsafe fn open(&mut self, tab: &str, own: bool) -> bool {
        if self.gpu.is_none() || self.menu.open {
            return true;
        }
        self.build_menu(own);
        if let Some(i) = self.menu.tabs.iter().position(|t| t.title == tab) {
            self.menu.show_tab(i);
        }
        MENU_KEYS.clear();
        self.pads.pressed();
        self.run_menu();
        self.own
    }
    unsafe fn run_menu(&mut self) {
        let mut quit = false;
        while self.menu.open && !quit {
            quit = messages();
            let mut r = RECT::default();
            let _ = GetClientRect(dd::HWND_, &mut r);
            let window = (r.right as u32, r.bottom as u32);
            for (at, button) in std::mem::take(&mut MOUSE) {
                self.mouse = Some(at);
                match button {
                    1 | 2 if self.ask.is_some() => MENU_KEYS = vec![1],
                    0 if self.ask.is_some() => {}
                    0 => self.menu.point(window, at),
                    b => self.menu.click(window, at, b == 2),
                }
            }
            if let Some(ask) = self.ask {
                let pad = self.pads.button(self.sails());
                let key = std::mem::take(&mut MENU_KEYS).first().map(|k| (k & 0x7f | (k >> 1 & 0x80)) as u32);
                let chosen = match ask {
                    controls::Ask::Pad(_) => pad.map(|p| p.map(|(b, n)| if self.sails() { n } else { b }).filter(|b| *b != 0x10)).or(key.filter(|k| *k == 1).map(|_| None)),
                    controls::Ask::Key(_) => key.map(|k| Some(k).filter(|k| ![1, 0x44].contains(k))).or(pad.map(|_| None)),
                };
                if let Some(c) = chosen {
                    self.ask = None;
                    if let Some(c) = c {
                        if self.sails() {
                            self.controls.bind(ask, c);
                        } else {
                            if let controls::Ask::Pad(_) = ask {
                                self.own_layout(self.set.scheme);
                            }
                            self.flight.bind(ask, c);
                        }
                        self.save_controls();
                    }
                    let rows = self.rows();
                    menu::show_controls(&mut self.menu, &self.set, &rows, None);
                }
            } else {
                MENU_KEYS.extend(self.pads.pressed());
            }
            for c in std::mem::take(&mut MENU_KEYS) {
                if c & 0x100 != 0 {
                    self.menu.key(0xe0);
                }
                self.menu.key(c as u8);
            }
            if CLOSING {
                self.menu.open = false;
            }
            let old = self.set.clone();
            let sails = self.sails();
            let wish = menu::apply(&mut self.menu, &mut self.set, &mut self.crt, sails);
            match wish {
                Some(menu::Wish::Exit) => CLOSING = true,
                Some(menu::Wish::Own) => {
                    self.own = true;
                    self.menu.open = false;
                }
                Some(menu::Wish::Volume) => {
                    self.unsaved = true;
                    self.menu.status.clear();
                }
                Some(menu::Wish::Ask(ask)) => self.ask = Some(ask),
                Some(menu::Wish::Reset(pad)) => {
                    if self.sails() { self.controls.reset(pad) } else { self.flight.usual_keys() }
                    self.save_controls();
                }
                None => {}
            }
            if self.set.scheme != old.scheme {
                if let Some(s) = flight::SCHEMES.get(self.set.scheme as usize) {
                    (self.set.fly_right, self.set.fly_other) = (s.2, s.3);
                }
                self.save_controls();
            } else if (self.set.fly_right, self.set.fly_other) != (old.fly_right, old.fly_other) {
                self.own_layout(old.scheme);
                self.save_controls();
            }
            if wish.is_some() || self.set != old {
                let rows = self.rows();
                menu::show_controls(&mut self.menu, &self.set, &rows, self.ask);
            }
            if let Some(told) = self.crt.live.status.lock().unwrap().take() {
                self.menu.status = told;
            }
            let shot = self.test_steps();
            self.present(shot, false);
        }
        self.menu.open = false;
        self.crt.closed();
        if std::mem::take(&mut self.unsaved) {
            pages::save(self.sails());
        }
        let from = std::time::Instant::now();
        while !quit && from.elapsed().as_millis() < 1000 && ([VK_ESCAPE, VK_RETURN, VK_F10, VK_LBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) || self.pads.buttons() != 0) {
            quit = messages();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        MENU_OPEN = false;
        MENU_KEYS.clear();
        keys::block();
        // (not before: while the menu is open, the window's being closed only closes the menu)
        if std::mem::take(&mut CLOSING) {
            let _ = PostMessageA(Some(dd::HWND_), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    pub fn testing(&self) -> bool {
        self.testing
    }

    /// What a test run has to do at this frame; the picture it wants of it.
    unsafe fn test_steps(&mut self) -> Option<String> {
        self.shown += 1;
        if !self.testing {
            return None;
        }
        let hwnd = dd::HWND_;
        if self.track.0 > 0 {
            // how far triangles that look the same have moved since the last picture
            let (_, old, new) = &mut self.track;
            let mut moved: [Vec<f32>; 2] = Default::default();
            for (k, (x, y, n)) in new.iter() {
                if let Some((a, b, 1)) = old.get(k) {
                    if *n == 1 {
                        moved[0].push(x - a);
                        moved[1].push(y - b);
                    }
                }
            }
            let mid = moved.map(|mut v| {
                v.sort_by(f32::total_cmp);
                (v.len(), v.get(v.len() / 2).copied().unwrap_or(0.0))
            });
            log(&format!("moved {:.2} {:.2} ({})", mid[0].1, mid[1].1, mid[0].0));
            *old = std::mem::take(new);
            self.track.0 -= 1;
        }
        if let Some(d) = self.dump.take() {
            let _ = std::fs::write("dump.txt", d);
        }
        if self.shown % 120 == 0 {
            let [hit, miss, off] = std::mem::take(&mut self.exact.count);
            log(&format!("{}: mode {:?}, {} triangles a frame, exact {hit}, not found {miss}, not fitting {off}; {}", self.shown, dd::MODE, std::mem::take(&mut self.triangles) / 120, self.clock.told()));
        }
        let mut shot = None;
        let shown = self.shown;
        let (due, later): (Vec<Step>, Vec<Step>) = std::mem::take(&mut self.steps).into_iter().partition(|s| s.frame <= shown);
        self.steps = later;
        for s in due {
            let scan = (MapVirtualKeyW(s.more, MAPVK_VK_TO_VSC) as isize) << 16 | if (0x21..=0x28).contains(&s.more) { 1 << 24 } else { 0 };
            match s.what.as_str() {
                "shot" => shot = Some(s.arg),
                "dump" => self.dump = Some(String::new()),
                "set" => {
                    if let Some((k, v)) = s.arg.split_once('=') {
                        self.set.set(k, v.parse().unwrap_or(0));
                    }
                }
                "track" => self.track = (s.more, Default::default(), Default::default()),
                "close" => drop(PostMessageA(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0))),
                "stick" => {
                    for (v, t) in self.pads.sticks.iter_mut().zip(s.arg.split('/')) {
                        *v = t.parse::<f32>().unwrap_or(0.0) / 100.0;
                    }
                    self.pads.held = self.pads.held.or(Some(0));
                }
                "pad" => self.pads.held = Some(s.more),
                "poke" => {
                    if let Some((a, v)) = s.arg.split_once('=') {
                        put(usize::from_str_radix(a, 16).unwrap_or(0), u32::from_str_radix(v, 16).unwrap_or(0));
                    }
                }
                // patch:ADDR=HEX/ADDR=HEX...
                "patch" => for one in s.arg.split('/') {
                    let Some((a, v)) = one.split_once('=') else { continue };
                    let Ok(a) = usize::from_str_radix(a, 16) else { continue };
                    let mut was = windows::Win32::System::Memory::PAGE_PROTECTION_FLAGS(0);
                    let _ = windows::Win32::System::Memory::VirtualProtect(a as *const _, v.len() / 2, windows::Win32::System::Memory::PAGE_EXECUTE_READWRITE, &mut was);
                    for i in 0..v.len() / 2 {
                        put(a + i, u8::from_str_radix(&v[i * 2..i * 2 + 2], 16).unwrap_or(0x90));
                    }
                },
                // (G-Police) blocks:0 the game's own list of blocks, 1: ours
                "blocks" => game::OWN_BLOCKS = s.arg == "0",
                "crt" => self.crt.test(&s.arg),
                "menu" => MENU_KEYS.push(s.more as u16),
                "post" => drop(PostMessageA(Some(hwnd), WM_KEYDOWN, WPARAM(s.more as usize), LPARAM(scan | 1))),
                "down" | "up" if s.more != 0x1b && s.more != 0xd || self.triangles > 0 || self.shown % 120 == 0 => keys::press((scan >> 16 & 0xff) as u8 | if scan >> 24 != 0 { 0x80 } else { 0 }, s.what == "down"),
                "down" => drop(PostMessageA(Some(hwnd), WM_KEYDOWN, WPARAM(s.more as usize), LPARAM(scan | 1))),
                "up" => drop(PostMessageA(Some(hwnd), WM_KEYUP, WPARAM(s.more as usize), LPARAM(scan | 1 | 3 << 30))),
                "end" => music::near_end(s.more),
                "music" => log(&format!("{}: music {}", self.shown, music::about())),
                "mem" => log(&format!("{}: {:x} = {:x?}", self.shown, s.more, get::<[u32; 8]>(s.more as usize))),
                _ => {
                    log("quit");
                    { let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 0); }
                }
            }
        }
        shot
    }
}

/// The dots of the texture that half a rectangle showed on the game's own screen, from the middle of the first to the middle of the last;
/// anything else: all. (Some end a little beyond their last dot: seen in our many dots, not in the game's few.)
fn part(c: [&Corner; 3], size: [f32; 2]) -> [f32; 4] {
    let mut out = gpu::ALL;
    let at = c.map(|c| [c.u * size[0], c.v * size[1]]);
    for i in 0..2 {
        // the side along which only this one changes
        let side = [(0, 1), (1, 2), (2, 0)].into_iter().find(|(a, b)| at[*a][1 - i] == at[*b][1 - i] && at[*a][i] != at[*b][i]);
        let Some((a, b)) = side else { return gpu::ALL };
        let long = (c[a].x - c[b].x).hypot(c[a].y - c[b].y);
        let (from, to) = (at[a][i].min(at[b][i]), at[a][i].max(at[b][i]));
        let half = (to - from) / long.max(1.0) / 2.0;
        (out[i], out[i + 2]) = ((from + half).floor() + 0.5, (to - half).floor() + 0.5);
    }
    out
}
/// Instruments and text: the depth the game gives them all.
fn is_flat(c: &Corner) -> bool {
    c.w == 1.0 || c.z == 100000.0 && (c.w - 0.002).abs() < 1e-6
}
pub fn from_565(p: u16) -> [u8; 4] {
    let p = p as u32;
    [((p >> 11) * 255 / 31) as u8, ((p >> 5 & 63) * 255 / 63) as u8, ((p & 31) * 255 / 31) as u8, 255]
}

static mut MENU_OPEN: bool = false;
/// Ctrl+F6 was pressed.
/// The window is to be closed while our menu is open.
static mut CLOSING: bool = false;
static mut COMPARE: bool = false;
static mut CTRL: bool = false;
/// Scancodes for our menu (100h: extended).
static mut MENU_KEYS: Vec<u16> = Vec::new();
/// The mouse for our menu: place in the window, 0 moved, 1 left, 2 right button pressed.
static mut MOUSE: Vec<((i32, i32), u8)> = Vec::new();

/// The window's messages while the game waits. True: the game is to end.
unsafe fn messages() -> bool {
    let mut m = MSG::default();
    while PeekMessageA(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
        if m.message == WM_QUIT {
            PostQuitMessage(m.wParam.0 as i32);
            return true;
        }
        DispatchMessageA(&m);
    }
    false
}

/// The window's messages, before the game's own: takes our keys out.
unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let key = VIRTUAL_KEY(w.0 as u16);
    let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    if state().testing && [WM_ACTIVATE, WM_ACTIVATEAPP, WM_KILLFOCUS, WM_SETFOCUS].contains(&msg) && (w.0 & 0xffff == 0 || msg == WM_KILLFOCUS) {
        return LRESULT(0);
    }
    if msg == WM_KILLFOCUS {
        CTRL = false;
    } else if down || msg == WM_KEYUP || msg == WM_SYSKEYUP {
        if key == VK_CONTROL {
            CTRL = down;
        }
        let first = l.0 & 1 << 30 == 0;
        if key == VK_F10 || MENU_OPEN && down && key != VK_F4 {
            let code = (l.0 >> 16 & 0xff) as u16 | (l.0 >> 24 & 1) as u16 * 0x100;
            if down && (first || [0x148, 0x150, 0x14b, 0x14d].contains(&code)) {
                MENU_KEYS.push(code);
            }
            return LRESULT(0);
        }
        if CTRL && key == VK_F6 {
            COMPARE |= down && first;
            return LRESULT(0);
        }
    }
    if MENU_OPEN {
        match msg {
            WM_CLOSE => {
                CLOSING = true;
                return LRESULT(0);
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                let at = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
                MOUSE.push((at, if msg == WM_LBUTTONDOWN { 1 } else if msg == WM_RBUTTONDOWN { 2 } else { 0 }));
                return LRESULT(0);
            }
            WM_SETCURSOR => {
                SetCursor(None);
                return LRESULT(1);
            }
            _ => {}
        }
    }
    CallWindowProcA(std::mem::transmute::<i32, WNDPROC>(GAME_PROC), hwnd, msg, w, l)
}

/// (test) Where the game is while no picture comes: looked at from another thread.
unsafe fn watch() {
    use std::sync::atomic::*;
    use windows::Win32::System::Threading::*;
    static SHOWN: AtomicU32 = AtomicU32::new(0);
    static ON: std::sync::Once = std::sync::Once::new();
    SHOWN.fetch_add(1, Ordering::Relaxed);
    ON.call_once(|| {
        let id = GetCurrentThreadId();
        std::thread::spawn(move || {
            let Ok(t) = OpenThread(THREAD_ALL_ACCESS, false, id) else { return };
            let (mut last, mut quiet) = (0, 0);
            loop {
                std::thread::sleep(std::time::Duration::from_millis(60));
                let now = SHOWN.load(Ordering::Relaxed);
                quiet = if now == last { quiet + 1 } else { 0 };
                last = now;
                if quiet < 3 {
                    continue;
                }
                #[repr(align(16))]
                struct Aligned(CONTEXT);
                let mut c = Aligned(CONTEXT { ContextFlags: CONTEXT_FLAGS(0x10003), ..Default::default() });
                let mut calls = Vec::new();
                SuspendThread(t);
                if GetThreadContext(t, &mut c.0).is_ok() {
                    for i in 0..600usize {
                        let at = c.0.Esp as usize + i * 4;
                        if !game::readable(at) { break; }
                        let v = get::<u32>(at);
                        if (0x401000..0x4fa000).contains(&v) && calls.len() < 14 { calls.push(v); }
                    }
                }
                ResumeThread(t);
                log(&format!("quiet at {now}: {:x} < {calls:x?}", c.0.Eip));
            }
        });
    });
}

/// A crash leaves its place in the log.
unsafe extern "system" fn crashed(info: *const EXCEPTION_POINTERS) -> i32 {
    let (r, c) = (&*(*info).ExceptionRecord, &*(*info).ContextRecord);
    let mut calls = String::new();
    for i in 0..400usize {
        let v = get::<usize>(c.Esp as usize + i * 4);
        if (0x401000..0x4fa000).contains(&v) {
            calls += &format!(" {v:x}");
        }
        if calls.len() > 300 {
            break;
        }
    }
    log(&format!(
        "crash {:x} at {:x} (our DLL at {:x}), address {:x}; eax {:x} ebx {:x} ecx {:x} edx {:x} esi {:x} edi {:x}; stack{calls}",
        r.ExceptionCode.0, r.ExceptionAddress as usize, SELF, r.ExceptionInformation[1], c.Eax, c.Ebx, c.Ecx, c.Edx, c.Esi, c.Edi
    ));
    0
}
static mut SELF: usize = 0;

unsafe fn start() {
    SetUnhandledExceptionFilter(Some(crashed));
    let _ = std::fs::remove_file("enhanced.log");
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let mut steps = Vec::new();
    for s in std::env::var("PSY_TEST").unwrap_or_default().split(',') {
        let p: Vec<&str> = s.split(':').collect();
        if p.len() < 2 {
            continue;
        }
        let frame = p[0].parse().unwrap_or(0);
        let arg = p.get(2).unwrap_or(&"").to_string();
        let more = u32::from_str_radix(&arg, 16).unwrap_or(0);
        if p[1] == "key" {
            let held: u32 = p.get(3).and_then(|n| n.parse().ok()).unwrap_or(5);
            steps.push(Step { frame, what: "down".into(), arg: arg.clone(), more });
            steps.push(Step { frame: frame + held, what: "up".into(), arg, more });
        } else {
            steps.push(Step { frame, what: p[1].into(), arg, more });
        }
    }
    let game = game::find();
    log(game.map_or("not a program this is made for: no exact corners", |g| g.name));
    if let Some(g) = game {
        g.install();
        keys::install(g.input);
    }
    STATE = Some(State {
        game,
        exact: game::Exact::new(),
        leaning: 0,
        pads: pad::Pads::new(),
        controls: controls::Controls::load(),
        flight: flight::Flight::load(),
        ask: None,
        own: false,
        unsaved: false,
        track: Default::default(),
        haze: [0; 2],
        gpu: None,
        set: settings::Settings::load(),
        crt: crt_menu::Crt::load(),
        r: Render { texture: 0, smooth: 1, src: 2, dst: 1, texture_blend: 2, flat: false, blend: false, fog: false, added: false, fog_colour: 0, key: false },
        handles: vec![],
        before: vec![],
        now: true,
        part: [0.0; 4],
        size: (0, 0),
        window: HWND::default(),
        menu: overlay::Menu::new(vec![]),
        mouse: None,
        clock: clock::Clock::new(),
        shown: 0,
        triangles: 0,
        dump: None,
        testing: !steps.is_empty(),
        steps,
    });
}

#[unsafe(no_mangle)]
unsafe extern "system" fn DllMain(me: HINSTANCE, why: u32, _: *mut c_void) -> i32 {
    if why == 1 {
        SELF = me.0 as usize;
        start();
    }
    1
}
