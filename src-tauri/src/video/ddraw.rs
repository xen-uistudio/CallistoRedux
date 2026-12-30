//! DirectDraw für das Spiel: Flächen im Arbeitsspeicher. Die beiden Flächen des Bildschirms (die
//! gezeigte und die, auf der gezeichnet wird) haben dazu je ein Bild auf der Grafikkarte in
//! voller Auflösung. Greift das Spiel selbst auf eine zu, bekommt es das Bild in seiner Auflösung
//! und wir übernehmen danach nur, was es geändert hat.
//!
//! Grundaufbau der Flächen und Bildmodi nach src/platform/ddraw.rs von future_rust_cop (MIT,
//! Copyright (c) 2026 RadiatorTwo), über Precinct Redux; siehe
//! third_party/future_rust_cop-LICENSE.txt.

use crate::{native::*, *};
use std::{collections::BTreeMap, sync::OnceLock};

const INVALID: i32 = 0x80070057u32 as i32;
const GENERIC: i32 = 0x80004005u32 as i32;
pub const NO_INTERFACE: i32 = 0x80004002u32 as i32;
const PRIMARY: u32 = 0x200;
const VIDEO_MEMORY: u32 = 0x4000;

/// Bits je Pixel und die Masken für Rot, Grün, Blau, Deckkraft.
#[derive(Clone, Copy, PartialEq)]
pub struct Format { pub bpp: i32, pub mask: [u32; 4] }
pub const F565: Format = Format { bpp: 16, mask: [0xf800, 0x7e0, 0x1f, 0] };
pub const F1555: Format = Format { bpp: 16, mask: [0x7c00, 0x3e0, 0x1f, 0x8000] };
pub const F4444: Format = Format { bpp: 16, mask: [0xf00, 0xf0, 0xf, 0xf000] };
/// Nur für die Filme: ihr Decoder zeichnet am liebsten so.
const X888: Format = Format { bpp: 32, mask: [0xff0000, 0xff00, 0xff, 0] };
const F8: Format = Format { bpp: 8, mask: [0; 4] };

pub struct Surface {
    pub w: i32, pub h: i32, pitch: i32, pub format: Format, refs: i32,
    pixels: Vec<u64>,
    caps: u32, back: usize, palette: usize, clipper: usize,
    pub key: Option<(u32, u32)>,
    /// Zählt bei jeder Änderung weiter; damit weiß der Zeichner, ob seine Textur noch stimmt.
    pub version: u32,
    /// Die Textur auf der Grafikkarte und die Version, die sie zeigt.
    pub texture: (u32, u32),
    /// Nummer des Bildes auf der Grafikkarte, nur bei den Flächen des Bildschirms.
    pub screen: Option<usize>,
    /// Das Bild auf der Grafikkarte ist neuer als das im Arbeitsspeicher.
    pub ahead: bool,
    /// Der Inhalt, bevor das Spiel hineinschreibt.
    before: Vec<u64>,
}

static mut SURFACES: BTreeMap<usize, Surface> = BTreeMap::new();
static mut PALETTES: BTreeMap<usize, [u32; 256]> = BTreeMap::new();
static mut MODE: (i32, i32, i32) = (640, 480, 16);
static mut SCREEN: usize = 0;

/// Sperre, die derselbe Thread mehrmals nehmen darf.
pub struct Gate;
static mut SECTION: [usize; 8] = [0; 8];
static READY: OnceLock<()> = OnceLock::new();
pub fn lock() -> Gate {
    unsafe {
        let s = &raw mut SECTION as *mut _;
        READY.get_or_init(|| InitializeCriticalSection(s));
        EnterCriticalSection(s);
    }
    Gate
}
impl Drop for Gate {
    fn drop(&mut self) {
        unsafe { LeaveCriticalSection(&raw mut SECTION as *mut _) }
    }
}

// ---- COM-Objekte -------------------------------------------------------------------------------

/// Ein Objekt ist nur ein Zeiger auf seine Funktionstabelle; seine Adresse ist der Name.
pub fn object(table: usize) -> usize {
    Box::leak(Box::new([table, 0, 0, 0])).as_ptr() as usize
}
pub fn keep(t: &[usize]) -> usize {
    t.to_vec().leak().as_ptr() as usize
}

macro_rules! always {
    ($($name:ident($($a:ident),*) $v:expr;)*) => { $(unsafe extern "system" fn $name($($a: usize),*) -> i32 { $(let _ = $a;)* $v })* };
}
always! {
    ok1(a) 0; ok2(a, b) 0; ok3(a, b, c) 0; ok4(a, b, c, d) 0; one1(a) 1;
    no2(a, b) missing(); no3(a, b, c) missing(); no4(a, b, c, d) missing(); no5(a, b, c, d, e) missing(); no6(a, b, c, d, e, f) missing();
}

fn missing() -> i32 {
    log!("DirectDraw: Methode fehlt");
    GENERIC
}

struct Tables { draw1: usize, draw2: usize, surface: usize, palette: usize, clipper: usize }

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    fn draw(set_mode: usize) -> usize {
        keep(&[
            query_draw as usize, one1 as usize, ok1 as usize, ok1 as usize, create_clipper as usize, create_palette as usize, create_surface as usize, no3 as usize,
            enum_modes as usize, no5 as usize, ok1 as usize, get_caps as usize, get_mode as usize, no3 as usize, no2 as usize, get_frequency as usize, no2 as usize,
            blank_status as usize, ok2 as usize, ok1 as usize, set_cooperative_level as usize, set_mode, ok3 as usize, video_mem as usize,
        ])
    }
    T.get_or_init(|| Tables {
        draw1: draw(set_mode as usize),
        draw2: draw(set_mode2 as usize),
        surface: keep(&[
            query_surface as usize, add_ref as usize, release as usize, ok2 as usize, no2 as usize, blt as usize, no4 as usize, blt_fast as usize, ok3 as usize, no3 as usize,
            no4 as usize, flip as usize, get_attached as usize, ok2 as usize, get_surface_caps as usize, get_clipper as usize, get_key as usize, no2 as usize, ok2 as usize,
            no3 as usize, get_palette as usize, get_format as usize, get_desc as usize, ok3 as usize, ok1 as usize, lock_surface as usize, ok2 as usize, ok1 as usize,
            set_clipper as usize, set_key as usize, no3 as usize, set_palette as usize, unlock as usize, no6 as usize, no2 as usize, no3 as usize, get_interface as usize,
            ok2 as usize, ok2 as usize, no3 as usize,
        ]),
        palette: keep(&[no3 as usize, one1 as usize, ok1 as usize, palette_caps as usize, get_entries as usize, ok4 as usize, set_entries as usize]),
        clipper: keep(&[no3 as usize, one1 as usize, ok1 as usize, no4 as usize, clipper_window as usize, ok3 as usize, list_changed as usize, no3 as usize, ok3 as usize]),
    })
}

// ---- IDirectDraw -------------------------------------------------------------------------------

pub unsafe extern "system" fn create(_guid: usize, result: *mut usize, _outer: usize) -> i32 {
    *result = object(tables().draw1);
    0
}

pub unsafe extern "system" fn enumerate(f: unsafe extern "system" fn(usize, *const u8, *const u8, usize) -> i32, ctx: usize) -> i32 {
    f(0, c"Primary Display Driver".as_ptr().cast(), c"display".as_ptr().cast(), ctx);
    0
}

unsafe extern "system" fn query_draw(_me: usize, iid: *const u32, result: *mut usize) -> i32 {
    let t = match *iid { 0x6c14db80 => tables().draw1, 0xb3a6f3e0 => tables().draw2, 0x3bba0080 => d3d::table(), _ => 0 };
    *result = if t == 0 { 0 } else { object(t) };
    if t == 0 { log!("DirectDraw: Schnittstelle {:x} fehlt", *iid); NO_INTERFACE } else { 0 }
}

/// DDCAPS: Kopieren, Farbschlüssel, Flächen im Grafikspeicher und Direct3D.
unsafe extern "system" fn get_caps(_me: usize, driver: *mut u32, hel: *mut u32) -> i32 {
    for p in [driver, hel] {
        if p.is_null() { continue; }
        let n = *p as usize / 4;
        let c = std::slice::from_raw_parts_mut(p, n);
        c[1..].fill(0);
        for (i, v) in [(1, 0x1 | 0x40 | 0x400000 | 0x4000000), (2, 0x40000), (3, 0x4a00), (4, 0xffffffff), (15, 64 << 20), (16, 60 << 20)] { if i < n { c[i] = v; } }
        // DDSCAPS am Ende der alten Fassung
        if n > 27 { c[26] = 0x1000 | 0x2000 | 0x4000 | 0x40 | 0x10 | 0x8 | PRIMARY; }
    }
    0
}

unsafe extern "system" fn create_clipper(_me: usize, _flags: usize, result: *mut usize, _outer: usize) -> i32 {
    *result = object(tables().clipper);
    0
}

unsafe extern "system" fn create_palette(_me: usize, _flags: usize, entries: *const u32, result: *mut usize, _outer: usize) -> i32 {
    let o = object(tables().palette);
    let p = std::array::from_fn(|i| if entries.is_null() { 0 } else { *entries.add(i) & 0xffffff });
    let _g = lock();
    PALETTES.insert(o, p);
    *result = o;
    0
}

fn new_surface(w: i32, h: i32, format: Format, caps: u32) -> usize {
    let pitch = w * format.bpp / 8 + 7 & !7;
    let o = object(tables().surface);
    let pixels = vec![0; (pitch * h / 8 + 8) as usize];
    let s = Surface { w, h, pitch, format, refs: 1, pixels, caps, back: 0, palette: 0, clipper: 0, key: None, version: 1, texture: (0, 0), screen: None, ahead: false, before: vec![] };
    unsafe { SURFACES.insert(o, s) };
    o
}

/// Die Auflösung, in der das Spiel gerade zeichnet.
pub fn mode() -> (i32, i32) {
    unsafe { (MODE.0, MODE.1) }
}

unsafe extern "system" fn create_surface(_me: usize, desc: *const [u32; 27], result: *mut usize, _outer: usize) -> i32 {
    let d = &*desc;
    let flags = d[1];
    let caps = if flags & 1 != 0 { d[26] } else { 0 };
    let _g = lock();
    let o;
    if caps & PRIMARY != 0 {
        let (w, h, bpp) = MODE;
        let f = screen_format(bpp);
        o = new_surface(w, h, f, caps | 0x8000 | 0x20 | VIDEO_MEMORY);
        (*get(o)).screen = Some(0);
        if flags & 0x20 != 0 && d[5] > 0 {
            let b = new_surface(w, h, f, caps & !(PRIMARY | 0x8000) | 4 | VIDEO_MEMORY);
            (*get(b)).screen = Some(1);
            (*get(b)).back = o;
            (*get(o)).back = b;
        }
        SCREEN = o;
        render::reset();
    } else {
        let w = if flags & 4 != 0 { d[3] as i32 } else { 0 };
        let h = if flags & 2 != 0 { d[2] as i32 } else { 0 };
        if w <= 0 || h <= 0 { return INVALID; }
        let f = if flags & 0x1000 == 0 { F565 } else if d[19] & 4 != 0 { return 0x88760218u32 as i32 /* gepackte Texturen kennen wir nicht */ } else if d[21] == 8 { F8 } else {
            Format { bpp: 16, mask: [d[22], d[23], d[24], if d[19] & 1 != 0 { d[25] } else { 0 }] }
        };
        o = new_surface(w, h, f, caps | if caps & 0x800 == 0 { VIDEO_MEMORY } else { 0 });
        if flags & 0x10000 != 0 { (*get(o)).key = Some((d[16], d[17])); }
    }
    *result = o;
    0
}

fn screen_format(bpp: i32) -> Format {
    match bpp { 8 => F8, 32 => X888, _ => F565 }
}

/// DDPIXELFORMAT
pub unsafe fn describe_format(p: *mut u32, f: Format) {
    let [r, g, b, a] = f.mask;
    *(p as *mut [u32; 8]) = if f.bpp == 8 { [32, 0x60, 0, 8, 0, 0, 0, 0] } else { [32, 0x40 | (a != 0) as u32, 0, f.bpp as u32, r, g, b, a] };
}

unsafe fn mode_desc(p: *mut u32, w: i32, h: i32, bpp: i32) {
    *(p as *mut [u32; 27]) = [0; 27];
    for (i, v) in [(0, 108), (1, 0x4100e), (2, h), (3, w), (4, w * bpp / 8), (6, 60)] { *p.add(i) = v as u32; }
    describe_format(p.add(18), screen_format(bpp));
}

unsafe extern "system" fn enum_modes(_me: usize, _flags: usize, _desc: usize, ctx: usize, f: unsafe extern "system" fn(*mut u32, usize) -> i32) -> i32 {
    for (w, h) in window::modes() {
        // die Demo hat keine Filme
        let film = image::full() && (w, h) == (640, 480);
        for bpp in [8, 16, 32].into_iter().take(if film { 3 } else { 2 }) {
            let mut d = [0; 27];
            mode_desc(d.as_mut_ptr(), w, h, bpp);
            if f(d.as_mut_ptr(), ctx) == 0 { return 0; }
        }
    }
    0
}

unsafe extern "system" fn get_mode(_me: usize, desc: *mut u32) -> i32 {
    mode_desc(desc, MODE.0, MODE.1, MODE.2);
    0
}

unsafe extern "system" fn get_frequency(_me: usize, r: *mut u32) -> i32 { *r = 60; 0 }
unsafe extern "system" fn blank_status(_me: usize, r: *mut u32) -> i32 { *r = 1; 0 }

unsafe extern "system" fn video_mem(_me: usize, _caps: usize, total: *mut u32, free: *mut u32) -> i32 {
    for p in [total, free] { if !p.is_null() { *p = 64 << 20; } }
    0
}

unsafe extern "system" fn set_cooperative_level(_me: usize, hwnd: usize, flags: usize) -> i32 {
    log!("DirectDraw: Fenster {hwnd:x}, Modus {flags:x}");
    0
}

unsafe extern "system" fn set_mode(_me: usize, w: i32, h: i32, bpp: i32) -> i32 { change(w, h, bpp) }
unsafe extern "system" fn set_mode2(_me: usize, w: i32, h: i32, bpp: i32, _hz: usize, _flags: usize) -> i32 { change(w, h, bpp) }

unsafe fn change(w: i32, h: i32, bpp: i32) -> i32 {
    wide::mode(w as i32, h as i32);
    log!("DirectDraw: Bildmodus {w}x{h}x{bpp}");
    MODE = (w, h, bpp);
    0
}

// ---- IDirectDrawSurface ------------------------------------------------------------------------

pub unsafe fn get(o: usize) -> *mut Surface {
    SURFACES.get_mut(&o).map_or(std::ptr::null_mut(), |s| s as *mut _)
}

unsafe extern "system" fn query_surface(me: usize, iid: *const u32, result: *mut usize) -> i32 {
    *result = match *iid {
        0x6c14db81 | 0x57805885 | 0xda044e00 => { add_ref(me); me }
        0x2cdcd9e0 => d3d::texture(me),
        0x84e63de0 | 0xa4665c60 => d3d::device(me),
        _ => 0,
    };
    if *result == 0 { log!("DirectDraw: Schnittstelle {:x} einer Fläche fehlt", *iid); NO_INTERFACE } else { 0 }
}

pub unsafe extern "system" fn add_ref(me: usize) -> i32 {
    let _g = lock();
    SURFACES.get_mut(&me).map_or(0, |s| { s.refs += 1; s.refs })
}

pub unsafe extern "system" fn release(me: usize) -> i32 {
    let _g = lock();
    let Some(s) = SURFACES.get_mut(&me) else { return 0 };
    s.refs -= 1;
    if s.refs > 0 { return s.refs; }
    let mut k = me;
    while let Some(s) = SURFACES.remove(&k) {
        render::forget(s.texture.0);
        k = s.back;
    }
    if SCREEN == me { SCREEN = 0; }
    0
}

impl Surface {
    fn area(&self, r: *const Rect) -> Rect {
        if r.is_null() { Rect { l: 0, t: 0, r: self.w, b: self.h } } else { unsafe { *r } }
    }
    fn row(&self, y: i32) -> *mut u8 {
        unsafe { (self.pixels.as_ptr() as *mut u8).offset((y * self.pitch) as isize) }
    }
    unsafe fn set(&self, x: i32, y: i32, c: u32) {
        let row = self.row(y);
        match self.format.bpp { 8 => *row.offset(x as isize) = c as u8, 32 => *(row as *mut u32).offset(x as isize) = c, _ => *(row as *mut u16).offset(x as isize) = c as u16 }
    }
    pub unsafe fn read(&self, x: i32, y: i32) -> u32 {
        let row = self.row(y);
        match self.format.bpp { 8 => *row.offset(x as isize) as u32, 32 => *(row as *const u32).offset(x as isize), _ => *(row as *const u16).offset(x as isize) as u32 }
    }

    /// Füllt einen Bereich mit einem Wert.
    unsafe fn fill(&self, a: Rect, c: u32) {
        let (l, r, t, b) = (a.l.max(0), a.r.min(self.w), a.t.max(0), a.b.min(self.h));
        if l >= r || t >= b { return; }
        for x in l..r { self.set(x, t, c); }
        let (from, n) = ((l * self.format.bpp / 8) as usize, ((r - l) * self.format.bpp / 8) as usize);
        for y in t + 1..b { std::ptr::copy_nonoverlapping(self.row(t).add(from), self.row(y).add(from), n); }
    }

    /// Die Farbe des ersten Punkts, wie in `colors`.
    unsafe fn first(&self) -> u32 {
        let line = Surface { w: 1, h: 1, pixels: self.pixels[..4].to_vec(), before: vec![], ..*self };
        line.colors()[0]
    }

    /// Alle Farben als R, G, B, A in einer Zahl.
    pub unsafe fn colors(&self) -> Vec<u32> {
        let pal = if self.format.bpp == 8 { PALETTES.get(&self.palette).copied() } else { None };
        let table: Vec<u32> = if self.format.bpp == 8 { (0..256).map(|i| pal.map_or(0, |p| p[i]) | 0xff000000).collect() } else { vec![] };
        if self.format == X888 {
            return (0..self.w * self.h).map(|i| { let v = self.read(i % self.w, i / self.w); 0xff000000 | (v & 0xff) << 16 | v & 0xff00 | v >> 16 & 0xff }).collect();
        }
        let m = self.format.mask;
        let part = |v: u32, m: u32| if m == 0 { 255 } else { (v & m) * 255 / m };
        // die Masken sind für ein Bild immer gleich: Multiplikation passt, weil 16 Bit * 255 in 32 passen
        let mut o = Vec::with_capacity((self.w * self.h) as usize);
        for y in 0..self.h {
            for x in 0..self.w {
                let v = self.read(x, y);
                let mut c = if self.format.bpp == 8 { table[v as usize] } else { part(v, m[0]) | part(v, m[1]) << 8 | part(v, m[2]) << 16 | part(v, m[3]) << 24 };
                if self.key.is_some_and(|(lo, hi)| v >= lo && v <= hi) { c &= 0xffffff; }
                o.push(c);
            }
        }
        o
    }

    /// Vor einem Zugriff des Spiels: sein Bild auf den neuesten Stand bringen.
    unsafe fn open(&mut self) {
        let Some(i) = self.screen else { return };
        if front::on() { return; }
        if self.ahead {
            self.ahead = false;
            if self.format.bpp != 8 {
                let px = render::read(i, self.w, self.h);
                let wide = |v: u32| (v >> 11) * 255 / 31 << 16 | (v >> 5 & 63) * 255 / 63 << 8 | (v & 31) * 255 / 31;
                for y in 0..self.h { for x in 0..self.w {
                    let v = px[(y * self.w + x) as usize] as u32;
                    self.set(x, y, if self.format == X888 { wide(v) } else { v });
                } }
            }
        }
        if self.before.is_empty() { self.before = self.pixels.clone(); }
    }

    /// Danach: was sich geändert hat, kommt über das Bild auf der Grafikkarte.
    unsafe fn close(&mut self) {
        self.version += 1;
        let Some(i) = self.screen else { return };
        if front::on() {
            // das Hintergrundbild einer Menüseite: unser Bild beginnt damit
            self.before.clear();
            render::begin(i, front::width(), 480);
            front::backdrop(&self.colors(), self.w, self.h);
            render::begun();
            return;
        }
        let before = std::mem::take(&mut self.before);
        if before.is_empty() { return; }
        let mut now = self.colors();
        let (a, bytes) = (before.as_ptr() as *const u8, (self.format.bpp / 8) as usize);
        let (w, h) = (self.w as usize, self.h as usize);
        let mut touched = vec![false; w * h];
        for y in 0..h {
            let (old, new) = (a.add(y * self.pitch as usize), self.row(y as i32) as *const u8);
            let n = w;
            if std::slice::from_raw_parts(old, n * bytes) == std::slice::from_raw_parts(new, n * bytes) { continue; }
            for x in 0..n {
                let same = match bytes { 1 => *old.add(x) == *new.add(x), 4 => *(old as *const u32).add(x) == *(new as *const u32).add(x), _ => *(old as *const u16).add(x) == *(new as *const u16).add(x) };
                if same { continue; }
                // einen Punkt Rand dazu: sonst bleibt beim Vergrößern die Kante des Vorigen halb stehen
                for v in y.saturating_sub(1)..(y + 2).min(h) { touched[v * n + x.saturating_sub(1)..v * n + (x + 2).min(n)].fill(true); }
            }
        }
        if touched.contains(&true) {
            for (c, t) in now.iter_mut().zip(&touched) { if !t { *c = 0; } }
            render::overlay(i, &now, self.w, self.h);
        }
    }
}

unsafe extern "system" fn blt(me: usize, dr: *const Rect, src: usize, sr: *const Rect, flags: u32, fx: *const u32) -> i32 {
    let _g = lock();
    let d = get(me);
    if d.is_null() { return INVALID; }
    let a = (*d).area(dr);
    if flags & 0x400 != 0 {
        let c = if fx.is_null() { 0 } else { *fx.add(20) };
        let whole = a.l <= 0 && a.t <= 0 && a.r >= (*d).w && a.b >= (*d).h;
        if !whole { (*d).open(); }
        (*d).fill(a, c);
        if let (true, Some(i)) = (whole, (*d).screen) {
            (*d).ahead = false;
            (*d).before.clear();
            render::clear(i, (*d).first(), None);
            return 0;
        }
    } else {
        let s = get(src);
        if s.is_null() { return INVALID; }
        (*s).open();
        (*s).before.clear();
        (*d).open();
        let key = if flags & 0x10000 != 0 && !fx.is_null() { Some((*fx.add(23), *fx.add(24))) } else if flags & 0x8000 != 0 { (*s).key } else { None };
        copy(d, a, s, (*s).area(sr), key);
    }
    (*d).close();
    changed(me);
    0
}

unsafe extern "system" fn blt_fast(me: usize, x: i32, y: i32, src: usize, sr: *const Rect, flags: u32) -> i32 {
    let _g = lock();
    let (d, s) = (get(me), get(src));
    if d.is_null() || s.is_null() { return INVALID; }
    let b = (*s).area(sr);
    (*s).open();
    (*s).before.clear();
    (*d).open();
    copy(d, Rect { l: x, t: y, r: x + b.w(), b: y + b.h() }, s, b, if flags & 1 != 0 { (*s).key } else { None });
    (*d).close();
    changed(me);
    0
}

/// Kopiert eine ganze Textur (IDirect3DTexture::Load).
pub unsafe fn load(to: usize, from: usize) -> i32 {
    let _g = lock();
    let (d, s) = (get(to), get(from));
    if d.is_null() || s.is_null() { return INVALID; }
    if (*d).format == (*s).format && (*d).pixels.len() == (*s).pixels.len() {
        (*d).pixels.copy_from_slice(&(*s).pixels);
    } else {
        copy(d, (*d).area(std::ptr::null()), s, (*s).area(std::ptr::null()), None);
    }
    (*d).palette = (*s).palette;
    (*d).key = (*s).key;
    (*d).version += 1;
    0
}

unsafe fn copy(d: *const Surface, a: Rect, s: *const Surface, b: Rect, key: Option<(u32, u32)>) {
    let up = d == s && a.t > b.t; // überlappend: von unten nach oben
    let (d, s) = (&*d, &*s);
    let (dw, dh, sw, sh) = (a.w(), a.h(), b.w(), b.h());
    if dw <= 0 || dh <= 0 || sw <= 0 || sh <= 0 { return; }
    let plain = dw == sw && dh == sh && key.is_none() && d.format.bpp == s.format.bpp;
    for i in 0..dh {
        let y = if up { dh - 1 - i } else { i };
        let (dy, sy) = (a.t + y, b.t + (y as i64 * sh as i64 / dh as i64) as i32);
        if dy < 0 || dy >= d.h || sy < 0 || sy >= s.h { continue; }
        if plain {
            let skip = 0.max(-a.l).max(-b.l);
            let n = dw.min(d.w - a.l).min(s.w - b.l) - skip;
            let px = d.format.bpp / 8;
            if n > 0 { std::ptr::copy(s.row(sy).offset(((b.l + skip) * px) as isize), d.row(dy).offset(((a.l + skip) * px) as isize), (n * px) as usize); }
            continue;
        }
        for x in 0..dw {
            let (dx, sx) = (a.l + x, b.l + (x as i64 * sw as i64 / dw as i64) as i32);
            if dx < 0 || dx >= d.w || sx < 0 || sx >= s.w { continue; }
            let v = s.read(sx, sy);
            if key.is_some_and(|(lo, hi)| v >= lo && v <= hi) { continue; }
            d.set(dx, dy, v);
        }
    }
}

unsafe extern "system" fn flip(me: usize, _target: usize, _flags: usize) -> i32 {
    let _g = lock();
    let a = get(me);
    let b = if a.is_null() { a } else { get((*a).back) };
    if b.is_null() { return INVALID; }
    std::ptr::swap(&raw mut (*a).pixels, &raw mut (*b).pixels);
    std::ptr::swap(&raw mut (*a).screen, &raw mut (*b).screen);
    std::ptr::swap(&raw mut (*a).ahead, &raw mut (*b).ahead);
    drop(_g);
    render::finish((*a).screen.unwrap_or(0));
    0
}

unsafe extern "system" fn get_attached(me: usize, _caps: usize, result: *mut usize) -> i32 {
    let _g = lock();
    let s = get(me);
    let b = if s.is_null() { s } else { get((*s).back) };
    if b.is_null() { return 0x887600ffu32 as i32; }
    (*b).refs += 1;
    *result = (*s).back;
    0
}

unsafe extern "system" fn get_surface_caps(me: usize, r: *mut u32) -> i32 {
    let _g = lock();
    *r = SURFACES.get(&me).map_or(0, |s| s.caps);
    0
}

unsafe fn describe(s: &Surface, p: *mut u32, pixels: *mut u8) {
    let d = &mut *(p as *mut [u32; 27]);
    *d = [0; 27];
    (d[0], d[1], d[2], d[3], d[4]) = (108, 0x180f, s.h as u32, s.w as u32, s.pitch as u32);
    if s.back != 0 && s.caps & PRIMARY != 0 { d[1] |= 0x20; d[5] = 1; }
    if let Some((lo, hi)) = s.key { d[1] |= 0x10000; (d[16], d[17]) = (lo, hi); }
    d[9] = pixels as u32;
    d[26] = s.caps;
    describe_format(p.add(18), s.format);
}

unsafe extern "system" fn get_desc(me: usize, desc: *mut u32) -> i32 {
    let _g = lock();
    let s = get(me);
    if s.is_null() { return INVALID; }
    describe(&*s, desc, std::ptr::null_mut());
    0
}

unsafe extern "system" fn get_format(me: usize, p: *mut u32) -> i32 {
    let _g = lock();
    describe_format(p, SURFACES.get(&me).map_or(F565, |s| s.format));
    0
}

unsafe extern "system" fn lock_surface(me: usize, r: *const Rect, desc: *mut u32, _flags: usize, _event: usize) -> i32 {
    let _g = lock();
    let s = get(me);
    if s.is_null() { return INVALID; }
    (*s).open();
    let a = (*s).area(r);
    describe(&*s, desc, (*s).row(a.t).offset((a.l * (*s).format.bpp / 8) as isize));
    0
}

unsafe extern "system" fn unlock(me: usize, _p: usize) -> i32 {
    let _g = lock();
    let s = get(me);
    if s.is_null() { return INVALID; }
    (*s).close();
    changed(me);
    0
}

/// Schreibt das Spiel direkt auf die gezeigte Fläche, sieht man es sofort.
unsafe fn changed(surface: usize) {
    if surface != SCREEN || SCREEN == 0 { return; }
    render::finish((*get(SCREEN)).screen.unwrap_or(0));
}

unsafe extern "system" fn set_key(me: usize, flags: u32, key: *const (u32, u32)) -> i32 {
    let _g = lock();
    if flags & 8 != 0 {
        if let Some(s) = SURFACES.get_mut(&me) {
            s.key = if key.is_null() { None } else { Some(*key) };
            s.version += 1;
        }
    }
    0
}

unsafe extern "system" fn get_key(me: usize, _flags: u32, key: *mut u32) -> i32 {
    let _g = lock();
    let Some((lo, hi)) = SURFACES.get(&me).and_then(|s| s.key) else { return 0x88760186u32 as i32 };
    (*key, *key.add(1)) = (lo, hi);
    0
}

unsafe extern "system" fn set_palette(me: usize, p: usize) -> i32 {
    let _g = lock();
    if let Some(s) = SURFACES.get_mut(&me) { s.palette = p; s.version += 1; }
    0
}
unsafe extern "system" fn get_palette(me: usize, r: *mut usize) -> i32 {
    let _g = lock();
    *r = SURFACES.get(&me).map_or(0, |s| s.palette);
    if *r == 0 { 0x88760203u32 as i32 } else { 0 }
}
unsafe extern "system" fn set_clipper(me: usize, p: usize) -> i32 {
    let _g = lock();
    if let Some(s) = SURFACES.get_mut(&me) { s.clipper = p; }
    0
}
unsafe extern "system" fn get_clipper(me: usize, r: *mut usize) -> i32 {
    let _g = lock();
    *r = SURFACES.get(&me).map_or(0, |s| s.clipper);
    0
}
unsafe extern "system" fn get_interface(_me: usize, r: *mut usize) -> i32 { *r = object(tables().draw1); 0 }

// ---- Palette und Clipper -----------------------------------------------------------------------

unsafe extern "system" fn palette_caps(_me: usize, r: *mut u32) -> i32 { *r = 0x44; 0 }

unsafe extern "system" fn get_entries(me: usize, _flags: usize, first: usize, n: usize, p: *mut u32) -> i32 {
    let _g = lock();
    let Some(pal) = PALETTES.get(&me) else { return INVALID };
    for (i, c) in pal.iter().skip(first).take(n).enumerate() { *p.add(i) = *c; }
    0
}

unsafe extern "system" fn set_entries(me: usize, _flags: usize, first: usize, n: usize, p: *const u32) -> i32 {
    let _g = lock();
    let Some(pal) = PALETTES.get_mut(&me) else { return INVALID };
    for (i, c) in pal.iter_mut().skip(first).take(n).enumerate() { *c = *p.add(i) & 0xffffff; }
    for s in SURFACES.values_mut().filter(|s| s.palette == me) { s.version += 1; }
    0
}

unsafe extern "system" fn clipper_window(_me: usize, r: *mut usize) -> i32 { *r = game::WINDOW; 0 }
unsafe extern "system" fn list_changed(_me: usize, r: *mut i32) -> i32 { *r = 0; 0 }

/// Die Fläche, die gerade gezeigt wird, als Nummer ihres Bildes auf der Grafikkarte.
pub unsafe fn shown() -> Option<usize> {
    let _g = lock();
    SURFACES.get(&SCREEN)?.screen
}

/// Auf der Fläche wurde auf der Grafikkarte gezeichnet.
pub unsafe fn drawn(o: usize) {
    if let Some(s) = SURFACES.get_mut(&o) { s.ahead = true; }
}

/// Speichert eine Textur als Bild, durchsichtige Punkte in Cyan.
pub unsafe fn dump(o: usize) {
    let s = get(o);
    if s.is_null() { return; }
    let px: Vec<u32> = (*s).colors().iter().map(|c| if c >> 24 == 0 { 0x00ffff } else { (c & 255) << 16 | c & 0xff00 | c >> 16 & 255 }).collect();
    log!("Textur {:?} Schlüssel {:x?} Bits {:x?}", ((*s).w, (*s).h), (*s).key, ((*s).format.bpp, (*s).format.mask));
    testing::save("textur", &px, (*s).w, (*s).h, false);
}

/// Eine Fläche in Worten, zum Prüfen.
pub unsafe fn about(o: usize) -> String {
    let s = get(o);
    if s.is_null() { return "keine Textur".into(); }
    let s = &*s;
    let c = s.colors();
    format!("{}x{} Fassung {} Farben {:x?}", s.w, s.h, s.version, c.iter().step_by((c.len() / 6).max(1)).collect::<Vec<_>>())
}
