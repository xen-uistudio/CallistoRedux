//! Die Anzeigen in der Mission: Ring um das Fadenkreuz, Kursband, Radar, Hülle, Waffe, Ziel, Wegpunkt.

use super::{cockpit, color, font, laser::{Laser, Path, Step}, mix, shapes::{around, P}, tasks::{Duty, State, Tasks}, wave, Sheet, GREEN, RED, SOFT, TINT, WARM, WHITE};
use crate::{lang::tr, mem::*, native::*, *};

const NODE: usize = 0x2c;
const MESH: usize = 0x3c;
const HEALTH: usize = 0x1f3;
const HEALTH_FULL: f32 = 5000.0;
pub(super) const THRUST: usize = 0x17b;
/// Bits: 4 Luftbremse, 8 zu tief, 0x40 zu hoch.
pub(super) const STATE: usize = 0x159;
pub(super) const WEAPONS: usize = 17;
/// Maßstab der Höhenanzeige des Spiels.
const PER_METRE: f32 = 500.0;
/// Was das Radar bis zum Rand zeigt.
const RANGE: f32 = 200.0;
/// Halbmesser und halber Winkel der Bögen um die Bildmitte.
const RING: f32 = 104.0;
const SPAN: f32 = 34.0;
const MID: f32 = 240.0;

type V3 = [f32; 3];

/// Der gezeigte Stand der Hülle, hinter dem echten her, und die Zeit des letzten Bildes.
pub(super) static mut SHOWN: f32 = 1.0;
pub(super) static mut HIT: f64 = -9.0;
static mut LAST: f64 = 0.0;
static mut START: f64 = 0.0;
/// Der größte gesehene Vorrat je Waffe: das Spiel kennt keinen Höchstwert.
pub(super) static mut MOST: [i32; WEAPONS] = [0; WEAPONS];
/// Ort und Spielzeit für die Geschwindigkeit.
static mut BEFORE: ([i32; 3], f64) = ([0; 3], 0.0);
static mut SPEED: f32 = 0.0;
pub(super) static mut PUSH: f32 = 0.0;
static mut TASKS: Option<Tasks> = None;

/// Was der Auftrag verlangt, und was davon erledigt ist.
const GOLD: u32 = 0xffc640;
const GREY: u32 = 0x9aa2ac;
/// Weiter weg greift uns niemand ernsthaft an, in m.
const REACH: f32 = 700.0;

unsafe fn place(object: usize) -> Option<[i32; 3]> {
    let node: usize = if object == 0 { 0 } else { rd(object + NODE) };
    if node == 0 { return None; }
    let p = gp_call(at::WORLD_PLACE(), node, rd(at::TIME()), 0, 0);
    (p != 0).then(|| rd(p))
}

/// Kurs, Nase und Querlage, wie sie im Bild zu sehen sind, in Grad.
pub(super) unsafe fn attitude(player: usize) -> V3 {
    let node: usize = rd(player + NODE);
    if node == 0 { [0.0; 3] } else { smooth::attitude(node) }
}

fn between(a: [i32; 3], b: [i32; 3]) -> V3 { std::array::from_fn(|i| b[i].wrapping_sub(a[i]) as f32) }
fn metres(d: V3) -> f32 { d.iter().map(|v| v * v).sum::<f32>().sqrt() / PER_METRE }

/// Ort im Bild: x, y, Abstand in Blickrichtung (hinter uns negativ), Vergrößerung.
unsafe fn seen(p: [i32; 3], w: f32) -> Option<(f32, f32, f32, f32)> {
    let camera: usize = rd(at::CAMERA_AT());
    let lens: usize = rd(at::LENS());
    if camera == 0 || lens == 0 { return None; }
    let eye: [i32; 3] = rd(camera + 0x16);
    let d: [i32; 3] = std::array::from_fn(|i| p[i].wrapping_sub(eye[i]));
    let mut v = [0i32; 3];
    gp_call(at::TO_VIEW(), d.as_ptr() as usize, camera, v.as_mut_ptr() as usize, 0);
    let z = v[2] as f32;
    let k = rd::<i32>(lens + 8) as f32 / z.abs().max(1.0);
    Some((w / 2.0 + v[0] as f32 * k, MID - v[1] as f32 * k, z, k))
}

/// Ein Gegenstand, den das Radar kennt.
struct Contact {
    node: usize, object: usize, side: u32, kind: u32, at: [i32; 3],
    /// Zustand von 0 bis 1.
    health: f32,
    scanned: bool,
    /// Der Akteur im Missionsskript.
    actor: usize,
    /// Hat uns als Ziel gewählt.
    attacks: bool,
    duty: Option<Duty>,
    done: bool,
}


unsafe fn contacts(player: usize) -> Vec<Contact> {
    let mut all = vec![];
    let me: usize = rd(player + 0x68);
    let mut n: usize = rd(at::CONTACTS());
    for _ in 0..400 {
        if n == 0 { break; }
        let o: usize = rd(n + 12);
        let mesh: usize = if o == 0 { 0 } else { rd(o + MESH) };
        if mesh != 0 && o != player && rd::<u8>(mesh + 0x7d) & 0x40 != 0 {
            if let Some(at) = place(o) {
                let actor: usize = rd(o + 0x68);
                let side = rd(n + 4);
                all.push(Contact {
                    node: n, object: o, side, kind: rd(o + 0x18), at, actor,
                    health: state(n),
                    scanned: rd::<u8>(n + 8) & 2 != 0,
                    attacks: side != 0 && actor != 0 && me != 0 && rd::<usize>(actor + 0x30) == me,
                    duty: None, done: false,
                });
            }
        }
        n = rd(n);
    }
    all
}

fn side(node_side: u32, flags: u8) -> (&'static str, u32) {
    match node_side { 0 => ("G-POLICE", TINT), 1 => ("KRAKOV", RED), 2 => ("NANOSOFT", WARM), 3 if flags & 2 != 0 => ("ZIVIL", GREEN), _ => ("UNBEKANNT", 0xd6deea) }
}

/// Womit der Pilot gerade zu tun hat, für die Anzeige im Cockpit.
pub(super) struct Focus { pub name: &'static str, pub tone: u32, pub far: f32, pub health: Option<f32>, /** Richtung im Bild von oben gesehen, in Grad. */ pub turn: f32 }

/// Das erfasste Ziel, sonst der Wegpunkt.
pub(super) unsafe fn focus() -> Option<Focus> {
    let player: usize = rd(at::PLAYER());
    let here = place(player)?;
    let course = attitude(player)[0];
    let make = |to: [i32; 3], name, tone, health| { let d = between(here, to); Focus { name: tr(name), tone, far: metres(d), health, turn: d[0].atan2(d[2]).to_degrees() - course } };
    let t: usize = rd(at::TARGET());
    let o: usize = if t == 0 { 0 } else { rd(t + 12) };
    if o != 0 && o != player {
        if let Some(there) = place(o) {
            let (name, tone) = side(rd(t + 4), rd(t + 8));
            return Some(make(there, name, tone, Some(state(t))));
        }
    }
    let to = waypoint(player)?;
    let f = make(to, "WEGPUNKT", GOLD, None);
    (!reached(player, f.far)).then_some(f)
}

/// Zustand eines Eintrags der Radarliste von 0 bis 1.
unsafe fn state(t: usize) -> f32 {
    let (now, full): (usize, i32) = (rd(t + 0x10), rd(t + 0x14));
    if now == 0 || full <= 0 { 1.0 } else { (rd::<i32>(now) as f32 / full as f32).clamp(0.0, 1.0) }
}

/// Wohin der Auftrag führt. Liegt es unter einer anderen Kuppel, der Durchgang dorthin.
unsafe fn waypoint(player: usize) -> Option<[i32; 3]> {
    let mind: usize = rd(player + 0x68);
    if mind == 0 { return None; }
    let (path, now): (usize, usize) = (rd(mind + 0x2c), rd(mind + 0x30));
    if path == 0 || now == 0 || rd::<i32>(now + 4) != -2 && rd::<u8>(now + 8) & 2 == 0 { return None; }
    let to: [i32; 3] = if rd::<i32>(path + 4) == -2 { rd(path + 12) } else { place(rd(now + 0x18))? };
    let dome = gp_call(at::DOME(), to.as_ptr() as usize, 0, 0, 0);
    let home: usize = rd(player + 0x38);
    let here: usize = if home == 0 { dome } else { rd(home + 0x28) };
    if dome == here || dome > 40 || here > 40 { return Some(to); }
    let gate: usize = rd(at::GATES() + dome * 4 + here * 40);
    if gate == 0 { None } else { Some(rd(gate + 4)) }
}

pub unsafe fn draw(s: &mut Sheet, words: Vec<super::Word>) {
    let player: usize = rd(at::PLAYER());
    if player == 0 { return; }
    crate::testing::later();
    let now = seconds();
    let dt = (now - LAST) as f32;
    LAST = now;
    let health = (rd::<i32>(player + HEALTH) as f32 / HEALTH_FULL).clamp(0.0, 1.0);
    if dt > 1.0 { (SHOWN, MOST, START, HIT) = (health, [0; WEAPONS], now, -9.0); } // neue Mission
    if health < SHOWN - 0.001 && now - HIT > 0.6 { HIT = now; }
    if now - HIT > 0.35 { SHOWN = health.max(SHOWN - dt * 0.7); }
    let Some(here) = place(player) else { return };
    let [course, _, bank] = attitude(player);
    let course = course.rem_euclid(360.0);
    let bearing = |d: V3| d[0].atan2(d[2]).to_degrees() - course;
    let mut all = contacts(player);
    let tasks = TASKS.get_or_insert_default();
    tasks.refresh(&all.iter().filter(|c| c.actor != 0).map(|c| (c.actor, (c.side, c.scanned))).collect(), now);
    for c in all.iter_mut() { (c.duty, c.done) = (tasks.duty.get(&c.actor).copied(), tasks.done.contains(&c.actor)); }
    all.sort_by(|a, b| metres(between(here, a.at)).total_cmp(&metres(between(here, b.at))));
    let mut goal = waypoint(player);
    // steht dort etwas, mit dem etwas zu tun ist, genügt dessen Rahmen
    if let Some(g) = goal { if all.iter().any(|c| (c.duty.is_some() || c.done) && metres(between(g, c.at)) < 40.0) { goal = None; } }
    let goal = goal.map(|g| (g, reached(player, metres(between(here, g)))));
    let target = match rd(at::TARGET()) { t if t != 0 && rd::<usize>(t + 12) != player => t, _ => 0 };
    let w = s.width;

    // beim Missionsstart zeichnet ein Laser die Teile der Reihe nach
    let mut laser = Laser::running();
    let mut from = (0, 0);
    let mut drawn = |s: &mut Sheet, start: i32, long: i32, path: Path| {
        if let Some(l) = laser.as_mut() { l.reveal(s, from, Step(start, long, path)); }
        from = (s.flat.len(), s.text.len());
    };
    let mid = w / 2.0;
    edges(s, health, now);
    crosshair(s, player, here, w);
    drawn(s, 150, 600, Path::Sweep { c: (mid, MID), r: 20.0, from: 0.0, to: 360.0 });
    ring(s, player, here, bank, mid, dt);
    drawn(s, 600, 900, Path::Lift { c: (mid, MID), r: RING, half: 72.0 });
    compass(s, mid, course, goal.map(|g| (bearing(between(here, g.0)), g.1)), all.iter().find(|c| c.node == target).map(|c| (bearing(between(here, c.at)), side(c.side, 0).1)));
    drawn(s, 1200, 800, Path::Scan { x0: mid - 150.0, x1: mid + 150.0, y0: 10.0, y1: 34.0 });
    let mut taken = vec![];
    aim(s, target, all.iter().find(|c| c.node == target), here, w, now, &mut taken);
    others(s, &all, target, here, w, now, &mut taken);
    if let Some((g, old)) = goal { marker(s, g, old, here, w, &mut taken); }
    drawn(s, 3300, 400, Path::Fade);
    let board = (s.flat.len(), s.text.len());
    radar(s, (66.0, 406.0), here, course, &all, target, goal, now);
    drawn(s, 1700, 900, Path::Sweep { c: (66.0, 406.0), r: 50.0, from: 0.0, to: 360.0 });
    hull(s, health, now);
    drawn(s, 2350, 600, Path::Scan { x0: 116.0, x1: 254.0, y0: 416.0, y1: 456.0 });
    weapon(s, w, now);
    drawn(s, 2350, 600, Path::Scan { x0: w - 2.0, x1: w - 160.0, y0: 416.0, y1: 456.0 });
    cockpit::follow(s, board);
    warnings(s, player, mid);
    let y = clock(s, words);
    briefing(s, y, tasks, &all, goal.filter(|g| !g.1).map(|g| metres(between(here, g.0))), here, now);
    drawn(s, 2800, 750, Path::Scan { x0: 12.0, x1: 176.0, y0: 14.0, y1: 56.0 });
    banner(s, w, now);
    if let Some(l) = laser { l.beams(s); return; }

    // sonst blendet sich beim Start alles ein
    let ramp = ((now - START) as f32 / 0.8).min(1.0);
    if ramp < 1.0 { for v in s.flat.iter_mut().chain(s.text.iter_mut()) { v.color = v.color & 0xffffff | (((v.color >> 24) as f32 * ramp) as u32) << 24; } }
}

/// Treffer und kritische Hülle färben den Bildrand.
fn edges(s: &mut Sheet, health: f32, now: f64) {
    let hit = unsafe { 1.0 - ((now - HIT) as f32 / 0.55).clamp(0.0, 1.0) };
    let low = if health <= 0.25 { 0.10 + 0.10 * wave(1.2) } else { 0.0 };
    let a = (hit * 0.5).max(low);
    if a <= 0.0 { return; }
    let (c, n, w) = (color(RED, a), color(RED, 0.0), s.width);
    let (x, y) = (w * 0.13, 70.0);
    s.quad([(0.0, 0.0), (w, 0.0), (w - x, y), (x, y)], c, n);
    s.quad([(0.0, 480.0), (w, 480.0), (w - x, 480.0 - y), (x, 480.0 - y)], c, n);
    s.quad([(0.0, 0.0), (0.0, 480.0), (x, 480.0 - y), (x, y)], c, n);
    s.quad([(w, 0.0), (w, 480.0), (w - x, 480.0 - y), (w - x, y)], c, n);
}

/// Das Fadenkreuz dort, wohin die Nase zeigt; nur in der Sicht aus der Kanzel.
unsafe fn crosshair(s: &mut Sheet, player: usize, here: [i32; 3], w: f32) {
    if rd::<i32>(at::VIEW()) != 2 { return; }
    let nose: [i16; 9] = rd(rd::<usize>(player + NODE) + 0x24);
    let far: [i32; 3] = std::array::from_fn(|i| here[i] + (nose[6 + i] as f32 / 16384.0 * 60000.0) as i32);
    let Some((x, y, z, _)) = seen(far, w) else { return };
    if z <= 0.0 { return; }
    let p = (x.clamp(12.0, w - 12.0), y.clamp(12.0, 468.0));
    let t: usize = rd(at::TARGET());
    let hot = t != 0 && place(rd(t + 12)).and_then(|q| seen(q, w)).is_some_and(|q| q.2 > 0.0 && (q.0 - p.0).hypot(q.1 - p.1) < 16.0);
    let c = if hot { RED } else { WHITE };
    s.disc(p, 1.3, color(c, 1.0), color(c, 1.0));
    for d in [90.0, 180.0, 270.0] { s.line(around(p, 7.0, d), around(p, 14.0, d), 1.0, color(c, 0.95), color(c, 0.6)); }
    let r = if hot { 17.0 } else { 20.0 };
    for d in [45.0, 135.0, 225.0, 315.0] { s.arc(p, r, d - 16.0, d + 16.0, 0.9, color(if hot { RED } else { TINT }, 0.85), color(if hot { RED } else { TINT }, 0.85)); }
}

/// Bögen um die Bildmitte: links Schub mit Tempo, rechts Vorrat mit Höhe; dazwischen die Querlage.
unsafe fn ring(s: &mut Sheet, player: usize, here: [i32; 3], bank: f32, mid: f32, dt: f32) {
    let c = (mid, MID);
    let time = smooth::time();
    let passed = time - BEFORE.1;
    if !(0.0..=1000.0).contains(&passed) { (BEFORE, SPEED) = ((here, time), 0.0); } else if passed >= 60.0 {
        let speed = metres(between(BEFORE.0, here)) / passed as f32 * 3600.0;
        // schneller fliegt nichts: das Spiel hat die Maschine versetzt
        if speed < 2000.0 { SPEED += (speed - SPEED) * 0.4; }
        BEFORE = (here, time);
    }
    let thrust = rd::<i16>(player + THRUST) as f32;
    PUSH += (thrust - PUSH) * (dt * 14.0).min(1.0);
    let boost = thrust > 105.0;
    let tone = if boost { WARM } else if thrust < 0.0 { RED } else { TINT };
    let (dim, tick) = (color(0xffffff, 0.16), color(0xffffff, 0.35));

    // links, von unten nach oben
    s.arc(c, RING, 270.0 - SPAN, 270.0 + SPAN, 2.6, dim, dim);
    for i in 0..=4 { let a = 270.0 - SPAN + SPAN * 0.5 * i as f32; s.line(around(c, RING + 3.5, a), around(c, RING + 6.5, a), 0.8, tick, tick); }
    let part = (PUSH.abs() / 100.0).min(1.0);
    if part > 0.01 { s.arc(c, RING, 270.0 - SPAN, 270.0 - SPAN + SPAN * 2.0 * part, 2.6, color(mix(tone, 0, 0.25), 0.9), color(mix(tone, WHITE, 0.25), 1.0)); }
    if boost { s.arc(c, RING - 4.5, 270.0 - SPAN, 270.0 + SPAN, 1.0, color(WARM, 0.0), color(WARM, 0.4 + 0.6 * wave(4.0))); }
    let x = mid - RING - 14.0;
    // im Schweben wippt die Maschine: das ist keine Fahrt
    let speed = if thrust == 0.0 && SPEED < 7.0 { 0.0 } else { SPEED };
    s.word(&format!("{}", speed.round() as i32), x, MID - 14.0, 20.0, 1.0, color(WHITE, 1.0));
    s.word("KM/H", x, MID + 9.0, 7.5, 1.0, color(SOFT, 0.9));
    let foot = around(c, RING + 5.0, 270.0 - SPAN - 5.0);
    let label = if boost { tr("NACHBRENNER").to_string() } else { format!("{}  {}", tr("SCHUB"), thrust as i32) };
    s.word(&label, foot.0 + 8.0, foot.1 + 1.0, 8.0, 1.0, color(if boost { WARM } else { SOFT }, 0.95));

    // rechts: Vorrat der gewählten Waffe
    let i = rd::<u8>(at::WEAPON()) as usize;
    if i < WEAPONS {
        let n = rd::<[i32; WEAPONS]>(at::AMMO())[i];
        let part = if n < 0 { 1.0 } else { (n as f32 / MOST[i].max(n).max(1) as f32).min(1.0) };
        let tone = if part < 0.2 { RED } else { TINT };
        s.arc(c, RING, 90.0 + SPAN, 90.0 - SPAN, 2.6, dim, dim);
        for i in 0..=4 { let a = 90.0 - SPAN + SPAN * 0.5 * i as f32; s.line(around(c, RING + 3.5, a), around(c, RING + 6.5, a), 0.8, tick, tick); }
        if part > 0.0 { s.arc(c, RING, 90.0 + SPAN, 90.0 + SPAN - SPAN * 2.0 * part, 2.6, color(mix(tone, 0, 0.25), 0.9), color(mix(tone, WHITE, 0.25), 1.0)); }
        let foot = around(c, RING + 5.0, 90.0 + SPAN + 5.0);
        let count = if n < 0 { "∞".to_string() } else { n.to_string() };
        s.word(&format!("{count}  {}", weapon_name(i)), foot.0 - 8.0, foot.1 + 1.0, 8.0, 0.0, color(if part < 0.2 { RED } else { SOFT }, 0.95));
    }
    let x = mid + RING + 14.0;
    let state = rd::<u8>(player + STATE);
    let wrong = state & 0x48 != 0;
    s.word(&format!("{}", (here[1] as f32 / PER_METRE).round() as i32), x, MID - 14.0, 20.0, 0.0, color(if wrong { mix(RED, WHITE, wave(2.0) * 0.5) } else { WHITE }, 1.0));
    s.word(tr("M HÖHE"), x, MID + 9.0, 7.5, 0.0, color(SOFT, 0.9));
    if wrong && wave(2.0) > 0.3 {
        if state & 8 != 0 { s.arrow((x + 8.0, MID - 25.0), 6.0, 0.0, color(RED, 1.0)); }
        if state & 0x40 != 0 { s.arrow((x + 8.0, MID + 29.0), 6.0, 180.0, color(RED, 1.0)); }
    }

    // Querlage: der künstliche Horizont
    for d in [90.0, 270.0] {
        s.line(around(c, 58.0, d + bank), around(c, 80.0, d + bank), 0.9, color(TINT, 0.75), color(TINT, 0.25));
        let end = around(c, 58.0, d + bank);
        s.line(end, (end.0 + 5.0 * bank.to_radians().sin() * -1.0, end.1 + 5.0 * bank.to_radians().cos()), 0.9, color(TINT, 0.75), color(TINT, 0.75));
    }
}

/// Der Kurs als laufendes Band, mit Wegpunkt und Ziel.
fn compass(s: &mut Sheet, mid: f32, course: f32, goal: Option<(f32, bool)>, target: Option<(f32, u32)>) {
    const HALF: f32 = 130.0;
    const PER: f32 = 1.75;
    let dark = color(0x050a14, 0.42);
    s.across(mid - HALF - 20.0, 9.0, HALF + 20.0, 25.0, color(0x050a14, 0.0), dark);
    s.across(mid, 9.0, HALF + 20.0, 25.0, dark, color(0x050a14, 0.0));
    let first = ((course - HALF / PER) / 5.0).ceil() as i32;
    for i in first..=((course + HALF / PER) / 5.0).floor() as i32 {
        let x = (i as f32 * 5.0 - course) * PER;
        let a = (1.0 - (x.abs() / HALF).powi(3)).max(0.0);
        let n = (i * 5).rem_euclid(360);
        let near = x.abs() < 18.0;
        s.line((mid + x, 11.0), (mid + x, if n % 15 == 0 { 17.0 } else { 14.0 }), 0.8, color(TINT, a), color(TINT, a * 0.6));
        if n % 45 == 0 {
            let name = ["N", "NO", "O", "SO", "S", "SW", "W", "NW"][n as usize / 45];
            if !near { s.word(tr(name), mid + x, 18.0, if n % 90 == 0 { 11.0 } else { 9.0 }, 0.5, color(WHITE, a)); }
        } else if n % 15 == 0 && !near { s.word(&n.to_string(), mid + x, 19.5, 7.5, 0.5, color(SOFT, a * 0.9)); }
    }
    let turn = (course.round() as i32).rem_euclid(360);
    s.word(&format!("{turn:03}°"), mid + 1.0, 17.5, 13.0, 0.5, color(WHITE, 1.0));
    s.arrow((mid, 7.0), 3.6, 180.0, color(WHITE, 1.0));
    let mut mark = |rel: f32, c: u32, round: bool| {
        let rel = (rel + 540.0).rem_euclid(360.0) - 180.0;
        let x = mid + (rel * PER).clamp(-HALF - 6.0, HALF + 6.0);
        if round { s.disc((x, 38.0), 2.2, color(c, 1.0), color(c, 1.0)); } else { s.diamond((x, 38.0), 3.4, 0.0, color(c, 1.0)); }
    };
    if let Some((g, old)) = goal { mark(g, if old { GREY } else { GOLD }, false); }
    if let Some((b, c)) = target { mark(b, c, true); }
}

fn tick(s: &mut Sheet, p: P, r: f32, c: u32) {
    s.line((p.0 - r, p.1), (p.0 - r * 0.25, p.1 + r * 0.7), 1.1, c, c);
    s.line((p.0 - r * 0.25, p.1 + r * 0.7), (p.0 + r, p.1 - r * 0.7), 1.1, c, c);
}

fn duty_text(d: Duty) -> &'static str { match d { Duty::Scan => tr("SCANNEN"), Duty::Destroy => tr("ZERSTÖREN"), Duty::Protect => tr("SCHÜTZEN") } }

/// Rahmen um alles, was zählt: wer uns angreift, und womit noch etwas zu tun ist.
unsafe fn others(s: &mut Sheet, all: &[Contact], target: usize, here: [i32; 3], w: f32, now: f64, taken: &mut Vec<P>) {
    let (mut arrows, mut labels, mut pointed) = (0, 0, false);
    for c in all {
        if c.node == target { if c.duty.is_some() { pointed = true; } continue; }
        let hostile = matches!(c.side, 1 | 2);
        let Some((x, y, z, k)) = seen(c.at, w) else { continue };
        let far = metres(between(here, c.at));
        let attacks = c.attacks && far < REACH;
        if !attacks && !hostile && c.duty.is_none() && !c.done { continue; }
        let tone = if attacks { RED } else { match c.duty { Some(Duty::Protect) => GREEN, Some(_) => GOLD, None if c.done => GREY, None => side(c.side, 0).1 } };
        if let Some((p, deg)) = rim(x, y, z, w) {
            // am Rand nur die nächsten Angreifer und die nächste Aufgabe
            if attacks && arrows < 4 {
                arrows += 1;
                let p = dodge(taken, p);
                s.arrow(around(p, 5.0, deg), 7.0, deg, color(RED, 0.65 + 0.35 * wave(2.0)));
                s.word(&far_text(far), p.0, p.1 + 8.0, 8.0, 0.5, color(mix(RED, WHITE, 0.35), 1.0));
            } else if !attacks && c.duty.is_some() && !pointed && (c.duty != Some(Duty::Protect) || far < REACH && c.health < 1.0) {
                pointed = true;
                let p = dodge(taken, p);
                s.arrow(around(p, 9.0, deg), 5.0, deg, color(tone, 1.0));
                s.brackets(p, 4.0, 2.4, 1.0, color(tone, 1.0));
                s.word(&format!("{} {}", duty_text(c.duty.unwrap()), far_text(far)), p.0, p.1 + 7.0, 8.0, 0.5, color(tone, 1.0));
            }
            continue;
        }
        let size = (rd::<i32>(rd::<usize>(c.object + MESH) + 0x34) as f32 * k).clamp(8.0, 70.0);
        if c.done {
            if far < 400.0 { s.brackets((x, y), size + 2.0, (size * 0.25).min(5.0), 0.9, color(GREY, 0.6)); tick(s, (x, y - size - 5.0), 4.0, color(GREY, 0.8)); }
            continue;
        }
        if attacks {
            // getroffen: der Rahmen schlägt aus
            let hit = (1.0 - (now - HIT) as f32 / 0.5).clamp(0.0, 1.0);
            let half = size + 2.0 + hit * 3.0;
            s.brackets((x, y), half, (half * 0.45).min(10.0), 1.3, color(mix(RED, WHITE, hit * 0.6), 1.0));
            let wide = half.max(12.0);
            s.bar(x - wide, y - half - 5.5, wide * 2.0, 2.2, c.health, 0.0, RED);
            s.word(&far_text(far), x, y + half + 2.0, 8.0, 0.5, color(mix(RED, WHITE, 0.35), 1.0));
        } else if let Some(d) = c.duty {
            pointed = true;
            let half = size + 2.0;
            s.brackets((x, y), half, (half * 0.4).min(8.0), 1.0, color(tone, 0.95));
            if d == Duty::Protect { let wide = half.max(12.0); s.bar(x - wide, y - half - 5.5, wide * 2.0, 2.0, c.health, 0.0, tone); }
            // Beschriftung nur bei den nächsten, sonst überdecken sie sich
            if labels < 3 { labels += 1; s.word(&format!("{} {}", duty_text(d), far_text(far)), x, y + half + 2.0, 8.0, 0.5, color(tone, 1.0)); }
        } else if far < 450.0 {
            s.arrow((x, y - size - 6.0), 3.6, 180.0, color(tone, 1.0 - far / 550.0));
        }
    }
}

/// Ein Platz am Rand, an dem noch nichts steht.
fn dodge(taken: &mut Vec<P>, mut p: P) -> P {
    let step = if p.1 < MID { 26.0 } else { -26.0 };
    for _ in 0..8 {
        if !taken.iter().any(|q| (q.0 - p.0).abs() < 44.0 && (q.1 - p.1).abs() < 25.0) { break; }
        p.1 += step;
    }
    taken.push(p);
    p
}

/// Ist der Wegpunkt erreicht? Er bleibt es, bis ein neuer kommt oder er sich weit entfernt.
unsafe fn reached(player: usize, far: f32) -> bool {
    static mut SEEN: ([usize; 2], bool) = ([0; 2], false);
    let mind: usize = rd(player + 0x68);
    let id = [rd(mind + 0x2c), rd(mind + 0x30)];
    if SEEN.0 != id || far > 250.0 { SEEN = (id, false); }
    if far < 60.0 { SEEN.1 = true; }
    SEEN.1
}

/// Der Punkt am Bildrand, der in Richtung eines Ortes außerhalb liegt.
fn rim(x: f32, y: f32, z: f32, w: f32) -> Option<(P, f32)> {
    let (rx, ry) = ((w / 2.0 - 40.0).min(290.0), 165.0);
    let (mut dx, mut dy) = (x - w / 2.0, y - MID);
    if z > 0.0 && dx.abs() < w / 2.0 - 24.0 && y > 48.0 && y < 440.0 { return None; }
    if z <= 0.0 { dy = dy.abs().max(1.0); if dx.abs() < 1.0 { dx = 1.0; } }
    let k = 1.0 / ((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt().max(1e-6);
    Some(((w / 2.0 + dx * k, MID + dy * k), dx.atan2(-dy).to_degrees()))
}

pub(super) fn far_text(m: f32) -> String { if m >= 1000.0 { format!("{:.1} km", m / 1000.0) } else { format!("{} m", m.round() as i32) } }

/// Der Wegpunkt des Auftrags in der Welt.
unsafe fn marker(s: &mut Sheet, goal: [i32; 3], old: bool, here: [i32; 3], w: f32, taken: &mut Vec<P>) {
    let Some((x, y, z, _)) = seen(goal, w) else { return };
    let far = far_text(metres(between(here, goal)));
    match rim(x, y, z, w) {
        None if old => {
            s.diamond((x, y), 5.0, 0.9, color(GREY, 0.6));
            tick(s, (x, y), 2.6, color(GREY, 0.8));
        }
        None => {
            s.diamond((x, y), 6.5, 1.1, color(GOLD, 0.95));
            s.disc((x, y), 1.3, color(GOLD, 1.0), color(GOLD, 1.0));
            s.word(&format!("{} {far}", tr("WEGPUNKT")), x, y + 9.0, 8.0, 0.5, color(GOLD, 1.0));
        }
        Some(_) if old => {}
        Some((p, deg)) => {
            let p = dodge(taken, p);
            s.arrow(around(p, 9.0, deg), 5.0, deg, color(GOLD, 1.0));
            s.diamond(p, 3.6, 1.0, color(GOLD, 0.95));
            s.word(&format!("{} {far}", tr("WEGPUNKT")), p.0, p.1 + 7.0, 8.0, 0.5, color(GOLD, 0.95));
        }
    }
}

/// Bricht einen Text um.
fn wrap(t: &str, size: f32, wide: f32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in t.split_whitespace() {
        let last = lines.last_mut().unwrap();
        let longer = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if last.is_empty() || font::width(&longer) * size <= wide { *last = longer; } else { lines.push(word.into()); }
    }
    lines
}

/// Oben links: was als Nächstes zu tun ist, darunter die übrigen Ziele und was erledigt ist.
unsafe fn briefing(s: &mut Sheet, top: f32, tasks: &Tasks, all: &[Contact], way: Option<f32>, here: [i32; 3], now: f64) {
    const WIDE: f32 = 142.0;
    let next = tasks.next();
    let count = |d: Duty| all.iter().filter(|c| c.duty == Some(d)).count();
    let mut rows: Vec<(String, f32, u32, Option<State>, f32)> = vec![]; // Text, Größe, Farbe, Zeichen, Abstand danach
    // manche Missionen führen keine Ziele: dann sagt das Skript, was ansteht
    let line = match next {
        Some(i) => Some(tasks.goals[i].1.text.as_str()),
        None if count(Duty::Scan) > 0 => Some(tr("Markierte Objekte scannen")),
        None if count(Duty::Destroy) > 0 => Some(tr("Markierte Gegner zerstören")),
        None if all.iter().any(|c| c.attacks) => Some(tr("Angreifer abwehren")),
        None => way.map(|_| tr("Zum Wegpunkt fliegen")),
    };
    if let Some(line) = line {
        rows.push((tr("NÄCHSTES ZIEL").into(), 7.5, color(GOLD, 1.0), None, 11.0));
        for l in wrap(line, 11.0, WIDE) { rows.push((l, 11.0, color(WHITE, 1.0), None, 13.5)); }
        let hint = [Duty::Scan, Duty::Destroy].into_iter().find(|&d| count(d) > 0).map(|d| {
            let far = all.iter().find(|c| c.duty == Some(d)).map_or(0.0, |c| metres(between(here, c.at)));
            format!("{}: {} · {}", if d == Duty::Scan { tr("Noch zu scannen") } else { tr("Noch zu zerstören") }, count(d), far_text(far))
        }).or(way.map(|m| format!("{} · {}", tr("Zum Wegpunkt"), far_text(m))));
        if let Some(h) = hint { rows.push((h, 8.5, color(GOLD, 0.95), None, 12.0)); }
    }
    let old: Vec<usize> = (0..tasks.goals.len()).filter(|&i| tasks.goals[i].1.state != State::Open).collect();
    for i in (0..tasks.goals.len()).filter(|&i| Some(i) != next && (tasks.goals[i].1.state == State::Open || old.iter().rev().take(3).any(|o| *o == i))) {
        let g = &tasks.goals[i].1;
        // eben erledigt: kurz farbig, dann grau
        let fresh = (1.0 - (now - g.since) as f32 / 3.0).clamp(0.0, 1.0);
        let c = match g.state { State::Open => color(SOFT, 0.95), State::Done => color(mix(GREY, GREEN, fresh), 0.95), State::Failed => color(mix(GREY, RED, 0.35 + 0.65 * fresh), 0.9) };
        let lines = wrap(&g.text, 8.5, WIDE - 10.0);
        let n = lines.len();
        for (k, l) in lines.into_iter().enumerate() { rows.push((l, 8.5, c, (k == 0).then_some(g.state), if k + 1 == n { 12.5 } else { 10.5 })); }
    }
    if rows.is_empty() { return; }
    let h = rows.iter().map(|r| r.4).sum::<f32>() + 6.0;
    s.rect(15.4, top, 110.0, h, color(0x050a14, 0.55));
    s.across(125.4, top, 50.0, h, color(0x050a14, 0.55), color(0x050a14, 0.0));
    s.rect(14.0, top, 1.4, h, color(if line.is_some() { GOLD } else { GREY }, 0.95));
    let mut y = top + 3.0;
    let first = rows.iter().position(|r| r.3.is_some()).unwrap_or(rows.len());
    for (i, (t, size, c, sign, after)) in rows.into_iter().enumerate() {
        let x = if i >= first { 33.0 } else { 23.0 };
        match sign {
            Some(State::Open) => for (a, b) in [((0.0, 0.0), (5.0, 0.0)), ((5.0, 0.0), (5.0, 5.0)), ((5.0, 5.0), (0.0, 5.0)), ((0.0, 5.0), (0.0, 0.0))] { s.line((23.0 + a.0, y + 3.2 + a.1), (23.0 + b.0, y + 3.2 + b.1), 0.7, c, c); },
            Some(State::Done) => tick(s, (25.5, y + 5.5), 3.0, c),
            Some(State::Failed) => { s.line((23.0, y + 3.0), (28.0, y + 8.0), 1.0, c, c); s.line((28.0, y + 3.0), (23.0, y + 8.0), 1.0, c, c); }
            None => {}
        }
        s.word(&t, x, y, size, 0.0, c);
        y += after;
    }
}

/// Was für ein Gerät das Ziel ist; erst nach dem Abtasten bekannt.
unsafe fn model(o: usize) -> String {
    let i: usize = match rd::<u32>(o + 0x18) { 0xe | 0xf => rd(o + 0x1ac), 0x10 | 0x11 => rd(o + 0x94), 0x14 => return tr("GESCHÜTZ").into(), 5 | 0x16 => return tr("GEBÄUDE").into(), _ => return String::new() };
    if i < 64 { text((at::TYPES() + i * 165) as *const u8) } else { String::new() }
}

/// Karte oben rechts: wer das Ziel ist und wie es ihm geht.
unsafe fn card(s: &mut Sheet, t: usize, name: &str, c: u32, far: &str, health: f32, w: f32) {
    let (x, right) = (w - 150.0, w - 16.0);
    let kind = if rd::<u8>(t + 8) & 2 != 0 { model(rd(t + 12)) } else { String::new() };
    let h = if kind.is_empty() { 35.0 } else { 47.0 };
    s.across(x - 24.0, 12.0, 24.0, h, color(0x050a14, 0.0), color(0x050a14, 0.55));
    s.rect(x, 12.0, right - x, h, color(0x050a14, 0.55));
    s.rect(right - 1.4, 12.0, 1.4, h, color(c, 0.95));
    s.word(tr(name), right - 8.0, 14.5, 12.0, 1.0, color(mix(c, WHITE, 0.3), 1.0));
    s.word(far, x, 16.0, 9.5, 0.0, color(WHITE, 0.95));
    if !kind.is_empty() { s.word(&kind, right - 8.0, 30.0, 8.5, 1.0, color(SOFT, 1.0)); }
    let y = 12.0 + h - 8.0;
    s.word(&format!("{} %", (health * 100.0).round() as i32), x, y - 4.5, 7.5, 0.0, color(SOFT, 1.0));
    s.bar(x + 26.0, y - 0.5, right - x - 34.0, 3.0, health, 0.0, if health > 0.3 { c } else { RED });
}

/// Das erfasste Ziel: Rahmen im Bild oder Pfeil am Rand.
unsafe fn aim(s: &mut Sheet, t: usize, contact: Option<&Contact>, here: [i32; 3], w: f32, now: f64, taken: &mut Vec<P>) {
    static mut CHANGED: (usize, f64) = (0, 0.0);
    if CHANGED.0 != t { CHANGED = (t, now); }
    if t == 0 { return; }
    let o: usize = rd(t + 12);
    let Some(there) = place(o) else { return };
    let flags = rd::<u8>(t + 8);
    let (name, mut c) = side(rd(t + 4), flags);
    // dieselben Farben wie bei allen anderen Rahmen
    if let Some(k) = contact { if k.attacks { c = RED; } else if matches!(k.duty, Some(Duty::Scan | Duty::Destroy)) { c = GOLD; } else if k.done { c = GREY; } }
    let Some((x, y, z, k)) = seen(there, w) else { return };
    let far = far_text(metres(between(here, there)));
    let health = state(t);
    card(s, t, name, c, &far, health, w);
    let attacks = contact.is_some_and(|c| c.attacks);
    if let Some((p, deg)) = rim(x, y, z, w) {
        let p = dodge(taken, p);
        s.arrow(around(p, 10.0, deg), 7.0, deg, color(c, 1.0));
        s.arc(p, 5.0, 0.0, 360.0, 1.1, color(c, 0.9), color(c, 0.9));
        s.word(&far, p.0, p.1 + 9.0, 8.5, 0.5, color(mix(c, WHITE, 0.4), 1.0));
        return;
    }
    let mesh: usize = rd(o + MESH);
    let size = if mesh == 0 { 12.0 } else { rd::<i32>(mesh + 0x34) as f32 * k };
    let snap = 1.0 - ((now - CHANGED.1) as f32 / 0.25).min(1.0);
    let half = size.clamp(11.0, 80.0) * (1.0 + snap * 1.4);
    s.brackets((x, y), half, (half * 0.4).min(12.0), 1.4, color(mix(c, WHITE, snap), 1.0 - snap * 0.4));
    let tx = x + half + 7.0;
    s.word(tr(name), tx, y - half - 2.0, 9.5, 0.0, color(mix(c, WHITE, 0.35), 1.0));
    s.word(&far, tx, y - half + 10.0, 9.5, 0.0, color(WHITE, 0.95));
    s.bar(tx, y - half + 23.0, 34.0, 1.8, health, 0.0, if health > 0.3 { c } else { RED });
    if attacks { s.word(tr("GREIFT AN"), x, y - half - 13.0, 8.0, 0.5, color(RED, 0.6 + 0.4 * wave(2.0))); }
    let left: i32 = rd(at::SCAN_LEFT());
    if let Some(c) = contact.filter(|_| left <= 0 || flags & 2 != 0) {
        if let Some(d) = c.duty { s.word(duty_text(d), x, y + half + 3.0, 8.0, 0.5, color(if d == Duty::Protect { GREEN } else { GOLD }, 1.0)); }
        else if c.done { s.word(tr("ERLEDIGT"), x, y + half + 3.0, 8.0, 0.5, color(GREY, 1.0)); }
    }
    if flags & 3 == 1 && left > 0 {
        let part = 1.0 - (left as f32 / 5000.0).clamp(0.0, 1.0);
        s.bar(x - half, y + half + 6.0, half * 2.0, 2.4, part, 0.0, 0xffc640);
        s.word(tr("ABTASTEN"), x, y + half + 10.0, 7.5, 0.5, color(0xffc640, 0.6 + 0.4 * wave(1.5)));
    }
}

/// Rundes Radar, die Flugrichtung ist oben.
unsafe fn radar(s: &mut Sheet, c: P, here: [i32; 3], course: f32, all: &[Contact], target: usize, goal: Option<([i32; 3], bool)>, now: f64) {
    const R: f32 = 50.0;
    s.disc(c, R + 3.0, color(0x071222, 0.70), color(0x050a14, 0.62));
    s.wedge(c, R, -32.0, 32.0, color(TINT, 0.30), color(TINT, 0.02));
    let sweep = (now * 110.0 % 360.0) as f32;
    for i in 0..8 { s.wedge(c, R, sweep - 5.0 * (i + 1) as f32, sweep - 5.0 * i as f32, color(TINT, 0.0), color(TINT, 0.13 * (1.0 - i as f32 / 8.0))); }
    for r in [R / 3.0, R * 2.0 / 3.0] { s.arc(c, r, 0.0, 360.0, 0.5, color(TINT, 0.28), color(TINT, 0.28)); }
    s.arc(c, R + 3.0, 0.0, 360.0, 1.0, color(TINT, 0.75), color(TINT, 0.75));
    for i in 0..12 { let a = i as f32 * 30.0 - course; s.line(around(c, R + 0.5, a), around(c, R + 3.0, a), 0.7, color(TINT, 0.6), color(TINT, 0.8)); }
    for (i, n) in ["N", "O", "S", "W"].iter().enumerate() {
        let p = around(c, R - 5.5, i as f32 * 90.0 - course);
        s.word(tr(n), p.0, p.1 - 5.0, 7.5, 0.5, color(if i == 0 { WHITE } else { SOFT }, if i == 0 { 1.0 } else { 0.7 }));
    }
    let spot = |p: [i32; 3]| {
        let d = between(here, p);
        let far = d[0].hypot(d[2]) / PER_METRE / RANGE;
        (around(c, R * far.min(1.0), d[0].atan2(d[2]).to_degrees() - course), far, d[1] / PER_METRE)
    };
    for k in all {
        let (p, far, up) = spot(k.at);
        let mine = k.node == target;
        if far > 1.0 && !mine { continue; }
        let tone = if k.done { GREY } else { side(k.side, if k.scanned { 2 } else { 0 }).1 };
        let flying = matches!(k.kind, 0xe | 0xf);
        if flying { s.diamond(p, 2.6, 0.0, color(tone, 1.0)); } else { s.disc(p, 1.6, color(tone, 1.0), color(tone, 1.0)); }
        if flying && up.abs() > 10.0 { let y = if up > 0.0 { -5.0 } else { 5.0 }; s.arrow((p.0, p.1 + y), 1.8, if up > 0.0 { 0.0 } else { 180.0 }, color(tone, 0.9)); }
        if let Some(d) = k.duty { let c = if d == Duty::Protect { GREEN } else { GOLD }; s.arc(p, 4.2, 0.0, 360.0, 0.8, color(c, 0.9), color(c, 0.9)); }
        if k.attacks { s.arc(p, 4.4 + 1.6 * wave(1.5), 0.0, 360.0, 0.8, color(RED, 0.9), color(RED, 0.9)); }
        if mine { s.brackets(p, 5.0, 2.4, 0.9, color(WHITE, 1.0)); }
    }
    if let Some((g, old)) = goal.filter(|g| !g.1 || metres(between(here, g.0)) < RANGE) {
        let (p, far, _) = spot(g);
        s.diamond(p, 3.6, if far > 1.0 { 0.0 } else { 1.1 }, color(if old { GREY } else { GOLD }, 1.0));
    }
    s.arrow(c, 4.4, 0.0, color(WHITE, 1.0));
}

/// Die Farbe für einen Zustand von 0 bis 1.
pub(super) fn condition(health: f32) -> u32 {
    if health > 0.6 { mix(0xffc640, TINT, (health - 0.6) / 0.15) } else if health > 0.3 { mix(WARM, 0xffc640, (health - 0.3) / 0.3) } else { RED }
}

/// Der Zustand der Maschine, rechts neben dem Radar.
unsafe fn hull(s: &mut Sheet, health: f32, now: f64) {
    let tone = condition(health);
    let alarm = if health <= 0.25 { 0.45 + 0.55 * wave(2.0) } else { 1.0 };
    let x = 130.0;
    s.across(x - 14.0, 414.0, 14.0, 46.0, color(0x050a14, 0.0), color(0x050a14, 0.50));
    s.across(x, 414.0, 122.0, 46.0, color(0x050a14, 0.50), color(0x050a14, 0.0));
    let kick = (1.0 - (now - HIT) as f32 / 0.25).clamp(0.0, 1.0);
    let n = format!("{}", (health * 100.0).ceil() as i32);
    s.word(&n, x, 414.0, 27.0, 0.0, color(mix(mix(tone, WHITE, 0.75), RED, kick), alarm));
    let after = x + font::width(&n) * 27.0 + 4.0;
    s.word("%", after, 419.0, 10.0, 0.0, color(SOFT, 0.95));
    s.word(tr("HÜLLE"), after, 431.0, 8.5, 0.0, color(SOFT, 0.95));
    s.bar(x, 450.0, 104.0, 4.0, health, SHOWN, tone);
}

pub(super) unsafe fn weapon_name(i: usize) -> String { text(rd::<usize>(at::WEAPON_NAMES() + 4 * i) as *const u8) }

/// Ein kleines Bild der Waffe.
fn picture(s: &mut Sheet, name: &str, x: f32, y: f32, c: u32) {
    if name.contains("CAN") || name.contains("GUN") || name.contains("LAS") {
        for i in 0..3 {
            let x = x + i as f32 * 8.0;
            s.rect(x, y + 6.0, 4.6, 11.0, c);
            s.tri([(x, y + 5.2), (x + 4.6, y + 5.2), (x + 2.3, y - 1.0)], c);
            s.rect(x, y + 18.2, 4.6, 1.6, c);
        }
    } else if name.contains("BOMB") || name.contains("MINE") {
        s.disc((x + 10.0, y + 8.0), 6.5, c, c);
        s.tri([(x + 4.0, y + 20.0), (x + 16.0, y + 20.0), (x + 10.0, y + 11.0)], c);
    } else {
        // Rakete, schräg nach oben
        let p = |a: f32, b: f32| (x + 10.0 + a * 0.72 + b * 0.70, y + 10.0 - a * 0.70 + b * 0.72);
        s.line(p(-9.0, 0.0), p(7.0, 0.0), 4.0, c, c);
        s.tri([p(7.6, -2.2), p(7.6, 2.2), p(13.0, 0.0)], c);
        s.tri([p(-4.0, 1.8), p(-10.0, 1.8), p(-10.0, 6.0)], c);
        s.tri([p(-4.0, -1.8), p(-10.0, -1.8), p(-10.0, -6.0)], c);
    }
}

unsafe fn weapon(s: &mut Sheet, w: f32, now: f64) {
    static mut CHANGED: (usize, f64) = (0, 0.0);
    let i = rd::<u8>(at::WEAPON()) as usize;
    if i >= WEAPONS { return; }
    let ammo: [i32; WEAPONS] = rd(at::AMMO());
    for k in 0..WEAPONS { MOST[k] = MOST[k].max(ammo[k]); }
    if CHANGED.0 != i { CHANGED = (i, now); }
    let since = (now - CHANGED.1) as f32;
    let right = w - 16.0;
    let part = if ammo[i] < 0 { 1.0 } else { ammo[i] as f32 / MOST[i].max(1) as f32 };
    let low = part < 0.2;
    let tone = if low { RED } else { TINT };
    s.across(right - 142.0, 414.0, 142.0, 46.0, color(0x050a14, 0.0), color(0x050a14, 0.50));
    s.across(right, 414.0, 14.0, 46.0, color(0x050a14, 0.50), color(0x050a14, 0.0));
    let count = if ammo[i] < 0 { "∞".to_string() } else { ammo[i].to_string() };
    s.word(&count, right, 414.0, 27.0, 1.0, color(if low { mix(RED, WHITE, wave(1.5) * 0.5) } else { WHITE }, 1.0));
    let edge = right - font::width(&count) * 27.0 - 6.0;
    let flash = (1.0 - since / 0.4).clamp(0.0, 1.0);
    let name = weapon_name(i);
    s.word(&name, edge, 431.0, 10.0, 1.0, color(mix(SOFT, WHITE, flash), 1.0));
    picture(s, &name, right - 104.0 - 32.0, 434.0, color(mix(tone, WHITE, 0.3 + flash * 0.7), 0.95));
    s.bar(right - 104.0, 450.0, 104.0, 4.0, part, 0.0, tone);

    // beim Wechseln kurz alle, die an Bord sind
    let show = (1.0 - (since - 1.8) / 0.4).clamp(0.0, 1.0);
    let owned: Vec<usize> = (0..WEAPONS).filter(|&k| ammo[k] != 0 || k == i).collect();
    if show > 0.0 && owned.len() > 1 {
        // bei vielen nur die Nachbarn
        let here = owned.iter().position(|&k| k == i).unwrap_or(0);
        let first = here.saturating_sub(2).min(owned.len().saturating_sub(5));
        for (n, &k) in owned.iter().skip(first).take(5).rev().enumerate() {
            let y = 398.0 - n as f32 * 17.0;
            let mine = k == i;
            let (x, tone) = (right - 104.0, if mine { WHITE } else { SOFT });
            s.across(x - 10.0, y - 1.0, 114.0, 15.0, color(if mine { TINT } else { 0x050a14 }, 0.0), color(if mine { TINT } else { 0x050a14 }, show * if mine { 0.55 } else { 0.45 }));
            s.word(&weapon_name(k), right - 34.0, y + 1.0, 9.0, 1.0, color(tone, show));
            s.word(&if ammo[k] < 0 { "∞".to_string() } else { ammo[k].to_string() }, right - 5.0, y + 1.0, 9.0, 1.0, color(tone, show));
        }
    }
}

/// Unter dem Fadenkreuz: was der Pilot jetzt wissen muss.
unsafe fn warnings(s: &mut Sheet, player: usize, mid: f32) {
    let blink = 0.55 + 0.45 * wave(2.0);
    let missile = rd::<i32>(at::MISSILE()) != 0;
    if missile {
        for d in [0.0, 180.0] { s.arc((mid, MID), RING + 12.0, d - 24.0, d + 24.0, 2.0, color(RED, blink), color(RED, blink)); }
    }
    let mut y = 352.0;
    for (on, what, c, a) in [
        (missile, tr("RAKETENALARM"), RED, blink),
        ((1..400).contains(&rd::<i32>(player + HEALTH)), tr("STEUERUNG BESCHÄDIGT"), RED, blink),
        (rd::<u8>(player + STATE) & 4 != 0, tr("LUFTBREMSE"), TINT, 0.95),
        (rd::<i32>(at::BOMB()) != 0, tr("BOMBE ANGEHÄNGT"), WARM, 0.95),
        (rd::<i32>(at::CRATE()) != 0, tr("KISTE ANGEHÄNGT"), WARM, 0.95),
    ] {
        if !on { continue; }
        let half = font::width(what) * 10.5 / 2.0 + 14.0;
        s.across(mid - half, y, half, 16.0, color(c, 0.0), color(c, 0.30 * a));
        s.across(mid, y, half, 16.0, color(c, 0.30 * a), color(c, 0.0));
        s.word(what, mid, y + 1.5, 10.5, 0.5, color(mix(c, WHITE, 0.45), a));
        y += 19.0;
    }
}

/// Zeiten im Training und in Missionen auf Zeit: der Text kommt vom Spiel.
fn clock(s: &mut Sheet, mut words: Vec<super::Word>) -> f32 {
    if words.is_empty() { return 12.0; }
    words.sort_by_key(|w| (w.y, w.x));
    let mut lines: Vec<(i32, String)> = vec![];
    for w in words {
        match lines.last_mut().filter(|r| r.0 == w.y) { Some(r) => r.1 += &w.text, None => lines.push((w.y, w.text)) }
    }
    // die Zeit steht neben oder unter ihrer Beschriftung
    let mut rows: Vec<(String, String)> = vec![];
    for (_, t) in lines {
        let (label, value) = t.split_at(t.find(|c: char| c.is_ascii_digit() || c == '-').unwrap_or(t.len()));
        let label = match label.trim().trim_end_matches(':') { "BEST LAP" => tr("BESTE RUNDE"), "LAST LAP" => tr("LETZTE RUNDE"), "THIS LAP" => tr("DIESE RUNDE"), "TIME LEFT" => tr("RESTZEIT"), l => l }.to_string();
        match rows.last_mut().filter(|r| label.is_empty() && r.1.is_empty()) { Some(r) => r.1 = value.into(), None => rows.push((label, value.into())) }
    }
    let h = 8.0 + rows.len() as f32 * 15.0;
    s.across(15.4, 12.0, 160.0, h, color(0x050a14, 0.60), color(0x050a14, 0.0));
    s.rect(14.0, 12.0, 1.4, h, color(TINT, 0.95));
    for (i, (label, value)) in rows.iter().enumerate() {
        let y = 15.0 + i as f32 * 15.0;
        s.word(label, 23.0, y + 2.0, 8.0, 0.0, color(SOFT, 1.0));
        s.word(value, 148.0, y - 1.0, 12.0, 1.0, color(WHITE, 1.0));
    }
    12.0 + h + 6.0
}

/// Zum Prüfen: zeigt die Meldung ohne Ende der Mission.
pub static mut TEST: i32 = 0;
/// Auftrag erfüllt oder gescheitert.
unsafe fn banner(s: &mut Sheet, w: f32, now: f64) {
    static mut SHOWN: (i32, f64) = (0, 0.0);
    let state = if TEST != 0 { TEST } else { rd::<i32>(at::OUTCOME()) };
    if SHOWN.0 != state { SHOWN = (state, now); }
    let (what, c) = match state { 4 => (tr("AUFTRAG ERFÜLLT"), GREEN), 5 => (tr("AUFTRAG GESCHEITERT"), RED), _ => return };
    let f = ((now - SHOWN.1) as f32 / 0.35).min(1.0);
    let open = w / 2.0 * (1.0 - (1.0 - f).powi(3));
    let mid = w / 2.0;
    for (y, h, a) in [(92.0, 44.0, 0.62), (91.0, 1.2, 0.0), (135.8, 1.2, 0.0)] {
        let (edge, core) = if a > 0.0 { (color(0x050a14, 0.0), color(0x050a14, a)) } else { (color(c, 0.0), color(c, 0.9)) };
        s.across(mid - open, y, open, h, edge, core);
        s.across(mid, y, open, h, core, edge);
    }
    s.word(what, mid, 99.0, 25.0, 0.5, color(mix(c, WHITE, 0.5), f));
}
