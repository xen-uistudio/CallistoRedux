//! Zwischenbilder. Das Spiel rechnet mit der Zeit, die seit dem letzten Bild vergangen ist, aber in
//! ganzen Zahlen: bei sehr vielen Bildern werden die Schritte zu kurz und Drehungen zu schnell.
//! Deshalb rechnet es bei uns höchstens alle 16 ms. Die Bilder dazwischen zeigen jeden Gegenstand
//! zwischen seinen Plätzen aus den letzten drei Schritten, also gut einen Schritt später.

use crate::{mem::*, native::*, *};
use std::collections::HashMap;

/// Der kürzeste Schritt, in ms.
const STEP: i32 = 16;
/// Darunter lohnen Zwischenbilder nicht: jedes Bild ist dann ein eigener Schritt.
const FROM: i32 = 90;
/// Größere Sprünge sind keine Bewegung.
const FAR: i32 = 20_000 << 8;
const TURN: i32 = 0x1c00;

// Aufbau eines Knotens der Szene
const MATRIX: usize = 0x24;
const WHEN: usize = 0x48;
const PLACE: usize = 0x4c;
const FINE: usize = 0x58;
const SPEED: usize = 0x80;
const FLAGS: usize = 0x90;
const KNOWN: u8 = 3; // Weltmatrix und Weltort sind gültig
const UNTURNED: u8 = 8;
const RESTS: u8 = 0x10;

#[derive(Clone, Copy, PartialEq)]
struct Place { m: [i16; 9], p: [i32; 3] }

/// Was im Knoten stand, bevor wir ihn verschoben haben, und was wir hineingeschrieben haben.
#[derive(Clone, Copy)]
struct Saved { m: [i16; 9], place: [i32; 6], when: i32, unturned: u8, written: Place }

#[derive(Default)]
struct Node { old: Option<Place>, last: Option<Place>, now: Option<Place>, saved: Option<Saved> }

static mut NODES: Option<HashMap<usize, Node>> = None;
static mut MOVED: bool = false;
/// Spielzeiten der letzten drei Schritte, in ms.
static mut TIMES: [i32; 3] = [0; 3];
/// So weit hinter der Uhr zeigen wir, in ms: der längste Schritt der letzten Zeit.
static mut LATE: f64 = 0.0;
/// Wie weit unsere Uhr der des Spiels voraus ist, in ms; das Spiel kennt nur ganze ms.
static mut OFFSET: f64 = 0.0;
static mut READY: bool = false;
static mut INSTALLED: bool = false;
/// Spielzeit, die das jetzige Bild zeigt, in ms.
static mut SHOWS: f64 = 0.0;
/// Schritte und Bilder, für die Prüfung.
pub static mut STEPS: u32 = 0;

unsafe fn nodes() -> &'static mut HashMap<usize, Node> {
    NODES.get_or_insert_default()
}

unsafe extern "C" fn born(node: usize, _: usize, _: usize, _: usize) -> usize {
    nodes().insert(node, Node::default());
    0
}
unsafe extern "C" fn died(node: usize, _: usize, _: usize, _: usize) -> usize {
    nodes().remove(&node);
    0
}

pub unsafe fn install() {
    if !image::known() { return; }
    before(at::NODE_BORN(), 5, born);
    before(at::NODE_DIED(), 7, died);
    INSTALLED = replace_call(at::SIMULATE_CALL(), at::SIMULATE(), simulate) && replace_call(at::CLOCK_CALL(), at::CLOCK(), shown);
    if !INSTALLED { log!("Hauptschleife nicht erkannt: keine Zwischenbilder"); }
}

unsafe fn read(at: usize, time: i32) -> Place {
    let mut p: [i32; 3] = rd(at + FINE);
    if rd::<u8>(at + FLAGS) & RESTS == 0 {
        let (v, dt) = (rd::<[i32; 3]>(at + SPEED), time - rd::<i32>(at + WHEN));
        for i in 0..3 { p[i] = p[i].wrapping_add(v[i].wrapping_mul(dt)); }
    }
    Place { m: rd(at + MATRIX), p }
}

unsafe fn between(a: &Place, b: &Place, f: f32) -> Place {
    if a == b || (0..3).any(|i| (b.p[i].wrapping_sub(a.p[i])).unsigned_abs() > FAR as u32) || (0..9).any(|i| (b.m[i] as i32 - a.m[i] as i32).abs() > TURN) { return *b; }
    let mut o = *b;
    for i in 0..3 { o.p[i] = a.p[i] + ((b.p[i] - a.p[i]) as f64 * f as f64) as i32; }
    for i in 0..9 { o.m[i] = (a.m[i] as f32 + (b.m[i] as f32 - a.m[i] as f32) * f).round() as i16; }
    o
}

/// Stellt alles für ein Bild zwischen zwei Schritte: die letzten oder die beiden davor.
unsafe fn shift(older: bool, f: f32) {
    let time = rd::<i32>(at::TIME());
    for (&at, n) in nodes() {
        let Some(now) = &n.now else { continue };
        let (Some(a), Some(b)) = (if older { &n.old } else { &n.last }, if older { &n.last } else { &n.now }) else { continue };
        if a == b && b == now { continue; }
        let to = between(a, b, f);
        let flags = rd::<u8>(at + FLAGS);
        n.saved = Some(Saved { m: rd(at + MATRIX), place: rd(at + PLACE), when: rd(at + WHEN), unturned: flags & UNTURNED, written: to });
        put(at, &to, time);
        if to.m != now.m { wr(at + FLAGS, flags & !UNTURNED); }
    }
    forget();
    MOVED = true;
}

unsafe fn put(at: usize, to: &Place, time: i32) {
    wr(at + MATRIX, to.m);
    wr(at + FINE, to.p);
    wr(at + PLACE, to.p.map(|v| v >> 8));
    wr(at + WHEN, time);
}

/// Weltmatrizen und Weltorte rechnet das Spiel bei Bedarf neu.
unsafe fn forget() {
    for &at in nodes().keys() { wr(at + FLAGS, rd::<u8>(at + FLAGS) & !KNOWN); }
}

/// Stellt den wirklichen Stand wieder her, außer das Spiel hat inzwischen selbst etwas geändert.
unsafe fn restore() {
    if !MOVED { return; }
    MOVED = false;
    for (&at, n) in nodes() {
        let Some(s) = n.saved.take() else { continue };
        if rd::<[i16; 9]>(at + MATRIX) == s.written.m {
            wr(at + MATRIX, s.m);
            wr(at + FLAGS, rd::<u8>(at + FLAGS) & !UNTURNED | s.unturned);
        }
        if rd::<[i32; 3]>(at + FINE) == s.written.p {
            wr(at + PLACE, s.place);
            wr(at + WHEN, s.when);
        }
    }
    forget();
}

/// Statt des Rechenschritts in der Hauptschleife.
unsafe extern "C" fn simulate(a: usize, d: usize, b: usize, c: usize) -> usize {
    restore();
    controls::frame();
    pilot::hold();
    if !settings::smooth() || render::rate() < FROM || rd::<i32>(at::PAUSED()) != 0 {
        READY = false;
        return gp_call(at::SIMULATE(), a, d, b, c);
    }
    let now = seconds() * 1000.0;
    let clock = gp_call(at::CLOCK(), 0, 0, 0, 0) as i32;
    let ahead = clock - rd::<i32>(at::TIME());
    let off = now - clock as f64;
    OFFSET = if !READY || (off - OFFSET).abs() > 40.0 { off } else { OFFSET + (off - OFFSET) * 0.02 };
    if !(0..STEP).contains(&ahead) || !READY {
        gp_call(at::SIMULATE(), a, d, b, c);
        STEPS += 1;
        let time = rd::<i32>(at::TIME());
        for (&at, n) in nodes() {
            n.old = if READY { n.last } else { None };
            n.last = if READY { n.now } else { None };
            n.now = Some(read(at, time));
        }
        TIMES = if READY { [TIMES[1], TIMES[2], time] } else { [time; 3] };
        LATE = ((TIMES[2] - TIMES[1]) as f64).max(LATE - 0.1).clamp(STEP as f64, 45.0);
        READY = true;
        if rd::<i32>(at::PAUSED()) != 0 { return 0; }
    }
    // gleichmäßig hinter der Uhr her, gleich wie lang die einzelnen Schritte waren
    let at = now - OFFSET - LATE - 1.0;
    let older = at < TIMES[1] as f64;
    let (a, b) = if older { (TIMES[0], TIMES[1]) } else { (TIMES[1], TIMES[2]) };
    let f = ((at - a as f64) / (b - a).max(1) as f64).clamp(0.0, 1.0);
    shift(older, f as f32);
    SHOWS = a as f64 + (b - a) as f64 * f;
    0
}

/// Die Spielzeit zu dem, was im Bild zu sehen ist, in ms.
pub unsafe fn time() -> f64 { if MOVED { SHOWS } else { rd::<i32>(at::TIME()) as f64 } }

/// Kurs, Nase (nach unten) und Querlage (nach links) der eigenen Maschine, so wie das Bild sie zeigt, in Grad.
/// Die Winkel des Spiels selbst springen nur bei jedem Rechenschritt weiter und eilen dem Bild voraus.
pub unsafe fn attitude(node: usize) -> [f32; 3] { angles(rd(node + MATRIX)) }

fn angles(m: [i16; 9]) -> [f32; 3] {
    let m = m.map(|v| v as f32 / 16384.0);
    [m[6].atan2(m[8]), -m[7].atan2(m[6].hypot(m[8])), m[1].atan2(m[4])].map(f32::to_degrees)
}

/// Das Bild ist gezeigt.
unsafe extern "C" fn shown(a: usize, d: usize, b: usize, c: usize) -> usize {
    testing::trace();
    restore();
    gp_call(at::CLOCK(), a, d, b, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gleiche Vorzeichen wie die Winkel des Spiels: Kurs 90, Nase 30 Grad nach oben, 45 Grad nach rechts.
    #[test]
    fn attitude() {
        for want in [[0.0f32, 0.0, 0.0], [90.0, -30.0, -45.0], [-170.0, 60.0, 20.0]] {
            let [(hs, hc), (ps, pc), (bs, bc)] = want.map(|d| d.to_radians().sin_cos());
            let (nose, side) = ([hs * pc, -ps, hc * pc], [hc, 0.0, -hs]);
            let top = [hs * ps, pc, hc * ps];
            let row = |a: f32, b: f32| -> [f32; 3] { std::array::from_fn(|i| side[i] * a + top[i] * b) };
            let all = [row(bc, bs), row(-bs, bc), nose].concat();
            let got = angles(std::array::from_fn(|i| (all[i] * 16384.0).round() as i16));
            for i in 0..3 { assert!((got[i] - want[i]).abs() < 0.05, "{want:?} {got:?}"); }
        }
    }
}
