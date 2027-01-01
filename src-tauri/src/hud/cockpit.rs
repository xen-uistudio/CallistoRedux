//! Das Cockpit der modernen Darstellung. Das alte Modell des Spiels rechnet im Hintergrund weiter, zu sehen
//! ist unseres: ein schmaler Bügel um die Haube, ein Pult mit Fassungen für die Anzeigen des HUDs und in der
//! Mitte drei eigene Bildschirme. Beim Fliegen gibt es etwas nach, und die Anzeigen darauf gehen mit.
//!
//! Gebaut wird es vom Bild her: Orte sind in den 480 Zeilen des HUDs angegeben, dazu die Entfernung z.

use super::{color, flight, mix, shapes::{around, P}, wave, Sheet, GREEN, RED, SOFT, TINT, WARM, WHITE};
use crate::{cabin::{self, Look, Point}, lang::tr, mem::*, native::*, render::Vertex, *};

const FOCAL: f32 = 420.0;
type V3 = [f32; 3];

// Stoffe, wie im Shader
const METAL: f32 = 0.0;
const CARBON: f32 = 1.0;
const LAMP: f32 = 2.0;
const GLASS: f32 = 3.0;
const RUBBER: f32 = 4.0;
/// Metall mit Fugen und Nieten.
const PLATE: f32 = 5.0;

/// Ein Streifen eines Querschnitts: Stoff, Schein am Anfang und Ende, Helligkeit am Anfang und Ende.
#[derive(Clone, Copy)]
struct Skin(f32, [f32; 2], [f32; 2]);
const fn plain(kind: f32) -> Skin { Skin(kind, [0.0; 2], [1.0; 2]) }

fn add(a: V3, b: V3, k: f32) -> V3 { std::array::from_fn(|i| a[i] + b[i] * k) }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn unit(a: V3) -> V3 { let n = a.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9); a.map(|v| v / n) }

/// Der Ort, der x neben der Bildmitte in Zeile y zu sehen ist.
fn spot(x: f32, y: f32, z: f32) -> V3 { [x * z / FOCAL, (240.0 - y) * z / FOCAL, z] }

/// Eine ebene Tafel: Mitte, Richtungen nach rechts und unten, zum Piloten; je so lang wie eine Bildzeile.
#[derive(Clone, Copy)]
struct Board { o: V3, u: V3, v: V3, n: V3, half: P }

impl Board {
    /// `turn`: um die Senkrechte gedreht, `tip`: oben nach hinten geneigt (Grad).
    fn new(x: f32, y: f32, z: f32, half: P, turn: f32, tip: f32) -> Board {
        let (a, b, k) = (turn.to_radians(), tip.to_radians(), z / FOCAL);
        let u = [a.cos(), 0.0, a.sin()];
        let v = [b.sin() * a.sin(), -b.cos(), -b.sin() * a.cos()];
        Board { o: spot(x, y, z), u: u.map(|c| c * k), v: v.map(|c| c * k), n: unit(cross(u, v)).map(|c| -c * k), half }
    }
    fn at(&self, x: f32, y: f32, up: f32) -> V3 { add(add(add(self.o, self.u, x), self.v, y), self.n, up) }
    /// Der Rand mit runden Ecken, um `o` erweitert und um `up` gehoben.
    fn rim(&self, r: f32, o: f32, up: f32) -> Vec<V3> {
        const N: usize = 9;
        let (w, h, r) = (self.half.0 + o, self.half.1 + o, (r + o).max(0.2));
        [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].iter().enumerate().flat_map(|(i, s)| {
            let c = (s.0 * (w - r), s.1 * (h - r));
            (0..=N).map(move |k| around(c, r, i as f32 * 90.0 + 90.0 * k as f32 / N as f32))
        }).map(|p| self.at(p.0, p.1, up)).collect()
    }
}

struct Mesh { all: Vec<Point> }

impl Mesh {
    /// Spannt eine Haut über Querschnitte: längs weich, zwischen den Streifen mit Kante.
    fn loft(&mut self, rows: &[Vec<V3>], skins: &[Skin], closed: bool) {
        let n = rows.len();
        let last = if closed { n } else { n - 1 };
        let along = |i: usize, j: usize| {
            let (a, b) = if closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
            add(rows[b][j], rows[a][j], -1.0)
        };
        for (j, s) in skins.iter().enumerate() {
            let point = |i: usize, k: usize| {
                let i = i % n;
                let step = add(rows[i][j + 1], rows[i][j], -1.0);
                Point { p: rows[i][j + k], n: unit(cross(along(i, j + k), step)), m: [s.0, s.1[k], s.2[k], k as f32] }
            };
            for i in 0..last {
                let q = [point(i, 0), point(i + 1, 0), point(i + 1, 1), point(i, 1)];
                self.all.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
            }
        }
    }

    /// Eine Fassung um eine Tafel, mit Glas darin: vom Pult schräg heraus, Rand, Leuchtkante, hinein.
    fn screen(&mut self, b: &Board, r: f32, edge: f32) {
        let steps = [(edge + 1.6, -5.0), (edge, 1.2), (edge - 0.8, 2.0), (1.5, 2.0), (0.9, 1.7), (0.0, -0.6)];
        let rims: Vec<Vec<V3>> = steps.iter().map(|&(o, up)| b.rim(r, o, up)).collect();
        let rows: Vec<Vec<V3>> = (0..rims[0].len()).map(|i| rims.iter().map(|r| r[i]).collect()).collect();
        self.loft(&rows, &[Skin(METAL, [0.0; 2], [0.35, 0.9]), plain(METAL), Skin(METAL, [0.0, 0.35], [1.0; 2]), plain(LAMP), Skin(RUBBER, [1.0, 0.3], [1.0; 2])], true);
        let rim = b.rim(r, 0.0, -0.6);
        let n = unit(b.n);
        let high = |i: usize| (rim[i][1] - b.o[1]) / (b.half.1 * -b.v[1]) * 0.5 + 0.5;
        for i in 0..rim.len() {
            let j = (i + 1) % rim.len();
            for (p, w) in [(b.at(0.0, 0.0, -0.6), 0.5), (rim[i], high(i)), (rim[j], high(j))] { self.all.push(Point { p, n, m: [GLASS, 0.0, 1.0, w] }); }
        }
    }

    /// Ein flacher Knopf oder eine Schraube.
    fn stud(&mut self, b: Board, r: f32, tall: f32, top: f32) {
        let b = Board { half: (r, r), ..b };
        let rims = [b.rim(r, 0.3, -1.0), b.rim(r, 0.0, tall), b.rim(r, -r * 0.3, tall)];
        let rows: Vec<Vec<V3>> = (0..rims[0].len()).map(|i| rims.iter().map(|r| r[i]).collect()).collect();
        self.loft(&rows, &[plain(RUBBER), plain(METAL)], true);
        for i in 0..rims[2].len() {
            for p in [b.at(0.0, 0.0, tall), rims[2][i], rims[2][(i + 1) % rims[2].len()]] { self.all.push(Point { p, n: unit(b.n), m: [top, 0.0, 1.0, 0.5] }); }
        }
    }
}

/// Wo die Anzeigen des HUDs liegen; das Pult ist um sie herum gebaut.
const RADAR: P = (66.0, 406.0);

struct Cockpit { width: f32, mesh: Vec<Point>, ship: Option<Board>, sky: Board, lens: Board, arms: Option<Board>, lamps: Board, fresh: bool }

/// Oberkante des Pults: in der Mitte eine flache Hutze, außen zieht es zum Bügel hoch.
fn top(x: f32, w: f32) -> f32 {
    let hood = 1.0 / (1.0 + (x / 78.0).powi(6));
    let side = ((x.abs() - (w / 2.0 - 140.0)) / 125.0).clamp(0.0, 1.0);
    404.0 - 9.0 * hood - 36.0 * side * side * (3.0 - 2.0 * side)
}

fn build(w: f32) -> Cockpit {
    let mut m = Mesh { all: vec![] };
    let half = w / 2.0;

    // das Pult, quer über das Bild
    let n = 150;
    let rows: Vec<Vec<V3>> = (0..=n).map(|i| {
        let x = (i as f32 / n as f32 * 2.0 - 1.0) * (half + 45.0);
        let y = top(x, w);
        [(y + 5.0, 1.42), (y, 1.36), (y + 5.5, 1.12), (y + 7.0, 1.10), (y + 7.9, 1.105), (y + 9.4, 1.15), (y + 24.0, 1.13), (510.0, 1.04)].map(|(y, z)| spot(x, y, z)).to_vec()
    }).collect();
    m.loft(&rows, &[plain(CARBON), plain(CARBON), plain(METAL), plain(LAMP), Skin(RUBBER, [0.8, 0.6], [1.0, 0.6]), Skin(PLATE, [0.7, 0.0], [0.55, 1.0]), Skin(PLATE, [0.0; 2], [1.0, 0.45])], false);

    // der Bügel der Haube: eine Superellipse, unten im Pult
    let (a, foot, b) = (half - 13.0, 398.0, 393.0);
    let n = 180;
    let bow = |t: f32| {
        const E: f32 = 2.0 / 5.0;
        let (s, c) = t.sin_cos();
        (-a * c.abs().powf(E) * c.signum(), foot - b * s.max(0.0).powf(E))
    };
    let rows: Vec<Vec<V3>> = (0..=n).map(|i| {
        let t = 0.0005 + (std::f32::consts::PI - 0.001) * i as f32 / n as f32;
        let (p, q) = (bow(t - 0.0004), bow(t + 0.0004));
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let l = dx.hypot(dy).max(1e-9);
        // nach außen
        let (nx, ny) = (dy / l, -dx / l);
        let p = bow(t);
        // unten kräftiger
        let k = 1.0 + 0.7 * ((p.1 - 120.0) / 280.0).clamp(0.0, 1.0);
        [(-4.2, 1.34), (-4.4, 1.215), (-3.7, 1.205), (-2.2, 1.18), (4.0, 1.17), (7.5, 1.20), (9.0, 1.34)].map(|(o, z): (f32, f32)| spot(p.0 + nx * o * k, p.1 + ny * o * k, z)).to_vec()
    }).collect();
    m.loft(&rows, &[Skin(RUBBER, [0.2, 0.9], [0.6, 1.0]), plain(LAMP), Skin(METAL, [0.8, 0.1], [1.0; 2]), plain(CARBON), plain(METAL), Skin(METAL, [0.0; 2], [0.8, 0.4])], false);

    // Fassungen um Radar, Hülle und Waffe
    let flat = |x0: f32, y0: f32, x1: f32, y1: f32, z: f32| Board::new((x0 + x1) / 2.0 - half, (y0 + y1) / 2.0, z, ((x1 - x0) / 2.0, (y1 - y0) / 2.0), 0.0, 0.0);
    m.screen(&flat(RADAR.0 - 54.0, RADAR.1 - 54.0, RADAR.0 + 54.0, RADAR.1 + 54.0, 0.94), 54.0, 6.5);
    m.screen(&flat(112.0, 413.0, 243.0, 463.0, 1.0), 5.0, 4.5);
    m.screen(&flat(w - 158.0, 413.0, w - 10.0, 463.0, 1.0), 5.0, 4.5);

    // die Bildschirme der Mitte; im schmalen Bild ist nur für einen Platz
    let free = half - 254.0;
    let sky = Board::new(0.0, 439.0, 0.99, (34.0, 28.0), 0.0, 8.0);
    m.screen(&sky, 6.0, 5.0);
    let side = |s: f32| Board::new(s * 82.0, 441.0, 0.98, (33.0, 24.0), s * -14.0, 8.0);
    let (ship, arms) = if free > 118.0 { (Some(side(-1.0)), Some(side(1.0))) } else { (None, None) };
    for b in [&ship, &arms].into_iter().flatten() { m.screen(b, 4.0, 4.0); }

    // Warnleuchten rechts außen
    let lamps = flat(w - 112.0, 387.0, w - 14.0, 398.0, 1.04);
    m.screen(&lamps, 2.0, 2.2);

    // Tasten unter den Bildschirmen, Schrauben am Pult
    for i in 0..5 { m.stud(Board::new((i as f32 - 2.0) * 11.0, 476.5, 0.99, (0.0, 0.0), 0.0, 8.0), 1.7, 1.2, if i == 2 { LAMP } else { METAL }); }
    let out = if free > 118.0 { half - 262.0 + 128.0 } else { 0.0 };
    if free > 150.0 { for s in [-1.0, 1.0] { for i in 0..3 { m.stud(Board::new(s * (out / 2.0 + 58.0).min(126.0 + (free - 126.0) / 2.0), 428.0 + i as f32 * 13.0, 1.06, (0.0, 0.0), 0.0, 4.0), 3.2, 1.8, if i == 0 { LAMP } else { METAL }); } } }
    // die Zielanzeige auf der Hutze
    let lens = Board::new(0.0, 393.0, 1.10, (50.0, 6.2), 0.0, 20.0);
    m.screen(&lens, 2.5, 2.6);
    Cockpit { width: w, mesh: m.all, ship, sky, lens, arms, lamps, fresh: true }
}

static mut COCKPIT: Option<Cockpit> = None;
/// Verschiebung und Drehung in diesem Bild; ohne Cockpit keine.
static mut SHIFT: Option<[f32; 4]> = None;
static mut SWAY: [f32; 3] = [0.0; 3];
static mut LAST: (V3, f64) = ([0.0; 3], 0.0);

pub fn on() -> bool { super::on() && settings::modern_cockpit() }

/// An der Stelle, wo das Spiel sein Cockpit zeichnet.
pub unsafe extern "C" fn instead(a: usize, d: usize, b: usize, c: usize) -> usize {
    if settings::glow() { super::send(); render::glow(); }
    if !on() { return gp_call(at::COCKPIT(), a, d, b, c); }
    super::send();
    render::MUTED = true;
    let r = gp_call(at::COCKPIT(), a, d, b, c);
    super::send();
    render::MUTED = false;
    let began = seconds();
    draw();
    render::spend(2, began);
    r
}

/// Das Cockpit eilt der Nase etwas voraus, der Kopf kommt nach; Treffer rütteln daran.
unsafe fn sway(now: f64) -> [f32; 4] {
    let dt = ((now - LAST.1) as f32).max(0.0);
    let is = flight::attitude(rd(at::PLAYER()));
    let was = std::mem::replace(&mut LAST, (is, now)).0;
    let turned: V3 = std::array::from_fn(|i| (is[i] - was[i] + 540.0).rem_euclid(360.0) - 180.0);
    if dt > 0.5 || turned.iter().any(|t| t.abs() > 25.0) { SWAY = [0.0; 3]; } else {
        for i in 0..3 { SWAY[i] = ((SWAY[i] + turned[i] * 0.35) * (-dt * 5.0).exp()).clamp(-6.0, 6.0); }
    }
    let hit = (1.0 - (now - flight::HIT) as f32 / 0.5).clamp(0.0, 1.0);
    let shake = |hz: f64| (now * hz * std::f64::consts::TAU).sin() as f32 * hit * hit * 3.0;
    [(SWAY[0] + shake(13.0)) / FOCAL, (SWAY[1] * 0.8 + shake(17.0)) / FOCAL, 0.0, (SWAY[2] * 0.10).to_radians()]
}

/// Wo ein Ort des Modells im Bild erscheint.
fn seen(p: V3, s: [f32; 4], w: f32) -> P {
    let q = [p[0] + s[0], p[1] + s[1], p[2] + s[2]];
    let (sin, cos) = s[3].sin_cos();
    (w / 2.0 + (q[0] * cos + q[1] * sin) * FOCAL / q[2], 240.0 - (q[1] * cos - q[0] * sin) * FOCAL / q[2])
}

/// Was auf dem Pult liegt, geht mit ihm mit: alles, was seit `from` dazukam.
pub unsafe fn follow(s: &mut Sheet, from: (usize, usize)) {
    let Some(shift) = SHIFT else { return };
    let w = s.width;
    for v in s.flat[from.0..].iter_mut().chain(s.text[from.1..].iter_mut()) { (v.x, v.y) = seen(spot(v.x - w / 2.0, v.y, 1.0), shift, w); }
}
/// Für die Prüfung.
pub unsafe fn moved() -> [f32; 4] { LATEST }
static mut LATEST: [f32; 4] = [0.0; 4];
/// Nach dem Bild: im nächsten ist es vielleicht nicht mehr da.
pub unsafe fn over() { SHIFT = None; }

unsafe fn draw() {
    if rd::<usize>(at::PLAYER()) == 0 { return; }
    let (gw, gh) = ddraw::mode();
    let w = 480.0 * gw as f32 / gh.max(1) as f32;
    if COCKPIT.as_ref().is_none_or(|c| (c.width - w).abs() > 0.5) { COCKPIT = Some(build(w)); }
    let c = COCKPIT.as_mut().unwrap();
    let now = seconds();
    let shift = sway(now);
    let alarm = rd::<i32>(at::MISSILE()) != 0 || flight::SHOWN <= 0.25;
    let (tone, power) = if alarm { (RED, 0.35 + 0.65 * wave(2.0)) } else { (TINT, 0.8) };
    let part = |n: u32| (tone >> n & 255) as f32 / 255.0;
    // hud::TINT und die anderen Farben: Blau ist das unterste Byte
    let look = Look { width: w, focal: FOCAL, shift, light: [part(16), part(8), part(0), power], time: (now % 1000.0) as f32 };
    if !cabin::draw(c.fresh.then_some(&c.mesh[..]), &look) { return; }
    c.fresh = false;
    (SHIFT, LATEST) = (Some(shift), shift);

    let mut s = Sheet { flat: vec![], text: vec![], width: w };
    let mut show = |b: &Board, paint: unsafe fn(&mut Sheet, P)| {
        let mut own = Sheet { flat: vec![], text: vec![], width: w };
        paint(&mut own, b.half);
        let place = |v: Vertex| { let (x, y) = seen(b.at(v.x, v.y, -0.6), shift, w); Vertex { x, y, ..v } };
        s.flat.extend(own.flat.into_iter().map(place));
        s.text.extend(own.text.into_iter().map(place));
    };
    show(&c.sky, horizon);
    show(&c.lens, aim);
    show(&c.lamps, lamps);
    if let Some(b) = &c.ship { show(b, ship); }
    if let Some(b) = &c.arms { show(b, arms); }
    render::resume();
    s.draw();
    render::resume();
}

/// Was erfasst ist, sonst der Weg zum Auftrag: Richtung, Name, Zustand und Entfernung.
unsafe fn aim(s: &mut Sheet, half: P) {
    let (x, y) = (half.0 - 4.0, -4.6);
    let Some(f) = flight::focus() else {
        let none = tr("KEIN ZIEL");
        s.plain(none, -super::font::width(none) * 3.75, y, 7.5, color(mix(SOFT, 0x16202e, 0.35), 1.0));
        return;
    };
    s.arrow((-x + 3.0, 0.0), 3.6, f.turn, color(f.tone, 1.0));
    s.plain(f.name, -x + 10.0, y, 7.5, color(mix(f.tone, WHITE, 0.35), 1.0));
    let far = flight::far_text(f.far);
    s.plain(&far, x - super::font::width(&far) * 7.5, y, 7.5, color(WHITE, 1.0));
    if let Some(h) = f.health { s.bar(-x + 10.0, half.1 - 2.0, x * 2.0 - 10.0, 1.1, h, 0.0, if h > 0.3 { f.tone } else { RED }); }
}

/// Künstlicher Horizont.
unsafe fn horizon(s: &mut Sheet, half: P) {
    let [_, down, bank] = flight::attitude(rd(at::PLAYER()));
    let pitch = -down;
    let r = half.1 - 4.0;
    let per = r / 40.0;
    let (sin, cos) = bank.to_radians().sin_cos();
    // Koordinaten der Kugel: längs des Horizonts, darunter
    let ball = |x: f32, y: f32| (x * cos - y * sin, x * sin + y * cos);
    s.disc((0.0, 0.0), r, color(0x1d4f8c, 0.95), color(0x0d2546, 0.95));
    let d = (pitch * per).clamp(-r * 0.98, r * 0.98);
    let open = (d / r).acos();
    let n = 40;
    let ring = |i: i32| { let t = open * (i as f32 / n as f32 * 2.0 - 1.0); ball(r * t.sin(), r * t.cos()) };
    let mid = ball(0.0, d);
    for i in 0..n { s.wedge_of(mid, ring(i), ring(i + 1), color(0x2a2f38, 1.0), color(0x11141b, 1.0)); }
    let long = r * open.sin();
    s.line(ball(-long, d), ball(long, d), 0.7, color(WHITE, 0.95), color(WHITE, 0.95));
    for step in -8i32..=8 {
        if step == 0 { continue; }
        let y = d - step as f32 * 10.0 * per;
        let x: f32 = if step % 3 == 0 { 7.5 } else { 4.5 };
        if x.hypot(y) > r - 1.5 { continue; }
        s.line(ball(-x, y), ball(x, y), 0.45, color(WHITE, 0.6), color(WHITE, 0.6));
        // die Zahlen zeigen, wie steil es ist
        if step % 3 == 0 && (x + 4.0).hypot(y) < r - 3.0 { let p = ball(x + 4.0, y); s.word(&(step.abs() * 10).to_string(), p.0, p.1 - 2.8, 4.4, 0.5, color(WHITE, 0.85)); }
    }
    s.arc((0.0, 0.0), r, 0.0, 360.0, 0.9, color(TINT, 0.9), color(TINT, 0.9));
    for d in [-60.0, -45.0, -30.0, -15.0, 0.0, 15.0, 30.0, 45.0, 60.0] { s.line(around((0.0, 0.0), r - 2.6, d), around((0.0, 0.0), r, d), 0.6, color(WHITE, 0.7), color(WHITE, 0.7)); }
    s.arrow(around((0.0, 0.0), r - 4.6, bank), 2.4, bank, color(WHITE, 1.0));
    // die eigene Maschine
    for k in [-1.0, 1.0] { s.line((k * 4.0, 0.0), (k * 12.0, 0.0), 1.3, color(WARM, 1.0), color(WARM, 1.0)); s.line((k * 4.0, 0.0), (k * 4.0, 2.2), 1.3, color(WARM, 1.0), color(WARM, 1.0)); }
    s.disc((0.0, 0.0), 0.9, color(WARM, 1.0), color(WARM, 1.0));
    let sign = |v: f32| format!("{:+}°", v.round() as i32);
    s.plain(&sign(pitch), -half.0 + 1.5, half.1 - 9.0, 5.5, color(SOFT, 0.9));
    s.word(&sign(-bank), half.0 - 1.5, half.1 - 9.0, 5.5, 1.0, color(SOFT, 0.9));
}

/// Die eigene Maschine von oben, in der Farbe ihres Zustands, und der Schub beider Triebwerke.
unsafe fn ship(s: &mut Sheet, half: P) {
    let health = flight::SHOWN;
    let tone = flight::condition(health);
    let blink = if health <= 0.25 { 0.4 + 0.6 * wave(2.0) } else { 1.0 };
    let hit = (1.0 - (seconds() - flight::HIT) as f32 / 0.4).clamp(0.0, 1.0);
    let line = color(mix(tone, WHITE, 0.2 + hit * 0.8), blink);
    let fill = color(tone, (0.20 + hit * 0.6) * blink);
    s.plain(tr("SYSTEM"), -half.0 + 2.5, -half.1 + 1.0, 6.0, color(TINT, 0.95));
    let c = (0.0, 2.0);
    let shape = |s: &mut Sheet, p: &[P]| {
        for k in [-1.0, 1.0] {
            let q: Vec<P> = p.iter().map(|p| (c.0 + p.0 * k, c.1 + p.1)).collect();
            for i in 1..q.len() - 1 { s.wedge_of(q[0], q[i], q[i + 1], fill, fill); }
            for i in 0..q.len() - 1 { s.line(q[i], q[i + 1], 0.7, line, line); }
        }
    };
    // Rumpf mit langem Heck, gepfeilte Flügel, Triebwerk mit Ausleger, Leitwerk
    shape(s, &[(0.0, -19.0), (1.3, -17.0), (1.8, -11.0), (3.4, -6.0), (3.4, 3.0), (2.0, 7.0), (1.2, 15.0), (0.0, 16.0)]);
    shape(s, &[(3.4, -9.0), (12.5, -3.0), (12.5, 1.5), (3.4, 0.5)]);
    shape(s, &[(3.2, 3.0), (6.4, 3.6), (6.4, 6.4), (2.2, 6.4)]);
    shape(s, &[(6.4, 2.0), (7.4, 0.8), (9.6, 0.8), (10.4, 2.0), (10.0, 10.5), (6.8, 10.5), (6.4, 2.0)]);
    shape(s, &[(1.2, 12.5), (4.6, 15.0), (4.6, 17.0), (0.9, 15.8)]);
    s.line((c.0, c.1 - 13.0), (c.0, c.1 - 7.0), 1.5, color(WHITE, 0.7 * blink), color(TINT, 0.4 * blink));
    let push = (flight::PUSH / 100.0).clamp(-1.0, 1.2);
    if push > 0.02 {
        let hot = if push > 1.05 { WARM } else { TINT };
        let long = 9.0 * push * (0.85 + 0.15 * wave(9.0));
        for k in [-1.0, 1.0] { s.line((c.0 + k * 8.4, c.1 + 11.0), (c.0 + k * 8.4, c.1 + 11.0 + long.min(10.0)), 2.6, color(mix(hot, WHITE, 0.5), 0.95), color(hot, 0.0)); }
    }
    for k in [-1.0, 1.0] {
        let (x, high) = (k * (half.0 - 6.0), 28.0);
        let foot = half.1 - 5.0;
        s.line((x, foot), (x, foot - high), 3.0, color(0xffffff, 0.12), color(0xffffff, 0.12));
        let hot = if push < 0.0 { RED } else if push > 1.05 { WARM } else { TINT };
        let up = high * push.abs().min(1.0);
        if up > 0.3 { s.line((x, foot), (x, foot - up), 3.0, color(mix(hot, 0, 0.3), 0.95), color(mix(hot, WHITE, 0.2), 1.0)); }
    }
}

/// Warnleuchten: dunkel, bis es so weit ist.
unsafe fn lamps(s: &mut Sheet, half: P) {
    let state = rd::<u8>(rd::<usize>(at::PLAYER()) + flight::STATE);
    let load = rd::<i32>(at::BOMB()) != 0 || rd::<i32>(at::CRATE()) != 0;
    let wide = (half.0 * 2.0 - 2.0) / 4.0;
    for (i, (name, on, tone, blink)) in [(tr("RAKETE"), rd::<i32>(at::MISSILE()) != 0, RED, true), (tr("HÖHE"), state & 0x48 != 0, RED, true), (tr("BREMSE"), state & 4 != 0, TINT, false), (tr("LAST"), load, WARM, false)].into_iter().enumerate() {
        let x = -half.0 + 1.0 + i as f32 * wide;
        let a = if !on { 0.0 } else if blink { 0.35 + 0.65 * wave(3.0) } else { 0.9 };
        s.rect(x + 0.7, -half.1 + 1.6, wide - 1.4, half.1 * 2.0 - 3.2, color(mix(0x16202e, tone, a), 0.95));
        s.plain(name, x + wide / 2.0 - super::font::width(name) * 2.4, -3.5, 4.8, color(mix(0x5c6b80, WHITE, a), 1.0));
    }
}

/// Alle Waffen an Bord mit ihrem Vorrat.
unsafe fn arms(s: &mut Sheet, half: P) {
    let now = rd::<u8>(at::WEAPON()) as usize;
    let ammo: [i32; flight::WEAPONS] = rd(at::AMMO());
    s.plain(tr("WAFFEN"), -half.0 + 2.5, -half.1 + 1.0, 6.0, color(TINT, 0.95));
    let owned: Vec<usize> = (0..flight::WEAPONS).filter(|&k| ammo[k] != 0 || k == now).collect();
    let here = owned.iter().position(|&k| k == now).unwrap_or(0);
    let first = here.saturating_sub(2).min(owned.len().saturating_sub(4));
    for (n, &k) in owned.iter().skip(first).take(4).enumerate() {
        let y = -half.1 + 10.0 + n as f32 * 9.2;
        let part = if ammo[k] < 0 { 1.0 } else { ammo[k] as f32 / flight::MOST[k].max(ammo[k]).max(1) as f32 };
        let mine = k == now;
        let tone = if part < 0.2 { RED } else if mine { TINT } else { GREEN };
        if mine { s.rect(-half.0 + 1.0, y - 0.6, half.0 * 2.0 - 2.0, 8.8, color(TINT, 0.24)); s.rect(-half.0 + 1.0, y - 0.6, 1.0, 8.8, color(TINT, 1.0)); }
        let c = color(if mine { WHITE } else { SOFT }, if mine { 1.0 } else { 0.85 });
        s.plain(&flight::weapon_name(k), -half.0 + 3.5, y - 0.6, 5.2, c);
        s.word(&if ammo[k] < 0 { "∞".to_string() } else { ammo[k].to_string() }, half.0 - 2.5, y - 0.6, 5.2, 1.0, c);
        s.bar(-half.0 + 3.5, y + 6.2, half.0 * 2.0 - 6.0, 1.0, part, 0.0, tone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In jedem Bildformat liegen alle Teile vor dem Piloten, und das Pult deckt den unteren Rand ganz ab.
    #[test]
    fn fits() {
        for w in [640.0, 768.0, 853.3, 1120.0, 1706.0] {
            let c = build(w);
            assert!(c.mesh.iter().all(|v| v.p[2] > 0.5 && v.p[2] < 2.0 && v.p.iter().chain(&v.n).all(|x| x.is_finite())), "{w}");
            let x: Vec<f32> = c.mesh.iter().map(|v| seen(v.p, [0.0; 4], w).0).collect();
            assert!(x.iter().cloned().fold(f32::MAX, f32::min) < -20.0 && x.iter().cloned().fold(f32::MIN, f32::max) > w + 20.0, "{w}");
            assert_eq!(c.ship.is_some(), w > 750.0);
        }
    }
}
