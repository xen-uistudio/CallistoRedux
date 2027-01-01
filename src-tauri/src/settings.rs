//! Unsere eigenen Einstellungen, in registry.txt gespeichert.

use crate::{at, image, mem::*, registry, window};

/// Bildformat, Nummer in window::FORMATS; ohne Eintrag das des Bildschirms.
pub const FORMAT: &str = "PictureFormat";
/// Name in registry.txt und Vorgabe.
pub const ALL: [(&str, u32); 18] = [("Original", 0), ("Filtering", 1), ("Supersampling", 1), ("FrameRate", 0), ("Brightness", 100), ("MouseSpeed", 100),
    ("SmoothMotion", 1), ("ModernHud", 1), ("ModernMenu", 1), (FORMAT, 0),
    ("MouseFlight", 1), ("MouseInvert", 0), ("SfxVolume", 5), ("MusicVolume", 5), ("ViewDistance", 3), ("ModernCockpit", 1), ("SharpTextures", 1), ("Glow", 1)];

static mut NOW: [u32; ALL.len()] = [0; ALL.len()];

pub fn index(name: &str) -> usize {
    ALL.iter().position(|a| a.0 == name).unwrap()
}
/// Der gespeicherte Wert.
pub fn stored(i: usize) -> u32 {
    registry::number(ALL[i].0).unwrap_or_else(|| if ALL[i].0 == FORMAT { window::suits_screen() as u32 } else { ALL[i].1 })
}

/// Der geltende Wert im Spiel.
pub fn value(i: usize) -> u32 {
    unsafe { NOW[i] }
}
pub unsafe fn set(i: usize, v: u32) {
    NOW[i] = v;
}

pub unsafe fn load() {
    for i in 0..ALL.len() { NOW[i] = stored(i); }
    window::set_format(shape(NOW[0] != 0, NOW[index(FORMAT)]));
}

/// Im Original ist das Bild immer 4:3.
pub fn shape(original: bool, format: u32) -> usize {
    if original { 0 } else { format as usize }
}

pub unsafe fn save() {
    for (a, v) in ALL.iter().zip(NOW) { registry::set_number(a.0, v); }
    registry::save();
}

/// So nah am Original wie möglich: alle Verbesserungen aus.
pub fn original() -> bool { value(0) != 0 }
/// Texturen auch in der Ferne und schräg gesehen glatt.
pub fn filter() -> bool { !original() && value(1) != 0 }
/// Texturen mit klaren Kanten hochrechnen.
pub fn sharp() -> bool { filter() && value(16) != 0 }
/// Lichter, Neon und Feuer bekommen einen Schein.
pub fn glow() -> bool { !original() && value(17) != 0 }
/// Kantenglättung: in doppelter Auflösung zeichnen und verkleinern, in großen Fenstern mit vier Punkten je Bildpunkt.
pub fn double() -> bool { !original() && value(2) != 0 }
/// Höchstens so viele Bilder je Sekunde; 0: so viele, wie der Bildschirm zeigt.
pub fn frame_rate() -> u32 { if original() { 30 } else { value(3) } }
/// Bilder zwischen den Rechenschritten des Spiels.
pub fn smooth() -> bool { !original() && value(6) != 0 }
/// Stufe der Sichtweite, 0: wie im Original.
pub fn sight() -> usize { if original() { 0 } else { value(14) as usize } }
pub fn modern_hud() -> bool { !original() && value(7) != 0 }
/// Unser Cockpit; es ist um unser HUD gebaut und gehört dazu.
pub fn modern_cockpit() -> bool { modern_hud() && value(15) != 0 }
pub fn modern_menu() -> bool { !original() && value(8) != 0 }
pub fn brightness() -> f32 { value(4).clamp(10, 300) as f32 / 100.0 }

/// Gibt dem Spiel unsere Lautstärken (0 bis 8), so wie sein eigenes Pausenmenü es macht.
pub unsafe fn apply_volume() {
    if !image::known() { return; }
    for (name, place, f) in [("SfxVolume", at::SFX(), at::SET_SFX()), ("MusicVolume", at::MUSIC(), at::SET_MUSIC())] {
        let v = value(index(name)).min(8);
        wr(place, v as u8);
        gp_call(f, (v * 255 / 9) as usize, 0, 0, 0);
    }
}
