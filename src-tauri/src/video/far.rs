//! Größere Sichtweite. Das Spiel blendet alles nach höchstens 390 m aus und zeichnet nur die sechs oder
//! neun Kacheln (je 262 m) vor der Kamera. Wir verschieben die Grenze und den Nebel, geben ihm eine
//! längere Liste von Kacheln und rechnen deren Ecken selbst, weil sein Feld dafür nur 6x6 Punkte fasst.

use crate::{mem::*, *};

/// Vielfaches der Sichtweite des Spiels in Prozent, je Stufe der Einstellung.
const STEPS: [i32; 4] = [100, 150, 200, 265];
/// Darüber laufen die Rechnungen des Spiels mit 32 Bit über.
const LIMIT: i32 = 0x7ff00;
const TILE: i32 = 0x20000;
/// Speicher für die Zeichnungen eines Bildes; im Original 512 KB aus dem knappen Vorrat des Spiels.
const ROOM: usize = 4 << 20;
static mut MEMORY: usize = 0;
static mut PLACED: bool = false;

type Tiles = Vec<[i32; 2]>;
static mut GROUND: Tiles = vec![];
static mut WALLS: Tiles = vec![];
/// Was das Spiel selbst eingestellt hat: Beginn des Nebels und Ende der Sicht.
static mut BASE: [i32; 2] = [0; 2];
/// Was wir zuletzt eingetragen haben.
static mut SET: [i32; 2] = [0; 2];
static mut ON: bool = false;
static mut READY: bool = false;
/// Ersetzt im Code des Spiels die Nummer der Kachel: wir legen die Ecken immer an dieselbe Stelle.
static mut ZERO: i32 = 0;

/// Eine Änderung am Code des Spiels: Ort, Original, Ersatz.
struct Patch { at: usize, old: Vec<u8>, new: Vec<u8> }
static mut PATCHES: Vec<Patch> = vec![];

/// Alle Kacheln bis zu dieser Entfernung, die fernsten zuerst.
fn tiles(across: i32, up: i32) -> Tiles {
    let mut all: Tiles = (-across..=across).flat_map(|x| (-up..=up).map(move |z| [x, z])).filter(|t| t[0] * t[0] + t[1] * t[1] <= across * across + 1).collect();
    all.sort_by_key(|t| -(t[0] * t[0] + t[1] * t[1]));
    all
}

pub unsafe fn install() {
    if !image::known() { return; }
    (GROUND, WALLS) = (tiles(6, 6), tiles(6, 2));
    let walls = at::DOME_WALLS();
    let zero = &raw const ZERO as usize as u32;
    // Ort, erwarteter Befehl davor, alter und neuer Wert
    let mut plan: Vec<(usize, &[u8], u32, u32)> = vec![
        (at::CORNERS() + 0x16, &[0x8b, 0x15], at::TILE_Z() as u32, zero),
        (at::CORNERS() + 0x1c, &[0x8b, 0x35], at::TILE_X() as u32, zero),
        (walls, &[0xbe], 0x40000, (LIMIT + LIMIT / 2) as u32),
    ];
    // zuerst kommt die Decke der Kuppel, sie liegt wie der Boden
    let list = |o: usize| if o < 0x300 { &*&raw const GROUND } else { &*&raw const WALLS };
    let (around, ahead) = (at::TILES_AROUND() as u32, at::TILES_AHEAD() as u32);
    for (o, head) in [(0x179, &[0xbbu8][..]), (0x194, &[0xc7, 0x45, 0x5a]), (0x42a, &[0xc7, 0x45, 0x5e]), (0x44d, &[0xbb]), (0x46f, &[0xb9]), (0x95c, &[0xc7, 0x45, 0x46]), (0x984, &[0xb9]), (0x9a6, &[0xb9])] {
        plan.push((walls + o, head, 9, list(o).len() as u32));
    }
    for o in [0x17e, 0x452, 0x474, 0x989, 0x9ab] { plan.push((walls + o, &[0xbf], around, list(o).as_ptr() as u32)); }
    for o in [0x209, 0x500, 0xa20] { plan.push((walls + o, &[0xbf], ahead, list(o).as_ptr() as u32)); }
    for (at, head, old, new) in plan {
        if slice::<u8>(at, head.len()) != head || rd::<u32>(at + head.len()) != old { log!("Sichtweite: {at:x} nicht erkannt"); return; }
        PATCHES.push(Patch { at: at + head.len(), old: old.to_le_bytes().into(), new: new.to_le_bytes().into() });
    }
    // add edi, …: wählt sonst die Liste für die Blickrichtung
    for (o, code) in [(0x222, [0x01u8, 0xc7]), (0x519, [0x01, 0xcf]), (0xa39, [0x01, 0xcf])] {
        if rd::<[u8; 2]>(walls + o) != code { log!("Sichtweite: {:x} nicht erkannt", walls + o); return; }
        PATCHES.push(Patch { at: walls + o, old: code.into(), new: vec![0x90, 0x90] });
    }
    if !replace_call(at::TILES_CALL(), at::TILES_PICK(), pick) { log!("Sichtweite: Kacheln nicht erkannt"); return; }
    MEMORY = code(ROOM);
    before(at::CORNERS(), 6, corners);
    before(at::LOOK(), 5, look);
    READY = true;
}

/// Beginn des Nebels und Ende der Sicht für eine Stufe.
fn reach(base: [i32; 2], step: usize) -> [i32; 2] {
    let end = (base[1] as i64 * STEPS[step.min(STEPS.len() - 1)] as i64 / 100).min(LIMIT.max(base[1]) as i64) as i32;
    if end <= base[1] { return base; }
    // weiter weg beginnt der Dunst früher, sonst stünde dort eine Wand
    [end - (end - base[1]) / 3 - (base[1] - base[0]), end]
}

/// Vor jedem Bild, bevor das Spiel seine Kamera ausrichtet.
unsafe extern "C" fn look(_: usize, _: usize, _: usize, _: usize) -> usize {
    let memory = rd::<usize>(at::DRAWINGS());
    if MEMORY != 0 && memory != 0 && memory != MEMORY {
        wr(at::DRAWINGS(), MEMORY);
        wr(at::DRAWINGS_END(), MEMORY + ROOM);
        PLACED = true;
    }
    // Beim Schließen mitten in der Mission gibt das Spiel alles frei und will danach noch ein Bild zeichnen.
    if memory == 0 && PLACED && !hud::MENUS { log!("Speicher schon frei: das Spiel endet"); game::exit(0); }
    let now = [rd::<i32>(at::HAZE_FROM()), rd::<i32>(at::SIGHT())];
    if now != SET || BASE[1] == 0 { BASE = now; }
    let want = if hud::MENUS { BASE } else { reach(BASE, settings::sight()) };
    if want != now {
        wr(at::HAZE_FROM(), want[0]);
        wr(at::SIGHT(), want[1]);
        wr(at::HAZE_FROM_NOW(), want[0]);
        wr(at::SIGHT_NOW(), want[1]);
        wr(at::SIGHT_END(), want[1]);
        wr(at::SIGHT_WIDE(), (want[1] > TILE) as i32);
    }
    SET = want;
    let on = want != BASE;
    if on != ON {
        ON = on;
        for p in (*&raw const PATCHES).iter() { slice::<u8>(p.at, p.old.len()).copy_from_slice(if on { &p.new } else { &p.old }); }
    }
    0
}

/// Wählt das Spiel seine Kacheln, bekommt es dafür unsere Liste.
unsafe extern "C" fn pick(a: usize, d: usize, b: usize, c: usize) -> usize {
    let r = gp_call(at::TILES_PICK(), a, d, b, c);
    if ON {
        wr(at::TILES(), GROUND.as_ptr() as usize);
        wr(at::TILES_COUNT(), GROUND.len() as i32);
    }
    r
}

/// Die vier Ecken der Kachel, die das Spiel gleich zeichnet, in der Sicht der Kamera.
unsafe extern "C" fn corners(_: usize, _: usize, _: usize, _: usize) -> usize {
    if !ON { return 0; }
    let camera = rd::<usize>(at::CAMERA_AT()) + 0x16;
    let m: [i16; 9] = rd(at::VIEW_MATRIX());
    let scale: [i16; 2] = rd(at::VIEW_SCALE());
    let here: [i32; 3] = rd(camera);
    let start = |i: usize, tile: usize| (here[i] & !(TILE - 1)) + rd::<i32>(tile) * TILE - here[i];
    let (x, z) = (start(0, at::TILE_X()), start(2, at::TILE_Z()));
    for row in 0..2i32 {
        for column in 0..2i32 {
            let p = [x + column * TILE, -here[1], z + (1 - row) * TILE];
            let v: [i32; 3] = std::array::from_fn(|i| (0..3).map(|k| (p[k] as i64 * m[k * 3 + i] as i64 >> 14) as i32).sum());
            // auf dem Bildschirm; 0x7fff: hinter der Kamera
            let flat = |i: usize| if v[2] <= 0 { 0x7fff } else { (v[i] as i64 * scale[i] as i64 / v[2] as i64 / 2).clamp(-0x7ffe, 0x7ffe) as i16 };
            let to = at::CORNER_FIELD() + ((row + 2) * 96 + (column + 2) * 16) as usize;
            wr(to, v);
            wr(to + 12, [flat(0), flat(1)]);
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sight() {
        let base = [175000, 195000];
        assert_eq!(reach(base, 0), base);
        for step in 1..STEPS.len() {
            let [from, end] = reach(base, step);
            assert!(end > reach(base, step - 1)[1] && end <= LIMIT && from > base[0] - 1 && from < end);
        }
        let all = tiles(6, 6);
        assert_eq!(all.last(), Some(&[0, 0]));
        assert!(all.contains(&[4, 4]) && all.len() < 160);
    }
}
