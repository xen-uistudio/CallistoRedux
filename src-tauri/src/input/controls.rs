//! Tastenbelegung mit zwei Plätzen je Aktion (virtuelle Tastencodes, 0 = frei). Das Spiel behält
//! seine eigenen Tasten; in der Mission bekommt es für unsere Taste die, die es für die Aktion
//! erwartet. In seinen Menüs gelten immer die echten Tasten. Gespeichert in registry.txt.

use crate::{lang::tr, mem::*, native::*, *};
use std::collections::HashMap;

/// Die Aktionen in der Reihenfolge der Tastentabelle des Spiels.
pub const COUNT: usize = 15;
const NAMES: [&str; COUNT] = ["PitchDown", "PitchUp", "RollLeft", "RollRight", "Fire", "AirBrake", "Thrust", "Reverse", "Special", "Target", "Up", "Down", "View", "WeaponBack", "WeaponNext"];
/// Die Tasten des Originals als Platz auf der Tastatur (DIK), falls wir die Tabelle nicht kennen.
const ORIGINAL: [u8; COUNT] = [0xc8, 0xd0, 0xcb, 0xcd, 0x1d, 0x38, 0x36, 0x9d, 0x02, 0x2e, 0x1f, 0x2d, 0x39, 0x1e, 0x2c];

/// Reihenfolge und Text in den Menüs: die ersten acht sind das Fliegen, dann Waffen, dann der Rest.
pub const ROWS: [(usize, &str); COUNT] = [
    (6, "Schub (doppelt: Nachbrenner)"), (7, "Rückwärts (doppelt: Stopp)"), (0, "Nase senken"), (1, "Nase heben"),
    (2, "Nach links rollen"), (3, "Nach rechts rollen"), (10, "Steigen"), (11, "Sinken"),
    (4, "Feuer"), (13, "Vorige Waffe"), (14, "Nächste Waffe"), (9, "Ziel erfassen"),
    (5, "Luftbremse"), (12, "Ansicht wechseln"), (8, "Zusatzfunktion (Taste 1)"),
];

pub const WHEEL_UP: u8 = 0x0a;
pub const WHEEL_DOWN: u8 = 0x0b;
const ESC: u8 = 0x1b;

pub type Keys = [[u8; 2]; COUNT];
pub const DEFAULTS: Keys = [
    [0x26, 0], [0x28, 0], [0x25, b'A'], [0x27, b'D'], [1, 0xa2], [0xa0, 0xa4], [b'W', 0xa1], [b'S', 0xa3],
    [b'1', 0], [2, b'C'], [b'E', 0x20], [b'Q', b'X'], [b'V', 4], [WHEEL_UP, 0], [WHEEL_DOWN, 0x09],
];

pub static mut KEYS: Keys = DEFAULTS;
/// Was gerade gedrückt ist: virtueller Code und Platz auf der Tastatur (0 bei Maustasten).
static mut HELD: Option<HashMap<u8, u8>> = None;
/// Vom Prüfen oder vom Gamepad direkt gedrückt, nach DIK.
static mut RAW: [bool; 256] = [false; 256];
/// Vom Gamepad gehaltene Aktionen.
pub static mut PAD: [bool; COUNT] = [false; COUNT];
/// Ein Raster des Mausrads gilt so lange als gedrückt.
static mut WHEEL: [i64; 2] = [0; 2];
static mut FRAME: i64 = -10_000;

/// Die Belegung aus registry.txt.
pub fn stored() -> Keys {
    std::array::from_fn(|i| registry::number(&format!("Key{}", NAMES[i])).map_or(DEFAULTS[i], |v| [v as u8, (v >> 8) as u8]))
}
pub fn store(keys: &Keys) {
    for (name, k) in NAMES.iter().zip(keys) { registry::set_number(&format!("Key{name}"), k[0] as u32 | (k[1] as u32) << 8); }
    registry::save();
}
pub unsafe fn load() {
    KEYS = stored();
}

/// Eine Mission läuft, auch wenn sie gerade pausiert.
pub unsafe fn in_mission() -> bool {
    now_ms() - FRAME < 500
}
/// Es wird geflogen.
pub unsafe fn playing() -> bool {
    in_mission() && rd::<i32>(at::PAUSED()) == 0
}

/// Einmal je Bild der Mission.
pub unsafe fn frame() {
    FRAME = now_ms();
    pad::frame();
    update();
}

/// Platz der Aktion in der Tastentabelle des Spiels. Version 1.19 hat eine weniger.
fn place(action: usize) -> Option<usize> {
    if !image::full() { return Some(action); }
    match action { 0..=4 => Some(action), 5 => Some(7), 6 => Some(5), 7 => Some(6), 8 => None, _ => Some(action - 1) }
}

/// Die Taste, auf die das Spiel bei dieser Aktion hört.
unsafe fn code(action: usize) -> u8 {
    let table: usize = if image::known() { rd(at::KEYS()) } else { 0 };
    if table == 0 { ORIGINAL[action] } else { match place(action) { Some(i) => rd(table + 4 * i), None => 0 } }
}

/// Aus der Fensternachricht: links und rechts getrennt.
pub unsafe fn exact(key: u8, l: isize) -> u8 {
    let right = l >> 24 & 1 != 0;
    match key {
        0x10 => MapVirtualKeyW((l >> 16 & 0xff) as u32, 3) as u8,
        0x11 => if right { 0xa3 } else { 0xa2 },
        0x12 => if right { 0xa5 } else { 0xa4 },
        _ => key,
    }
}

/// Eine Taste oder Maustaste; `dik` ist ihr Platz auf der Tastatur.
pub unsafe fn input(key: u8, dik: u8, down: bool) {
    let held = HELD.get_or_insert_default();
    if down { held.insert(key, dik); } else { held.remove(&key); }
    update();
}
pub unsafe fn wheel(up: bool) {
    WHEEL[!up as usize] = now_ms() + 70;
    update();
}
/// Eine Taste nur für das Spiel, unabhängig von der Belegung.
pub unsafe fn raw(dik: usize, down: bool) {
    RAW[dik & 0xff] = down;
    update();
}
pub unsafe fn release_all() {
    HELD.get_or_insert_default().clear();
    RAW = [false; 256];
    PAD = [false; COUNT];
    update();
}

/// Legt fest, welche Tasten das Spiel als gedrückt sieht.
pub unsafe fn update() {
    let mut want = RAW;
    let held = HELD.get_or_insert_default();
    let (known, plain) = (image::known(), settings::original());
    let ours = !plain && if known { playing() } else { true };
    if !ours {
        for &dik in held.values() { want[dik as usize] = true; }
    } else {
        let now = now_ms();
        let on = |k: u8| match k { 0 => false, WHEEL_UP => now < WHEEL[0], WHEEL_DOWN => now < WHEEL[1], k => held.contains_key(&k) };
        let codes: [u8; COUNT] = std::array::from_fn(|a| code(a));
        for a in 0..COUNT { if PAD[a] || KEYS[a].iter().any(|&k| on(k)) { want[codes[a] as usize] = true; } }
        // der Rest geht durch, außer er täte im Spiel etwas, das hier nicht mehr belegt ist
        for (k, &dik) in held.iter() {
            let arrow = !known && (0x25..=0x28).contains(k);
            if arrow || !codes.contains(&dik) && !KEYS.iter().flatten().any(|b| b == k) { want[dik as usize] = true; }
        }
    }
    want[0] = false;
    for (dik, down) in want.iter().enumerate() { dinput::key(dik, *down); }
}

pub fn name(key: u8) -> String {
    match key {
        0 => "–", 1 => tr("Linke Maustaste"), 2 => tr("Rechte Maustaste"), 4 => tr("Mittlere Maustaste"), 5 => tr("Maustaste 4"), 6 => tr("Maustaste 5"),
        WHEEL_UP => tr("Mausrad vor"), WHEEL_DOWN => tr("Mausrad zurück"),
        0x08 => tr("Rücktaste"), 0x09 => "Tab", 0x0d => tr("Eingabe"), 0x10 => tr("Umschalt"), 0x11 => tr("Strg"), 0x12 => "Alt",
        0xa0 => tr("Umschalt links"), 0xa1 => tr("Umschalt rechts"), 0xa2 => tr("Strg links"), 0xa3 => tr("Strg rechts"), 0xa4 => tr("Alt links"), 0xa5 => "Alt Gr",
        0x13 => "Pause", 0x14 => tr("Feststelltaste"), 0x20 => tr("Leertaste"), 0x21 => tr("Bild auf"), 0x22 => tr("Bild ab"),
        0x23 => tr("Ende"), 0x24 => tr("Pos1"), 0x25 => tr("Links"), 0x26 => tr("Hoch"), 0x27 => tr("Rechts"), 0x28 => tr("Runter"),
        0x2d => tr("Einfg"), 0x2e => tr("Entf"), 0x5b => tr("Linke Windows-Taste"), 0x5c => tr("Rechte Windows-Taste"), 0x5d => tr("Menütaste"),
        0x6a..=0x6f => return format!("{} {}", tr("Ziffernblock"), ["*", "+", "", "-", ",", "/"][key as usize - 0x6a]),
        0x90 => tr("Num"), 0x91 => tr("Rollen"),
        b'0'..=b'9' | b'A'..=b'Z' => return (key as char).into(),
        0x60..=0x69 => return format!("{} {}", tr("Ziffernblock"), key - 0x60),
        0x70..=0x87 => return format!("F{}", key - 0x6f),
        // Satzzeichen und Umlaute liegen je nach Tastatur anders
        _ => return match unsafe { MapVirtualKeyW(key as u32, 2) } {
            c @ 33..=0xffff => char::from_u32(c).unwrap_or('?').into(),
            _ => format!("{} {key}", tr("Taste")),
        },
    }.into()
}

/// Der Hinweis, dass die Taste bisher etwas anderes tat.
pub fn was(key: u8, before: &str) -> String {
    format!("{} {} {}", name(key), tr("war bisher:"), tr(before))
}

/// Belegt einen Platz. Eine Taste gehört immer nur zu einer Aktion; liefert, was sie vorher war.
pub fn assign(keys: &mut Keys, action: usize, slot: usize, key: u8) -> Option<&'static str> {
    if key == ESC { return None; } // bleibt das Pausenmenü
    let mut before = None;
    for (other, text) in ROWS {
        for k in keys[other].iter_mut().filter(|k| **k == key) {
            *k = 0;
            if other != action { before = Some(text); }
        }
    }
    keys[action][slot] = key;
    before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jede_aktion_einmal() {
        let mut all = ROWS.map(|r| r.0);
        all.sort();
        assert_eq!(all, std::array::from_fn(|i| i));
        let mut used: Vec<u8> = DEFAULTS.iter().flatten().copied().filter(|k| *k != 0).collect();
        let n = used.len();
        used.sort();
        used.dedup();
        assert_eq!(used.len(), n);
    }

    #[test]
    fn taste_wandert() {
        let mut k = DEFAULTS;
        assert_eq!(assign(&mut k, 4, 1, b'W'), Some("Schub (doppelt: Nachbrenner)"));
        assert_eq!((k[4][1], k[6][0]), (b'W', 0));
        assert_eq!(assign(&mut k, 4, 0, ESC), None);
        assert_eq!(k[4][0], 1);
    }
}
