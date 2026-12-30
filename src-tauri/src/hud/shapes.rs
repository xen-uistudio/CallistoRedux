//! Glatte Formen aus Dreiecken: Linien, Bögen, Scheiben. Jeder Rand läuft weich aus.

use super::{color, Sheet};
use crate::render::Vertex;

/// Breite des weichen Rands.
const SOFT: f32 = 0.45;

pub type P = (f32, f32);

/// Ein Punkt auf dem Kreis; 0 oben, im Uhrzeigersinn, in Grad.
pub fn around(c: P, r: f32, deg: f32) -> P {
    let a = deg.to_radians();
    (c.0 + r * a.sin(), c.1 - r * a.cos())
}

fn clear(c: u32) -> u32 { c & 0xffffff }
fn at(p: P, c: u32) -> Vertex { Vertex { x: p.0, y: p.1, rhw: 1.0, color: c, ..Default::default() } }

impl Sheet {
    fn patch(&mut self, p: [(P, u32); 4]) {
        let v = |i: usize| at(p[i].0, p[i].1);
        self.flat.extend([v(0), v(1), v(2), v(0), v(2), v(3)]);
    }

    /// Eine Linie, an den Seiten weich.
    pub fn line(&mut self, a: P, b: P, width: f32, ca: u32, cb: u32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let n = (dx * dx + dy * dy).sqrt();
        if n < 0.01 { return; }
        let (nx, ny) = (-dy / n, dx / n);
        let side = |p: P, d: f32| (p.0 + nx * d, p.1 + ny * d);
        let h = width / 2.0;
        self.patch([(side(a, -h), ca), (side(b, -h), cb), (side(b, h), cb), (side(a, h), ca)]);
        for s in [-1.0, 1.0] { self.patch([(side(a, s * h), ca), (side(b, s * h), cb), (side(b, s * (h + SOFT)), clear(cb)), (side(a, s * (h + SOFT)), clear(ca))]); }
    }

    /// Ein Bogen von `from` bis `to` (Grad), r ist die Mitte des Strichs.
    pub fn arc(&mut self, c: P, r: f32, from: f32, to: f32, width: f32, ca: u32, cb: u32) {
        let n = (((to - from).abs() / 360.0 * r * 1.6).ceil() as usize).clamp(1, 120);
        let h = width / 2.0;
        let col = |f: f32| super::mix4(ca, cb, f);
        for i in 0..n {
            let (f, g) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let (a, b) = (from + (to - from) * f, from + (to - from) * g);
            let (x, y) = (col(f), col(g));
            self.patch([(around(c, r - h, a), x), (around(c, r - h, b), y), (around(c, r + h, b), y), (around(c, r + h, a), x)]);
            for s in [-1.0, 1.0] { self.patch([(around(c, r + s * h, a), x), (around(c, r + s * h, b), y), (around(c, r + s * (h + SOFT), b), clear(y)), (around(c, r + s * (h + SOFT), a), clear(x))]); }
        }
    }

    /// Eine Scheibe, innen `a`, außen `b`.
    pub fn disc(&mut self, c: P, r: f32, a: u32, b: u32) {
        let n = ((r * 3.0) as usize).clamp(10, 90);
        let deg = 360.0 / n as f32;
        for i in 0..n {
            let (p, q) = (i as f32 * deg, (i + 1) as f32 * deg);
            self.flat.extend([at(c, a), at(around(c, r, p), b), at(around(c, r, q), b)]);
            self.patch([(around(c, r, p), b), (around(c, r, q), b), (around(c, r + SOFT, q), clear(b)), (around(c, r + SOFT, p), clear(b))]);
        }
    }

    /// Ein Kreisausschnitt, von der Mitte nach außen auslaufend.
    pub fn wedge(&mut self, c: P, r: f32, from: f32, to: f32, a: u32, b: u32) {
        let n = 12;
        for i in 0..n {
            let deg = |i: i32| from + (to - from) * i as f32 / n as f32;
            self.flat.extend([at(c, a), at(around(c, r, deg(i)), b), at(around(c, r, deg(i + 1)), b)]);
        }
    }

    /// Ein Dreieck mit Verlauf von der ersten Ecke zu den beiden anderen, ohne weichen Rand.
    pub fn wedge_of(&mut self, a: P, b: P, c: P, ca: u32, cb: u32) { self.flat.extend([at(a, ca), at(b, cb), at(c, cb)]); }

    pub fn tri(&mut self, p: [P; 3], c: u32) {
        self.flat.extend(p.map(|p| at(p, c)));
        for i in 0..3 { self.line(p[i], p[(i + 1) % 3], 0.1, c, c); }
    }

    /// Pfeilspitze an p, die in Richtung `deg` zeigt.
    pub fn arrow(&mut self, p: P, size: f32, deg: f32, c: u32) {
        let tail = around(p, size * 0.45, deg + 180.0);
        self.tri([around(p, size, deg), around(p, size, deg + 140.0), tail], c);
        self.tri([around(p, size, deg), around(p, size, deg - 140.0), tail], c);
    }

    pub fn diamond(&mut self, p: P, r: f32, width: f32, c: u32) {
        let q = [(p.0, p.1 - r), (p.0 + r, p.1), (p.0, p.1 + r), (p.0 - r, p.1)];
        if width <= 0.0 { self.tri([q[0], q[1], q[2]], c); self.tri([q[2], q[3], q[0]], c); }
        else { for i in 0..4 { self.line(q[i], q[(i + 1) % 4], width, c, c); } }
    }

    /// Vier Ecken um einen Punkt.
    pub fn brackets(&mut self, p: P, half: f32, arm: f32, width: f32, c: u32) {
        for sx in [-1.0, 1.0] { for sy in [-1.0, 1.0] {
            let q = (p.0 + sx * half, p.1 + sy * half);
            self.line(q, (q.0 - sx * arm, q.1), width, c, c);
            self.line(q, (q.0, q.1 - sy * arm), width, c, c);
        } }
    }

    /// Balken mit weichen Rändern, 0 bis 1; `trail` ist der nachlaufende Stand.
    pub fn bar(&mut self, x: f32, y: f32, w: f32, h: f32, part: f32, trail: f32, c: u32) {
        let y = y + h / 2.0;
        self.line((x, y), (x + w, y), h, color(0xffffff, 0.13), color(0xffffff, 0.13));
        if trail > part { self.line((x + w * part, y), (x + w * trail, y), h, color(0xfff0e0, 0.85), color(0xfff0e0, 0.85)); }
        if part > 0.0 { self.line((x, y), (x + w * part.min(1.0), y), h, color(super::mix(c, 0, 0.35), 0.95), color(super::mix(c, 0xffffff, 0.2), 1.0)); }
    }
}
