//! What the menu holds, and what its options do.

use crate::crt_menu::Crt;
use crate::controls::Ask;
use crate::flight;
use crate::pages;
use crate::overlay::{Item, Menu, Row, Tab, Value};
use crate::settings::Settings;

/// Thousands of the game's units; 0: as the game has it.
const FAR: &[i32] = &[0, 230, 262];
const SAMPLES: &[i32] = &[1, 2, 4, 8];

fn item(id: &str, label: &str, value: Value, hint: &str) -> Row {
    Row::Item { item: Item { id: id.into(), label: label.into(), value, hint: hint.into(), inactive: false }, depth: 0 }
}
fn choice(id: &str, label: &str, options: &[&str], index: i32, hint: &str) -> Row {
    item(id, label, Value::Choice { options: options.iter().map(|s| s.to_string()).collect(), index: (index.max(0) as usize).min(options.len() - 1) }, hint)
}
fn number(id: &str, label: &str, v: i32, (min, max, step): (i32, i32, i32), hint: &str) -> Row {
    item(id, label, Value::Number { value: v, min, max, step, suffix: "%".into() }, hint)
}
fn action(id: &str, label: &str, text: &str, hint: &str) -> Row {
    item(id, label, Value::Action(text.into()), hint)
}
fn section(t: &str) -> Row {
    Row::Section(t.into())
}

pub fn build(s: &Settings, crt: &mut Crt, title: &str, flies: bool, rows: &[(Ask, &str, String)], own: bool) -> Menu {
    const FILTER: &[&str] = &["Sharp", "Smooth"];
    let samples = SAMPLES.iter().position(|l| *l == s.samples).unwrap_or(2) as i32;
    let mut m = Menu::new(vec![
        Tab {
            title: "Graphics".into(),
            page: 0,
            rows: vec![
                section("Picture"),
                choice("modern", "Renderer", &["Original (1997 card)", "Modern Renderer"], s.modern, "Original: whole dots of the game's own screen. Ctrl+F6 switches as well. The options below are for the Modern Renderer."),
                choice("samples", "Anti-aliasing", &["Off", "2x", "4x", "8x"], samples, "Smooth edges of everything drawn."),
                choice("exact", "Steady shapes", &["Off", "On"], s.exact, "On: corners are where they really are. Off: they jump from dot to dot, as in 1997."),
                section("Texture filtering"),
                choice("smooth_world", "World", FILTER, s.smooth_world, "Everything in 3D."),
                choice("smooth_flat", "Instruments and text", FILTER, s.smooth_flat, ""),
            ],
        },
        crt.tab(),
    ]);
    if flies {
        let far = FAR.iter().position(|l| *l == s.far).unwrap_or(0) as i32;
        m.tabs[0].rows.extend([
            section("City"),
            choice("far", "View distance", &["The game's own", "Further", "Furthest"], far, "How far off the haze closes in."),
            choice("display", "Instruments", &["In the middle", "At the edges"], s.display, "Where a wide picture has target, height, damage and weapons. Radar and sight stay in the middle."),
        ]);
    }
    if !rows.is_empty() {
        const NEW: &str = "What it did before gets the old one.";
        let mut pad = if flies {
            let mut names: Vec<&str> = flight::SCHEMES.iter().map(|s| s.0).collect();
            names.push("Your own");
            vec![
                section("Controller"),
                choice("scheme", "Layout", &names, s.scheme, flight::about(s.scheme)),
                choice("fly_right", "Flies with", &flight::STICKS, s.fly_right, "The stick for nose and turning."),
                choice("fly_other", "The other stick", &flight::OTHER, s.fly_other, ""),
                number("rest_zone", "Dead zone", s.rest_zone, (0, 60, 2), "How far a stick has to move before anything happens. 20 is the game's own."),
                choice("invert", "Stick up", &["Nose down", "Nose up"], s.invert, "Nose down: as in an aircraft."),
                section("Buttons"),
            ]
        } else {
            vec![
                section("Player 1"),
                choice("play_with", "Plays with", &["Controller and keyboard", "Controller", "Keyboard"], s.play_with, "Two or more players: the first has the controller, the second the keyboard; Keyboard swaps them."),
                section("Controller"),
            ]
        };
        let mut keys = vec![section("Keyboard")];
        for (ask, name, text) in rows {
            let (to, what) = if let Ask::Pad(_) = ask { (&mut pad, "button") } else { (&mut keys, "key") };
            to.push(action(&id(*ask), name, text, &format!("Enter / A, then press the new {what}. {NEW}")));
        }
        if !flies {
            pad.push(action("reset:pad", "Back to the usual buttons", "Enter", ""));
        }
        keys.push(action("reset:key", "Back to the usual keys", "Enter", "The keys of 1997."));
        m.tabs.insert(1, Tab { title: "Controls".into(), page: 0, rows: pad });
        m.tabs.insert(2, Tab { title: "Keys".into(), page: 0, rows: keys });
    }
    if !rows.is_empty() {
        let volume = pages::volumes(!flies).iter().map(|v| {
            let value = Value::Number { value: unsafe { v.now() }, min: 0, max: v.steps, step: 1, suffix: format!(" of {}", v.steps) };
            item(v.id, v.name, value, "")
        });
        let sound = Tab { title: "Sound".into(), page: 0, rows: std::iter::once(section("Volume")).chain(volume).collect() };
        m.tabs.insert(m.tabs.len() - 1, sound);
        if !flies {
            m.tabs[0].rows.push(section("Sea"));
            for (id, name, at) in pages::SEA {
                m.tabs[0].rows.push(choice(id, name, &["Off", "On"], unsafe { crate::get::<i32>(at[0]) }, ""));
            }
        }
    }
    if own {
        for t in m.tabs.iter_mut().filter(|t| ["Graphics", "Controls", "Sound"].contains(&t.title.as_str())) {
            t.rows.push(section("G-Police's own page"));
            t.rows.push(action("own", "Go to it", "Enter", "The page of 1997, with the options that are not here."));
        }
    }
    const LOST: &str = "Back to Windows. What happened since the game last saved is lost.";
    m.tabs[0].rows.extend([section("Leave"), action("exit", "Exit game", "Exit", LOST)]);
    m.heading = title.into();
    m.open = true;
    m
}

fn id(ask: Ask) -> String {
    match ask {
        Ask::Pad(i) => format!("pad:{i}"),
        Ask::Key(i) => format!("key:{i}"),
    }
}
/// The sticks, buttons and keys as they are now, or that one is waited for.
pub fn show_controls(m: &mut Menu, s: &Settings, rows: &[(Ask, &str, String)], waits: Option<Ask>) {
    for (ask, _, text) in rows {
        if let Some(item) = m.item_mut(&id(*ask)) {
            item.value = Value::Action(match ask {
                _ if waits != Some(*ask) => text.clone(),
                Ask::Pad(_) => "Press a button...".into(),
                Ask::Key(_) => "Press a key...".into(),
            });
        }
    }
    for (id, now) in [("scheme", s.scheme), ("fly_right", s.fly_right), ("fly_other", s.fly_other)] {
        if let Some(item) = m.item_mut(id) {
            if let Value::Choice { index, .. } = &mut item.value {
                *index = now as usize;
            }
            if id == "scheme" {
                item.hint = flight::about(now).into();
            }
        }
    }
}

pub enum Wish {
    /// Wait for a button or key.
    Ask(Ask),
    /// The usual buttons (true) or keys.
    Reset(bool),
    /// Out of the game.
    Exit,
    /// The game's own page.
    Own,
    /// (a volume has changed)
    Volume,
}

/// Do what was changed. What is left for the controls to do.
pub fn apply(m: &mut Menu, s: &mut Settings, crt: &mut Crt, sails: bool) -> Option<Wish> {
    let mut wish = None;
    let old = s.clone();
    for id in std::mem::take(&mut m.changed) {
        if id.starts_with("crt_") {
            if let Some(told) = crt.apply(m, &id) {
                m.status = told;
            }
            continue;
        }
        const SURE: &str = "Sure? Again";
        let Some(item) = m.item_mut(&id) else { continue };
        if let (Value::Action(t), "exit") = (&mut item.value, id.as_str()) {
            if t == SURE {
                wish = Some(Wish::Exit);
            } else {
                *t = SURE.into();
            }
            continue;
        }
        match (&item.value, id.as_str()) {
            (Value::Choice { index, .. }, "samples") => s.samples = SAMPLES[*index],
            (Value::Choice { index, .. }, "far") => s.far = FAR[*index],
            (Value::Choice { index, .. }, name) if name.starts_with("sea_") => {
                for at in pages::SEA.iter().filter(|s| s.0 == name).flat_map(|s| s.2) {
                    unsafe { crate::put(*at, *index as u32) };
                }
            }
            (Value::Number { value, .. }, "music" | "effects") => {
                for v in pages::volumes(sails).iter().filter(|v| v.id == id) {
                    unsafe { v.change(*value) };
                }
                wish = Some(Wish::Volume);
            }
            (Value::Choice { index, .. }, name) => drop(s.set(name, *index as i32)),
            (Value::Action(_), name) => {
                if name == "own" {
                    wish = Some(Wish::Own);
                } else if let Some(i) = name.strip_prefix("pad:") {
                    wish = i.parse().ok().map(|i| Wish::Ask(Ask::Pad(i)));
                } else if let Some(i) = name.strip_prefix("key:") {
                    wish = i.parse().ok().map(|i| Wish::Ask(Ask::Key(i)));
                } else if let Some(which) = name.strip_prefix("reset:") {
                    wish = Some(Wish::Reset(which == "pad"));
                }
            }
            (Value::Number { value, .. }, name) => drop(s.set(name, *value)),
            _ => {}
        }
    }
    if *s != old {
        m.status = if s.save() { "Saved".into() } else { "Could not be saved".into() };
    }
    wish
}
