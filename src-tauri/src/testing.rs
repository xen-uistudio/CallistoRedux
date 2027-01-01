//! Hilfen zum Prüfen ohne Hand an der Tastatur. GP_SHOT=Ordner speichert Bilder, GP_INPUT schickt
//! Eingaben nur an das Spiel: "3000:key 28;9000:down 200;9500:up 200" (Zeit in ms, was, Werte).

use crate::{native::*, *};
use std::{path::PathBuf, thread::sleep, time::Duration};

pub static mut ACTIVE: bool = false;
static mut SHOTS: Option<PathBuf> = None;
static mut LAST: i64 = 0;
static mut EVERY: i64 = 700;
static mut N: i32 = 0;
const UP: isize = 0xc0000001u32 as isize;

pub unsafe fn start() {
    SHOTS = env("GP_SHOT").map(Into::into);
    let Some(script) = env("GP_INPUT") else { return };
    ACTIVE = true;
    // "@12000:down 54" richtet sich nach der Spielzeit der Mission statt nach der Uhr
    let (played, script): (Vec<_>, Vec<_>) = script.split(';').filter(|s| !s.is_empty()).map(str::to_owned).partition(|s| s.starts_with('@'));
    std::thread::spawn(move || unsafe {
        timeBeginPeriod(1);
        for step in played {
            let (at, what) = step[1..].split_once(':').unwrap_or(("0", ""));
            let at: i32 = at.parse().unwrap_or(0);
            while !image::known() || crate::mem::rd::<i32>(crate::at::TIME()) < at { sleep(Duration::from_millis(1)); }
            log!("Test: {step}");
            words(what);
        }
    });
    std::thread::spawn(move || unsafe {
        let t0 = now_ms();
        for step in &script {
            let (at, what) = step.split_once(':').unwrap_or(("0", ""));
            let wait = t0 + at.parse::<i64>().unwrap_or(0) - now_ms();
            if wait > 0 { sleep(Duration::from_millis(wait as u64)); }
            log!("Test: {step}");
            words(what);
        }
    });
}

unsafe fn words(step: &str) {
    let p: Vec<&str> = step.split(' ').collect();
    let n = |i: usize| p.get(i).and_then(|s| s.strip_prefix("0x").map_or_else(|| s.parse().ok(), |h| i32::from_str_radix(h, 16).ok())).unwrap_or(0);
    run(p[0], n(1), n(2), n(3));
}

unsafe fn run(what: &str, a: i32, b: i32, c: i32) {
    let main = game::WINDOW;
    let pause = |ms| sleep(Duration::from_millis(ms));
    match what {
        // Tasten nach Platz auf der Tastatur (DIK, dezimal)
        "key" => { controls::raw(a as usize, true); pause(if b > 0 { b as u64 } else { 120 }); controls::raw(a as usize, false); }
        "down" => controls::raw(a as usize, true),
        "up" => controls::raw(a as usize, false),
        "vk" => { PostMessageA(main, 0x100, a as usize, 1); pause(80); PostMessageA(main, 0x101, a as usize, UP); }
        "close" => { PostMessageA(main, 0x10, 0, 0); }
        // wie ein Wechsel in ein anderes Fenster und nach so vielen ms zurück
        "away" => {
            for m in [0x1c, 0x06] { PostMessageA(main, m, 0, 1); }
            pause(a.max(300) as u64);
            for m in [0x1c, 0x06] { PostMessageA(main, m, 1, 1); }
        }
        "move" => pilot::moved(a, b),
        // gleichmäßige Mausbewegung wie von einer Maus mit 1000 Hz: Punkte je Sekunde x, y, Dauer in ms
        "glide" => {
            let (t0, mut done) = (seconds(), (0, 0));
            while seconds() - t0 < c as f64 / 1000.0 {
                let to = ((a as f64 * (seconds() - t0)) as i32, (b as f64 * (seconds() - t0)) as i32);
                pilot::moved(to.0 - done.0, to.1 - done.1);
                done = to;
                pause(1);
            }
        }
        // je Bild Zeit, Knüppel und Lage der Maschine; 0 schreibt sie nach GP_SHOT/spur.csv
        "trace" => if a != 0 { TRACE = Some(vec![]); } else if let (Some(t), Some(dir)) = (TRACE.take(), SHOTS.as_ref()) {
            let _ = std::fs::write(dir.join("spur.csv"), t.join("\n"));
        },
        // eine Taste oder Maustaste wie vom Benutzer (virtueller Code), mit Dauer in ms
        "hold" => { controls::input(a as u8, 0, true); pause(b.max(60) as u64); controls::input(a as u8, 0, false); }
        "f1" => { PostMessageW(main, 0x100, 0x70, 0); }
        // im offenen Menü: Taste, Klick (640x480)
        "menu" => { PostMessageW(overlay::HWND, 0x100, a as usize, 0); pause(60); PostMessageW(overlay::HWND, 0x101, a as usize, UP); }
        "click" => { let c = client(overlay::HWND); let k = c.b as f32 / 480.0; let at = ((c.r - c.b * 4 / 3) / 2 + (a as f32 * k) as i32) as isize | ((b as f32 * k) as isize) << 16; for m in [0x200, 0x201, 0x202] { PostMessageW(overlay::HWND, m, 1, at); pause(40); } }
        "set" => settings::set(a as usize, b as u32),
        "menushot" => overlay::shot(),
        "button" => { dinput::button(a as usize, true); pause(120); dinput::button(a as usize, false); }
        // Zustand der Hülle, 0 bis 5000
        "hull" => { let o: usize = crate::mem::rd(crate::at::PLAYER()); if o != 0 { crate::mem::wr(o + 0x1f3, a); } }
        // dieselben Befehle, die das Spiel an das CD-Laufwerk schickt; die Demo tut das nie
        "music" => {
            let name = c"cdaudio";
            let (mut open, mut set, mut play) = ([0u32, 0, name.as_ptr() as u32, 0, 0], [0u32, 10, 0], [0u32, a as u32, a as u32 + 1]);
            let mut answers = vec![crate::music::command(0, 0x803, 0x2000, open.as_mut_ptr())];
            let id = open[1];
            answers.push(crate::music::command(id, 0x80d, 0x400, set.as_mut_ptr()));
            answers.push(crate::music::command(id, 0x806, 4 | 8, play.as_mut_ptr()));
            pause(1500);
            for item in [3u32, 4, 2] {
                let mut s = [0u32, 0, item, 0];
                answers.push(crate::music::command(id, 0x814, 0x100, s.as_mut_ptr()));
                answers.push(s[1]);
            }
            log!("CD-Befehle: {answers:x?}");
        }
        // ab welcher Breite nur noch die Kanten geglättet werden
        "fine" => render::DOUBLE = a,
        "every" => EVERY = a as i64,
        "shot" => LAST = 0,
        "size" => window::place(main, a),
        "mem" => log!("{a:x}: {:08x?}", crate::mem::slice::<u32>(a as usize, b.max(1) as usize)),
        // Speicher hinter einem Zeiger: Zeiger, Abstand, Anzahl
        "ptr" => {
            let at = crate::mem::rd::<usize>(a as usize);
            log!("[{a:x}]={at:x}+{b:x}: {:08x?}", if at == 0 { &[][..] } else { crate::mem::slice::<u32>(at + b as usize, c.max(1) as usize) });
        }
        // noch einen Zeiger weiter, 16 Werte
        "chain" => {
            let at = crate::mem::rd::<usize>(a as usize);
            let at = if at == 0 { 0 } else { crate::mem::rd::<usize>(at + b as usize) };
            log!("[[{a:x}]+{b:x}]+{c:x}: t={} {:?}", crate::mem::rd::<i32>(crate::at::TIME()), if at == 0 { &[][..] } else { crate::mem::slice::<i32>(at + c as usize, 16) });
        }
        // schreibt beim nächsten Bild auf, von wo aus das Spiel zeichnet
        // welche Dreiecke den Punkt im nächsten Bild bedecken (Koordinaten des Spiels)
        "pick" => PICK = Some((a as f32, b as f32)),
        "stack" => STACK = true,
        "mission" => mission(),
        "event" => event(a as usize),
        "bring" => bring(a, b as f32, KIND),
        "lock" => lock(a),
        "kind" => KIND = a as u32,
        "goals" => { use crate::{at, mem::rd}; for (n, p) in [("alle", at::GOALS()), ("offen", at::GOALS_OPEN()), ("erledigt", at::GOALS_DONE()), ("verfehlt", at::GOALS_FAILED()), ("Griff", at::MISSION()), ("Skript", at::SCRIPT())] { log!("{n} {:x}", rd::<usize>(p)); } }
        "finish" => crate::mem::wr(crate::at::GOALS_DONE(), crate::mem::rd::<u32>(crate::at::GOALS_DONE()) | 1 << a),
        "banner" => hud::flight::TEST = a as i32,
        // erfasst den a-ten Gegenstand der Radarliste
        "target" => { let mut n: usize = crate::mem::rd(crate::at::CONTACTS()); for _ in 0..a { if n != 0 { n = crate::mem::rd(n); } } crate::mem::wr(crate::at::TARGET(), n); }
        "page" => front::LOG = true,
        "text" => { for c in ["HAVOC 7", "X"][(a as usize).min(1)].chars() { PostMessageW(main, 0x102, c as usize, 1); } }
        // Maus in den Menüs: Ort in 480 Zeilen, x ab dem linken Rand
        "tap" => { let p = window::picture(); let k = p.h() as f32 / 480.0; let at = ((a as f32 * k) as i32 + p.l) as isize | (((b as f32 * k) as i32 + p.t) as isize) << 16; for m in [0x200, 0x201, 0x202] { PostMessageW(main, m, 1, at); pause(40); } }
        // sucht Bytes, die sich seit dem letzten Aufruf um so viel geändert haben (99: neu beginnen)
        "scan" => {
            static mut FOUND: Vec<(usize, u8)> = vec![];
            let now = |at: usize| crate::mem::rd::<u8>(at);
            if a == 99 { FOUND = (0x4f9000..0x589000).map(|at| (at, now(at))).collect(); } else { FOUND.retain(|f| now(f.0).wrapping_sub(f.1) == a as u8); }
            for f in FOUND.iter_mut() { f.1 = now(f.0); }
            log!("{} Stellen: {:x?}", FOUND.len(), &FOUND[..FOUND.len().min(30)]);
        }
        // schreibt ein Byte: 195 am Anfang einer Funktion schaltet sie ab
        "poke" => crate::mem::wr(a as usize, b as u8),
        "rate" => settings::set(settings::index("FrameRate"), a as u32),
        _ => log!("Test: unbekannt"),
    }
}

static mut TRACE: Option<Vec<String>> = None;
/// Vor dem Zurückstellen eines gezeigten Bildes.
pub unsafe fn trace() {
    let Some(t) = TRACE.as_mut() else { return };
    let o: usize = crate::mem::rd(crate::at::PLAYER());
    if o == 0 { return; }
    let n: usize = crate::mem::rd(o + 0x2c);
    let (s, m) = (pilot::stick(), crate::mem::rd::<[i16; 9]>(n + 0x24));
    let r: [i16; 4] = crate::mem::rd(crate::at::PITCH_HEADING());
    let shown = smooth::attitude(n);
    t.push(format!("{:.3};{};{:.4};{:.4};{};{};{};{}", seconds() * 1000.0, crate::mem::rd::<i32>(crate::at::TIME()), s.0, s.1, m.map(|v| v.to_string()).join(";"), r.map(|v| v.to_string()).join(";"), shown.map(|v| format!("{v:.3}")).join(";"), hud::sway().map(|v| format!("{v:.5}")).join(";")));
}

pub static mut PICK: Option<(f32, f32)> = None;
pub unsafe fn pick(s: &render::State, v: &[render::Vertex]) {
    let Some((x, y)) = PICK else { return };
    // pick -1 0: alle Dreiecke mit Farbschlüssel
    if x < 0.0 {
        for t in v.chunks_exact(3) { log!("Dreieck {:x} {:.2?}", s.texture, t.iter().map(|v| (v.x, v.y, v.u, v.v, v.z, v.rhw)).collect::<Vec<_>>()); }
        return;
    }
    for t in v.chunks_exact(3) {
        let side = |a: &render::Vertex, b: &render::Vertex| (b.x - a.x) * (y - a.y) - (b.y - a.y) * (x - a.x);
        let d = [side(&t[0], &t[1]), side(&t[1], &t[2]), side(&t[2], &t[0])];
        if d.iter().all(|d| *d > 0.0) || d.iter().all(|d| *d < 0.0) { ddraw::dump(s.texture); log!("Punkt: {s:?} {} {:x?}", ddraw::about(s.texture), t.iter().map(|v| (v.color, v.extra, v.u, v.v)).collect::<Vec<_>>()); }
    }
}

static mut STACK: bool = false;
/// Vom Zeichner beim Bildwechsel aufgerufen.
#[inline(never)]
pub unsafe fn frame() {
    static mut PICKED: bool = false;
    if PICK.is_some() { if PICKED { PICK = None; } PICKED = !PICKED; }
    if !std::mem::take(&mut STACK) { return; }
    let from = &raw const STACK as usize;
    let mut here = 0usize;
    let at = &raw mut here as usize;
    let _ = from;
    let found: Vec<String> = (at..game::stack_end()).step_by(4).map(|p| (p, crate::mem::rd::<usize>(p))).filter(|(_, v)| (0x401000..0x4f8000).contains(v) && crate::mem::rd::<u8>(v - 5) == 0xe8).take(24).map(|(p, v)| format!("{v:x}@{p:x}")).collect();
    log!("Stapel: {}", found.join(" "));
}

/// Ist ein neues Bild fällig (alle EVERY ms, höchstens 90)?
pub unsafe fn due() -> bool {
    if SHOTS.is_none() || N >= 90 || now_ms() - LAST < EVERY { return false; }
    LAST = now_ms();
    true
}

/// Speichert 32-Bit-Pixel (BGRA) als BMP.
pub unsafe fn save(kind: &str, px: &[u32], w: i32, h: i32, bottom_up: bool) {
    let Some(dir) = SHOTS.as_ref() else { return };
    let name = format!("{N:02}-{kind}.bmp");
    N += 1;
    let mut o = b"BM".to_vec();
    for v in [54 + w * h * 4, 0, 54, 40, w, if bottom_up { h } else { -h }, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { o.extend(v.to_le_bytes()); }
    o.extend(px.iter().flat_map(|p| p.to_le_bytes()));
    match std::fs::write(dir.join(&name), o) {
        Ok(()) => log!("Bild {name}"),
        Err(e) => log!("Bild {name} nicht gespeichert: {e}"),
    }
}

/// Schreibt das Skript der Mission auf (nur Version 1.19).
unsafe fn mission() {
    use crate::{mem::rd, native::text};
    let r = |a: usize| if a > 0x10000 { rd::<usize>(a) } else { 0 };
    let b = |a: usize| if a > 0x10000 { rd::<u8>(a) } else { 0 };
    let s = |a: usize| if a > 0x10000 { text(a as *const u8) } else { "-".into() };
    let me = r(r(crate::at::PLAYER()) + 0x68);
    let actor = |a: usize| if a < 0x10000 { format!("<{a:x}>") } else if rd::<i32>(a + 4) == -1 { format!("Gruppe[{}]", (0..5).map(|i| r(a + 8 + i * 4)).filter(|p| *p != 0).map(|p| format!("{}:{:x}", rd::<i32>(p + 4), b(p + 8))).collect::<Vec<_>>().join(",")) } else { format!("{}:{:x}", rd::<i32>(a + 4), b(a + 8)) };
    if crate::image::full() {
    log!("Ziele: alle {:x} verfügbar {:x} erledigt {:x} verfehlt {:x}", r(0x531fcc), r(0x5321b4), r(0x5321b8), r(0x5321ac));
    let h = r(0x531fc8);
    if h != 0 && r(h) & 3 == 0 {
        let d = r(h);
        for i in 0..32 { if r(0x531fcc) >> i & 1 != 0 { log!("  Ziel {i}: {} | {:x} | {} | n={}", s(r(r(d) + i * 4)), r(r(d + 4) + i * 4), actor(r(r(d + 8) + i * 4)), r(r(r(d + 8) + i * 4))); } }
    }
    let m = r(0x5321e8);
    log!("Skript {m:x}: {} Akteure, {} Ereignisse", rd::<u16>(m), rd::<u16>(m + 4));
    for i in 0..rd::<u16>(m + 4) as usize {
        let e = r(r(m + 16) + i * 4);
        let (kind, args) = (b(e + 2) as usize, r(e + 4));
        if kind != 6 { continue; }
        let acts: Vec<String> = (0..b(e + 3) as usize).map(|k| { let a = r(r(e + 8) + k * 4); let w = rd::<u16>(a) as usize; format!("{}({} {})", if w < 42 { s(r(0x50a594 + w * 8)) } else { w.to_string() }, actor(r(a + 4)), if matches!(w, 0xa | 0xb | 0x26 | 0x16) { b(a + 4) as i32 } else { -1 }) }).collect();
        log!("  E{i} an={} {kind}:{} {} {} {:x} => {}", b(e + 1), if kind < 24 { s(r(0x50a4cc + kind * 8)) } else { "?".into() }, if args != 0 { actor(r(args)) } else { "-".into() }, if args != 0 && matches!(kind, 4 | 5 | 7 | 15 | 16) { actor(r(args + 4)) } else { String::new() }, if args != 0 { r(args + 4) } else { 0 }, acts.join("; "));
    }
    }
    let mut n = r(crate::at::CONTACTS());
    while n != 0 {
        let a = r(r(n + 12) + 0x68);
        log!("  Kontakt {} Seite {} Bits {:x} Art {:x} Zustand {}/{} Auftrag {:x} gegen {}{}", if a != 0 { actor(a) } else { "-".into() }, r(n + 4), b(n + 8), r(r(n + 12) + 0x18), rd::<i32>(r(n + 0x10)), rd::<i32>(n + 0x14), b(a + 0x2a), actor(r(a + 0x30)), if a != 0 && r(a + 0x30) == me { " ICH" } else { "" });
        n = r(n);
    }
}

static mut KIND: u32 = 0;

static mut LATER: usize = usize::MAX;

/// Lässt ein Ereignis des Missionsskripts sofort auslösen (nur 1.19), im Faden des Spiels.
unsafe fn event(i: usize) { LATER = i; }

pub unsafe fn later() {
    use crate::mem::*;
    if LATER == usize::MAX || !crate::image::full() { return; }
    let e: usize = rd(rd::<usize>(rd::<usize>(crate::at::SCRIPT()) + 16) + LATER * 4);
    LATER = usize::MAX;
    gp_call(0x462ab8, e, rd::<usize>(rd::<usize>(crate::at::PLAYER()) + 0x68), 0, rd(crate::at::TIME()));
}

unsafe fn lock(id: i32) {
    use crate::mem::*;
    let mut n: usize = rd(crate::at::CONTACTS());
    while n != 0 { let a: usize = rd(rd::<usize>(n + 12) + 0x68); if a != 0 && rd::<i32>(a + 4) == id { wr(crate::at::TARGET(), n); return; } n = rd(n); }
}

/// Holt den n-ten Akteur mit dieser Nummer im Skript (KIND) so viele Meter vor die Nase, seitlich versetzt.
unsafe fn bring(id: i32, far: f32, side: u32) {
    use crate::{at, mem::*};
    let player: usize = rd(at::PLAYER());
    let world = |o: usize| rd::<[i32; 3]>(gp_call(at::WORLD_PLACE(), rd(o + 0x2c), rd(at::TIME()), 0, 0));
    let here = world(player);
    let nose: [i16; 9] = rd(rd::<usize>(player + 0x2c) + 0x24);
    let mut n: usize = rd(at::CONTACTS());
    while n != 0 {
        let o: usize = rd(n + 12);
        let actor: usize = rd(o + 0x68);
        if actor != 0 && rd::<i32>(actor + 4) == id {
            let at = world(o);
            let node: usize = rd(o + 0x2c);
            log!("Knoten {:x?}", rd::<[i32; 32]>(node));
            for i in 0..3 {
                let to = here[i] + ((nose[6 + i] as f32 * far + nose[i] as f32 * (side as f32 - 100.0)) / 16384.0 * 500.0) as i32;
                for base in [0xc, 0x4c] { let p = node + base + i * 4; wr(p, rd::<i32>(p) + to - at[i]); }
                wr(node + 0x90, rd::<u8>(node + 0x90) & !2);
            }
            log!("Akteur {id}: {:?} -> {:?}", at, world(o));
        }
        n = rd(n);
    }
}
