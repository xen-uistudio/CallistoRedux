//! Die Tastenbelegung im Spiel.

use crate::{canvas::*, controls::{self, Keys, ROWS}, lang::tr, overlay::*};

const TOP: i32 = 76;
const ROW_H: i32 = 22;
const KEY_X: i32 = 236;
const KEY_W: i32 = 180;
const KEY_GAP: i32 = 8;

pub struct ControlsPage {
    buttons: Buttons,
    keys: Keys,
    /// Wartet auf eine Taste für diese Zeile und diesen Platz.
    wait: Option<(usize, usize)>,
    note: String,
}

impl ControlsPage {
    pub fn new() -> Self {
        let all = vec![button(24, 434, 140, 26, tr("Standard")), button(384, 434, 110, 26, tr("Abbrechen")), button(504, 434, 110, 26, "OK")];
        ControlsPage { buttons: Buttons::new(all, None), keys: unsafe { controls::KEYS }, wait: None, note: String::new() }
    }

    fn assign(&mut self, key: u8) {
        let Some((row, slot)) = self.wait.take() else { return };
        self.note = controls::assign(&mut self.keys, ROWS[row].0, slot, key).map_or(String::new(), |was| controls::was(key, was));
    }
}

impl Page for ControlsPage {
    fn buttons(&mut self) -> &mut Buttons { &mut self.buttons }

    fn act(&mut self, i: usize) -> Go {
        match i {
            0 => {
                self.keys = controls::DEFAULTS;
                self.note = tr("Standardbelegung geladen, OK speichert sie").into();
                return Go::Stay;
            }
            2 => unsafe {
                controls::KEYS = self.keys;
                controls::store(&self.keys);
            },
            _ => {}
        }
        Go::Pop
    }

    fn key(&mut self, key: u8) -> Option<Go> {
        if self.wait.is_none() { return self.buttons.arrows(key).then_some(Go::Stay); }
        if key == 0x1b { self.wait = None; } else if key < 0xe0 { self.assign(key); }
        Some(Go::Stay)
    }

    fn wheel(&mut self, up: bool) { self.assign(if up { controls::WHEEL_UP } else { controls::WHEEL_DOWN }); }

    fn down(&mut self, button: u8, x: i32, y: i32) -> Go {
        if self.wait.is_some() {
            self.assign(button);
            return Go::Stay;
        }
        let (row, slot) = ((y - TOP) / ROW_H, (x - KEY_X) / (KEY_W + KEY_GAP));
        if button > 2 || y < TOP || row >= ROWS.len() as i32 || x < KEY_X || slot > 1 {
            self.buttons.press(button, x, y);
            return Go::Stay;
        }
        self.note.clear();
        let (row, slot) = (row as usize, slot as usize);
        if button == 2 { self.keys[ROWS[row].0][slot] = 0; } else { self.wait = Some((row, slot)); }
        Go::Stay
    }

    fn draw(&mut self, c: &Canvas) {
        c.boxed(4, 8, 632, 462, alpha(BACK, 230), LINE);
        c.title(tr("Steuerung"), 24, 16, 300, 30, WHITE, Left, 18);
        c.text(tr("Taste"), KEY_X, 52, KEY_W, 20, GREY, Center, 11);
        c.text(tr("Zweite Taste"), KEY_X + KEY_W + KEY_GAP, 52, KEY_W, 20, GREY, Center, 11);
        for (row, &(action, name)) in ROWS.iter().enumerate() {
            let y = TOP + row as i32 * ROW_H;
            c.text(tr(name), 24, y, KEY_X - 30, ROW_H, WHITE, Left, 12);
            for slot in 0..2 {
                let waiting = self.wait == Some((row, slot));
                let x = KEY_X + slot as i32 * (KEY_W + KEY_GAP);
                c.boxed(x, y + 1, KEY_W, ROW_H - 3, if waiting { alpha(ACTIVE, 60) } else { PANEL }, if waiting { ACTIVE } else { LINE });
                let key = self.keys[action][slot];
                let text = if waiting { tr("Drücken …").to_string() } else { controls::name(key) };
                c.text(&text, x + 4, y, KEY_W - 8, ROW_H - 1, if key == 0 && !waiting { GREY } else { WHITE }, Center, 12);
            }
        }
        let hint = if self.wait.is_some() { tr("Taste, Maustaste oder Mausrad betätigen, Esc bricht ab.") } else if !self.note.is_empty() { &self.note } else { tr("Klick ändert eine Taste, Rechtsklick löscht sie. Gamepad: feste Belegung.") };
        c.text(hint, 24, 410, 590, 18, if self.note.is_empty() { GREY } else { WARM }, Left, 11);
        self.buttons.draw(c, 12);
    }
}
