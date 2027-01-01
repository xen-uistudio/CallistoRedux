//! Einstellungen im Spiel. Alles wirkt sofort; gespeichert wird beim Verlassen der Seite.

use crate::{canvas::*, lang::tr, overlay::*, settings::*, *};

const X: i32 = 270;
const W: i32 = 200;
const Y: i32 = 82;
const STEP: i32 = 19;

/// Name, Text, kleinster und größter Wert, 100 Prozent.
const SLIDERS: [(&str, &str, i32, i32, i32); 4] = [("MouseSpeed", "Mausempfindlichkeit", 20, 300, 100), ("Brightness", "Helligkeit", 60, 200, 100), ("SfxVolume", "Soundeffekte", 0, 8, 8), ("MusicVolume", "Musik", 0, 8, 8)];
const SWITCHES: [(&str, &str, &str, &str); 11] = [
    ("Original", "Darstellung", "Wie 1997", "Verbessert"), ("ModernHud", "HUD", "Modern", "Original"), ("ModernCockpit", "Cockpit", "Modern", "Original"), ("ModernMenu", "Menüs", "Modern", "Original"),
    ("SmoothMotion", "Flüssige Bewegung", "Ein", "Aus"), ("Supersampling", "Kanten glätten", "Ein", "Aus"), ("Filtering", "Texturen glätten", "Ein", "Aus"),
    ("SharpTextures", "Texturen schärfen", "Ein", "Aus"), ("Glow", "Leuchten", "Ein", "Aus"),
    ("MouseFlight", "Mit der Maus fliegen", "Ein", "Aus"), ("MouseInvert", "Maus senkrecht umkehren", "Ein", "Aus"),
];
/// Stufen der Sichtweite, wie in video/far.rs.
const SIGHTS: [&str; 4] = ["Wie 1997", "Weit", "Sehr weit", "Maximal"];
const RATES: [u32; 5] = [0, 30, 60, 120, 144];

unsafe fn get(row: usize) -> i32 {
    value(index(SLIDERS[row].0)) as i32
}
unsafe fn put(row: usize, x: i32) {
    let (name, _, min, max, _) = SLIDERS[row];
    set(index(name), (min + ((x - X) * (max - min) + W / 2).div_euclid(W)).clamp(min, max) as u32);
    apply_volume();
}

/// Die Zeilen nach den Schaltern.
const N: usize = SWITCHES.len();
const FORM: usize = N + 1;
const FAR: usize = N + 2;

pub struct SettingsPage { buttons: Buttons, drag: Option<usize> }

fn y_of(i: usize) -> i32 { Y + (SLIDERS.len() + i) as i32 * STEP }

impl SettingsPage {
    pub unsafe fn new() -> Self {
        let mut all: Vec<_> = (0..SWITCHES.len() + 3).map(|i| button(X, y_of(i), 96, 17, "")).collect();
        all.push(button(240, 430, 160, 28, tr("Zurück")));
        SettingsPage { buttons: Buttons::new(all, None), drag: None }
    }
}

impl Page for SettingsPage {
    fn buttons(&mut self) -> &mut Buttons { &mut self.buttons }

    fn act(&mut self, i: usize) -> Go {
        unsafe {
            match i {
                0..N => { let k = index(SWITCHES[i].0); set(k, (value(k) == 0) as u32); }
                N => { let k = index("FrameRate"); let at = RATES.iter().position(|r| *r == value(k)).unwrap_or(0); set(k, RATES[(at + 1) % RATES.len()]); }
                // eine laufende Mission behält ihre Auflösung, das neue Format gilt ab der nächsten
                FORM => set(index(FORMAT), (value(index(FORMAT)) + 1) % window::FORMATS.len() as u32),
                FAR => { let k = index("ViewDistance"); set(k, (value(k) + 1) % SIGHTS.len() as u32); }
                _ => return self.back(),
            }
        }
        Go::Stay
    }

    fn back(&mut self) -> Go {
        unsafe {
            save();
            if !controls::in_mission() { window::change_format(shape(original(), value(index(FORMAT)))); }
        }
        Go::Pop
    }

    fn down(&mut self, button: u8, x: i32, y: i32) -> Go {
        let row = (y - Y) / STEP;
        if button == 1 && y >= Y && row < SLIDERS.len() as i32 && (X - 10..=X + W + 10).contains(&x) {
            self.drag = Some(row as usize);
            unsafe { put(row as usize, x) };
        } else { self.buttons.press(button, x, y); }
        Go::Stay
    }

    fn moved(&mut self, x: i32, y: i32) -> bool {
        let Some(row) = self.drag else { return self.buttons.hover(x, y) };
        unsafe {
            let before = get(row);
            put(row, x);
            get(row) != before
        }
    }

    fn up(&mut self, x: i32, y: i32) -> Go {
        if self.drag.take().is_some() { return Go::Stay; }
        match self.buttons.release(x, y) { Some(i) => self.act(i), None => Go::Stay }
    }

    fn draw(&mut self, c: &Canvas) {
        c.boxed(60, 34, 520, 432, alpha(BACK, 225), LINE);
        c.title(tr("Einstellungen"), 0, 42, 640, 36, WHITE, Center, 20);
        for (i, (_, text, min, max, full)) in SLIDERS.into_iter().enumerate() {
            let (y, v) = (Y + i as i32 * STEP, unsafe { get(i) });
            let w = ((v - min) * W / (max - min)).clamp(0, W);
            c.text(tr(text), 84, y, X - 92, 20, WHITE, Left, 12);
            c.boxed(X, y + 8, W, 4, PANEL, LINE);
            if w > 0 { c.boxed(X, y + 8, w, 4, ACTIVE, 0); }
            c.boxed(X + w - 3, y + 2, 6, 16, if self.drag == Some(i) { ACTIVE } else { WHITE }, LINE);
            c.text(&format!("{} %", (v * 100 + full / 2) / full), X + W + 14, y, 70, 20, GREY, Left, 12);
        }
        for (i, (name, text, on, off)) in SWITCHES.into_iter().enumerate() {
            c.text(tr(text), 84, y_of(i), X - 92, 20, WHITE, Left, 12);
            self.buttons.all[i].text = tr(if value(index(name)) != 0 { on } else { off }).into();
        }
        c.text(tr("Bilder je Sekunde"), 84, y_of(N), X - 92, 20, WHITE, Left, 12);
        self.buttons.all[N].text = match value(index("FrameRate")) { 0 => tr("Bildschirm").into(), n => n.to_string() };
        c.text(tr("Bildformat"), 84, y_of(FORM), X - 92, 20, WHITE, Left, 12);
        self.buttons.all[FORM].text = window::FORMATS[value(index(FORMAT)) as usize % window::FORMATS.len()].0.into();
        if unsafe { controls::in_mission() } { c.text(tr("gilt ab der nächsten Mission"), X + 106, y_of(FORM), 200, 20, GREY, Left, 11); }
        c.text(tr("Sichtweite"), 84, y_of(FAR), X - 92, 20, WHITE, Left, 12);
        self.buttons.all[FAR].text = tr(SIGHTS[value(index("ViewDistance")) as usize % SIGHTS.len()]).into();
        self.buttons.draw(c, 12);
    }
}
