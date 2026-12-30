//! Fliegen mit Maus und Gamepad. Die Maus bewegt einen gedachten Steuerknüppel, der von selbst zur
//! Mitte zurückkehrt; das Spiel bekommt ihn als Joystickwert, zusätzlich zu den Tasten.

use crate::{controls, mem::*, native::*, *};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

const LEFT: u32 = 1;
const RIGHT: u32 = 2;
const UP: u32 = 0x400;
const DOWN: u32 = 0x1000;
/// So lange, in Sekunden, bleibt der Knüppel nach einer Bewegung ausgelenkt.
const RETURN: f32 = 0.22;
const REACH: f32 = 0.0045;

static MOVED: [AtomicI32; 2] = [AtomicI32::new(0), AtomicI32::new(0)];
static mut STICK: (f32, f32) = (0.0, 0.0);
static mut WHEN: f64 = 0.0;
static mut ORIGINAL: usize = 0;
static mut HOLDING: bool = false;

pub unsafe fn install() {
    std::thread::spawn(|| unsafe { pump() });
    // fünf Mal push, das letzte je nach Fassung ein anderes
    if !image::known() || slice::<u8>(at::CONTROLS(), 5)[..4] != [0x53, 0x51, 0x52, 0x56] { log!("Steuerung nicht erkannt: keine Maus"); return; }
    ORIGINAL = detour(at::CONTROLS(), 5, callable(read));
}

/// Der Knüppel, für die Anzeige.
pub unsafe fn stick() -> (f32, f32) {
    STICK
}

pub fn moved(dx: i32, dy: i32) {
    MOVED[0].fetch_add(dx, Relaxed);
    MOVED[1].fetch_add(dy, Relaxed);
}

/// Sammelt die Rohbewegung der Maus.
unsafe fn pump() {
    let w = CreateWindowExW(0, wide("STATIC").as_ptr(), wide("").as_ptr(), 0, 0, 0, 0, 0, -3isize as H /* HWND_MESSAGE */, 0, 0, 0);
    let d = RawDevice { page: 1, usage: 2, flags: 0x100 /* RIDEV_INPUTSINK */, target: w };
    if RegisterRawInputDevices(&d, 1, size_of::<RawDevice>() as u32) == 0 { log!("Maus: keine Rohdaten"); }
    let mut m = Msg::default();
    // RAWINPUT (32 Bit): 16 Byte Kopf, dann RAWMOUSE
    let mut buf = [0u32; 64];
    while GetMessageA(&mut m, 0, 0, 0) > 0 {
        let mut n = 256;
        if m.id == 0xff && (1..256).contains(&GetRawInputData(m.l, 0x10000003, buf.as_mut_ptr().cast(), &mut n, 16)) && buf[0] == 0 && buf[4] & 1 == 0 && !testing::ACTIVE && HOLDING {
            moved(buf[7] as i32, buf[8] as i32);
        }
        DispatchMessageA(&m);
    }
}

pub unsafe fn mouse_on() -> bool {
    ORIGINAL != 0 && !settings::original() && settings::value(settings::index("MouseFlight")) != 0
}

/// Einmal je Bild: hält den Zeiger im Fenster, solange geflogen wird.
pub unsafe fn hold() {
    let on = controls::playing() && mouse_on() && !overlay::open() && !testing::ACTIVE && window::front();
    if on {
        let c = client(game::WINDOW);
        let mut p = Point::default();
        ClientToScreen(game::WINDOW, &mut p);
        ClipCursor(&Rect { l: p.x, t: p.y, r: p.x + c.r, b: p.y + c.b });
    } else if HOLDING { ClipCursor(std::ptr::null()); }
    HOLDING = on;
}

unsafe fn steer() -> (f32, f32) {
    let now = seconds();
    let dt = (now - WHEN).clamp(0.0, 0.1) as f32;
    WHEN = now;
    let d = [MOVED[0].swap(0, Relaxed) as f32, MOVED[1].swap(0, Relaxed) as f32];
    if !mouse_on() { STICK = (0.0, 0.0); } else {
        let k = REACH * settings::value(settings::index("MouseSpeed")) as f32 / 100.0;
        let flip = if settings::value(settings::index("MouseInvert")) != 0 { -1.0 } else { 1.0 };
        let rest = (-dt / RETURN).exp();
        STICK = limit(STICK.0 * rest + d[0] * k, STICK.1 * rest + d[1] * k * flip);
    }
    let p = pad::stick();
    limit(STICK.0 + p.0, STICK.1 + p.1)
}

fn limit(x: f32, y: f32) -> (f32, f32) {
    let n = (x * x + y * y).sqrt().max(1.0);
    (x / n, y / n)
}

/// So schnell, in Sekunden, folgt die Schräglage dem Knüppel.
const FOLLOW: f32 = 0.09;
/// Die größte Schräglage und Nicklage des Spiels, und die Nickgeschwindigkeit bei vollem Ausschlag.
const BANK: f32 = 8192.0;
const PITCH: f32 = 14000.0;
const NOD: f32 = 26000.0;

/// Setzt die Lage der Maschine nach dem Knüppel. Das Spiel selbst kennt für Maus und Tasten nur feste
/// Schritte je Bild und lässt die Maschine lange nachdrehen; das wirkt ruckelig und träge.
/// Der Kurs folgt im Spiel aus der Schräglage.
unsafe fn turn(x: f32, y: f32, dt: f32, bits: u32) {
    static mut LEVEL: bool = false; // die Maus hat die Schräglage bestimmt und nimmt sie zurück
    static mut REST: (f32, f32) = (0.0, 0.0);
    let angles = at::PITCH_HEADING();
    let (pitch, bank) = (angles + 2, angles + 4);
    if bits & (LEFT | RIGHT) != 0 { LEVEL = false; } else if x.abs() > 0.02 { LEVEL = true; }
    if LEVEL {
        let is = rd::<i16>(bank) as f32;
        let to = is + (-x * BANK - is) * (1.0 - (-dt / FOLLOW).exp()) + REST.0;
        REST.0 = to - to.round();
        wr(bank, to.round() as i16);
        if x.abs() <= 0.02 && to.abs() < 40.0 { LEVEL = false; }
    }
    if y.abs() > 0.004 && bits & (UP | DOWN) == 0 {
        let is = rd::<i16>(pitch) as f32;
        let to = is - y * NOD * dt + REST.1;
        // jenseits der Grenze nur zurück
        let to = if to.abs() > PITCH && to.abs() > is.abs() { is } else { to };
        REST.1 = to - to.round();
        wr(pitch, to.round() as i16);
    }
}

/// Statt der Abfrage der Steuerung: erst die des Spiels, dann der Knüppel dazu.
unsafe extern "C" fn read(out: usize, d: usize, b: usize, c: usize) -> usize {
    static mut BEFORE: i32 = 0;
    at::choose_keyboard(!settings::original());
    let r = gp_call(ORIGINAL, out, d, b, c);
    let (x, y) = steer();
    let time: i32 = rd(at::TIME());
    let dt = (time - BEFORE).clamp(0, 60) as f32 / 1000.0;
    BEFORE = time;
    // nicht, wenn das Spiel einen Joystick liest oder die Maschine selbst fliegt
    if rd::<u32>(at::STICK_ON()) != 0 || rd::<u16>(at::FLIGHT()) & 0x3fe0 != 0 || rd::<usize>(at::PLAYER()) == 0 { return r; }
    turn(x, y, dt, rd(out));
    r
}
