//! Die Schrift des HUDs: alle nötigen Zeichen einmal mit GDI auf eine Textur gezeichnet.

use crate::{native::*, render};

const CHARS: &str = " !%()+,-./0123456789:<>?ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzÄÖÜäöüß∞›·'\"&;#*=[]_’–…°";
const SIDE: i32 = 1024;
const CELL: (i32, i32) = (80, 84);
const EM: i32 = 64;
const EDGE: i32 = 4;
/// Zellhöhe je Schriftgröße.
pub const HEIGHT: f32 = CELL.1 as f32 / EM as f32;

#[derive(Clone, Copy, Default)]
pub struct Glyph { pub u0: f32, pub v0: f32, pub u1: f32, pub v1: f32, pub w: f32, pub advance: f32 }

static mut GLYPHS: Vec<Glyph> = vec![];
static mut TEXTURE: u32 = 0;

#[link(name = "gdi32")]
extern "system" { fn GetTextExtentPoint32W(dc: H, s: *const u16, n: i32, size: *mut Point) -> i32; }

unsafe fn make() -> Vec<u32> {
    let mut page = vec![0xffffffu32; (SIDE * SIDE) as usize];
    let mut bits = std::ptr::null_mut();
    let dc = CreateCompatibleDC(0);
    let bmp = CreateDIBSection(dc, bitmap_info(SIDE, -SIDE).as_ptr(), 0, &mut bits, 0, 0);
    let font = CreateFontW(-EM, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4 /* geglättet */, 0, wide("Bahnschrift").as_ptr());
    let (old_bmp, old_font) = (SelectObject(dc, bmp), SelectObject(dc, font));
    SetBkMode(dc, 1);
    SetTextColor(dc, 0xffffff);
    let per_row = SIDE / CELL.0;
    for (i, c) in CHARS.chars().enumerate() {
        let (x, y) = (i as i32 % per_row * CELL.0, i as i32 / per_row * CELL.1);
        let t = wide(&c.to_string());
        let mut size = Point::default();
        GetTextExtentPoint32W(dc, t.as_ptr(), 1, &mut size);
        let mut r = Rect { l: x + EDGE, t: y, r: x + CELL.0, b: y + CELL.1 };
        DrawTextW(dc, t.as_ptr(), 1, &mut r, 0x24 | 0x800 | 0x100);
        let w = (size.x + 2 * EDGE).min(CELL.0);
        let s = SIDE as f32;
        GLYPHS.push(Glyph { u0: x as f32 / s, v0: y as f32 / s, u1: (x + w) as f32 / s, v1: (y + CELL.1) as f32 / s, w: w as f32 / EM as f32, advance: size.x as f32 * 1.03 / EM as f32 });
    }
    GdiFlush();
    if !bits.is_null() { for (i, p) in page.iter_mut().enumerate() { *p |= (*bits.add(i) >> 8 & 255) << 24; } }
    SelectObject(dc, old_font);
    SelectObject(dc, old_bmp);
    DeleteObject(font);
    DeleteObject(bmp);
    DeleteDC(dc);
    page
}

pub unsafe fn texture() -> u32 {
    if TEXTURE == 0 {
        glyph(' ');
        TEXTURE = render::page(&PAGE.take().unwrap_or_default(), SIDE);
    }
    TEXTURE
}
static mut PAGE: Option<Vec<u32>> = None;

pub fn glyph(c: char) -> Glyph {
    unsafe {
        if GLYPHS.is_empty() { PAGE = Some(make()); }
        GLYPHS[CHARS.chars().position(|g| g == c).unwrap_or(0)]
    }
}
/// Breite je Schriftgröße.
pub fn width(s: &str) -> f32 {
    s.chars().map(|c| glyph(c).advance).sum()
}
