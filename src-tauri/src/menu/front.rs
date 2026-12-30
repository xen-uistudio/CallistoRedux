//! Unsere Menüs außerhalb der Missionen. Das Spiel führt seine Seiten im Hintergrund weiter (Ablauf,
//! Spielstände, Filme, Sprecher); wir lesen, was es zeigt, zeichnen es neu und lösen seine Flächen mit
//! einer gedachten Maus aus. Nur Version 1.19; die Demo behält ihre eigenen Menüs.

use crate::{controls_page::ControlsPage, native::seconds, hud::{color, Sheet, GREEN, RED, SOFT, TINT, WARM, WHITE}, lang::tr, mem::*, overlay, settings_page::SettingsPage, *};

// Adressen der Version 1.19
const TASKS: usize = 0x52c150;
const MAIN: usize = 0x42ad04;
const LOAD: usize = 0x437cc8;
const SAVE: usize = 0x436548;
const TRAINING: usize = 0x43b7a0;
const QUIT: usize = 0x431408;
const LEAVE: usize = 0x431b58;
const BRIEFING: usize = 0x42a364;
const WEAPONS: usize = 0x426df4;
const RESULT: usize = 0x43018c;
const CREDITS: usize = 0x43a808;
const FADES: [usize; 2] = [0x439b84, 0x439d6c];
/// Welche Liste das Hauptmenü zeigt: 1 Hauptmenü, 2 Optionen, 3 zwischen zwei Missionen.
const LIST: usize = 0x505358;
/// Die gerade gezeigte Liste: Anzahl, Zustand (Bit 2: wartet auf eine Wahl).
const ITEMS: usize = 0x506c14;
const LIST_SPEED: usize = 0x505280;
const MOUSE_X: usize = 0x5052e8;
const MOUSE_Y: usize = 0x5052ec;
const MOUSE_BUTTON: usize = 0x5052f0;
const BY_KEYS: usize = 0x5052f8;
const KEYS: usize = 0x53bd08;
const IDLE: usize = 0x505620;
const NOW: usize = 0x52cf40;
const SLOTS: usize = 0x52d3d0;
/// Abgeschlossene Missionen dieser Kampagne; ohne eine gilt ein Spielstand als leer.
const DONE: usize = 0x52d873;
const NAME_LENGTH: usize = 12;
const ENTER: u8 = 0x1c;

/// Ein Text des Spiels mit seinem Ort in 640x480 und seiner Farbe (Rotanteil).
#[derive(Clone, Copy)]
struct Word { small: bool, text: usize, x: i32, y: i32, red: i32 }

/// Was im Spiel der Reihe nach auszulösen ist.
#[derive(Clone)]
enum Step { Click(usize), Key(u8), Until(usize, u8), Text(usize), Name(usize, String) }

#[derive(Clone)]
enum Act { Game(Vec<Step>), Settings, Controls, Name(usize), Nothing }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Blank, Main, Between, Load, Save, Training, Quit, Leave, Briefing, Weapons, Result }

struct Item { x: f32, y: f32, w: f32, h: f32, text: String, more: String, act: Act, on: bool }

static mut INSTALLED: bool = false;
/// Die Schleife der Menüs läuft.
static mut RUNNING: bool = false;
static mut KIND: Kind = Kind::Blank;
static mut OTHER: bool = false;
static mut SINCE: f64 = 0.0;
static mut WORDS: Vec<Word> = vec![];
static mut SHOWN: Vec<Word> = vec![];
static mut ITEMS_NOW: Vec<Item> = vec![];
static mut SEL: usize = 0;
static mut TODO: Vec<Step> = vec![];
static mut STARTED: f64 = 0.0;
/// Der Platz, für den gerade ein Name eingegeben wird, und der Name.
static mut NAMING: Option<(usize, String)> = None;
static mut ART: u32 = 0;
pub static mut LOG: bool = false;

unsafe fn string(at: usize) -> String {
    (0..200).map(|i| rd::<u8>(at + i)).take_while(|&c| c != 0).map(|c| c as char).collect()
}

unsafe extern "C" fn small(a: usize, d: usize, b: usize, c: usize) -> usize {
    WORDS.push(Word { small: true, text: a, x: d as i16 as i32, y: b as i16 as i32, red: c as i32 });
    0
}
unsafe extern "C" fn typed(a: usize, d: usize, b: usize, c: usize) -> usize {
    WORDS.push(Word { small: false, text: a, x: rd::<i16>(d) as i32, y: b as i16 as i32, red: c as i32 });
    0
}

pub unsafe fn install() {
    if !image::full() { return; }
    let start = [0x56u8, 0x57, 0x55, 0x89, 0xe5];
    if slice::<u8>(0x425f28, 5) != start || slice::<u8>(0x424ed8, 5) != start || !replace_call(0x428ca8, 0x42c9e8, input) {
        log!("Menüseiten nicht erkannt: wie im Original");
        return;
    }
    before(0x425f28, 5, small);
    before(0x424ed8, 5, typed);
    INSTALLED = true;
}

/// Zeichnen wir gerade die Menüs?
pub fn on() -> bool {
    unsafe { INSTALLED && hud::MENUS && RUNNING && !OTHER && settings::modern_menu() && !at::film() }
}

/// Breite unserer Seiten bei 480 Zeilen.
pub unsafe fn width() -> i32 {
    let (w, h) = window::mission_mode();
    w * 480 / h.max(1)
}

/// Das Spiel verlässt oder betritt seine Menüs.
pub unsafe fn reset() {
    (RUNNING, KIND, OTHER, SINCE) = (false, Kind::Blank, false, seconds());
    TODO.clear();
    NAMING = None;
    ITEMS_NOW.clear();
}

unsafe fn tasks() -> Vec<usize> {
    let mut at: usize = rd(TASKS);
    let mut all = vec![];
    while at != 0 && all.len() < 20 { all.push(rd(at + 12)); at = rd(at); }
    all
}

/// Einmal je Bild, wo das Spiel Maus und Joystick liest: es sieht nur, was wir auslösen.
unsafe extern "C" fn input(a: usize, d: usize, b: usize, c: usize) -> usize {
    let r = gp_call(0x42c9e8, a, d, b, c);
    RUNNING = true;
    look();
    if !on() { return r; }
    wr(BY_KEYS, 0);
    wr(MOUSE_X, 0);
    wr(MOUSE_Y, 0);
    wr(MOUSE_BUTTON, 0);
    wr(LIST_SPEED, 160); // die Listen des Spiels fliegen unsichtbar herein: das kürzen wir ab
    wr(IDLE, rd::<i32>(NOW)); // keine Vorführung während jemand überlegt
    if !ready() { STARTED = seconds(); } else { step(); }
    0
}

/// Nimmt die Seite des Spiels gerade eine Eingabe an?
unsafe fn ready() -> bool {
    let all = tasks();
    if all.iter().any(|t| FADES.contains(t)) { return false; }
    !all.contains(&MAIN) || rd::<u8>(rd::<usize>(ITEMS) + 2) & 2 != 0
}

unsafe fn step() {
    let Some(next) = TODO.first().cloned() else { return };
    let done = match next {
        Step::Click(i) => {
            let r: [i32; 4] = rd(page_areas() + i * 16);
            wr(MOUSE_X, (r[0] + r[2]) / 2 - 16);
            wr(MOUSE_Y, (r[1] + r[3]) / 2 - 16);
            wr(MOUSE_BUTTON, 1);
            true
        }
        Step::Key(k) => { wr(KEYS + k as usize, rd::<u8>(KEYS + k as usize) | 2); true }
        Step::Until(at, mask) => rd::<u8>(at) & mask != 0,
        Step::Text(t) => SHOWN.iter().any(|w| w.text == t),
        Step::Name(i, n) => {
            // das Spiel bearbeitet den Namen im Platz selbst
            let d = slot_at(i);
            if d != 0 { slice::<u8>(d + 0x13, NAME_LENGTH + 1).fill(0); slice::<u8>(d + 0x13, n.len()).copy_from_slice(n.as_bytes()); }
            true
        }
    };
    if done { TODO.remove(0); STARTED = seconds(); }
    else if seconds() - STARTED > 3.0 { log!("Menü: {KIND:?} antwortet nicht"); TODO.clear(); }
}

/// Die klickbaren Flächen der Seite.
unsafe fn page_areas() -> usize {
    match KIND {
        Kind::Main | Kind::Blank => 0x505900,
        Kind::Between => 0x505990,
        Kind::Load | Kind::Save => 0x505b00,
        Kind::Training => 0x506330,
        Kind::Quit | Kind::Leave => 0x505a60,
        Kind::Briefing => 0x505a00,
        Kind::Weapons => 0x505a20,
        Kind::Result => 0x5059e0,
    }
}

/// Welche Seite zeigt das Spiel?
unsafe fn look() {
    let all = tasks();
    OTHER = all.contains(&CREDITS);
    let kind = all.iter().find_map(|&t| Some(match t {
        MAIN => match rd::<i32>(LIST) { 3 => Kind::Between, _ => Kind::Main },
        LOAD => Kind::Load,
        SAVE => Kind::Save,
        TRAINING => Kind::Training,
        QUIT => Kind::Quit,
        LEAVE => Kind::Leave,
        BRIEFING => Kind::Briefing,
        WEAPONS => Kind::Weapons,
        RESULT => Kind::Result,
        _ => return None,
    }));
    if let Some(k) = kind.filter(|&k| k != KIND) {
        (KIND, SINCE, SEL, NAMING) = (k, seconds(), 0, None);
        TODO.clear();
        SHOWN.clear();
    }
}

/// Ein Bild der Menüs ist fertig: was darauf stand, gilt für das nächste.
pub unsafe fn frame() {
    SHOWN = std::mem::take(&mut WORDS);
    if std::mem::take(&mut LOG) {
        log!("Seite: {KIND:?}, Aufgaben {:x?}", tasks());
        for w in &SHOWN { log!("  {} {:x} ({}, {}) {} {:?}", w.small, w.text, w.x, w.y, w.red, string(w.text)); }
    }
}

// ---- Eingaben ----------------------------------------------------------------------------------

unsafe fn act(i: usize) {
    let Some(item) = ITEMS_NOW.get(i).filter(|t| t.on) else { return };
    // was noch läuft, zuerst
    if !TODO.is_empty() { return; }
    match item.act.clone() {
        Act::Game(steps) => { TODO = steps; STARTED = seconds(); }
        Act::Settings => overlay::run(Box::new(SettingsPage::new())),
        Act::Controls => overlay::run(Box::new(ControlsPage::new())),
        Act::Name(slot) => NAMING = Some((slot, slot_text(slot).map_or(String::new(), |s| s.0))),
        Act::Nothing => {}
    }
}

fn clicks(all: &[usize]) -> Act { Act::Game(all.iter().map(|&i| Step::Click(i)).collect()) }

unsafe fn back() {
    if NAMING.take().is_some() || !TODO.is_empty() { return; }
    let to = match KIND {
        Kind::Main => 4,
        Kind::Between => 0,
        Kind::Load | Kind::Save => 16,
        Kind::Training => 12,
        Kind::Quit | Kind::Leave | Kind::Briefing | Kind::Weapons => 1,
        _ => return,
    };
    (TODO, STARTED) = (vec![Step::Click(to)], seconds());
}

/// Taste gedrückt (Windows-Code).
pub unsafe fn key(vk: u8) {
    if NAMING.is_some() {
        match vk {
            0x1b => NAMING = None,
            0x08 => { if let Some(n) = &mut NAMING { n.1.pop(); } }
            0x0d => if let Some((slot, name)) = NAMING.take() {
                let name = if name.trim().is_empty() { "G-POLICE".to_string() } else { name };
                // Platz wählen, Namen eintragen, bestätigen, speichern
                TODO = vec![Step::Click(slot), Step::Until(0x5069da, 0x80), Step::Name(slot, name), Step::Key(ENTER), Step::Until(0x506f3c, 1), Step::Click(15)];
                STARTED = seconds();
            },
            _ => {}
        }
        return;
    }
    match (vk, KIND) {
        (0x1b, _) => back(),
        (0x0d | 0x20, _) => act(SEL),
        (0x26 | 0x25, Kind::Weapons) => (TODO, STARTED) = (vec![Step::Click(2)], seconds()),
        (0x28 | 0x27, Kind::Weapons) => (TODO, STARTED) = (vec![Step::Click(3)], seconds()),
        (0x25 | 0x26 | 0x27 | 0x28, _) => walk(vk),
        _ => {}
    }
}

/// Zum nächsten Eintrag in dieser Richtung; am Ende geht es vorn weiter.
unsafe fn walk(vk: u8) {
    let all = &ITEMS_NOW;
    let Some(from) = all.get(SEL) else { return };
    let (dx, dy) = match vk { 0x25 => (-1.0, 0.0), 0x26 => (0.0, -1.0), 0x27 => (1.0, 0.0), _ => (0.0, 1.0) };
    let at = |t: &Item| (t.x + t.w / 2.0, t.y + t.h / 2.0);
    let (fx, fy) = at(from);
    let way = |t: &Item| { let (x, y) = at(t); ((x - fx) * dx + (y - fy) * dy, ((x - fx) * dy).abs() + ((y - fy) * dx).abs()) };
    let near = |ahead: bool| all.iter().enumerate().filter(|(i, t)| *i != SEL && t.on && (way(t).0 > 2.0) == ahead && way(t).0.abs() > 2.0)
        .min_by(|a, b| { let v = |t: &Item| way(t).0 + way(t).1 * 2.0; v(a.1).total_cmp(&v(b.1)) }).map(|(i, _)| i);
    if let Some(i) = near(true).or_else(|| if dy != 0.0 { near(false) } else { None }) { SEL = i; }
}

/// Eingetippter Buchstabe; das Spiel kennt in Namen nur diese.
pub unsafe fn letter(c: char) {
    if let Some((_, n)) = &mut NAMING {
        let c = c.to_ascii_uppercase();
        if n.len() < NAME_LENGTH && (c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '.')) { n.push(c); }
    }
}

/// Maus an diesem Ort (480 Zeilen, x ab dem linken Rand); `press`: linke Taste gedrückt.
pub unsafe fn mouse(x: f32, y: f32, press: bool) {
    if NAMING.is_some() { return; }
    let hit = ITEMS_NOW.iter().position(|t| t.on && x >= t.x && x < t.x + t.w && y >= t.y && y < t.y + t.h);
    if let Some(i) = hit {
        SEL = i;
        if press { act(i); }
    }
}

pub unsafe fn wheel(up: bool) {
    key(if up { 0x26 } else { 0x28 });
}

// ---- Bild --------------------------------------------------------------------------------------

/// Das Hintergrundbild des Spiels, abgedunkelt und so groß, dass es die Breite füllt.
pub unsafe fn backdrop(px: &[u32], w: i32, h: i32) {
    // die Bilder dieser Seiten enthalten schon Rahmen und Überschriften: dort bleibt das vorige
    if ART == 0 || !matches!(KIND, Kind::Briefing | Kind::Weapons | Kind::Result) { ART = render::upload_picture(ART, px, w, h); }
    let mut s = Sheet::new(width() as f32);
    let (wide, high) = (s.width, 480.0);
    let part = (high / (wide * h as f32 / w as f32)).min(1.0);
    s.picture(0.0, 0.0, wide, high, (0.0, 0.5 - part / 2.0, 1.0, 0.5 + part / 2.0), 0xff6f7c94);
    render::quads(ART, &s.text, wide, 480.0);
    s.text.clear();
    let (dark, soft) = (color(0x04070e, 0.94), color(0x04070e, 0.25));
    s.across(0.0, 0.0, wide * 0.75, high, dark, soft);
    s.across(wide * 0.75, 0.0, wide * 0.25, high, soft, soft);
    s.quad([(0.0, 380.0), (wide, 380.0), (wide, high), (0.0, high)], color(0x04070e, 0.0), color(0x04070e, 0.85));
    s.draw();
}

/// Die Daten eines Platzes, 0 wenn es ihn nicht gibt.
unsafe fn slot_at(i: usize) -> usize {
    let mut node: usize = rd(SLOTS);
    for _ in 0..i { if node != 0 { node = rd(node + 4); } }
    if node == 0 { 0 } else { rd(node) }
}

unsafe fn slot_text(i: usize) -> Option<(String, String)> {
    let d = slot_at(i);
    let done = if d == 0 { 0 } else { rd::<u8>(d + 0x3c) };
    if done == 0 { return None; }
    let name: String = (0..NAME_LENGTH).map(|k| rd::<u8>(d + 0x13 + k)).take_while(|&c| c != 0).map(|c| c as char).collect();
    let t: [u16; 6] = rd(d + 3); // Jahr, Monat, Wochentag, Tag, Stunde, Minute
    Some((name, format!("{:02}.{:02}.{} {:02}:{:02} · {} {}", t[3], t[1], t[0], t[4], t[5], tr("Missionen"), done)))
}

fn sentence(s: &str) -> String {
    // die Texte zu den Waffen stehen im Spiel ganz in Kleinbuchstaben
    s.replace(['<', '>'], "")
}

/// Zusammenhängender Text aus klein geschriebenen Zeilen, mit großen Satzanfängen.
fn prose(lines: &[String]) -> Vec<String> {
    let (mut start, mut dot) = (true, false);
    lines.iter().map(|l| {
        let line: String = l.chars().map(|c| {
            if dot && c.is_whitespace() { start = true; }
            let o = if start && c.is_alphabetic() { c.to_ascii_uppercase() } else { c };
            if !c.is_whitespace() { start = false; }
            dot = c == '.';
            o
        }).collect();
        if dot { start = true; }
        line.replace("h.u.d", "H.U.D").replace("H.U.D. On", "H.U.D. on").replace("havoc", "Havoc")
    }).collect()
}

unsafe fn has(text: usize) -> bool { SHOWN.iter().any(|w| w.text == text) }

/// Die Seite über dem fertigen Hintergrund.
pub unsafe fn draw() {
    let mut s = Sheet::new(width() as f32);
    let off = (s.width - 640.0) / 2.0;
    let left = 34.0 + off * 0.35;
    let mut items: Vec<Item> = vec![];
    let mut list = |x: f32, y: f32, w: f32, h: f32, gap: f32, all: Vec<(String, Act)>| {
        for (i, (text, act)) in all.into_iter().enumerate() { items.push(Item { x, y: y + i as f32 * (h + gap), w, h, text, more: String::new(), act, on: true }); }
    };
    let t = |s: &str| tr(s).to_string();
    match KIND {
        Kind::Blank => {}
        Kind::Main => {
            s.logo(left, 62.0);
            list(left, 176.0, 236.0, 32.0, 8.0, vec![(t("Neue Kampagne"), clicks(&[0])), (t("Spielstand laden"), clicks(&[1])), (t("Training"), clicks(&[2])), (t("Einstellungen"), Act::Settings), (t("Steuerung"), Act::Controls), (t("Spiel beenden"), clicks(&[4]))]);
        }
        Kind::Between => {
            s.head(left, tr("KAMPAGNE"), tr("Bereit für den nächsten Einsatz"));
            list(left, 136.0, 236.0, 32.0, 8.0, vec![(t("Weiter"), clicks(&[0])), (t("Spielstand speichern"), clicks(&[1])), (t("Training"), clicks(&[2])), (t("Einstellungen"), Act::Settings), (t("Steuerung"), Act::Controls), (t("Zum Hauptmenü"), clicks(&[4]))]);
        }
        Kind::Load | Kind::Save => {
            let load = KIND == Kind::Load;
            s.head(left, tr(if load { "SPIELSTAND LADEN" } else { "SPIELSTAND SPEICHERN" }), tr(if load { "Welchen Stand möchtest du fortsetzen?" } else { "Wähle einen Platz und gib ihm einen Namen" }));
            let usable = load || rd::<u8>(DONE) != 0;
            if !usable { s.word(tr("Speichern geht erst nach einer abgeschlossenen Mission"), left + 14.0, 90.0, 12.0, 0.0, color(WARM, 1.0)); }
            let w = (s.width - 2.0 * left - 20.0) / 3.0;
            for i in 0..15 {
                let slot = slot_text(i);
                let (x, y) = (left + (i % 3) as f32 * (w + 10.0), 122.0 + (i / 3) as f32 * 54.0);
                let act = if load { Act::Game(vec![Step::Click(i), Step::Until(0x506f6c, 0xff), Step::Click(15)]) } else { Act::Name(i) };
                let (text, more) = slot.clone().unwrap_or((t("Leer"), String::new()));
                items.push(Item { x, y, w, h: 46.0, text: format!("{}  {text}", i + 1), more, act, on: if load { slot.is_some() } else { usable } });
            }
            items.push(Item { x: left, y: 404.0, w: 130.0, h: 28.0, text: t("Zurück"), more: String::new(), act: clicks(&[16]), on: true });
            if items.get(SEL).is_none_or(|t| !t.on) { SEL = items.iter().position(|t| t.on).unwrap_or(0); }
        }
        Kind::Training => {
            s.head(left, tr("TRAINING"), tr("Geheime Einsätze werden in der Kampagne freigeschaltet"));
            // je Eintrag drei Texte: Name, Strich, Titel; gesperrte sind fast schwarz
            let titles: Vec<Word> = SHOWN.iter().filter(|w| w.x == 331 && w.y >= 140).copied().collect();
            let w = (s.width - 2.0 * left - 14.0) / 2.0;
            for title in titles {
                let i = ((title.y - 145) / 20) as usize;
                if i > 10 { continue; }
                let name = SHOWN.iter().find(|w| w.x == 241 && w.y == title.y).map_or(String::new(), |w| string(w.text));
                let (column, row) = if i < 5 { (0, i) } else { (1, i - 5) };
                let open = title.red > 60;
                items.push(Item { x: left + column as f32 * (w + 14.0), y: 122.0 + row as f32 * 44.0, w, h: 37.0, text: if open { string(title.text) } else { t("Gesperrt") }, more: name.replace("Flight", tr("Flug")).replace("Weapon", tr("Waffen")).replace("Secret", tr("Geheim")), act: Act::Game(vec![Step::Click(i), Step::Text(0x4fbfb8), Step::Click(11)]), on: open });
            }
            items.push(Item { x: left, y: 404.0, w: 130.0, h: 28.0, text: t("Zurück"), more: String::new(), act: clicks(&[12]), on: true });
        }
        Kind::Quit | Kind::Leave => {
            let (title, text) = if KIND == Kind::Quit { ("SPIEL BEENDEN", "Möchtest du Callisto Redux wirklich verlassen?") }
                else if has(0x4fbdb0) { ("ZUM HAUPTMENÜ", "Möchtest du deinen Fortschritt vorher speichern?") }
                else { ("ZUM HAUPTMENÜ", "Nicht gespeicherter Fortschritt geht verloren.") };
            s.head(left, tr(title), tr(text));
            list(left, 136.0, 180.0, 32.0, 8.0, vec![(t("Nein"), clicks(&[1])), (t("Ja"), clicks(&[0]))]);
        }
        Kind::Briefing => {
            s.head(left, tr("EINSATZBESPRECHUNG"), "");
            let (w, lines) = (s.width - 2.0 * left, SHOWN.iter().filter(|w| !w.small).copied().collect::<Vec<_>>());
            s.panel(left, 84.0, w, 196.0, false);
            for (l, text) in lines.iter().zip(prose(&lines.iter().map(|l| string(l.text)).collect::<Vec<_>>())) { s.word(&text, left + 16.0, 92.0 + (l.y - 51) as f32 * 1.02, 13.0, 0.0, color(WHITE, 0.96)); }
            buttons(&mut items, &s, left, vec![(t("Weiter"), clicks(&[0])), (t("Abbrechen"), clicks(&[1]))]);
        }
        Kind::Weapons => {
            s.head(left, tr("BEWAFFNUNG"), "");
            let at = |f: &dyn Fn(&Word) -> bool| SHOWN.iter().filter(|w| !w.small && f(w)).map(|w| string(w.text)).collect::<Vec<_>>();
            let first = |v: Vec<String>| v.first().cloned().unwrap_or_default();
            let (team, name, supply, code) = (at(&|w| w.x == 30), first(at(&|w| w.x == 50)), first(at(&|w| w.x > 100 && w.x < 330 && w.y > 200 && w.y < 260)), first(at(&|w| w.x > 400 && w.y < 100)));
            let clean = |s: &str| sentence(s).trim_end_matches(':').to_uppercase();
            for (i, pair) in team.chunks(2).enumerate() {
                let y = 88.0 + i as f32 * 34.0;
                s.word(&clean(&pair[0]).replace("WINGMAN", tr("FLÜGELMANN")).replace("GROUND TEAM", tr("BODENTEAM")), left, y, 9.0, 0.0, color(SOFT, 0.9));
                if let Some(who) = pair.get(1) { s.word(&clean(who).replace("NONE", tr("KEINER")), left, y + 11.0, 14.0, 0.0, color(WHITE, 1.0)); }
            }
            s.panel(left, 166.0, 236.0, 96.0, false);
            s.word(&code, left + 14.0, 172.0, 9.0, 0.0, color(TINT, 1.0));
            s.word(&name.to_uppercase(), left + 14.0, 184.0, 20.0, 0.0, color(WHITE, 1.0));
            s.word(tr("VORRAT"), left + 14.0, 220.0, 9.0, 0.0, color(SOFT, 0.9));
            s.word(&supply.to_uppercase().replace("CHARGE", tr("LÄDT NACH")), left + 14.0, 231.0, 14.0, 0.0, color(GREEN, 1.0));
            // Platz des drehenden Modells: Mitte bei 450, 177
            s.corners(off + 335.0, 72.0, 230.0, 200.0, color(TINT, 0.7));
            items.push(Item { x: off + 335.0, y: 278.0, w: 110.0, h: 22.0, text: t("Vorige"), more: String::new(), act: clicks(&[2]), on: true });
            items.push(Item { x: off + 455.0, y: 278.0, w: 110.0, h: 22.0, text: t("Nächste"), more: String::new(), act: clicks(&[3]), on: true });
            s.panel(left, 306.0, s.width - 2.0 * left, 92.0, false);
            for (i, l) in prose(&at(&|w| w.x == 26)).iter().enumerate() { s.word(l, left + 14.0, 311.0 + i as f32 * 16.5, 12.5, 0.0, color(WHITE, 0.95)); }
            buttons(&mut items, &s, left, vec![(t("Mission starten"), clicks(&[0])), (t("Abbrechen"), clicks(&[1]))]);
            // die Eingabetaste startet, die Pfeile wechseln die Waffe
            if seconds() - SINCE < 0.05 { SEL = 2; }
        }
        Kind::Result => {
            let lines: Vec<(i32, String)> = SHOWN.iter().filter(|w| !w.small && w.x == 60).map(|w| (w.y, string(w.text))).collect();
            let failed = lines.iter().position(|l| l.1.contains("Primary Objectives Failed")).and_then(|i| lines.get(i + 1)).is_some_and(|l| !l.1.trim().is_empty() && l.1 != "none");
            s.head(left, tr("AUSWERTUNG"), "");
            if failed { s.word(tr("HAUPTZIELE VERFEHLT"), s.width - left, 44.0, 16.0, 1.0, color(RED, 1.0)); }
            s.panel(left, 84.0, s.width - 2.0 * left, 308.0, false);
            for (y, l) in &lines {
                let title = l.starts_with('<');
                s.word(&result_text(l), left + if title { 14.0 } else { 26.0 }, 90.0 + (y - 58) as f32 * 0.95, 11.5, 0.0, if title { color(TINT, 1.0) } else { color(WHITE, 0.96) });
            }
            buttons(&mut items, &s, left, vec![(t("Weiter"), clicks(&[0]))]);
        }
    }
    if SEL >= items.len() { SEL = 0; }
    let naming = NAMING.is_some();
    for (i, t) in items.iter().enumerate() { s.item(t, i == SEL && !naming && t.on); }
    if KIND != Kind::Blank { s.word(tr(match KIND { Kind::Weapons => "Pfeiltasten: Waffe wechseln · Enter: starten · Esc: abbrechen", _ => "Pfeiltasten oder Maus: auswählen · Enter: bestätigen · Esc: zurück" }), s.width - left, 455.0, 9.0, 1.0, color(SOFT, 0.75)); }
    ITEMS_NOW = items;
    // Seitenwechsel: aus dem Dunkel
    let dark = 1.0 - ((seconds() - SINCE) / 0.22) as f32;
    let wide = s.width;
    s.draw();
    let mut over = Sheet::new(wide);
    if let Some((slot, name)) = &NAMING {
        over.rect(0.0, 0.0, wide, 480.0, color(0x02040a, 0.75));
        let x = wide / 2.0 - 150.0;
        over.slab(x, 180.0, 300.0, 110.0, 0.0, color(0x16233d, 0.98), color(0x0a1120, 0.98));
        over.corners(x, 180.0, 300.0, 110.0, color(TINT, 0.9));
        over.word(&format!("{} {}", tr("Name für Platz"), slot + 1), x + 18.0, 190.0, 11.0, 0.0, color(SOFT, 1.0));
        over.rect(x + 18.0, 236.0, 264.0, 1.0, color(TINT, 1.0));
        over.word(&format!("{name}{}", if seconds() % 1.0 < 0.5 { "_" } else { "" }), x + 18.0, 210.0, 18.0, 0.0, color(WHITE, 1.0));
        over.word(tr("Enter: speichern · Esc: zurück"), x + 18.0, 260.0, 9.5, 0.0, color(SOFT, 0.9));
    }
    if dark > 0.0 { over.rect(0.0, 0.0, wide, 480.0, color(0x02040a, dark)); }
    over.draw();
}

/// Die Knöpfe unten: der erste rechts, die anderen links daneben.
unsafe fn buttons(items: &mut Vec<Item>, s: &Sheet, left: f32, all: Vec<(String, Act)>) {
    for (i, (text, act)) in all.into_iter().enumerate() {
        items.push(Item { x: s.width - left - 160.0 - i as f32 * 140.0, y: 408.0, w: if i == 0 { 160.0 } else { 130.0 }, h: 30.0, text, more: String::new(), act, on: true });
    }
}

fn result_text(l: &str) -> String {
    let l = l.replace(['<', '>'], "");
    let mut o = l.clone();
    for (a, b) in [("Primary Objectives Completed", "Hauptziele erfüllt"), ("Primary Objectives Failed", "Hauptziele verfehlt"), ("Secondary Objectives Completed", "Nebenziele erfüllt"), ("Secondary Objectives Failed", "Nebenziele verfehlt"), ("Enemy Kills", "Feinde abgeschossen:"), ("Civilian Kills", "·  Zivilisten getroffen:"), ("hit ratio", "·  Trefferquote:")] {
        o = o.replace(a, tr(b));
    }
    if o == "none" { tr("keine").into() } else { o }
}

impl Sheet {
    fn new(width: f32) -> Self { Sheet { flat: vec![], text: vec![], width } }

    /// Ausschnitt (u0, v0, u1, v1) einer Textur.
    fn picture(&mut self, x: f32, y: f32, w: f32, h: f32, part: (f32, f32, f32, f32), c: u32) {
        let v = |a: f32, b: f32| render::Vertex { x: x + w * a, y: y + h * b, rhw: 1.0, color: c, u: part.0 + (part.2 - part.0) * a, v: part.1 + (part.3 - part.1) * b, ..Default::default() };
        self.text.extend([v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)]);
    }
    fn corners(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        let (n, d) = (12.0, 1.2);
        for y in [y, y + h - d] { for x in [x, x + w - n] { self.rect(x, y, n, d, c); } }
        for y in [y + d, y + h - n] { for x in [x, x + w - d] { self.rect(x, y, d, n - d, c); } }
    }
    fn logo(&mut self, x: f32, y: f32) {
        self.word("CALLISTO REDUX", x - 2.0, y, 44.0, 0.0, color(WHITE, 1.0));
        self.slab(x, y + 58.0, 60.0, 3.0, 1.0, color(TINT, 1.0), color(TINT, 1.0));
        self.slab(x + 64.0, y + 58.0, 172.0, 3.0, 1.0, color(TINT, 0.25), color(TINT, 0.25));
        self.word("G-POLICE · 2097", x, y + 66.0, 10.0, 0.0, color(SOFT, 0.9));
    }
    fn head(&mut self, x: f32, title: &str, text: &str) {
        self.slab(x, 34.0, 4.0, 30.0, 0.0, color(TINT, 1.0), color(TINT, 0.6));
        self.word(title, x + 14.0, 30.0, 27.0, 0.0, color(WHITE, 1.0));
        self.word(text, x + 14.0, 72.0, 12.0, 0.0, color(SOFT, 1.0));
    }
    fn item(&mut self, t: &Item, hot: bool) {
        let (a, b) = if hot { (color(0x8fd0ff, 1.0), color(0x3a97ea, 1.0)) } else if t.on { (color(0x1a2947, 0.86), color(0x0e172b, 0.86)) } else { (color(0x101828, 0.55), color(0x0a101c, 0.55)) };
        self.slab(t.x, t.y, t.w - 4.0, t.h, 4.0, a, b);
        if !hot { self.slab(t.x, t.y, 2.0, t.h, 4.0, color(TINT, if t.on { 0.8 } else { 0.2 }), color(TINT, if t.on { 0.5 } else { 0.1 })); }
        let c = if hot { color(0x04101f, 1.0) } else { color(if t.on { WHITE } else { SOFT }, if t.on { 1.0 } else { 0.45 }) };
        let x = t.x + 16.0;
        if t.more.is_empty() {
            let size = (t.h * 0.46).min(15.0);
            self.plain(&t.text, x, t.y + t.h / 2.0 - size * 0.66, size, c);
        } else {
            self.plain(&t.text, x, t.y + t.h / 2.0 - 16.5, 13.5, c);
            self.plain(&t.more, x, t.y + t.h / 2.0 + 2.0, 9.0, if hot { color(0x0a2340, 1.0) } else { color(if t.on { SOFT } else { WARM }, if t.on { 0.95 } else { 0.35 }) });
        }
    }
}
