//! Das Pausenmenü (Esc in der Mission) und die Frage nach einem Absturz, statt der Listen des Spiels.

use crate::{canvas::*, controls_page::ControlsPage, lang::tr, mem::*, overlay::*, settings_page::SettingsPage, *};

static mut ORIGINAL: usize = 0;
static mut CHOICE: usize = 0;

pub unsafe fn install() {
    if !image::known() || slice::<u8>(at::PAUSE(), 5) != [0x53, 0x51, 0x56, 0x57, 0x55] { log!("Pausenmenü nicht erkannt: wie im Original"); return; }
    ORIGINAL = detour(at::PAUSE(), 5, callable(handle));
    if !replace_call(at::PAUSE_DRAW_CALL(), at::PAUSE_DRAWING(), list_drawing) { log!("Pausenliste nicht erkannt"); }
}

/// Unter unserem Menü soll die Liste des Spiels nicht zu sehen sein.
unsafe extern "C" fn list_drawing(a: usize, d: usize, b: usize, c: usize) -> usize {
    if settings::modern_menu() { 0 } else { gp_call(at::PAUSE_DRAWING(), a, d, b, c) }
}

unsafe extern "C" fn handle(a: usize, d: usize, b: usize, c: usize) -> usize {
    let crashed = rd::<i32>(at::PAUSE_LIST()) == 2 && rd::<i32>(at::PAUSE_ENTRY()) >= 12;
    if !settings::modern_menu() || rd::<i32>(at::PAUSE_ENTRY()) > 6 && !crashed { return gp_call(ORIGINAL, a, d, b, c); }
    CHOICE = 0;
    controls::release_all();
    if crashed { run(Box::new(Crashed::new())); } else { run(Box::new(PauseMenu::new())); }
    match (CHOICE, crashed) {
        (0, false) => {
            gp_call(at::CLOCK_ON(), 0, 0, 0, 0);
            wr(at::PAUSED(), 0);
            wr(at::RESUMED(), 1);
        }
        (2, false) => {
            gp_call(at::ABANDON(), rd(at::PLAYER()), 2, 0, 0);
            gp_call(at::SILENCE(), 2, 0, 0, 0);
            wr(at::PAUSED(), 0);
            wr(at::RESULT(), 13);
        }
        (n, _) => {
            wr(at::PAUSED(), if crashed { 2 } else { 0 });
            wr(at::RESULT(), if n == 2 { at::gave_up() } else { 2 });
        }
    }
    wr(at::PAUSE_ENTRY(), 0);
    gp_call(at::FORGET_KEYS(), 0, 0, 0, 0);
    0
}

struct PauseMenu(Buttons);
struct Sure(Buttons, usize);
struct Crashed(Buttons);

fn list(y: i32, text: &[&str]) -> Buttons {
    Buttons::new(text.iter().enumerate().map(|(i, t)| button(225, y + i as i32 * 38, 190, 28, t)).collect(), Some(0))
}

impl PauseMenu {
    fn new() -> Self {
        PauseMenu(list(176, &[tr("Weiterfliegen"), tr("Einstellungen"), tr("Steuerung"), tr("Mission neu starten"), tr("Mission abbrechen")]))
    }
}
impl Page for PauseMenu {
    fn buttons(&mut self) -> &mut Buttons { &mut self.0 }
    fn act(&mut self, i: usize) -> Go {
        match i {
            0 => Go::Pop,
            1 => Go::Push(Box::new(unsafe { SettingsPage::new() })),
            2 => Go::Push(Box::new(ControlsPage::new())),
            _ => Go::Push(Box::new(Sure(Buttons::new(vec![button(200, 250, 115, 28, tr("Nein")), button(325, 250, 115, 28, tr("Ja"))], Some(0)), i - 2))),
        }
    }
    fn draw(&mut self, c: &Canvas) {
        c.title(tr("PAUSE"), 0, 112, 640, 40, WHITE, Center, 26);
        c.corners(200, 158, 240, 216, 12, ACTIVE);
        self.0.draw(c, 13);
        c.text(tr("Esc: weiterfliegen"), 0, 384, 640, 18, GREY, Center, 10);
    }
}

impl Page for Sure {
    fn buttons(&mut self) -> &mut Buttons { &mut self.0 }
    // die Knöpfe stehen nebeneinander
    fn key(&mut self, key: u8) -> Option<Go> {
        self.0.arrows(match key { 0x25 => 0x26, 0x27 => 0x28, k => k }).then_some(Go::Stay)
    }
    fn act(&mut self, i: usize) -> Go {
        if i == 0 { return Go::Pop; }
        unsafe { CHOICE = self.1 };
        Go::Close
    }
    fn draw(&mut self, c: &Canvas) {
        c.text(tr(if self.1 == 1 { "Mission wirklich neu starten?" } else { "Mission wirklich abbrechen?" }), 0, 200, 640, 34, WHITE, Center, 16);
        self.0.draw(c, 13);
    }
}

impl Crashed {
    fn new() -> Self {
        unsafe { CHOICE = 1 };
        Crashed(list(210, &[tr("Noch einmal versuchen"), tr(if image::full() { "Mission beenden" } else { "Zum Hauptmenü" })]))
    }
}
impl Page for Crashed {
    fn buttons(&mut self) -> &mut Buttons { &mut self.0 }
    fn act(&mut self, i: usize) -> Go {
        unsafe { CHOICE = i + 1 };
        Go::Close
    }
    fn back(&mut self) -> Go { Go::Stay }
    fn draw(&mut self, c: &Canvas) {
        c.title(tr("MISSION GESCHEITERT"), 0, 150, 640, 40, WARM, Center, 24);
        self.0.draw(c, 13);
    }
}
