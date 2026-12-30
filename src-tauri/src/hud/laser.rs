//! Der Missionsstart: ein Laser zeichnet das HUD vor dem noch schwarzen Bild. Er fährt die Formen
//! unserer Anzeigen ab, und was er überstrichen hat, leuchtet auf und bleibt stehen. Der Ablauf hängt
//! an der Spielzeit und passt damit zum Lasergeräusch des Spiels.

use super::{color, mix, shapes::{around, P}, Sheet, TINT, WHITE};
use crate::{mem::*, render::Vertex, *};

/// Der Laser läuft ab hier (das Geräusch beginnt), bei END blendet das Spiel die Welt ein (Spielzeit in ms).
const BEGIN: i32 = 6400;
const END: i32 = 10500;

/// Wie der Strahl einen Teil abfährt.
#[derive(Clone, Copy)]
pub enum Path {
    /// Kreisbogen um c, in Grad.
    Sweep { c: P, r: f32, from: f32, to: f32 },
    /// Zeile für Zeile quer durch ein Feld; x0 > x1: von rechts nach links.
    Scan { x0: f32, x1: f32, y0: f32, y1: f32 },
    /// Beide Bögen um die Bildmitte zugleich, von unten nach oben.
    Lift { c: P, r: f32, half: f32 },
    /// Ohne Strahl: blendet sich nur ein.
    Fade,
}

/// Wann ein Teil an der Reihe ist: Anfang und Dauer in ms ab BEGIN.
pub struct Step(pub i32, pub i32, pub Path);

pub struct Laser { time: f32, beams: Vec<(P, f32)> }

/// Wo dieser Punkt auf dem Weg liegt, 0 bis 1.
fn order(path: Path, p: P) -> f32 {
    match path {
        Path::Sweep { c, from, to, .. } => {
            let (dx, dy) = (p.0 - c.0, p.1 - c.1);
            if dx.hypot(dy) < 1.0 { return 0.5; }
            ((dx.atan2(-dy).to_degrees() - from).rem_euclid(360.0) / (to - from)).min(1.0)
        }
        Path::Scan { x0, x1, .. } => (p.0 - x0) / (x1 - x0),
        Path::Lift { c, half, .. } => (c.1 + half - p.1) / (2.0 * half),
        Path::Fade => 0.0,
    }.clamp(0.0, 1.0)
}

/// Wo der Strahl gerade steht.
fn heads(path: Path, f: f32) -> Vec<P> {
    match path {
        Path::Sweep { c, r, from, to } => vec![around(c, r, from + (to - from) * f)],
        Path::Scan { x0, x1, y0, y1 } => {
            // dreieckig auf und ab, achtmal
            let k = (f * 8.0).fract();
            vec![(x0 + (x1 - x0) * f, y0 + (y1 - y0) * if k < 0.5 { k * 2.0 } else { 2.0 - k * 2.0 })]
        }
        Path::Lift { c, r, half } => {
            let y = c.1 + half - 2.0 * half * f;
            let x = (r * r - (y - c.1).powi(2)).max(0.0).sqrt();
            vec![(c.0 - x, y), (c.0 + x, y)]
        }
        Path::Fade => vec![],
    }
}

impl Laser {
    /// Nur solange das Spiel selbst seine Laser zeigen würde.
    pub unsafe fn running() -> Option<Laser> {
        let time: i32 = rd(at::TIME());
        (rd::<u8>(at::FLIGHT() + 1) & 4 != 0 && time < END).then(|| Laser { time: (time - BEGIN) as f32, beams: vec![] })
    }

    /// Zeigt von allem, was seit `from` dazukam, nur das schon Gezeichnete.
    pub fn reveal(&mut self, s: &mut Sheet, from: (usize, usize), Step(start, long, path): Step) {
        let f = (self.time - start as f32) / long as f32;
        // der Rand der Zeichnung ist noch heiß, danach kühlt sie ab
        const EDGE: f32 = 0.05;
        let cool = 420.0 / long as f32;
        let touch = |v: &mut Vertex| {
            let since = if matches!(path, Path::Fade) { f } else { f * (1.0 + EDGE) - order(path, (v.x, v.y)) };
            let seen = (since / if matches!(path, Path::Fade) { 1.0 } else { EDGE }).clamp(0.0, 1.0);
            let heat = if matches!(path, Path::Fade) { 0.0 } else { (1.0 - since / cool).clamp(0.0, 1.0) };
            let a = (v.color >> 24) as f32 / 255.0;
            // dunkle Gründe werden nicht heiß, sonst glüht die ganze Fläche
            let bright = [0, 8, 16].iter().map(|b| v.color >> b & 255).max().unwrap() > 70;
            let c = if bright { mix(v.color & 0xffffff, mix(TINT, WHITE, 0.6), heat * 0.8) } else { v.color & 0xffffff };
            v.color = color(c, (a * if bright { 1.0 + heat * 0.6 } else { 1.0 }).min(1.0) * seen);
        };
        s.flat[from.0..].iter_mut().chain(s.text[from.1..].iter_mut()).for_each(touch);
        if (0.0..1.0).contains(&f) {
            let power = (f / 0.06).min((1.0 - f) / 0.06).min(1.0);
            self.beams.extend(heads(path, f).into_iter().map(|p| (p, power)));
            // die Spur der letzten Augenblicke
            let tail = 60.0 / long as f32;
            for i in 0..6 {
                let (a, b) = ((f - tail * (i + 1) as f32 / 6.0).max(0.0), (f - tail * i as f32 / 6.0).max(0.0));
                let c = 1.0 - i as f32 / 6.0;
                for (p, q) in heads(path, a).into_iter().zip(heads(path, b)) { s.line(p, q, 1.3 * c + 0.3, color(TINT, 0.7 * c * power * 0.8), color(mix(TINT, WHITE, 0.6), 0.8 * c * power)); }
            }
        }
    }

    /// Die Strahlen selbst: vom Projektor unten in der Kanzel zu den Punkten.
    pub fn beams(self, s: &mut Sheet) {
        let from = (s.width / 2.0, 392.0);
        let wink = 0.8 + 0.2 * (self.time * 0.09).sin() * (self.time * 0.037).cos();
        for &(p, power) in &self.beams {
            let k = power * wink;
            s.line(from, p, 5.0, color(TINT, 0.10 * k), color(TINT, 0.05 * k));
            s.line(from, p, 0.7, color(TINT, 0.55 * k), color(mix(TINT, WHITE, 0.5), 0.75 * k));
            s.disc(p, 11.0, color(TINT, 0.35 * k), color(TINT, 0.0));
            s.disc(p, 2.0, color(WHITE, k), color(mix(TINT, WHITE, 0.5), 0.9 * k));
            // Funken am Auftreffpunkt
            for i in 0..5 {
                let r = (self.time * 0.011 + i as f32 * 0.37).fract();
                let deg = i as f32 * 137.5 + (self.time * 0.011 + i as f32 * 0.37).floor() * 71.0;
                s.line(around(p, 3.0 + 9.0 * r, deg), around(p, 5.5 + 11.0 * r, deg), 0.5, color(WHITE, 0.0), color(mix(TINT, WHITE, 0.7), (1.0 - r) * 0.8 * k));
            }
        }
        let k = self.beams.iter().map(|b| b.1).fold(0.0, f32::max) * wink;
        if k > 0.0 {
            s.disc(from, 16.0, color(TINT, 0.40 * k), color(TINT, 0.0));
            s.disc(from, 2.4, color(WHITE, k), color(TINT, 0.8 * k));
        }
    }
}
