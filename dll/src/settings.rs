//! `enhanced.ini` beside the game: `name = number` lines.

const FILE: &str = "enhanced.ini";

macro_rules! settings {
    ($($(#[$doc:meta])* $name:ident = $default:expr;)*) => {
        #[derive(Clone, PartialEq)]
        pub struct Settings { $($(#[$doc])* pub $name: i32),* }
        impl Settings {
            pub fn load() -> Settings {
                let mut s = Settings { $($name: $default),* };
                for line in std::fs::read_to_string(FILE).unwrap_or_default().lines() {
                    let Some((k, v)) = line.split_once('=') else { continue };
                    let Ok(v) = v.trim().parse() else { continue };
                    match k.trim() { $(stringify!($name) => s.$name = v,)* _ => {} }
                }
                s
            }
            pub fn save(&self) -> bool {
                let mut t = String::new();
                $(t += &format!("{} = {}\r\n", stringify!($name), self.$name);)*
                std::fs::write(FILE, t).is_ok()
            }
            /// The menu's options have these names.
            pub fn set(&mut self, name: &str, v: i32) -> bool {
                match name { $(stringify!($name) => self.$name = v,)* _ => return false }
                true
            }
        }
    };
}

settings! {
    /// 1: the Modern Renderer, 0: as the game's own card drew it.
    modern = 1;
    /// 1: as wide as the display, 0: 4:3.
    wide = 1;
    /// Samples per pixel: 1, 2, 4, 8.
    samples = 4;
    /// 1: corners where they really are, 0: on whole dots of the game's screen.
    exact = 1;
    /// Smooth textures.
    smooth_world = 1;
    /// (instruments, text, menus)
    smooth_flat = 0;
    /// In a wide picture: 1: the instruments at its edges, 0: where a 4:3 one has them.
    display = 1;
    /// G-Police: how far one sees, in thousands of its units (0: its own setting).
    far = 262;
    /// Overboard, the first player: 0: controller and keyboard, 1: controller, 2: keyboard.
    play_with = 0;
    /// G-Police's pad: the layout (4: the player's own), the stick that flies (1: right), what the other one does.
    scheme = 0;
    fly_right = 0;
    fly_other = 0;
    /// Its dead zone, in hundredths; 1: stick up is nose up.
    rest_zone = 20;
    invert = 0;
    /// Lines of the game's own screen (0: our choice). Sets the size of Overboard's instruments.
    lines = 0;
    /// 1: pictures between the game's steps, one for each of the display's.
    smooth = 1;
}
