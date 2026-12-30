//! DirectInput für das Spiel: Tastatur und Maus aus den Nachrichten unseres Fensters. Das echte
//! DirectInput nimmt nur oberste Fenster an, unseres liegt in dem des Launchers.

use crate::native::*;
use std::{collections::VecDeque, sync::OnceLock};

const LOST: i32 = 0x8007001eu32 as i32;

/// Ein Ereignis, wie es das Spiel abholt: Taste oder Knopf, Zustand, Zeit, laufende Nummer.
type Event = [u32; 4];

struct Device { events: VecDeque<Event>, down: [bool; 256] }

static mut KEYS: Device = Device { events: VecDeque::new(), down: [false; 256] };
static mut BUTTONS: Device = Device { events: VecDeque::new(), down: [false; 256] };
static mut NUMBER: u32 = 0;
/// Bewegung der Maus seit der letzten Abfrage: x, y, Rad.
static mut MOVED: [i32; 3] = [0; 3];

impl Device {
    unsafe fn set(&mut self, at: usize, down: bool) {
        if self.down[at] == down { return; }
        self.down[at] = down;
        NUMBER += 1;
        if self.events.len() >= 32 { self.events.pop_front(); }
        self.events.push_back([at as u32, if down { 0x80 } else { 0 }, now_ms() as u32, NUMBER]);
    }
    unsafe fn release(&mut self) {
        for at in 0..256 { self.set(at, false); }
    }
}

/// Eine Taste nach ihrem Platz auf der Tastatur (DIK).
pub unsafe fn key(code: usize, down: bool) {
    KEYS.set(code & 0xff, down);
}
pub unsafe fn button(n: usize, down: bool) {
    BUTTONS.set(12 + n, down);
}
pub unsafe fn moved(dx: i32, dy: i32, wheel: i32) {
    for (m, d) in MOVED.iter_mut().zip([dx, dy, wheel]) { *m += d; }
}
/// Alles loslassen: das Fenster hat die Tastatur verloren.
pub unsafe fn release_all() {
    KEYS.release();
    BUTTONS.release();
    MOVED = [0; 3];
}

fn object(table: usize) -> usize {
    Box::leak(Box::new([table, 0, 0, 0])).as_ptr() as usize
}

macro_rules! always {
    ($($name:ident($($a:ident),*) $v:expr;)*) => { $(unsafe extern "system" fn $name($($a: usize),*) -> i32 { $(let _ = $a;)* $v })* };
}
always! {
    ok1(a) 0; ok2(a, b) 0; ok3(a, b, c) 0; ok4(a, b, c, d) 0; ok5(a, b, c, d, e) 0; one1(a) 1;
    no3(a, b, c) 0x80004002u32 as i32; no4(a, b, c, d) 0x80004001u32 as i32;
}

struct Tables { input: usize, keys: usize, mouse: usize }

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    fn keep(t: &[usize]) -> usize { t.to_vec().leak().as_ptr() as usize }
    fn device(state: usize, data: usize) -> usize {
        keep(&[
            no3 as usize, one1 as usize, ok1 as usize, ok2 as usize, ok4 as usize, ok3 as usize, ok3 as usize, ok1 as usize, ok1 as usize,
            state, data, ok2 as usize, ok2 as usize, ok3 as usize, ok4 as usize, ok2 as usize, ok3 as usize, ok4 as usize,
        ])
    }
    T.get_or_init(|| Tables {
        input: keep(&[no3 as usize, one1 as usize, ok1 as usize, create_device as usize, ok5 as usize, ok2 as usize, ok3 as usize, ok3 as usize]),
        keys: device(keys_state as usize, keys_data as usize),
        mouse: device(mouse_state as usize, mouse_data as usize),
    })
}

pub unsafe extern "system" fn create(_inst: H, _version: u32, result: *mut usize, _outer: usize) -> i32 {
    *result = object(tables().input);
    0
}

unsafe extern "system" fn create_device(_me: usize, guid: *const u32, result: *mut usize, _outer: usize) -> i32 {
    *result = match *guid { 0x6f1d2b61 => object(tables().keys), 0x6f1d2b60 => object(tables().mouse), _ => return no4(0, 0, 0, 0) };
    0
}

unsafe extern "system" fn keys_state(_me: usize, size: usize, out: *mut u8) -> i32 {
    for i in 0..size.min(256) { *out.add(i) = if KEYS.down[i] { 0x80 } else { 0 }; }
    0
}
unsafe extern "system" fn mouse_state(_me: usize, size: usize, out: *mut u8) -> i32 {
    if size < 16 { return LOST; }
    let m = std::mem::take(&mut MOVED);
    std::ptr::copy_nonoverlapping(m.as_ptr().cast(), out, 12);
    for i in 0..4 { *out.add(12 + i) = if BUTTONS.down[12 + i] { 0x80 } else { 0 }; }
    0
}

unsafe fn data(d: &mut Device, size: usize, out: *mut Event, n: *mut u32, flags: u32) -> i32 {
    let _ = size;
    let count = d.events.len().min(*n as usize);
    if !out.is_null() { for (i, e) in d.events.iter().take(count).enumerate() { *out.add(i) = *e; } }
    if flags & 1 == 0 { d.events.drain(..count); }
    *n = count as u32;
    0
}
unsafe extern "system" fn keys_data(_me: usize, size: usize, out: *mut Event, n: *mut u32, flags: u32) -> i32 { data(&mut KEYS, size, out, n, flags) }
unsafe extern "system" fn mouse_data(_me: usize, size: usize, out: *mut Event, n: *mut u32, flags: u32) -> i32 { data(&mut BUTTONS, size, out, n, flags) }
