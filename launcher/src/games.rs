//! The two games: their CDs, files and names.

use crate::patches;

pub struct Game {
    /// Of ours, for the window.
    pub title: &'static str,
    pub name: &'static str,
    /// Its program on the CD, the sum of the version known here, and where that goes: last, so it is there only if all the rest is.
    pub exe: &'static str,
    pub sha256: &'static str,
    pub original: &'static str,
    /// The changed copy.
    pub program: &'static str,
    pub length: usize,
    pub patches: patches::Patches,
    /// Our DLL's name for this game.
    pub dll: &'static str,
    /// The files of the CD that are needed, as the game calls them.
    pub files: &'static [&'static str],
    /// The game's own settings to begin with.
    pub settings: (&'static str, &'static str),
    /// Of the window: behind, the bar's trough, the accent, the text on it.
    pub colours: [[u32; 3]; 4],
}

pub static GPOLICE: Game = Game {
    title: "G-Police Enhanced",
    name: "G-Police",
    exe: "GPOLICE.EXE",
    sha256: "8c7580637b8d464dce3a70b077ae759548e2c709931e62af6e598662d472d318",
    original: "gpolice_cd.exe",
    program: "GPOLICE.EXE",
    length: patches::GPOLICE_LENGTH,
    patches: patches::GPOLICE,
    dll: "gpenh.dll",
    files: &[
        "LINGO.DAT", "RES.RDR", "RES.RDA", "RES.RDI", "RES.RDT", "RES.RDX", "DISK1.RDT", "DISK2.RDT", "README.TXT", "INTA.MPG", "INTH.MPG", "HORTA.MPG",
        "OUTA.MPG", "CAM1A.MPG", "CAM2A.MPG", "CAM3A.MPG", "CAM4A.MPG", "CAM5A.MPG", "CAM6A.MPG", "CAM7A.MPG", "STR1A.MPG", "STR2A.MPG", "STR3A.MPG", "STR4A.MPG",
        "STR5A.MPG", "STR6A.MPG",
    ],
    settings: ("GPOLICE.CFG", include_str!("gpolice.cfg")),
    colours: [[14, 20, 30], [38, 52, 70], [240, 140, 50], [32, 14, 0]],
};

pub static OVERBOARD: Game = Game {
    title: "Overboard! Enhanced",
    name: "Overboard!",
    exe: "OB.EXE",
    sha256: "eada7fd94364f42ea10a2317f16c9df313d41e15ea9cb37303931f831a1f3717",
    original: "ob_cd.exe",
    program: "Ob.exe",
    length: patches::OVERBOARD_LENGTH,
    patches: patches::OVERBOARD,
    dll: "obenh.dll",
    files: &[
        "RES.RDR", "RES.RDA", "RES.RDT", "s3detdll.dll", "README.TXT", "psyglogo.mpx", "dolby.mpx", "intro.mpx", "GAMEOVER.MPX", "COMPLETE.MPX",
    ],
    // (empty, as on the CD: its own settings)
    settings: ("ob.cfg", ""),
    colours: [[12, 34, 48], [30, 66, 86], [226, 188, 96], [40, 22, 0]],
};
