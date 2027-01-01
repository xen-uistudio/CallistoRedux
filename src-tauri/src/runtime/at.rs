//! Adressen im Spiel, je bekannter Fassung. Gefunden durch Vergleich des Maschinencodes.
#![allow(non_snake_case)]

use crate::image;

macro_rules! addresses {
    ($($(#[$doc:meta])* $name:ident $demo:literal $full:literal;)*) => { $($(#[$doc])* pub fn $name() -> usize { if image::full() { $full } else { $demo } })* };
}

//  Name            Demo 1.0  Version 1.19
addresses! {
    TIME            0x4f553c  0x509e8c;
    PAUSED          0x507ac4  0x532494;
    RESUMED         0x507ac0  0x53248c;
    RESULT          0x5091c8  0x531940;
    PLAYER          0x508ff8  0x531314;
    PITCH_HEADING   0x4f54e4  0x5095b0;
    WEAPON          0x509006  0x531322;
    AMMO            0x508f60  0x531274;
    WEAPON_NAMES    0x4f543c  0x509508;
    TARGET          0x4f3334  0x51dc14;
    SCAN_LEFT       0x507078  0x53177c;
    WORLD_PLACE     0x4690c0  0x479b20;
    /// Gesammelte Zeichnungen abschicken und neu beginnen.
    SEND            0x4a1464  0x4a0ce8;
    BEGIN           0x4a1040  0x4a0898;
    // Anzeigen: Funktion und ihr Aufruf
    ARCS            0x42a0d4  0x451d08;
    ARCS_CALL       0x425bc0  0x44c82e;
    DAMAGE          0x42a884  0x452ef4;
    DAMAGE_CALL     0x425bc7  0x44c83f;
    COMPASS         0x42ab8c  0x4531fc;
    COMPASS_CALL    0x425bd8  0x44c856;
    WEAPONS         0x42ae28  0x4538ac;
    WEAPONS_CALL    0x425bfc  0x44c86b;
    AIM             0x42bdfc  0x4544c0;
    AIM_CALL        0x425c27  0x44c8aa;
    HEIGHT          0x42c4b8  0x454b7c;
    HEIGHT_CALL     0x425c2e  0x44c9e9;
    /// Vorratsbalken; in der Demo gehört er noch zu WEAPONS.
    SUPPLY          0         0x4534dc;
    SUPPLY_CALL     0         0x44c872;
    /// Warnungen und Zustände als Text.
    NOTES           0x42d1c0  0x4558e0;
    NOTES_CALL      0x425bf5  0x44c87e;
    BOMB            0x508f9c  0x5312b0;
    CRATE           0x508fa0  0x5312b4;
    MISSILE         0x5075f4  0x531fc4;
    RADAR           0x425e9c  0x44cc50;
    RADAR_CALL      0x425be9  0x44c84f;
    /// Rahmen um Gegenstände im Bild.
    FRAMES          0x4276fc  0x44f208;
    CROSS           0x42cfcc  0x4556ec;
    CROSS_CALL      0x425c35  0x44c864;
    /// Pfeile an der Höhenanzeige.
    ARROWS          0         0x454f4c;
    ARROWS_CALL     0         0x44c9f0;
    /// Das Modell der Kanzel, wenn man aus ihr blickt.
    COCKPIT         0x42885c  0x4503e0;
    COCKPIT_CALL    0x464595  0x458a65;
    /// Verbleibende Zeit in Missionen auf Zeit.
    TIMER           0x42e1f4  0x456984;
    TIMER_CALL      0x425c1e  0x44c8a1;
    /// Schreibt Text in der Schrift der Anzeigen.
    TEXT            0x425538  0x44c164;
    /// Liste aller Gegenstände, die das Radar kennt.
    CONTACTS        0x4f3330  0x51dc10;
    /// Sicht: 2 aus der Kanzel.
    VIEW            0x506ca4  0x53117c;
    CAMERA_AT       0x514880  0x541d60;
    LENS            0x4fd6b8  0x525720;
    /// Dreht einen Abstand (eax) in die Sicht der Kamera (edx), Ergebnis nach ebx.
    TO_VIEW         0x488e8c  0x491b90;
    /// Unter welcher Kuppel ein Ort liegt, und die Durchgänge zwischen ihnen.
    DOME            0x4364dc  0x461438;
    GATES           0x507640  0x532010;
    /// Namen der Fluggeräte und Fahrzeuge, 165 Byte je Eintrag.
    TYPES           0x4e926c  0x500bf4;
    /// 4 Auftrag erfüllt, 5 gescheitert.
    OUTCOME         0x4ed3c8  0x507004;
    /// Beim Missionsstart: Kästen, die ein Laser um die alten Anzeigen zieht.
    LASER           0x425640  0x44c26c;
    // Ziele der Mission: Texte (über einen Griff), dann je ein Bit; ab Bit 16 Nebenziele
    MISSION         0x5075f8  0x531fc8;
    /// Holt die Daten zu einem Griff herein (eax) und gibt sie wieder frei.
    LOCK            0x4767a8  0x47f898;
    UNLOCK          0x476778  0x47f868;
    GOALS           0x5075fc  0x531fcc;
    GOALS_OPEN      0x5077fc  0x5321b4;
    GOALS_DONE      0x507808  0x5321b8;
    GOALS_FAILED    0x5077e8  0x5321ac;
    /// Das Skript: +4 Zahl der Ereignisse, +16 Zeiger auf sie. Ereignis: +1 Zustand, +2 Auslöser,
    /// +3 Zahl der Aktionen, +4 Angaben zum Auslöser, +8 Aktionen.
    SCRIPT          0x507800  0x5321e8;
    /// Rundenzeiten im Training.
    LAPS            0x42d5d8  0x455d70;
    LAPS_CALL       0x425c0c  0x44c88f;
    // Steuerung
    KEYS            0x4e9028  0x5009b0;
    CONTROLS        0x43d63c  0x468764;
    /// Bits: fliegt der Spieler selbst (0x3fe0: nein, etwa beim Start oder Landen)?
    FLIGHT          0x507adc  0x5324ac;
    STICK_ON        0x4eeab0  0x50b000;
    FORGET_KEYS     0x485b70  0x483764;
    // Pause
    PAUSE           0x43afd0  0x465d50;
    PAUSE_LIST      0x507a94  0x532464;
    PAUSE_ENTRY     0x507a9c  0x532468;
    PAUSE_DRAWING   0x43b954  0x4668a0;
    PAUSE_DRAW_CALL 0x4646bd  0x458be3;
    ABANDON         0x423e10  0x43f710;
    SILENCE         0x423158  0x43ea58;
    // Hauptschleife
    CLOCK           0x48a980  0x482520;
    CLOCK_CALL      0x4646fb  0x458bf3;
    CLOCK_ON        0x48a950  0x4824f4;
    SIMULATE        0x43d530  0x468480;
    SIMULATE_CALL   0x464363  0x45883a;
    NODE_BORN       0x468e00  0x479860;
    NODE_DIED       0x468f64  0x4799c4;
    FRONT           0x4480c4  0x4281f8;
    FRONT_CALL      0x463d83  0x457d2d;
    // Bild
    SET_MODE        0x46634c  0x46afa0;
    SET_MODE_CALL   0x448d49  0x457e13;
    /// Gibt Bild, Texturen und CD frei, wenn das Spiel wieder in den Vordergrund kommt.
    COME_BACK       0x4656d0  0x46a330;
    COME_BACK_CALL  0x464ea1  0x469932;
    MODES           0x51f860  0x588b10;
    MODE_COUNT      0x51f8e0  0x588b90;
    CAMERA          0x487060  0x4925f0;
    CAMERA_CALL     0x4653f4  0x469f36;
    // Sichtweite: Beginn des Nebels und Ende der Sicht, eingestellt und für dieses Bild
    HAZE_FROM       0x512610  0x53dfe8;
    SIGHT           0x5125fc  0x53dfd4;
    HAZE_FROM_NOW   0x512618  0x53dff0;
    SIGHT_NOW       0x51261c  0x53dff4;
    SIGHT_END       0x51487c  0x541d5c;
    /// 1: neun statt sechs Kacheln.
    SIGHT_WIDE      0x4fd6b4  0x52571c;
    /// Richtet die Kamera für ein Bild aus.
    LOOK            0x4871c4  0x49277c;
    /// Speicher für die Zeichnungen eines Bildes.
    DRAWINGS        0x4fe084  0x526d58;
    DRAWINGS_END    0x55fd50  0x800640;
    /// Wählt die Liste der Kacheln vor der Kamera: Abstände x, z zur eigenen.
    TILES_PICK      0x46dd30  0x475d7c;
    TILES_CALL      0x4698ea  0x47192a;
    TILES           0x50cb6c  0x53602c;
    TILES_COUNT     0x50cb84  0x536044;
    TILES_AROUND    0x4f55d4  0x51ded0;
    TILES_AHEAD     0x4f56dc  0x51dfd8;
    /// Holt die Ecken der Kachel TILE_X, TILE_Z aus einem Feld mit 6x6 Punkten.
    CORNERS         0x46e1dc  0x476228;
    CORNER_FIELD    0x50a1c0  0x533670;
    TILE_X          0x50cc54  0x536104;
    TILE_Z          0x50cc58  0x536108;
    VIEW_MATRIX     0x5124cc  0x53dea4;
    VIEW_SCALE      0x512684  0x53e05c;
    /// Wände und Decke der Kuppel, ab dem Befehl mit ihrer größten Entfernung.
    DOME_WALLS      0x48af02  0x4aa5e2;
    // Lautstärke
    SFX             0x4f35de  0x504feb;
    MUSIC           0x4f35df  0x504fec;
    SET_SFX         0x422794  0x43df6c;
    SET_MUSIC       0x422784  0x43df5c;
}

#[allow(non_snake_case)]
pub fn LASER_CALLS() -> [usize; 2] { if image::full() { [0x458afb, 0x458b43] } else { [0x4645fc, 0x46464e] } }
pub fn FRAMES_CALLS() -> &'static [usize] { if image::full() { &[0x44c85d] } else { &[0x4645f2, 0x464644, 0x464680, 0x4646aa] } }

/// "MISSION ACCOMPLISHED" und "MISSION FAILED".
pub fn BANNERS() -> [usize; 2] { if image::full() { [0x4fc294, 0x4fc2ac] } else { [0x4e33bc, 0x4e33d4] } }

/// Was der Startdialog einträgt: gestartet, Direct3D, erste Karte und Filme an.
pub fn start_answers() -> &'static [(usize, i32)] {
    if image::full() { &[(0x5326a8, 1), (0x5326ac, 3), (0x5326b0, 0), (0x5326b4, 1), (0x5326b8, 0)] }
    else { &[(0x509428, 1), (0x50942c, 3), (0x509430, 0), (0x4fdfc8, 1), (0x4fdfc4, 0), (0x509434, 1)] }
}

/// Die Vollversion liest die Richtungstasten nur, wenn als Steuergerät die Tastatur gewählt ist, und
/// ohne gespeicherte Einstellungen ist es keines. Maus und Gamepad kommen von uns.
pub unsafe fn choose_keyboard(always: bool) {
    const DEVICE: usize = 0x5324b8;
    if image::full() && (always || crate::mem::rd::<u32>(DEVICE) == 0) { crate::mem::wr(DEVICE, 0xe0u32); }
}

/// Läuft gerade ein Film? Die Demo hat keine.
pub fn film() -> bool { image::full() && unsafe { crate::mem::rd::<i32>(0x53256c) == 1 } }

/// Ergebnis der Mission nach einem Absturz ohne neuen Versuch.
pub fn gave_up() -> i32 { if image::full() { 6 } else { 13 } }
