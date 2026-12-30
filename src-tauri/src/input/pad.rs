//! Gamepad über XInput. In der Mission feste Belegung, in Menüs Steuerkreuz, A und B.

use crate::{controls, native::*, *};

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Pad { packet: u32, buttons: u16, left: u8, right: u8, lx: i16, ly: i16, rx: i16, ry: i16 }

static mut READ: usize = 0;
static mut LOADED: bool = false;
static mut NEXT: i64 = 0;
static mut NOW: Option<Pad> = None;
static mut MENU: [bool; 6] = [false; 6];

unsafe fn poll() {
    if !LOADED {
        LOADED = true;
        for dll in [c"xinput1_4.dll", c"xinput9_1_0.dll"] {
            let m = LoadLibraryA(dll.as_ptr().cast());
            if m != 0 { READ = GetProcAddress(m, c"XInputGetState".as_ptr() as usize); }
            if READ != 0 { break; }
        }
    }
    // ohne Gerät dauert die Abfrage lange: nur alle zwei Sekunden nachsehen
    if READ == 0 || NOW.is_none() && now_ms() < NEXT { return; }
    NEXT = now_ms() + 2000;
    let mut p = Pad::default();
    let f: extern "system" fn(u32, *mut Pad) -> u32 = std::mem::transmute(READ);
    NOW = (f(0, &mut p) == 0 && !settings::original()).then_some(p);
}

/// Der linke Stick, rechts und unten positiv, mit totem Bereich.
pub unsafe fn stick() -> (f32, f32) {
    let Some(p) = NOW else { return (0.0, 0.0) };
    shape(p.lx as f32 / 32767.0, -p.ly as f32 / 32767.0)
}

fn shape(x: f32, y: f32) -> (f32, f32) {
    const DEAD: f32 = 0.2;
    let n = (x * x + y * y).sqrt();
    if n < DEAD { return (0.0, 0.0); }
    let k = ((n - DEAD) / (1.0 - DEAD)).min(1.0).powf(1.5) / n;
    (x * k, y * k)
}

/// Einmal je Bild der Mission.
pub unsafe fn frame() {
    poll();
    let Some(p) = NOW else { controls::PAD = Default::default(); return };
    let b = |bit: u16| p.buttons & bit != 0;
    let mut on = [false; controls::COUNT];
    on[4] = b(0x200) || b(0x1000);  // RB, A: Feuer
    on[5] = b(0x100);               // LB: Luftbremse
    on[6] = p.right > 60;           // RT: Schub
    on[7] = p.left > 60;            // LT: zurück
    on[8] = b(0x80);                // rechter Stick gedrückt
    on[9] = b(0x2000);              // B: Ziel
    on[10] = b(1) || p.ry > 16000;  // hoch: steigen
    on[11] = b(2) || p.ry < -16000; // runter: sinken
    on[12] = b(0x8000);             // Y: Ansicht
    on[13] = b(4);                  // links, rechts oder X: Waffe
    on[14] = b(8) || b(0x4000);
    controls::PAD = if controls::playing() { on } else { Default::default() };
    menu(p, controls::in_mission() && !controls::playing());
}

/// Einmal je Bild außerhalb der Mission.
pub unsafe fn menus() {
    poll();
    match NOW { Some(p) => menu(p, true), None => menu(Pad::default(), true) }
}

/// In unseren eigenen Menüs: als Tastennachrichten an deren Fenster.
pub unsafe fn overlay(hwnd: H) {
    poll();
    let now = buttons(NOW.unwrap_or_default(), true);
    for (i, vk) in [0x1b, 0x0d, 0x26, 0x28, 0x25, 0x27].into_iter().enumerate() {
        if now[i] != MENU[i] { PostMessageW(hwnd, if now[i] { 0x100 } else { 0x101 }, vk, 0); }
    }
    MENU = now;
}

/// Tasten für die Menüs des Spiels und das Pausenmenü (Start).
unsafe fn menu(p: Pad, all: bool) {
    let now = buttons(p, all);
    if at::film() && (now[0] && !MENU[0] || now[1] && !MENU[1]) { window::skip_film(); }
    for (i, dik) in [1, 0x1c, 0xc8, 0xd0, 0xcb, 0xcd].into_iter().enumerate() {
        if now[i] == MENU[i] { continue; }
        if front::on() { if now[i] { front::key([0x1b, 0x0d, 0x26, 0x28, 0x25, 0x27][i]); } } else { controls::raw(dik, now[i]); }
    }
    MENU = now;
}

/// Zurück, Auswählen, hoch, runter, links, rechts.
fn buttons(p: Pad, all: bool) -> [bool; 6] {
    let b = |bit: u16| p.buttons & bit != 0;
    [b(0x10) || all && b(0x2000), all && b(0x1000), all && (b(1) || p.ly > 16000), all && (b(2) || p.ly < -16000), all && (b(4) || p.lx < -16000), all && (b(8) || p.lx > 16000)]
}

#[cfg(test)]
mod tests {
    #[test]
    fn stick_mit_totem_bereich() {
        assert_eq!(super::shape(0.1, 0.1), (0.0, 0.0));
        let (x, y) = super::shape(1.0, 0.0);
        assert!((x - 1.0).abs() < 1e-5 && y == 0.0);
    }
}
