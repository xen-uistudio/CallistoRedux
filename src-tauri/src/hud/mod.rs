//! Das moderne HUD. Die Anzeigen des Spiels laufen im Hintergrund weiter (manche schalten dabei auch
//! etwas), gezeichnet werden sie aber nicht: an ihre Stelle kommen unsere, scharf in der Auflösung
//! des Fensters und im Breitbild am wirklichen Rand.

mod cockpit;
pub mod flight;
mod font;
mod laser;
mod shapes;
mod tasks;

use crate::{lang::tr, mem::*, native::*, render::Vertex, *};

pub const TINT: u32 = 0x56b4ff;
pub const WHITE: u32 = 0xeef4ff;
pub const SOFT: u32 = 0xa9bbd8;
pub const WARM: u32 = 0xff8c3a;
pub const RED: u32 = 0xff4438;
pub const GREEN: u32 = 0x52e08a;

static mut INSTALLED: bool = false;
static mut WANTED: bool = false;
/// Das Spiel sammelt, was es zeichnet; das hier schickt es gleich ab und beginnt neu.
unsafe fn send() {
    gp_call(at::SEND(), 0, 0, 0, 0);
    gp_call(at::BEGIN(), 0, 0, 0, 0);
}

macro_rules! hidden {
    ($($name:ident $at:ident;)*) => { $(unsafe extern "C" fn $name(a: usize, d: usize, b: usize, c: usize) -> usize {
        if !on() { return gp_call(at::$at(), a, d, b, c); }
        WANTED = true;
        send();
        render::MUTED = true;
        let r = gp_call(at::$at(), a, d, b, c);
        send();
        render::MUTED = false;
        r
    })* };
}
hidden! { thrust ARCS; damage DAMAGE; compass COMPASS; weapons WEAPONS; target AIM; height HEIGHT; supply SUPPLY; notes NOTES; radar RADAR; frames FRAMES; cross CROSS; arrows ARROWS; laser_ LASER; }

/// Ein Text, den das Spiel selbst schreiben wollte.
pub struct Word { pub x: i32, pub y: i32, pub text: String }
static mut WORDS: Vec<Word> = vec![];
static mut LISTEN: bool = false;

unsafe extern "C" fn heard(a: usize, d: usize, b: usize, _: usize) -> usize {
    if LISTEN { WORDS.push(Word { x: d as i32, y: b as i32, text: text(a as *const u8) }); }
    0
}

/// Uhren im Training und in Missionen auf Zeit: nur der Text wird gebraucht.
macro_rules! clocks {
    ($($name:ident $hidden:ident;)*) => { $(unsafe extern "C" fn $name(a: usize, d: usize, b: usize, c: usize) -> usize {
        LISTEN = on();
        let r = $hidden(a, d, b, c);
        LISTEN = false;
        r
    })* };
}
hidden! { laps_ LAPS; timer_ TIMER; }
clocks! { laps laps_; timer timer_; }

/// Bewegung des Cockpits, für die Prüfung.
pub unsafe fn sway() -> [f32; 4] { cockpit::moved() }

pub fn on() -> bool {
    unsafe { INSTALLED && settings::modern_hud() }
}

pub unsafe fn install() {
    if !image::known() { return; }
    let calls: [(usize, usize, Ours); 13] = [(at::ARCS_CALL(), at::ARCS(), thrust), (at::DAMAGE_CALL(), at::DAMAGE(), damage), (at::COMPASS_CALL(), at::COMPASS(), compass), (at::WEAPONS_CALL(), at::WEAPONS(), weapons), (at::AIM_CALL(), at::AIM(), target), (at::HEIGHT_CALL(), at::HEIGHT(), height), (at::SUPPLY_CALL(), at::SUPPLY(), supply), (at::NOTES_CALL(), at::NOTES(), notes), (at::LAPS_CALL(), at::LAPS(), laps), (at::RADAR_CALL(), at::RADAR(), radar), (at::CROSS_CALL(), at::CROSS(), cross), (at::ARROWS_CALL(), at::ARROWS(), arrows), (at::TIMER_CALL(), at::TIMER(), timer)];
    INSTALLED = calls.iter().filter(|c| c.0 != 0).all(|&(at, was, f)| replace_call(at, was, f))
        && at::FRAMES_CALLS().iter().all(|&at| replace_call(at, at::FRAMES(), frames))
        && at::LASER_CALLS().iter().all(|&at| replace_call(at, at::LASER(), laser_));
    if INSTALLED { before(at::TEXT(), 5, heard); }
    if INSTALLED && !replace_call(at::COCKPIT_CALL(), at::COCKPIT(), cockpit::instead) { log!("Cockpit nicht erkannt: bleibt wie im Original"); }
    if !INSTALLED { log!("Anzeigen nicht erkannt: HUD wie im Original"); }
}

/// Sammelt Flächen und Schrift in 480 Zeilen, x ab dem linken Rand.
pub struct Sheet { pub flat: Vec<Vertex>, pub text: Vec<Vertex>, pub width: f32 }

pub fn color(rgb: u32, alpha: f32) -> u32 {
    rgb & 0xffffff | ((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24
}
fn mix(a: u32, b: u32, f: f32) -> u32 {
    [0, 8, 16].iter().map(|s| { let (a, b) = ((a >> s & 255) as f32, (b >> s & 255) as f32); ((a + (b - a) * f.clamp(0.0, 1.0)) as u32) << s }).sum()
}

/// Wie `mix`, mit der Deckkraft.
fn mix4(a: u32, b: u32, f: f32) -> u32 {
    if a == b { return a; }
    let (x, y) = ((a >> 24) as f32, (b >> 24) as f32);
    mix(a & 0xffffff, b & 0xffffff, f) | ((x + (y - x) * f) as u32) << 24
}

impl Sheet {
    pub fn quad(&mut self, p: [(f32, f32); 4], a: u32, b: u32) {
        let v = |i: usize, c: u32| Vertex { x: p[i].0, y: p[i].1, rhw: 1.0, color: c, ..Default::default() };
        self.flat.extend([v(0, a), v(1, a), v(2, b), v(0, a), v(2, b), v(3, b)]);
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.quad([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], c, c);
    }
    /// Fläche mit Verlauf von links nach rechts.
    pub fn across(&mut self, x: f32, y: f32, w: f32, h: f32, a: u32, b: u32) {
        let v = |x: f32, y: f32, c: u32| Vertex { x, y, rhw: 1.0, color: c, ..Default::default() };
        self.flat.extend([v(x, y, a), v(x + w, y, b), v(x + w, y + h, b), v(x, y, a), v(x + w, y + h, b), v(x, y + h, a)]);
    }
    /// Schräges Feld: oben um `lean` nach rechts versetzt.
    pub fn slab(&mut self, x: f32, y: f32, w: f32, h: f32, lean: f32, a: u32, b: u32) {
        self.quad([(x + lean, y), (x + w + lean, y), (x + w, y + h), (x, y + h)], a, b);
    }
    /// Grund eines Feldes: nach innen auslaufend, mit Strich am Rand.
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, right: bool) {
        let (dark, none) = (color(0x050a14, 0.62), color(0x050a14, 0.0));
        let v = |x: f32, y: f32, c: u32| Vertex { x, y, rhw: 1.0, color: c, ..Default::default() };
        let (l, r) = if right { (none, dark) } else { (dark, none) };
        self.flat.extend([v(x, y, l), v(x + w, y, r), v(x + w, y + h, r), v(x, y, l), v(x + w, y + h, r), v(x, y + h, l)]);
        self.rect(if right { x + w - 1.5 } else { x }, y, 1.5, h, color(TINT, 0.9));
    }
    /// Text; `align`: 0 links, 0.5 mittig, 1 rechts von x.
    pub fn word(&mut self, s: &str, x: f32, y: f32, size: f32, align: f32, c: u32) {
        let x = x - font::width(s) * size * align;
        self.plain(s, x + 0.7, y + 0.7, size, color(0, (c >> 24) as f32 / 255.0 * 0.6));
        self.plain(s, x, y, size, c);
    }
    /// Text ohne Schatten.
    pub fn plain(&mut self, s: &str, mut x: f32, y: f32, size: f32, c: u32) {
        for g in s.chars().map(font::glyph) {
            let (w, h) = (g.w * size, font::HEIGHT * size);
            let v = |a: f32, b: f32| Vertex { x: x + a * w, y: y + b * h, rhw: 1.0, color: c, u: g.u0 + (g.u1 - g.u0) * a, v: g.v0 + (g.v1 - g.v0) * b, ..Default::default() };
            self.text.extend([v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)]);
            x += g.advance * size;
        }
    }
}

fn wave(hz: f64) -> f32 {
    0.5 + 0.5 * ((seconds() * hz % 1.0) as f32 * std::f32::consts::TAU).sin()
}

/// Die großen Meldungen des Spiels: mit unserem HUD sind sie leer, wir zeigen eigene.
unsafe fn banners() {
    static mut EMPTY: bool = false;
    if !INSTALLED || EMPTY == on() { return; }
    EMPTY = on();
    for at in at::BANNERS() { wr(at, if EMPTY { 0 } else { b'M' }); }
}

/// Vor dem Zeigen eines Bildes: was darauf gehört. Leer, wenn nichts zu zeichnen ist.
pub unsafe fn build(aspect: f32) -> Option<Sheet> {
    let mut s = Sheet { flat: vec![], text: vec![], width: 480.0 * aspect };
    banners();
    let words = std::mem::take(&mut WORDS);
    if std::mem::take(&mut WANTED) { flight::draw(&mut s, words); }
    cockpit::over();
    if hint_wanted() { hint(&mut s); }
    (!s.flat.is_empty()).then_some(s)
}

impl Sheet {
    pub unsafe fn draw(&self) {
        render::quads(0, &self.flat, self.width, 480.0);
        render::quads(font::texture(), &self.text, self.width, 480.0);
    }
}

// ---- Der Hinweis in den Menüs des Spiels -------------------------------------------------------

const HINT: (f32, f32, f32, f32) = (118.0, 20.0, 12.0, 10.0);

unsafe fn hint_wanted() -> bool {
    settings::modern_menu() && image::known() && MENUS && !front::on() && !at::film() && !controls::in_mission()
}
/// Das Spiel zeigt seine Menüs (und nicht gerade einen Ladebildschirm).
pub static mut MENUS: bool = false;

fn hint(s: &mut Sheet) {
    let (w, h, right, bottom) = HINT;
    let (x, y) = (s.width - right - w, 480.0 - bottom - h);
    s.slab(x, y, w, h, 5.0, color(0x172440, 0.9), color(0x0c1322, 0.9));
    s.rect(x, y + h - 1.0, w, 1.0, color(TINT, 0.9));
    s.word("F1", x + 13.0, y + 3.0, 10.0, 0.0, color(TINT, 1.0));
    s.word(tr("Einstellungen"), x + 31.0, y + 3.0, 10.0, 0.0, color(WHITE, 1.0));
}
/// Trifft ein Klick (im Bild, in 480 Zeilen) den Hinweis?
pub unsafe fn hint_hit(x: f32, y: f32, width: f32) -> bool {
    let (w, h, right, bottom) = HINT;
    hint_wanted() && x >= width - right - w && x <= width - right + 5.0 && y >= 480.0 - bottom - h && y <= 480.0 - bottom
}
