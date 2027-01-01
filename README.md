# G-Police Enhanced

**Psygnosis' 1997 gunship shooter over the domed city of Callisto, with a modern renderer, widescreen, a further view and twin-stick controls.**

The original Windows game, running on today's computers and on the Steam Deck. No emulator, no wrappers, one program.

<p align="center">
  <img src="assets/city-ultrawide.jpg" width="100%" alt="G-Police Enhanced on Windows at 3840 x 1600: the gunship from behind, engines burning blue, diving between towers with lit windows towards a street full of traffic">
</p>
<p align="center"><em>Mission 1, on Windows at 3840 x 1600 (21:9 ultrawide).</em></p>

<table>
  <tr>
    <td width="50%"><img src="assets/dome.jpg" alt="The gunship crossing the city below the honeycomb of the dome, an advertising board on a building to the right"></td>
    <td width="50%"><img src="assets/cockpit.jpg" alt="The view from the cockpit, flying between two towers with lit windows"></td>
  </tr>
</table>

<p align="center"><em>Outside and cockpit views, with the Modern Renderer.</em></p>

> [!IMPORTANT]
> No game files are included. You need your own G-Police CD for the PC.

## Why this exists

G-Police felt extremely cinematic and open world at the time, and modern controls, mainly dual analogue sticks, make it even better:
flying on one stick, altitude on the other, thrust on the triggers. On a modern system, though, it stops at a CD check, asks for
its installer's registry key, and doesn't know what to do with a modern controller. This sorts that out, and then gives the city the picture it
deserved.

## What this project is (and what it isn't)

This project is about keeping an old game going: getting it to work on modern systems, in a way that suits modern screens and modern
controllers and does what players expect today, so that people can keep playing the games they own.

It **isn't** a remaster. There are no new models, no hi-res textures and no attempt to make everything HD or 4K. The gunships, the city
and the music are the ones from the 1997 CD. They are drawn sharply, smoothly and at the shape of your screen, and the game
underneath is still the original.

There is no official remake or remaster of G-Police that I know of. If one ever comes, please buy it, and support the people keeping
these games alive.

## What's new

### The picture

- **The Modern Renderer**: everything is drawn on the GPU (Direct3D 11) at your display's resolution, with anti-aliasing.
- **Widescreen**, at any aspect ratio up to ultrawide: you see more of the city at the sides (Hor+), nothing is stretched. The instruments
  can move out to the edges, or stay in the middle.
- **See further**: the haze closes in further away, so there is more city ahead of you. The original distance is an option.
- **Steady shapes**: buildings no longer shiver as you fly past. The game put every corner on a whole dot of its screen; now they are
  where they really are.
- **Your choice of look**: filtered or sharp textures, separately for the world and for the instruments and text.
- **CRT filters**: 108 RetroArch CRT shaders (crt-royale, crt-geom, crt-guest-advanced and many more), through a built-in port
  of [ShaderGlass](https://github.com/mausimus/ShaderGlass).

### The controls

- **Controllers as they should be**: any Xbox controller works from the first start, with analogue steering and analogue thrust.
- **Four layouts**, two of them twin-stick, **and your own**: any action on any button, either stick for flying, dead zone, and
  stick up as nose down or nose up.
- **The keyboard beside it**, at any time, with every key changeable.

### The rest

- **One menu for everything**: press View (or F10). The game waits while it is open, and its own options pages lead there too.
- **Exit game** from that menu, at any moment, instead of through screen after screen.
- **It installs the game for you**, straight from your CD image, in a few seconds. No setup program.
- **The CD's soundtrack**, without the CD, kept without any loss.
- **The original look** is still there: set the renderer to *Original (1997 card)*, or press Ctrl+F6 to compare.

## Setting up

1. Make a new folder and unzip this program into it.
2. Put your CD in the same folder, as a CD image (`.cue` and `.bin`, or CloneCD's `.ccd` and `.img`).
3. Run `GPoliceEnhanced.exe`.

```
GPoliceEnhanced.exe
GPolice.cue
GPolice.bin
```

The image's name does not matter, and if there is none in the folder, a window asks you for it. The first start installs the
game into a folder named `game` (about 590 MB). If it is interrupted, just run it again.

**The CD image is not needed after that.**

An `.iso` works too, but has no music. The program knows one version of the game: the US CD, the "AGP Enhanced" release (1.18). The program checks this, and says so if yours is another one.

To update, replace `GPoliceEnhanced.exe` with the new one. Your settings and saved games stay.

### Steam Deck

1. Set up the folder as above, anywhere on the Deck.
2. In Desktop Mode, open Steam: *Games > Add a Non-Steam Game to My Library*, browse to `GPoliceEnhanced.exe` and add it.
3. In the shortcut's *Properties*:
   - *Compatibility*: force **Proton 11**.
   - *Launch options*: none needed.
   - *Controller*: the **Gamepad** layout.
4. Back in Gaming Mode, play.

## Controls

The *Standard* layout. The others, and your own buttons, are in the menu under *Controls*.

| Action | Controller | Keyboard |
|---|---|---|
| Nose down / up, turn | Left stick | Arrow keys |
| Thrust forward / back | RT / LT | Right Shift / Right Ctrl |
| Climb / descend | Right stick up / down | S / X |
| Fire | A | Left Ctrl |
| Airbrake | B | Left Alt |
| Scan | RB | C |
| Next / previous weapon | LB / X | A / Z |
| Change view | Y | Space |
| Look around (cockpit) | D-pad | |
| Pause | Menu (Start) | Esc |
| Skip a film | A or Menu (Start) | Enter |
| **The menu** | | |
| Open / close | View (Back) | F10 |
| Move, change | D-pad or left stick | Arrow keys or mouse |
| Previous / next tab | LB / RB | Page Up / Page Down |
| **To compare** | | |
| Original picture / Modern Renderer | | Ctrl+F6 |

The other layouts:

| Layout | Flying | Thrust | Climb / descend | Fire | Airbrake |
|---|---|---|---|---|---|
| Trigger fire | Left stick | RB / LB | Right stick | RT | LT |
| Twin stick | Right stick | Left stick | RB / LB | RT | LT |
| Twin stick, left-handed | Left stick | Right stick | RB / LB | RT | LT |

**Controllers: XInput** (Xbox controllers and pads that act as one). For a PlayStation controller, add the game to Steam as
a non-Steam game with Steam Input on, or use DS4Windows, so that it appears as an Xbox controller.

## Settings

Press **View** (keyboard: F10) and change the tab with LB / RB. Everything is kept in the folder `game`: `enhanced.ini`,
`enhancedkeys.ini`, `enhancedcrt.ini`, and the game's own `GPOLICE.CFG`. Saved games are in `GPOLICE.SAV`.

| | |
|---|---|
| **Graphics** | |
| Renderer | *Modern Renderer*, or *Original (1997 card)* |
| Anti-aliasing | off, 2x, 4x (default), 8x |
| Steady shapes | on (default), or corners on whole dots as in 1997 |
| Texture filtering | for the world, and for instruments and text |
| View distance | the game's own, further, furthest (default) |
| Instruments | at the edges (default) or in the middle |
| Exit game | back to Windows |
| **Controls, Keys** | layout, sticks, dead zone, stick up, every button and key |
| **Sound** | music and sound effects |
| **CRT** | the CRT filters and their settings |

The game's own graphics, controls and sound pages open these tabs. *Go to it*, at the end of a tab, still opens the game's own page, for
the options that are not in ours (traffic, gamma and a few more).

## Known limits

- The menus and the films are 4:3 pictures: black bars at the sides on a wide screen.
- Not yet played through from start to end. If something looks wrong, see [Issues and Pull Requests](#issues-and-pull-requests).
- Images from Alcohol 120% (`.mds`) should work, but have not been tried with this game.

If something goes wrong, `game\enhanced.log` often says why.

## Issues and Pull Requests

**Found a bug? Please report it.** Real problems get looked at, and a good report is what gets them fixed. I need to be able to make it
happen here, so please include:

- what you did, step by step, from starting the game to the moment it went wrong,
- what happened, and what you expected instead,
- where in the game it was (which mission, which view), and whether it happens every time,
- your version of GPoliceEnhanced, your system (Windows version or Steam Deck, graphics card, screen resolution) and your controller,
- screenshots or a short video, if it is something you can see,
- the file `game\enhanced.log` from straight after it happened.

It also helps to know whether the original picture (Ctrl+F6) has the same problem.

**Issues made without effort will just be closed.** "It doesn't work" on its own gives me nothing to go on.

**Issues are for bugs, not for feature requests** outside the scope of the original game or the spirit of this enhancement (see
[What this project is](#what-this-project-is-and-what-it-isnt)). Requests for things like new models, new content or new game modes will be closed.

**Want to do something new? Send a pull request**, and I can have a look. Fixes for real bugs are very welcome that way too. Please say
what it changes and how you tested it, and don't include any game files.

And feel free to fork: the code is GPL v3, so you can take it in your own direction.

## How it works

`GPoliceEnhanced.exe` copies the game's files from your CD image and makes a changed copy of `GPOLICE.EXE`; the CD's original stays beside it as
`gpolice_cd.exe`. The game's own code still runs the show. It draws through an early version of Direct3D; the copy loads our DLL, `gpenh.dll`,
instead of Windows' `ddraw.dll`. That draws the same things with Direct3D 11, and makes the other changes in memory while the game
runs. It is written in Rust. Nothing of the game itself is in this repository.

- **The launcher** (`launcher/`): the first-run window, the install, the changed bytes (`patches.rs`, made by `tools/make_patches.py`),
  and the start of the game.
- **The CD image** (`disc/`): reads `.cue`, `.ccd`, `.mds` and `.iso` images, their files and music tracks.
- **The Modern Renderer** (`dll/src/dd.rs`, `d3d.rs`, `gpu.rs`, `shader.hlsl`), and what it has to know of each game (`game.rs`).
- **The controls** (`flight.rs`, `pad.rs`), **the music** (`music.rs`).
- **The menu** (`menu.rs`, `overlay.rs`, `pages.rs`, `settings.rs`).
- **The CRT filters** (`crt/`, `dll/src/crt_menu.rs`).

## Building from source

On Windows, with Rust (stable), Visual Studio 2022's C++ build tools and Git Bash:

```
rustup target add i686-pc-windows-msvc x86_64-pc-windows-msvc
sh build.sh
```

The program is `dist/GPoliceEnhanced.exe`. `sh build.sh test` runs the tests, and `python release/make_zip.py gpolice` packs the zip.

G-Police and Overboard! were made with the same 3D library, so one source tree does both games, and `build.sh` builds both programs. The
same source is in [overboard-enhanced](https://github.com/framerateuk/overboard-enhanced).

The CRT shader library is not in this repository. The release has it inside; to build with it, make the file with the `srtool
crt-pack` tool of [racrally-recomp](https://github.com/framerateuk/racrally-recomp) and put it at `work/crt-shaders.pak`. Without it
everything else works, and the CRT tab says that it is missing.

## The earlier kit

This repository used to hold a set of Python scripts that prepared the game for dgVoodoo2 and ogg-winmm. They are still here, under the
tag [`python-kit`](../../tree/python-kit). This program does what they did, and needs none of that.

## Legal

This project contains **no part of the original game**: no game data and no executables. It installs and runs the copy you
provide.

*G-Police* is © its rights holders; it was published by Psygnosis. This project is not affiliated with or endorsed by them.

The code is released under the **GNU General Public License v3.0** ([LICENSE](LICENSE)).

## Credits

- **Psygnosis**, for the original game.
- **Rick-Barber**, for [ScreamerRally-Recomp](https://github.com/Rick-Barber/ScreamerRally-Recomp): the menu and the CD
  image reader come from it.
- **mausimus**, for ShaderGlass, and the libretro shader authors (CRT filters).
- **claxon** and **flacenc**, the FLAC libraries used for the music.
- Developed with [Claude Code](https://claude.com/claude-code).
