//! Das Spielfenster: frei vergrößerbar, das Bild immer im eingestellten Format in der Mitte. Es
//! liegt als Kind im Fenster des Launchers oder steht zum Prüfen allein.

use crate::{native::*, *};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Die Auflösung der Menüs des Spiels.
pub const W: i32 = 640;
pub const H_: i32 = 480;
pub const WIDTH_SETTING: &str = "WindowWidth";
const START_DIALOG: usize = 101;

static mut ORIGINAL: usize = 0;
/// Das Fenster des Launchers, in dem wir liegen; 0: wir haben ein eigenes.
pub static mut HOST: H = 0;

unsafe fn is_main(hwnd: H) -> bool {
    hwnd != 0 && hwnd == game::WINDOW
}

/// Das Fenster mit Rahmen und Titel.
pub unsafe fn top() -> H {
    GetAncestor(game::WINDOW, 2)
}

/// Arbeitet der Benutzer gerade mit uns?
pub unsafe fn front() -> bool {
    GetForegroundWindow() == top()
}

/// Die Bildformate zur Auswahl.
pub const FORMATS: [(&str, i32, i32); 4] = [("4:3", 4, 3), ("16:10", 16, 10), ("16:9", 16, 9), ("21:9", 64, 27)];
static FORMAT: AtomicUsize = AtomicUsize::new(0);

pub fn format() -> usize {
    FORMAT.load(Relaxed)
}
/// Wahr: es hat sich geändert.
pub fn set_format(i: usize) -> bool {
    let i = i.min(FORMATS.len() - 1);
    FORMAT.swap(i, Relaxed) != i
}
pub fn ratio() -> (i32, i32) {
    let (_, w, h) = FORMATS[format()];
    (w, h)
}
/// Das Format, das dem Bildschirm am nächsten kommt.
pub fn suits_screen() -> usize {
    let (w, h) = unsafe { (GetSystemMetrics(0), GetSystemMetrics(1).max(1)) };
    match w * 100 / h { 0..147 => 0, 147..169 => 1, 169..206 => 2, _ => 3 }
}

/// Die Auflösung für die Missionen: 480 Zeilen, so breit wie das Bildformat (durch 8 teilbar).
pub fn mission_mode() -> (i32, i32) {
    let (w, h) = ratio();
    ((H_ * w / h + 4) & !7, H_)
}

/// Die Auflösungen, die das Spiel angeboten bekommt.
pub fn modes() -> Vec<(i32, i32)> {
    let mut all = vec![(W, H_)];
    if !all.contains(&mission_mode()) { all.push(mission_mode()); }
    all
}

/// Das Bild in der Mitte des Fensters.
pub unsafe fn picture() -> Rect {
    fit(client(game::WINDOW), if front::on() { (front::width(), 480) } else { ddraw::mode() })
}

/// Das größte Rechteck mit diesem Seitenverhältnis in der Mitte eines anderen.
pub fn fit(c: Rect, (rw, rh): (i32, i32)) -> Rect {
    let (mut w, mut h) = (c.w().min(c.h() * rw / rh).max(1), c.h().min(c.w() * rh / rw).max(1));
    // ein Rand von einem oder zwei Punkten kommt nur vom Runden
    if c.w() - w < 5 { w = c.w().max(1); }
    if c.h() - h < 5 { h = c.h().max(1); }
    let (x, y) = (c.l + (c.w() - w) / 2, c.t + (c.h() - h) / 2);
    Rect { l: x, t: y, r: x + w, b: y + h }
}

/// Ein Punkt in einer Fläche dieser Größe in den Angaben unserer Menüs: 640x480 in der Mitte, daneben
/// geht es mit negativen Zahlen und über 640 weiter.
pub fn units(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let h = h.max(1);
    ((x - (w - h * W / H_) / 2) * H_ / h, y * H_ / h)
}

/// Wie viel der Rahmen in Breite und Höhe ausmacht.
pub unsafe fn frame(hwnd: H) -> (i32, i32) {
    let mut o = Rect::default();
    GetWindowRect(hwnd, &mut o);
    let c = client(hwnd);
    (o.w() - c.r, o.h() - c.b)
}

unsafe extern "system" fn proc_(hwnd: H, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        0x214 => { // WM_SIZING
            keep_ratio(frame(hwnd), w, &mut *(l as *mut Rect));
            return 1;
        }
        0x24 => { // WM_GETMINMAXINFO
            let f = frame(hwnd);
            let p = l as *mut i32;
            *p.add(6) = H_ / 2 * ratio().0 / ratio().1 + f.0;
            *p.add(7) = H_ / 2 + f.1;
            return 0;
        }
        0x14 => return 1, // WM_ERASEBKGND
        0x0f => { // WM_PAINT
            let r = CallWindowProcA(ORIGINAL, hwnd, msg, w, l);
            repaint();
            return r;
        }
        0x05 if w != 1 => { // WM_SIZE, nicht verkleinert
            repaint();
            overlay::resized();
            return 0;
        }
        host::TAKE_KEYS => { if overlay::open() { overlay::focus(); } else { SetFocus(hwnd); } return 0; }
        0x08 => controls::release_all(), // WM_KILLFOCUS
        // das Spiel bräche den Film ab
        0x1c if w == 0 && (at::film() || testing::ACTIVE && l != 1) => return 0,
        // Alt und F10 sind Spieltasten, kein Weg ins Fenstermenü
        0x112 if w & 0xfff0 == 0xf100 => return 0,
        0x100 | 0x101 | 0x104 | 0x105 => {
            let down = msg & 1 == 0;
            if w == 0x73 && msg == 0x104 { return DefWindowProcW(hwnd, msg, w, l); } // Alt+F4
            if overlay::open() { return 0; }
            if w == 0x70 && down && l >> 30 & 1 == 0 { open_settings(); return 0; }
            if front::on() { if down { front::key(w as u8); } return 0; }
            controls::input(controls::exact(w as u8, l), (l >> 16 & 0x7f) as u8 | (l >> 17 & 0x80) as u8, down);
            // die Funktionstasten des Spiels schalten Auflösung und Glätten um: das machen wir
            if (0x70..=0x7b).contains(&w) { return 0; }
            let msg = if down { 0x100 } else { 0x101 };
            return CallWindowProcA(ORIGINAL, hwnd, msg, w, l);
        }
        0x201 if at::film() => return skip_film(),
        0x102 if front::on() => { front::letter(char::from_u32(w as u32).unwrap_or('\0')); return 0; }
        0x200 | 0x201 | 0x203 if front::on() => { let (x, y) = spot(l); front::mouse(x, y, msg != 0x200); return 0; }
        0x202..=0x20d if front::on() => { if msg == 0x20a { front::wheel((w >> 16) as i16 > 0); } else if msg == 0x204 { front::key(0x1b); } return 0; }
        0x201 if hint_at(hwnd, l) => { open_settings(); return 0; }
        0x201..=0x209 | 0x20b..=0x20d => {
            let key = match msg { 0x201..=0x203 => 1, 0x204..=0x206 => 2, 0x207..=0x209 => 4, _ => if w >> 16 & 1 != 0 { 5 } else { 6 } };
            controls::input(key, 0, !matches!(msg, 0x202 | 0x205 | 0x208 | 0x20c));
            return 0;
        }
        0x20a => { controls::wheel((w >> 16) as i16 > 0); return 0; }
        0x20 if l & 0xffff == 1 => { // WM_SETCURSOR im Bild: beim Fliegen kein Zeiger
            SetCursor(if controls::playing() && pilot::mouse_on() { 0 } else { LoadCursorW(0, 32512) });
            return 1;
        }
        0x232 => { // WM_EXITSIZEMOVE
            registry::set_number(WIDTH_SETTING, client(hwnd).r as u32);
            registry::save();
        }
        _ => {}
    }
    CallWindowProcA(ORIGINAL, hwnd, msg, w, l)
}

/// Liegt der Klick auf unserem Hinweis in den Menüs des Spiels?
unsafe fn hint_at(hwnd: H, l: isize) -> bool {
    let p = picture();
    let (x, y) = spot(l);
    let _ = hwnd;
    hud::hint_hit(x, y, p.w() as f32 * 480.0 / p.h().max(1) as f32)
}

/// Der Ort einer Mausnachricht im Bild, in 480 Zeilen.
unsafe fn spot(l: isize) -> (f32, f32) {
    let p = picture();
    let k = 480.0 / p.h().max(1) as f32;
    ((l as i16 as i32 - p.l) as f32 * k, ((l >> 16) as i16 as i32 - p.t) as f32 * k)
}

/// Weiter zum nächsten Film oder ins Menü, wie mit der Eingabetaste.
pub unsafe fn skip_film() -> isize {
    CallWindowProcA(ORIGINAL, game::WINDOW, 0x100, 13, 1)
}

/// F1 oder ein Klick auf den Hinweis: Einstellungen, aus den Menüs des Spiels heraus.
unsafe fn open_settings() {
    if hud::MENUS && !at::film() && settings::modern_menu() { overlay::run(Box::new(settings_page::SettingsPage::new())); }
}

/// Zeigt das letzte Bild noch einmal.
pub unsafe fn repaint() {
    if let Some(i) = ddraw::shown() { render::present(i); }
}

/// Im Spiel wurde ein anderes Bildformat gewählt.
pub unsafe fn change_format(i: usize) {
    if !set_format(i) { return; }
    if HOST != 0 { PostMessageW(HOST, host::SHAPE, i, 0); } else { reshape(top()); }
}

/// Gibt einem Fenster das eingestellte Format, bei gleicher Höhe; maximiert bleibt es, wie es ist.
pub unsafe fn reshape(hwnd: H) {
    if IsZoomed(hwnd) == 0 { place(hwnd, client(hwnd).b * ratio().0 / ratio().1); }
}

pub fn keep_ratio(frame: (i32, i32), edge: usize, r: &mut Rect) {
    // 1 links, 2 rechts, 3 oben, 4 oben links, 5 oben rechts, 6 unten, 7 unten links, 8 unten rechts
    let (rw, rh) = ratio();
    if edge == 3 || edge == 6 {
        r.r = r.l + (r.h() - frame.1) * rw / rh + frame.0;
        return;
    }
    let h = (r.w() - frame.0) * rh / rw + frame.1;
    if edge == 4 || edge == 5 { r.t = r.b - h } else { r.b = r.t + h }
}

unsafe fn work_area() -> Rect {
    let mut a = Rect::default();
    SystemParametersInfoA(0x30, 0, &mut a, 0);
    a
}

/// Setzt die Breite des Bildes (0: passend zum Bildschirm), das Fenster in die Mitte des Bildschirms.
pub unsafe fn place(hwnd: H, width: i32) {
    let (rw, rh) = ratio();
    let width = if width > 0 { width } else { work_area().h() * 3 / 4 * rw / rh };
    let (a, f) = (work_area(), frame(hwnd));
    let width = width.min((a.w() - f.0).min((a.h() - f.1) * rw / rh)).max(W / 2);
    let (w, h) = (width + f.0, width * rh / rw + f.1);
    SetWindowPos(hwnd, 0, a.l + (a.w() - w) / 2, a.t + (a.h() - h) / 2, w, h, 0x14);
}

/// Nach einem Wechsel in ein anderes Fenster gäbe das Spiel das ganze Bild frei, weil es damals verloren
/// war, und baute es erst später neu auf. Waffenauswahl und Besprechung zeichnen aber vorher weiter und
/// stürzen ab. Bei uns geht nichts verloren, also bleibt alles, wie es ist.
pub unsafe fn install() {
    if !image::known() || !crate::mem::replace_call(at::COME_BACK_CALL(), at::COME_BACK(), keep) { log!("Rückkehr ins Fenster nicht erkannt: wie im Original"); }
}
unsafe extern "C" fn keep(_a: usize, _d: usize, _b: usize, _c: usize) -> usize { 0 }

// ---- Importe des Spiels ------------------------------------------------------------------------

pub unsafe extern "system" fn create(ex: u32, cls: *const u8, name: *const u8, style: u32, x: i32, y: i32, w: i32, h: i32, parent: H, menu: H, inst: H, p: H) -> H {
    if parent != 0 || game::WINDOW != 0 { return CreateWindowExA(ex, cls, name, style, x, y, w, h, parent, menu, inst, p); }
    let hwnd = if HOST != 0 {
        // Kind im Fenster des Launchers: WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN
        let c = client(HOST);
        CreateWindowExA(0, cls, name, 0x46000000, 0, 0, c.r, c.b, HOST, 0, inst, p)
    } else {
        CreateWindowExA(0, cls, name, 0x02cf0000, 0, 0, W, H_, 0, 0, inst, p)
    };
    if hwnd == 0 {
        log!("Kein Fenster ({})", GetLastError());
        return 0;
    }
    game::WINDOW = hwnd;
    ORIGINAL = SetWindowLongA(hwnd, -4, proc_ as usize as isize) as usize;
    if HOST != 0 {
        PostMessageW(HOST, host::READY, hwnd, 0);
        // das bekommt sonst nur ein oberstes Fenster
        PostMessageW(hwnd, 0x1c, 1, 0);
        PostMessageW(hwnd, 0x06, 1, 0);
    } else {
        place(hwnd, registry::number(WIDTH_SETTING).unwrap_or(0) as i32);
    }
    hwnd
}

pub unsafe extern "system" fn client_rect(hwnd: H, r: *mut Rect) -> i32 {
    if !is_main(hwnd) { return GetClientRect(hwnd, r); }
    let (w, h) = ddraw::mode();
    *r = Rect { l: 0, t: 0, r: w, b: h };
    1
}

pub unsafe extern "system" fn to_screen(hwnd: H, p: *mut Point) -> i32 {
    if is_main(hwnd) { 1 } else { ClientToScreen(hwnd, p) }
}

/// Das Spiel macht sein Fenster so groß wie den Bildschirm.
pub unsafe extern "system" fn metrics(i: i32) -> i32 {
    match i { 0 => ddraw::mode().0, 1 => ddraw::mode().1, _ => GetSystemMetrics(i) }
}

pub unsafe extern "system" fn show(hwnd: H, how: i32) -> i32 {
    ShowWindow(hwnd, if is_main(hwnd) && how != 0 { 5 } else { how })
}

/// Der Zähler des Spiels gälte für alles, auch für unsere Menüs.
pub unsafe extern "system" fn show_cursor(on: i32) -> i32 {
    if on != 0 { 1 } else { -1 }
}
pub unsafe extern "system" fn set_cursor(_c: H) -> H {
    0
}

/// Das Spiel schaltet Bildschirmschoner und Tastenkürzel von Windows ab. Das braucht es bei uns nicht.
pub unsafe extern "system" fn parameters(_what: u32, _p: u32, _r: usize, _flags: u32) -> i32 { 1 }

/// Der Startdialog des Spiels (Grafikkarte, Texturspeicher, Filme): die Antworten stehen fest.
pub unsafe extern "system" fn dialog(inst: H, template: usize, parent: H, f: usize, p: isize) -> isize {
    use crate::mem::wr;
    if template != START_DIALOG { return DialogBoxParamA(inst, template, parent, f, p); }
    if image::known() {
        for &(place, v) in at::start_answers() { wr(place, v); }
        return 0;
    }
    unknown_dialog(f)
}

/// Unbekannte Fassung: der Dialog selbst trägt die Werte ein, also drücken wir seine Knöpfe.
unsafe fn unknown_dialog(f: usize) -> isize {
    log!("Startdialog bei {f:x}: Fassung unbekannt");
    0
}
