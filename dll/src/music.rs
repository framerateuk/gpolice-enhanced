//! The CD music. Both games play tracks through MCI (time format TMSF: track, minute, second, frame, a byte each) and look now and then
//! whether it has ended, to begin again. Here the CD is the folder `Music` (`Track02.flac` on), played through waveOut; what is to
//! repeat goes on at once, without the pause.

use crate::{get, log, put};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const RATE: u64 = 44100;
/// Frames in a buffer, buffers waiting: a quarter of a second.
const FRAMES: usize = 2205;
const BUFFERS: usize = 5;

/// 0 to FFFFh, as the game's slider sets it.
static VOLUME: AtomicU32 = AtomicU32::new(0xffff);
/// The number of the order that is being played, 0: none.
static PLAYING: AtomicU32 = AtomicU32::new(0);
/// Track, and the frame in it that is heard.
static TRACK: AtomicU32 = AtomicU32::new(0);
static AT: AtomicU32 = AtomicU32::new(0);
static PLAYER: Mutex<Option<Sender<Option<Song>>>> = Mutex::new(None);
/// The game's: whether to repeat, and the track it began with.
static mut REPEAT: [usize; 2] = [0; 2];

/// A track and a frame in it.
type Place = (u32, u64);
struct Song {
    number: u32,
    from: Place,
    to: Place,
    /// Where it begins again.
    again: Option<u32>,
}

/// The frames of each track, 0: no such file.
fn lengths() -> &'static [u64; 100] {
    static ALL: std::sync::OnceLock<[u64; 100]> = std::sync::OnceLock::new();
    ALL.get_or_init(|| std::array::from_fn(|t| claxon::FlacReader::open(file(t as u32)).ok().and_then(|r| r.streaminfo().samples).unwrap_or(0)))
}
fn file(track: u32) -> String {
    format!("Music/Track{track:02}.flac")
}
fn last() -> u32 {
    lengths().iter().rposition(|n| *n > 0).unwrap_or(0) as u32
}

/// None: silence.
fn order(song: Option<Song>) {
    PLAYING.store(song.as_ref().map_or(0, |s| s.number), Relaxed);
    if let Some(s) = &song {
        TRACK.store(s.from.0, Relaxed);
        AT.store(s.from.1 as u32, Relaxed);
    }
    let mut player = PLAYER.lock().unwrap_or_else(|e| e.into_inner());
    let to = player.get_or_insert_with(|| {
        let (to, orders) = channel();
        std::thread::spawn(move || play(orders));
        to
    });
    let _ = to.send(song);
}
/// For test runs: on to two seconds before the track's end, as part of `tracks` that repeat.
pub fn near_end(tracks: u32) {
    let t = TRACK.load(Relaxed);
    order(Some(Song { number: u32::MAX, from: (t, lengths()[t as usize].saturating_sub(2 * RATE)), to: (t + tracks, 0), again: Some(t) }));
}
/// For test runs.
pub fn about() -> String {
    format!("track {} at {:.1} s{}, volume {:x}", TRACK.load(Relaxed), AT.load(Relaxed) as f32 / RATE as f32, if PLAYING.load(Relaxed) > 0 { "" } else { " (stopped)" }, VOLUME.load(Relaxed))
}

fn place(tmsf: [u8; 4]) -> Place {
    let [t, m, s, f] = tmsf.map(u64::from);
    (t as u32, ((m * 60 + s) * 75 + f) * RATE / 75)
}
/// Minute, second, frame.
fn time(at: u64) -> [u8; 3] {
    let f = at * 75 / RATE;
    [(f / 4500) as u8, (f / 75 % 60) as u8, (f % 75) as u8]
}

/// mciSendCommandA
unsafe extern "system" fn command(_device: u32, what: u32, flags: u32, more: usize) -> u32 {
    match what {
        // MCI_OPEN: the device's number
        0x803 => put(more + 4, 1u32),
        // MCI_CLOSE, MCI_STOP, MCI_PAUSE (they go on by playing from where it was)
        0x804 | 0x808 | 0x809 => order(None),
        // MCI_PLAY: from (4) to (8)
        0x806 => {
            let from = if flags & 4 != 0 { place(get(more + 4)) } else { (TRACK.load(Relaxed), AT.load(Relaxed) as u64) };
            // (G-Police "goes on" when it starts, before anything has played: MCIERR_OUTOFRANGE)
            if lengths().get(from.0 as usize).is_none_or(|n| *n == 0) {
                return 282;
            }
            let to = if flags & 8 != 0 { place(get(more + 8)) } else { (from.0 + 1, 0) };
            let [repeat, first] = REPEAT;
            let again = (get::<u32>(repeat) != 0).then(|| get::<u32>(first)).filter(|t| (1..=from.0).contains(t));
            log(&format!("music: track {} at {} to {} at {}{}", from.0, from.1, to.0, to.1, if again.is_some() { ", repeated" } else { "" }));
            static COUNT: AtomicU32 = AtomicU32::new(1);
            order(Some(Song { number: COUNT.fetch_add(1, Relaxed), from, to, again }));
        }
        // MCI_STATUS: what (+8), of the track (+12) if flag 10h
        0x814 => {
            let track = if flags & 0x10 != 0 { get::<u32>(more + 12) } else { 0 };
            let length = lengths().get(track as usize).copied().unwrap_or(0);
            put(more + 4, match get::<u32>(more + 8) {
                1 => {
                    let [m, s, f] = time(if track > 0 { length } else { lengths().iter().sum() });
                    u32::from_le_bytes([m, s, f, 0])
                }
                2 if track > 0 => track,
                2 => {
                    let [m, s, f] = time(AT.load(Relaxed) as u64);
                    u32::from_le_bytes([TRACK.load(Relaxed) as u8, m, s, f])
                }
                3 => last(),
                4 => 525 + (PLAYING.load(Relaxed) > 0) as u32,
                5 => (last() > 0) as u32,
                8 => TRACK.load(Relaxed),
                // the track's kind: music, or not
                0x4001 => 0x440 + (length == 0) as u32,
                _ => 0,
            });
        }
        _ => {}
    }
    0
}
unsafe extern "system" fn devices() -> u32 {
    1
}
/// auxGetDevCapsA: "is a CD" (+28h) and "has a volume" (+2Ch) are looked at, and the name.
unsafe extern "system" fn caps(_: usize, to: usize, size: u32) -> u32 {
    std::ptr::write_bytes(to as *mut u8, 0, size.min(0x30) as usize);
    put(to + 0x28, 1u16);
    put(to + 0x2c, 1u32);
    0
}
unsafe extern "system" fn volume(_: u32, to: *mut u32) -> u32 {
    *to = VOLUME.load(Relaxed) * 0x10001;
    0
}
unsafe extern "system" fn set_volume(_: u32, v: u32) -> u32 {
    VOLUME.store(v & 0xffff, Relaxed);
    0
}

/// Puts these in place of the game's WINMM functions (its import table).
pub unsafe fn install(sails: bool) {
    let (aux, mci) = if sails { (0x4b1308, 0x4b132c) } else { (0x4f8368, 0x4f838c) };
    REPEAT = if sails { [0x4d13c8, 0x4d13d4] } else { [0x52c348, 0x52c34c] };
    let mut was = PAGE_PROTECTION_FLAGS(0);
    let _ = VirtualProtect(aux as *const _, mci + 4 - aux, PAGE_EXECUTE_READWRITE, &mut was);
    for (at, to) in [
        (aux, caps as *const () as usize),
        (aux + 4, devices as *const () as usize),
        (aux + 8, volume as *const () as usize),
        (aux + 12, set_volume as *const () as usize),
        (mci, command as *const () as usize),
    ] {
        put(at, to);
    }
}

/// A track being read.
struct Samples {
    reader: claxon::FlacReader<std::fs::File>,
    block: Option<claxon::Block>,
    taken: u32,
    track: u32,
    /// Frames read.
    at: u64,
}
impl Samples {
    fn open((track, from): Place) -> Option<Samples> {
        let reader = match claxon::FlacReader::open(file(track)) {
            Ok(r) if r.streaminfo().channels == 2 && r.streaminfo().bits_per_sample == 16 => r,
            _ => {
                log(&format!("music: {} is missing or no 16-bit stereo", file(track)));
                return None;
            }
        };
        let mut s = Samples { reader, block: None, taken: 0, track, at: 0 };
        // (FLAC has to be read up to there)
        while s.at < from && s.next().is_some() {}
        Some(s)
    }
    fn next(&mut self) -> Option<[i32; 2]> {
        while self.block.as_ref().is_none_or(|b| self.taken >= b.duration()) {
            let old = self.block.take().map_or_else(Vec::new, |b| b.into_buffer());
            self.block = Some(self.reader.blocks().read_next_or_eof(old).ok().flatten()?);
            self.taken = 0;
        }
        let b = self.block.as_ref()?;
        self.taken += 1;
        self.at += 1;
        Some([0, 1].map(|c| b.sample(c, self.taken - 1)))
    }
}
impl Song {
    /// The next frame: of this track, the next one, or from the beginning again.
    fn next(&self, s: &mut Samples) -> Option<[i32; 2]> {
        // (two hundredths short of the end is the end: times are in 1/75 s)
        let stop = self.to.0 == s.track && s.at >= self.to.1 && self.to.1 + RATE / 50 < lengths()[s.track as usize % 100];
        if let (false, Some(v)) = (stop, s.next()) {
            return Some(v);
        }
        let more = s.track + 1 < self.to.0 || s.track + 1 == self.to.0 && self.to.1 > 0;
        let next = if more { s.track + 1 } else { self.again? };
        *s = Samples::open((next, 0))?;
        log(&format!("music: on with track {next}"));
        s.next()
    }
}

struct Buffer {
    data: Box<[i16; FRAMES * 2]>,
    head: Box<WAVEHDR>,
    used: bool,
    /// Where the music is after it.
    after: Place,
}

/// The thread that plays.
fn play(orders: Receiver<Option<Song>>) {
    let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
    let mut out = HWAVEOUT::default();
    let r = unsafe { waveOutOpen(Some(&mut out), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) };
    if r != 0 {
        log(&format!("music: no sound output ({r})"));
        return;
    }
    let size = size_of::<WAVEHDR>() as u32;
    let mut buffers: Vec<Buffer> = (0..BUFFERS).map(|_| Buffer { data: Box::new([0; FRAMES * 2]), head: Default::default(), used: false, after: (0, 0) }).collect();
    for b in &mut buffers {
        b.head.lpData = windows::core::PSTR(b.data.as_mut_ptr().cast());
        b.head.dwBufferLength = (FRAMES * 4) as u32;
        unsafe { waveOutPrepareHeader(out, &mut *b.head, size) };
    }
    let testing = std::env::var_os("PSY_TEST").is_some();
    let mut song: Option<(Song, Samples)> = None;
    let mut gain = 0.0f32;
    let mut ended = false;
    loop {
        let order = if song.is_some() { orders.recv_timeout(Duration::from_millis(10)) } else { orders.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        match order {
            Ok(order) => {
                unsafe { waveOutReset(out) };
                buffers.iter_mut().for_each(|b| b.used = false);
                song = order.and_then(|s| {
                    let from = Samples::open(s.from)?;
                    Some((s, from))
                });
                ended = false;
                gain = VOLUME.load(Relaxed) as f32 / 65535.0;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let Some((s, samples)) = &mut song else { continue };
        // (silent behind other windows, as the game's sounds are)
        let front = testing || unsafe { GetForegroundWindow() == crate::dd::HWND_ };
        let volume = if front { VOLUME.load(Relaxed) as f32 / 65535.0 } else { 0.0 };
        for b in &mut buffers {
            if b.used && b.head.dwFlags & WHDR_DONE != 0 {
                b.used = false;
                TRACK.store(b.after.0, Relaxed);
                AT.store(b.after.1 as u32, Relaxed);
            }
            if b.used || ended {
                continue;
            }
            for f in b.data.chunks_exact_mut(2) {
                let v = if ended { None } else { s.next(samples) };
                ended |= v.is_none();
                // (no steps to be heard when the slider moves)
                gain += (volume - gain) * 0.002;
                for (to, v) in f.iter_mut().zip(v.unwrap_or_default()) {
                    *to = (v as f32 * gain) as i16;
                }
            }
            b.after = (samples.track, samples.at);
            b.used = true;
            unsafe { waveOutWrite(out, &mut *b.head, size) };
        }
        if ended && buffers.iter().all(|b| !b.used) {
            // (unless the game has just asked for another)
            let _ = PLAYING.compare_exchange(s.number, 0, Relaxed, Relaxed);
            song = None;
        }
    }
}
