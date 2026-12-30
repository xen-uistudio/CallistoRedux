//! Direct3D in der Fassung von 1996: das Spiel schreibt Befehle und fertig projizierte Eckpunkte in
//! Puffer (Execute Buffers), wir lesen sie aus und geben sie an den Zeichner.

use crate::{ddraw::{self, add_ref, keep, lock, object, release, F1555, F4444, F565}, mem::*, native::*, render::{self, State, Vertex}};
use std::{collections::BTreeMap, sync::OnceLock};

const INVALID: i32 = 0x80070057u32 as i32;
/// 84E63DE0-46AA-11CF-816F-0000C020156E
const HAL: [u32; 4] = [0x84e63de0, 0x11cf46aa, 0x00006f81, 0x6e1520c0];

macro_rules! always {
    ($($name:ident($($a:ident),*) $v:expr;)*) => { $(unsafe extern "system" fn $name($($a: usize),*) -> i32 { $(let _ = $a;)* $v })* };
}
always! {
    ok1(a) 0; ok2(a, b) 0; ok3(a, b, c) 0; ok4(a, b, c, d) 0; ok5(a, b, c, d, e) 0; ok6(a, b, c, d, e, f) 0; one1(a) 1;
    no3(a, b, c) ddraw::NO_INTERFACE;
}

struct Buffer { data: Vec<u64>, desc: [u32; 12] }

static mut BUFFERS: BTreeMap<usize, Buffer> = BTreeMap::new();
/// Farbe je Material; die Nummer des Materials ist seine Adresse.
static mut MATERIALS: BTreeMap<usize, u32> = BTreeMap::new();
static mut BACKGROUND: u32 = 0xff000000;
static mut VIEWPORT: [u32; 11] = [0; 11];
/// Die Fläche, auf die das Gerät zeichnet.
static mut TARGET: usize = 0;
static mut STATE: State = State::NEW;
/// Dreiecke im laufenden Bild, für das Log.
pub static mut TRIANGLES: usize = 0;

struct Tables { d3d: usize, device: usize, buffer: usize, viewport: usize, material: usize, texture: usize, light: usize }

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables {
        d3d: keep(&[no3 as usize, one1 as usize, ok1 as usize, ok2 as usize, enum_devices as usize, create_light as usize, create_material as usize, create_viewport as usize, ok3 as usize]),
        device: keep(&[
            no3 as usize, one1 as usize, ok1 as usize, ok4 as usize, get_caps as usize, ok3 as usize, create_buffer as usize, ok2 as usize, execute as usize, ok2 as usize, ok2 as usize,
            ok4 as usize, ok5 as usize, ok3 as usize, enum_formats as usize, ok2 as usize, ok3 as usize, ok3 as usize, ok2 as usize, ok1 as usize, ok1 as usize, ok2 as usize,
        ]),
        buffer: keep(&[no3 as usize, one1 as usize, release_buffer as usize, ok3 as usize, lock_buffer as usize, ok1 as usize, set_data as usize, get_data as usize, ok5 as usize, ok2 as usize]),
        viewport: keep(&[
            no3 as usize, one1 as usize, ok1 as usize, ok2 as usize, get_viewport as usize, set_viewport as usize, ok6 as usize, ok3 as usize, set_background as usize, ok3 as usize, ok2 as usize,
            ok3 as usize, clear as usize, ok2 as usize, ok2 as usize, ok4 as usize,
        ]),
        material: keep(&[no3 as usize, one1 as usize, ok1 as usize, ok3 as usize, set_material as usize, ok2 as usize, material_handle as usize, ok1 as usize, ok1 as usize]),
        texture: keep(&[query_texture as usize, texture_add as usize, texture_release as usize, ok3 as usize, texture_handle as usize, ok3 as usize, texture_load as usize, ok1 as usize]),
        light: keep(&[no3 as usize, one1 as usize, ok1 as usize, ok2 as usize, ok2 as usize, ok2 as usize]),
    })
}

pub fn table() -> usize {
    tables().d3d
}

/// Das Gerät zu einer Fläche des Bildschirms.
pub unsafe fn device(surface: usize) -> usize {
    TARGET = surface;
    STATE = State::NEW;
    log!("Direct3D: Gerät geöffnet");
    object(tables().device)
}

// ---- IDirect3D ---------------------------------------------------------------------------------

/// D3DDEVICEDESC: alles, was eine gute Karte von 1998 konnte.
fn describe() -> [u32; 51] {
    let mut d = [0u32; 51];
    // Kennzeichen, Farbmodell RGB, Eckpunkte und Texturen im Grafikspeicher
    (d[0], d[1], d[2], d[3]) = (0xcc, 0x7ff, 2, 0x10 | 0x40 | 0x80 | 0x100 | 0x200 | 0x400);
    (d[4], d[5], d[6]) = (8, 1, 1);
    for (i, v) in [16, 7, 1, 8].into_iter().enumerate() { d[7 + i] = v; }
    // D3DPRIMCAPS für Linien und Dreiecke
    for at in [11, 25] {
        let shade = 0x2 | 0x8 | 0x80 | 0x200 | 0x1000 | 0x4000 | 0x40000 | 0x80000;
        for (i, v) in [56, 0x72, 0x1 | 0x10 | 0x20 | 0x80, 0xff, 0x1fff, 0x1fff, 0xff, shade, 1 | 2 | 4 | 8, 0x3f, 0xff, 0x1f, 0, 0].into_iter().enumerate() { d[at + i] = v; }
    }
    (d[39], d[40], d[41], d[42]) = (0x400 | 0x800, 0x400, 0, 0);
    (d[43], d[44], d[45], d[46]) = (8, 8, 1024, 1024);
    d
}

unsafe extern "system" fn enum_devices(_me: usize, f: unsafe extern "system" fn(*const u32, *const u8, *const u8, *const u32, *const u32, usize) -> i32, ctx: usize) -> i32 {
    let hw = describe();
    let mut hel = [0u32; 51];
    hel[0] = 0xcc;
    f(HAL.as_ptr(), c"OpenGL".as_ptr().cast(), c"Direct3D HAL".as_ptr().cast(), hw.as_ptr(), hel.as_ptr(), ctx);
    0
}

unsafe extern "system" fn create_light(_me: usize, r: *mut usize, _outer: usize) -> i32 { *r = object(tables().light); 0 }
unsafe extern "system" fn create_material(_me: usize, r: *mut usize, _outer: usize) -> i32 { *r = object(tables().material); 0 }
unsafe extern "system" fn create_viewport(_me: usize, r: *mut usize, _outer: usize) -> i32 { *r = object(tables().viewport); 0 }

// ---- Material und Ausschnitt -------------------------------------------------------------------

unsafe extern "system" fn set_material(me: usize, m: *const f32) -> i32 {
    let c = |i: usize| ((*m.add(1 + i)).clamp(0.0, 1.0) * 255.0) as u32;
    MATERIALS.insert(me, c(0) | c(1) << 8 | c(2) << 16 | 0xff000000);
    0
}
unsafe extern "system" fn material_handle(me: usize, _device: usize, h: *mut usize) -> i32 { *h = me; 0 }

unsafe extern "system" fn set_background(_me: usize, material: usize) -> i32 {
    BACKGROUND = MATERIALS.get(&material).copied().unwrap_or(0xff000000);
    0
}
unsafe extern "system" fn set_viewport(_me: usize, v: *const [u32; 11]) -> i32 { VIEWPORT = *v; 0 }
unsafe extern "system" fn get_viewport(_me: usize, v: *mut [u32; 11]) -> i32 { *v = VIEWPORT; 0 }

unsafe extern "system" fn clear(_me: usize, n: u32, r: *const Rect, flags: u32) -> i32 {
    if flags & 1 == 0 { return 0; }
    let _g = lock();
    let s = ddraw::get(TARGET);
    if s.is_null() { return INVALID; }
    let Some(i) = (*s).screen else { return INVALID };
    for k in 0..n as usize {
        let a = *r.add(k);
        let whole = a.l <= 0 && a.t <= 0 && a.r >= (*s).w && a.b >= (*s).h;
        render::clear(i, BACKGROUND, if whole { None } else { Some((a, (*s).w, (*s).h)) });
    }
    ddraw::drawn(TARGET);
    0
}

// ---- Texturen ----------------------------------------------------------------------------------

static mut OWNER: BTreeMap<usize, usize> = BTreeMap::new();

/// Die Textur zu einer Fläche; ihre Nummer im Befehlspuffer ist die Adresse der Fläche.
pub unsafe fn texture(surface: usize) -> usize {
    let t = object(tables().texture);
    add_ref(surface);
    OWNER.insert(t, surface);
    t
}

unsafe fn owner(t: usize) -> usize {
    OWNER.get(&t).copied().unwrap_or(0)
}
unsafe extern "system" fn query_texture(me: usize, iid: *const u32, r: *mut usize) -> i32 {
    *r = if *iid == 0x6c14db81 { owner(me) } else { 0 };
    if *r == 0 { return ddraw::NO_INTERFACE; }
    add_ref(*r);
    0
}
unsafe extern "system" fn texture_add(_me: usize) -> i32 { 1 }
unsafe extern "system" fn texture_release(me: usize) -> i32 {
    if let Some(s) = OWNER.remove(&me) { release(s); }
    0
}
unsafe extern "system" fn texture_handle(me: usize, _device: usize, h: *mut usize) -> i32 { *h = owner(me); 0 }
unsafe extern "system" fn texture_load(me: usize, from: usize) -> i32 { ddraw::load(owner(me), owner(from)) }

// ---- IDirect3DDevice ---------------------------------------------------------------------------

unsafe extern "system" fn get_caps(_me: usize, hw: *mut u32, hel: *mut u32) -> i32 {
    for p in [hw, hel] {
        if p.is_null() { continue; }
        let n = (*p as usize / 4).min(51);
        std::ptr::copy_nonoverlapping(describe()[1..].as_ptr(), p.add(1), n.saturating_sub(1));
    }
    0
}

unsafe extern "system" fn enum_formats(_me: usize, f: unsafe extern "system" fn(*const u32, usize) -> i32, ctx: usize) -> i32 {
    for format in [F565, F1555, F4444] {
        let mut d = [0u32; 27];
        (d[0], d[1], d[26]) = (108, 0x1001, 0x1000);
        ddraw::describe_format(d.as_mut_ptr().add(18), format);
        if f(d.as_ptr(), ctx) == 0 { break; }
    }
    0
}

unsafe extern "system" fn create_buffer(_me: usize, desc: *const u32, r: *mut usize, _outer: usize) -> i32 {
    let size = (*desc.add(3) as usize).clamp(0x1000, 1 << 24);
    let o = object(tables().buffer);
    BUFFERS.insert(o, Buffer { data: vec![0; size / 8 + 8], desc: [0; 12] });
    *r = o;
    0
}
unsafe extern "system" fn release_buffer(me: usize) -> i32 { BUFFERS.remove(&me); 0 }
unsafe extern "system" fn lock_buffer(me: usize, desc: *mut u32) -> i32 {
    let Some(b) = BUFFERS.get(&me) else { return INVALID };
    for (i, v) in [0x14, 7, 0, b.data.len() as u32 * 8, b.data.as_ptr() as u32].into_iter().enumerate() { *desc.add(i) = v; }
    0
}
unsafe extern "system" fn set_data(me: usize, d: *const [u32; 12]) -> i32 {
    if let Some(b) = BUFFERS.get_mut(&me) { b.desc = *d; }
    0
}
unsafe extern "system" fn get_data(me: usize, d: *mut [u32; 12]) -> i32 {
    if let Some(b) = BUFFERS.get(&me) { *d = b.desc; }
    0
}

unsafe extern "system" fn execute(_me: usize, buffer: usize, _viewport: usize, _flags: usize) -> i32 {
    let Some(b) = BUFFERS.get(&buffer) else { return INVALID };
    let _g = lock();
    let s = ddraw::get(TARGET);
    if s.is_null() { return INVALID; }
    let Some(screen) = (*s).screen else { return INVALID };
    let base = b.data.as_ptr() as usize;
    let end = base + b.data.len() * 8;
    let vertices = (base + b.desc[1] as usize) as *const Vertex;
    let count = (b.desc[2] as usize).min((end - vertices as usize) / size_of::<Vertex>());
    let mut at = base + b.desc[3] as usize;
    let mut out: Vec<Vertex> = Vec::with_capacity(count * 2);
    render::begin(screen, (*s).w, (*s).h);
    while at + 4 <= end {
        let (op, size, n) = (rd::<u8>(at), rd::<u8>(at + 1) as usize, rd::<u16>(at + 2) as usize);
        at += 4;
        if at + size * n > end { break; }
        match op {
            3 => for k in 0..n { // Dreiecke
                let [a, b, c] = rd::<[u16; 3]>(at + k * size).map(usize::from);
                if a < count && b < count && c < count {
                    // flache Schattierung nimmt die Farbe des ersten Punkts, hier des letzten (OpenGL)
                    out.extend([b, c, a].map(|i| *vertices.add(i)));
                    TRIANGLES += 1;
                }
            },
            2 => for k in 0..n { // Linien
                let [a, b] = rd::<[u16; 2]>(at + k * size).map(usize::from);
                if a < count && b < count { render::line(&mut out, *vertices.add(a), *vertices.add(b)); }
            },
            1 => for k in 0..n { // Punkte: Anzahl, erster
                let [m, first] = rd::<[u16; 2]>(at + k * size).map(usize::from);
                for i in first..(first + m).min(count) { let v = *vertices.add(i); render::line(&mut out, v, v); }
            },
            8 => for k in 0..n {
                let [what, value] = rd::<[u32; 2]>(at + k * size);
                let mut next = STATE;
                next.set(what, value);
                if next != STATE {
                    render::draw(&STATE, &out);
                    out.clear();
                    STATE = next;
                }
            },
            11 => break,
            _ => {}
        }
        at += size * n;
    }
    render::draw(&STATE, &out);
    ddraw::drawn(TARGET);
    0
}
