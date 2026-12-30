//! Breitbild. Missionen laufen in einer Auflösung mit 480 Zeilen und der Breite des Bildformats, die
//! Menüs weiter in 640x480. Das Spiel leitet seine Brennweite von der Breite ab und schnitte oben und
//! unten ab; bei uns kommt links und rechts etwas dazu.

use crate::{mem::*, *};

/// Brennweite mal [0] geteilt durch [1].
static mut SCALE: [i32; 2] = [1, 1];

pub unsafe fn install() {
    if !image::known() { return; }
    if !replace_call(at::FRONT_CALL(), at::FRONT(), front) { log!("Menüs nicht erkannt"); }
    let camera_call = at::CAMERA_CALL();
    if rd::<u8>(camera_call) != 0xe8 || !replace_call(at::SET_MODE_CALL(), at::SET_MODE(), mission) {
        log!("Auflösungswechsel nicht erkannt: kein Breitbild");
        return;
    }
    // push eax; mov eax, edx; imul [SCALE]; idiv [SCALE + 4]; mov edx, eax; pop eax; jmp at::CAMERA()
    let (t, scale) = (code(32), &raw const SCALE as usize);
    slice::<u8>(t, 5).copy_from_slice(&[0x50, 0x89, 0xd0, 0xf7, 0x2d]);
    wr(t + 5, scale);
    slice::<u8>(t + 9, 2).copy_from_slice(&[0xf7, 0x3d]);
    wr(t + 11, scale + 4);
    slice::<u8>(t + 15, 3).copy_from_slice(&[0x89, 0xc2, 0x58]);
    jump(t + 18, at::CAMERA());
    wr(camera_call + 1, t.wrapping_sub(camera_call + 5) as i32);
}

/// Neuer Bildmodus, bevor das Spiel seine Kamera einrichtet.
pub unsafe fn mode(w: i32, h: i32) {
    SCALE = [h * 4, w.max(1) * 3];
}

/// Die Mission beginnt: jetzt gilt die Auflösung passend zum Bildformat.
unsafe extern "C" fn mission(_: usize, d: usize, b: usize, c: usize) -> usize {
    hud::MENUS = false;
    settings::apply_volume();
    let want = window::mission_mode();
    let modes = slice::<[i32; 2]>(at::MODES(), rd::<u32>(at::MODE_COUNT()).min(16) as usize);
    let i = modes.iter().position(|m| (m[0], m[1]) == want).unwrap_or(0);
    gp_call(at::SET_MODE(), i, d, b, c)
}

unsafe extern "C" fn front(a: usize, d: usize, b: usize, c: usize) -> usize {
    settings::apply_volume();
    // in den Menüs geänderte Bildformate gelten jetzt
    window::change_format(settings::shape(settings::original(), settings::value(settings::index(settings::FORMAT))));
    front::reset();
    hud::MENUS = true;
    let r = gp_call(at::FRONT(), a, d, b, c);
    hud::MENUS = false;
    front::reset();
    r
}
