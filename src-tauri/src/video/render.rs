//! Der Zeichner: die Dreiecke des Spiels über OpenGL 3.3 in voller Auflösung des Fensters.

use crate::{ddraw, gl::{self, *}, native::*, *};

/// Ein fertig projizierter Eckpunkt, wie ihn das Spiel liefert (D3DTLVERTEX).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Vertex { pub x: f32, pub y: f32, pub z: f32, pub rhw: f32, pub color: u32, pub extra: u32, pub u: f32, pub v: f32 }

/// Der Zustand von Direct3D, soweit wir ihn brauchen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct State { pub texture: usize, flat: bool, blend: bool, src: u32, dst: u32, mix: u32, mag: u32, min: u32, address: u32, fog: bool, fog_color: u32, specular: bool, perspective: bool }

impl State {
    pub const NEW: State = State { texture: 0, flat: false, blend: false, src: 2, dst: 1, mix: 2, mag: 1, min: 1, address: 1, fog: false, fog_color: 0, specular: false, perspective: true };

    pub fn set(&mut self, what: u32, v: u32) {
        match what {
            1 => self.texture = v as usize,
            3 => self.address = v,
            4 => self.perspective = v != 0,
            9 => self.flat = v == 1,
            17 => self.mag = v,
            18 => self.min = v,
            19 => match v { 12 => (self.src, self.dst) = (5, 6), 13 => (self.src, self.dst) = (6, 5), _ => self.src = v },
            20 => self.dst = v,
            21 => self.mix = v,
            27 => self.blend = v != 0,
            28 => self.fog = v != 0,
            29 => self.specular = v != 0,
            34 => self.fog_color = v,
            _ => {}
        }
    }
}

/// Ein Bild auf der Grafikkarte: Textur und der Rahmen, um hineinzuzeichnen.
#[derive(Clone, Copy, Default)]
pub struct Target { pub texture: u32, pub frame: u32 }

struct Gl {
    dc: H, rc: H,
    scene: u32, u_size: i32, u_mode: i32, u_fog: i32, u_warp: i32,
    copy: u32, u_adjust: i32,
    vertices: u32, cells: u32, array: u32, empty: u32,
    targets: [Target; 2],
    size: (i32, i32),
    small: (Target, i32, i32),
    layer: u32,
    drawing: Option<usize>,
    /// Kantenglättung in großen Fenstern: hier wird gezeichnet, mit vier Punkten je Bildpunkt. Rahmen, Speicher,
    /// Größe; für welches der beiden Bilder das gerade gilt und ob dort schon alles angekommen ist.
    multi: (u32, u32, (i32, i32)),
    owner: Option<usize>,
    dirty: bool,
    /// Seit begin() hat niemand etwas umgestellt.
    bound: bool,
    game: (i32, i32),
    aniso: bool,
    /// Bilder je Sekunde des Bildschirms.
    hz: i32,
}

static mut GL: Option<Gl> = None;
/// Was das Spiel gerade zeichnet, soll nicht zu sehen sein.
pub static mut MUTED: bool = false;
static mut FAILED: bool = false;
static mut FRAMES: u32 = 0;
static mut SINCE: i64 = 0;
/// Wohin die Zeit geht (GP_STATS): Texturen, Lesen vom Bild, Cockpit, Warten auf den Takt, Zeigen,
/// Dreiecke sammeln, Dreiecke zeichnen; in Sekunden.
pub static mut SPENT: [f64; 7] = [0.0; 7];
pub static mut TIMES: [u32; 7] = [0; 7];
pub unsafe fn spend(i: usize, since: f64) { SPENT[i] += seconds() - since; TIMES[i] += 1; }

const VERTEX: &str = "#version 330
layout(location=0) in vec4 p; layout(location=1) in vec4 c; layout(location=2) in vec4 s; layout(location=3) in vec2 t; layout(location=4) in vec4 b;
uniform vec2 size; uniform vec2 warp;
out vec4 color; out vec4 extra; flat out vec4 fcolor; flat out vec4 fextra; out vec2 uv; flat out vec4 cell;
void main() {
    float w = p.w > 0.0 && warp.x > 0.0 ? 1.0 / p.w : 1.0;
    gl_Position = vec4((p.x / size.x * 2.0 - 1.0) * w, (1.0 - p.y / size.y * 2.0) * w, 0.0, w);
    color = c; extra = s; fcolor = c; fextra = s; uv = t; cell = b;
}";
// mode: Textur ja/nein, Mischart, flach, Nebel (1), Glanz (2), Farbschlüssel ohne (4) und mit Mischung (8)
// cell: Zeichenfeld in einer Sammeltextur; daneben liegt anderes, das beim Glätten nicht hineinlaufen darf
const FRAGMENT: &str = "#version 330
in vec4 color; in vec4 extra; flat in vec4 fcolor; flat in vec4 fextra; in vec2 uv; flat in vec4 cell;
uniform sampler2D tex; uniform ivec4 mode; uniform vec4 fog;
out vec4 o;
void main() {
    vec4 c = mode.z != 0 ? fcolor : color;
    vec4 s = mode.z != 0 ? fextra : extra;
    if (mode.x != 0) {
        vec4 t = cell.z > cell.x ? textureLod(tex, clamp(uv, cell.xy, cell.zw), 0.0) : texture(tex, uv);
        if (mode.y == 1 || mode.y == 5 || mode.y == 7) c = t;
        else if (mode.y == 3) c = vec4(mix(c.rgb, t.rgb, t.a), c.a);
        else if (mode.y == 4) c = c * t;
        else if (mode.y == 8) c = vec4(c.rgb + t.rgb, c.a);
        else c = vec4(c.rgb * t.rgb, mode.x == 2 ? t.a : c.a);
        if ((mode.w & 4) != 0) c.a = t.a;
        if ((mode.w & 8) != 0) c.rgb *= t.a;
    }
    if ((mode.w & 2) != 0) c.rgb += s.rgb;
    if ((mode.w & 1) != 0) c.rgb = mix(fog.rgb, c.rgb, s.a);
    o = clamp(c, 0.0, 1.0);
}";
const COPY_V: &str = "#version 330
out vec2 uv;
void main() { uv = vec2(gl_VertexID & 1, gl_VertexID >> 1); gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0); }";
// adjust: Helligkeit, oben und unten vertauscht
const COPY_F: &str = "#version 330
in vec2 uv; uniform sampler2D tex; uniform vec2 adjust; out vec4 o;
void main() {
    vec4 c = texture(tex, adjust.y > 0.0 ? vec2(uv.x, 1.0 - uv.y) : uv);
    o = vec4(adjust.x == 1.0 ? c.rgb : pow(c.rgb, vec3(1.0 / adjust.x)), c.a);
}";

unsafe fn open() -> Result<Gl, String> {
    let dc = GetDC(game::WINDOW);
    let rc = gl::open(dc)?;
    let scene = program(VERTEX, FRAGMENT)?;
    let copy = program(COPY_V, COPY_F)?;
    let (vertices, cells) = (make(glGenBuffers), make(glGenBuffers));
    let (array, empty) = (make(glGenVertexArrays), make(glGenVertexArrays));
    glBindVertexArray(array);
    glBindBuffer(0x8892, vertices);
    for (i, (n, kind, norm, at)) in [(4, 0x1406, 0, 0), (0x80e1, 0x1401, 1, 16), (0x80e1, 0x1401, 1, 20), (2, 0x1406, 0, 24)].into_iter().enumerate() {
        glEnableVertexAttribArray(i as u32);
        glVertexAttribPointer(i as u32, n, kind, norm, 32, at);
    }
    glBindBuffer(0x8892, cells);
    glEnableVertexAttribArray(4);
    glVertexAttribPointer(4, 4, 0x1406, 0, 16, 0);
    glPixelStorei(0xd05, 1);
    glPixelStorei(0xcf5, 1);
    // der Treiber wartet im Fenster nicht verlässlich auf den Bildschirm: pace() übernimmt das
    interval(0);
    let hz = match GetDeviceCaps(dc, 116) { hz if hz < 30 => 60, hz => hz };
    log!("Bildschirm: {hz} Hz");
    MEASURE = env("GP_STATS").is_some();
    timeBeginPeriod(1);
    Ok(Gl {
        dc, rc, scene, copy, vertices, cells, array, empty,
        u_size: uniform(scene, c"size"), u_mode: uniform(scene, c"mode"), u_fog: uniform(scene, c"fog"), u_warp: uniform(scene, c"warp"), u_adjust: uniform(copy, c"adjust"),
        targets: [Target::default(); 2], size: (0, 0), small: (Target::default(), 0, 0), layer: texture(), drawing: None, multi: (make(glGenFramebuffers), make(glGenRenderbuffers), (0, 0)), owner: None, dirty: false, bound: false, game: (640, 480), aniso: true, hz,
    })
}

/// Der Zeichner, wenn dieser Thread zeichnen darf.
unsafe fn get() -> Option<&'static mut Gl> {
    if GL.is_none() {
        if FAILED || game::WINDOW == 0 { return None; }
        match open() {
            Ok(g) => GL = Some(g),
            Err(e) => { FAILED = true; start::fail(&e); return None; }
        }
    }
    let g = GL.as_mut()?;
    if wglGetCurrentContext() != g.rc && wglMakeCurrent(g.dc, g.rc) == 0 { return None; }
    flush();
    g.bound = false;
    Some(g)
}

pub unsafe fn picture(t: &mut Target, w: i32, h: i32) {
    if t.texture == 0 { *t = Target { texture: texture(), frame: make(glGenFramebuffers) }; }
    glBindTexture(0xde1, t.texture);
    glTexImage2D(0xde1, 0, 0x8058, w, h, 0, 0x1908, 0x1401, std::ptr::null());
    for (what, v) in [(0x2800, 0x2601), (0x2801, 0x2601), (0x2802, 0x812f), (0x2803, 0x812f)] { glTexParameteri(0xde1, what, v); }
    glBindFramebuffer(0x8d40, t.frame);
    glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, t.texture, 0);
}

/// Bis zu dieser Breite zeichnen wir doppelt so fein; darüber wäre es zu viel, und wir glätten nur die Kanten.
pub static mut DOUBLE: i32 = 2200;

impl Gl {
    /// Die Auflösung, in der wir zeichnen: die des Fensters, doppelt, solange es sinnvoll ist.
    unsafe fn wanted(&self) -> (i32, i32) {
        if settings::original() { return ddraw::mode(); }
        let p = window::picture();
        let k = if settings::double() && p.w() <= DOUBLE { 2 } else { 1 };
        ((p.w() * k).max(64), (p.h() * k).max(48))
    }

    /// Passt die beiden Bilder an die Fenstergröße an, der Inhalt bleibt.
    unsafe fn resize(&mut self) {
        let size = self.wanted();
        let fine = settings::double() && window::picture().w() > DOUBLE;
        if size == self.size && fine == (self.multi.2 == size) { return; }
        self.settle();
        self.owner = None;
        self.multi.2 = if fine { size } else { (0, 0) };
        glBindFramebuffer(0x8d40, self.multi.0);
        glBindRenderbuffer(0x8d41, self.multi.1);
        // ausgeschaltet bleibt ein winziger Rest
        glRenderbufferStorageMultisample(0x8d41, 4, 0x8058, if fine { size.0 } else { 4 }, if fine { size.1 } else { 4 });
        glFramebufferRenderbuffer(0x8d40, 0x8ce0, 0x8d41, self.multi.1);
        for i in 0..2 {
            let mut new = Target::default();
            picture(&mut new, size.0, size.1);
            glClearColor(0.0, 0.0, 0.0, 1.0);
            glDisable(0xc11);
            glClear(0x4000);
            let old = self.targets[i];
            if old.texture != 0 {
                glBindFramebuffer(0x8ca8, old.frame);
                glBlitFramebuffer(0, 0, self.size.0, self.size.1, 0, 0, size.0, size.1, 0x4000, 0x2601);
                glDeleteFramebuffers(1, &old.frame);
                glDeleteTextures(1, &old.texture);
            }
            self.targets[i] = new;
        }
        log!("Bild: {}x{}{} für {:?}", size.0, size.1, if fine { ", Kanten geglättet" } else { "" }, ddraw::mode());
        self.size = size;
        self.drawing = None;
        cabin::prepare();
        polish::prepare();
    }

    unsafe fn target(&mut self, i: usize) { self.aim(i, true); }

    /// Ab jetzt in dieses Bild; `keep`: was schon darauf ist, wird noch gebraucht.
    unsafe fn aim(&mut self, i: usize, keep: bool) {
        self.resize();
        let (i, (w, h)) = (i & 1, self.size);
        let mut frame = self.targets[i].frame;
        if self.multi.2 == self.size {
            if self.owner != Some(i) {
                if self.owner.is_some() { self.settle(); }
                if keep {
                    glDisable(0xc11);
                    glBindFramebuffer(0x8ca8, frame);
                    glBindFramebuffer(0x8ca9, self.multi.0);
                    glBlitFramebuffer(0, 0, w, h, 0, 0, w, h, 0x4000, 0x2600);
                }
                self.owner = Some(i);
            }
            self.dirty = true;
            frame = self.multi.0;
        }
        glBindFramebuffer(0x8d40, frame);
        glViewport(0, 0, w, h);
    }

    /// Bringt das mit geglätteten Kanten Gezeichnete in sein Bild. Nötig, bevor jemand daraus liest.
    unsafe fn settle(&mut self) {
        let Some(i) = self.owner.filter(|_| std::mem::take(&mut self.dirty)) else { return };
        let (w, h) = self.size;
        self.bound = false;
        glDisable(0xc11);
        glBindFramebuffer(0x8ca8, self.multi.0);
        glBindFramebuffer(0x8ca9, self.targets[i].frame);
        glBlitFramebuffer(0, 0, w, h, 0, 0, w, h, 0x4000, 0x2600);
    }

    /// Ein Bild über die ganze Fläche.
    unsafe fn cover(&self, texture: u32, brightness: f32, flip: bool) {
        glUseProgram(self.copy);
        glUniform2f(self.u_adjust, brightness, flip as i32 as f32);
        glBindVertexArray(self.empty);
        glBindTexture(0xde1, texture);
        glDrawArrays(5, 0, 4);
    }
}

/// Neuer Bildmodus: beide Bilder beginnen schwarz.
pub unsafe fn reset() {
    let Some(g) = get() else { return };
    for i in 0..2 {
        g.target(i);
        glDisable(0xc11);
        glClearColor(0.0, 0.0, 0.0, 1.0);
        glClear(0x4000);
    }
}

/// Eine Textur, die nicht mehr gebraucht wird.
pub unsafe fn forget(texture: u32) {
    if texture != 0 && get().is_some() { glDeleteTextures(1, &texture); }
}

/// Füllt ein Bild; `part`: nur dieses Rechteck einer Fläche dieser Größe.
pub unsafe fn clear(i: usize, color: u32, part: Option<(Rect, i32, i32)>) {
    let Some(g) = get() else { return };
    g.aim(i, part.is_some());
    g.drawing = None;
    if part.is_none() { FRESH = true; }
    if let Some((r, w, h)) = part {
        let (sx, sy) = (g.size.0 as f32 / w as f32, g.size.1 as f32 / h as f32);
        glEnable(0xc11);
        glScissor((r.l as f32 * sx) as i32, ((h - r.b) as f32 * sy) as i32, (r.w() as f32 * sx).ceil() as i32, (r.h() as f32 * sy).ceil() as i32);
    } else {
        glDisable(0xc11);
    }
    let c = |n: u32| (color >> n & 255) as f32 / 255.0;
    glClearColor(c(0), c(8), c(16), 1.0);
    glClear(0x4000);
    glDisable(0xc11);
}

/// Ab jetzt in dieses Bild zeichnen, Koordinaten in w x h.
pub unsafe fn begin(i: usize, w: i32, h: i32) {
    // das Spiel beginnt je Bild sehr oft neu
    if GL.as_ref().is_some_and(|g| g.bound && g.drawing == Some(i) && g.game == (w, h)) { return; }
    let Some(g) = get() else { return };
    g.target(i);
    g.drawing = Some(i);
    g.game = (w, h);
    glUseProgram(g.scene);
    glUniform2f(g.u_size, w as f32, h as f32);
    glBindVertexArray(g.array);
    glBindBuffer(0x8892, g.vertices);
    glDisable(0xb44);
    glDisable(0xb71);
    g.bound = true;
}

/// Was außerhalb einer Szene gezeichnet wurde, ist fertig.
pub unsafe fn begun() {
    flush();
    if let Some(g) = GL.as_mut() { g.drawing = None; }
}

/// Eine Linie als schmales Rechteck, einen Bildpunkt des Spiels breit.
pub unsafe fn line(out: &mut Vec<Vertex>, a: Vertex, b: Vertex) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let n = (dx * dx + dy * dy).sqrt();
    let (dx, dy) = if n < 0.01 { (0.5, 0.0) } else { (dx / n * 0.5, dy / n * 0.5) };
    // Mitte des Bildpunkts, an beiden Enden einen halben länger
    let at = |v: Vertex, along: f32, side: f32| Vertex { x: v.x + 0.5 + dx * along - dy * side, y: v.y + 0.5 + dy * along + dx * side, ..v };
    let c = [at(a, -1.0, -1.0), at(b, 1.0, -1.0), at(a, -1.0, 1.0), at(b, 1.0, 1.0)];
    out.extend([c[0], c[1], c[2], c[1], c[3], c[2]]);
}

fn factor(v: u32) -> u32 {
    // D3DBLEND 1 bis 11
    [1, 0, 1, 0x300, 0x301, 0x302, 0x303, 0x304, 0x305, 0x306, 0x307, 0x308][v.min(11) as usize]
}

/// Zeichnet Dreiecke mit diesem Zustand.
pub unsafe fn draw(s: &State, v: &[Vertex]) {
    if v.is_empty() || MUTED { return; }
    if front::on() {
        // von den Menüseiten des Spiels bleibt nur, was räumlich ist: die Modelle der Waffen
        if v.iter().all(|p| p.rhw > 0.9) { return; }
        let wide = front::width() as f32;
        let moved: Vec<Vertex> = v.iter().map(|p| Vertex { x: p.x + (wide - 640.0) / 2.0, ..*p }).collect();
        return triangles(s, &moved, Some((wide, 480.0)));
    }
    triangles(s, v, None);
}

/// Ein aufgeschobener Befehl: Zustand, Textur, ihre Art (0 ohne, 1, 2 mit Deckkraft), Farbschlüssel, Größe des Bildes und seine Eckpunkte.
struct Order { state: State, texture: u32, textured: i32, keyed: i32, size: (f32, f32), first: usize, n: usize }
static mut ORDERS: Vec<Order> = vec![];
static mut QUEUE: Vec<Vertex> = vec![];
static mut CELLS: Vec<[f32; 4]> = vec![];

/// Merkt sich Dreiecke. Das Spiel liefert sie in tausend kleinen Stücken; einzeln zur Grafikkarte
/// geschickt kosten die Aufrufe weit mehr Zeit als das Zeichnen.
unsafe fn triangles(s: &State, v: &[Vertex], size: Option<(f32, f32)>) {
    let began = seconds();
    let Some(g) = GL.as_mut() else { return };
    if g.drawing.is_none() { return; }
    if testing::PICK.is_some() { testing::pick(s, v); }
    let (mut textured, mut key, mut texture) = (0, None, 0);
    if s.texture != 0 { (textured, key, texture) = bind(g, s); }
    // Direct3D lässt Punkte in der Schlüsselfarbe immer aus, auch ohne Mischung
    let keyed = match key { None => 0, Some(_) if !s.blend => 4, Some(_) if s.src != 5 => 8, _ => 0 };
    let size = size.unwrap_or((g.game.0 as f32, g.game.1 as f32));
    let first = QUEUE.len();
    QUEUE.extend_from_slice(v);
    cells(&mut CELLS, v, key);
    match ORDERS.last_mut() {
        Some(o) if o.state == *s && (o.texture, o.textured, o.keyed, o.size) == (texture, textured, keyed, size) => o.n += v.len(),
        _ => ORDERS.push(Order { state: *s, texture, textured, keyed, size, first, n: v.len() }),
    }
    spend(5, began);
}

/// Zeichnet alles Aufgeschobene in einem Zug. Nötig, bevor irgendetwas anderes die Grafikkarte benutzt.
unsafe fn flush() {
    if ORDERS.is_empty() { return; }
    let began = seconds();
    if let Some(g) = GL.as_ref().filter(|g| g.drawing.is_some()) {
        glUseProgram(g.scene);
        glBindVertexArray(g.array);
        g.upload(&QUEUE, &CELLS);
        let mut last: Option<&Order> = None;
        for o in &ORDERS {
            let s = &o.state;
            if last.is_none_or(|l| l.size != o.size) { glUniform2f(g.u_size, o.size.0, o.size.1); }
            if o.texture != 0 && last.is_none_or(|l| (l.texture, l.state.address, l.state.min, l.state.mag) != (o.texture, s.address, s.min, s.mag)) { look(o.texture, s); }
            let blend = |o: &Order| if o.keyed == 4 { Some((0x302, 0x303)) } else if o.state.blend { Some((factor(o.state.src), factor(o.state.dst))) } else { None };
            if last.is_none_or(|l| blend(l) != blend(o)) {
                match blend(o) { Some((a, b)) => { glEnable(0xbe2); glBlendFunc(a, b); } None => glDisable(0xbe2) }
            }
            let mode = |o: &Order| (o.textured, o.state.mix as i32, o.state.flat as i32, o.state.fog as i32 | (o.state.specular as i32) << 1 | o.keyed);
            if last.is_none_or(|l| mode(l) != mode(o)) { let m = mode(o); glUniform4i(g.u_mode, m.0, m.1, m.2, m.3); }
            if last.is_none_or(|l| l.state.fog_color != s.fog_color) {
                let c = |n: u32| (s.fog_color >> n & 255) as f32 / 255.0;
                glUniform4f(g.u_fog, c(16), c(8), c(0), 1.0);
            }
            if last.is_none_or(|l| l.state.perspective != s.perspective) { glUniform2f(g.u_warp, s.perspective as i32 as f32, 0.0); }
            glDrawArrays(4, o.first as i32, o.n as i32);
            last = Some(o);
        }
        TIMES[6] += ORDERS.len() as u32 - 1;
    }
    ORDERS.clear();
    QUEUE.clear();
    CELLS.clear();
    spend(6, began);
}

/// Das Zeichenfeld eines Dreiecks, das flach zum Bildschirm liegt und einen rechteckigen Ausschnitt zeigt.
fn cell(t: &[Vertex], (w, h): (f32, f32)) -> [f32; 4] {
    let side = |f: fn(&Vertex) -> f32| {
        let (a, b) = t.iter().map(f).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        (a, b, t.iter().all(|p| (f(p) - a).abs() < 1e-5 || (f(p) - b).abs() < 1e-5))
    };
    let (u, v) = (side(|p| p.u), side(|p| p.v));
    let flat = t[0].rhw == t[1].rhw && t[0].rhw == t[2].rhw && side(|p| p.x).2 && side(|p| p.y).2;
    if !flat || !u.2 || !v.2 || u.0 < 0.0 || v.0 < 0.0 || u.1 > 1.001 || v.1 > 1.001 { return [0.0; 4]; }
    // von der Mitte des ersten bis zur Mitte des letzten Texturpunkts; der Rand ist oft um Bruchteile verschoben
    let range = |a: f32, b: f32, n: f32| { let (a, b) = ((a * n + 0.2).floor() + 0.5, (b * n - 0.2).ceil() - 0.5); (a / n, b.max(a + 0.01) / n) };
    let ((a, c), (b, d)) = (range(u.0, u.1, w), range(v.0, v.1, h));
    [a, b, c, d]
}

/// Hängt für jeden Eckpunkt sein Zeichenfeld an; `size` nur bei Texturen mit Farbschlüssel.
fn cells(to: &mut Vec<[f32; 4]>, v: &[Vertex], size: Option<(f32, f32)>) {
    match size {
        Some(size) if settings::filter() => for t in v.chunks(3) { let c = if t.len() == 3 { cell(t, size) } else { [0.0; 4] }; to.extend(t.iter().map(|_| c)); },
        _ => to.resize(to.len() + v.len(), [0.0; 4]),
    }
}

impl Gl {
    /// Eckpunkte und ihre Zeichenfelder auf die Grafikkarte.
    unsafe fn upload(&self, v: &[Vertex], cells: &[[f32; 4]]) {
        glBindBuffer(0x8892, self.cells);
        glBufferData(0x8892, size_of_val(cells) as isize, cells.as_ptr().cast(), 0x88e0);
        glBindBuffer(0x8892, self.vertices);
        glBufferData(0x8892, size_of_val(v) as isize, v.as_ptr().cast(), 0x88e0);
    }
}

/// Die Textur des Zustands, bei Bedarf neu geladen; liefert 0 ohne, 1 ohne Deckkraft, 2 mit, bei einem Farbschlüssel ihre Größe, und ihre Nummer.
unsafe fn bind(g: &mut Gl, s: &State) -> (i32, Option<(f32, f32)>, u32) {
    let t = ddraw::get(s.texture);
    if t.is_null() { return (0, None, 0); }
    let t = &mut *t;
    // dazu, wie sie aufbereitet ist: das lässt sich im Spiel umstellen
    let made = t.version << 2 | (settings::sharp() as u32) << 1 | settings::filter() as u32;
    if t.texture.1 != made {
        // Aufgeschobenes braucht noch den alten Inhalt
        if ORDERS.iter().any(|o| o.texture == t.texture.0) { flush(); }
        let began = seconds();
        if t.texture.0 == 0 { t.texture.0 = texture(); }
        t.texture.1 = made;
        let mut px = t.colors();
        if t.format.mask[3] != 0 || t.key.is_some() { bleed(&mut px, t.w as usize, t.h as usize); }
        let sharp = settings::sharp();
        glBindTexture(0xde1, if sharp { g.layer } else { t.texture.0 });
        glTexImage2D(0xde1, 0, 0x8058, t.w, t.h, 0, 0x1908, 0x1401, px.as_ptr());
        if sharp {
            if !polish::sharpen(g.layer, t.texture.0, t.w, t.h, s.address == 3) {
                glBindTexture(0xde1, t.texture.0);
                glTexImage2D(0xde1, 0, 0x8058, t.w, t.h, 0, 0x1908, 0x1401, px.as_ptr());
            }
            // zurück zum begonnenen Bild
            if let Some(i) = g.drawing { g.target(i); }
            glUseProgram(g.scene);
            glBindVertexArray(g.array);
            glBindTexture(0xde1, t.texture.0);
        }
        if settings::filter() {
            glGenerateMipmap(0xde1);
            if g.aniso { glTexParameteri(0xde1, 0x84fe, 8); }
        }
        LOADED += 1;
        spend(0, began);
    }
    (if t.format.mask[3] != 0 || t.key.is_some() { 2 } else { 1 }, t.key.map(|_| (t.w as f32, t.h as f32)), t.texture.0)
}

/// Wählt die Textur mit Glättung und Rand dieses Zustands.
unsafe fn look(texture: u32, s: &State) {
    glBindTexture(0xde1, texture);
    let fine = settings::filter();
    let wrap = match s.address { 2 => 0x8370, 3 => 0x812f, _ => 0x2901 };
    let smooth = |f: u32| matches!(f, 2 | 4 | 6);
    let min = if fine { 0x2703 } else if smooth(s.min) { 0x2601 } else { 0x2600 };
    let mag = if fine || smooth(s.mag) { 0x2601 } else { 0x2600 };
    for (what, v) in [(0x2801, min), (0x2800, mag), (0x2802, wrap), (0x2803, wrap)] { glTexParameteri(0xde1, what, v); }
}

/// Durchsichtige Punkte bekommen die Farbe ihrer Nachbarn: sonst entsteht beim Glätten ein dunkler Rand.
fn bleed(px: &mut [u32], w: usize, h: usize) {
    let old = px.to_vec();
    for y in 0..h {
        for x in 0..w {
            if old[y * w + x] >> 24 != 0 { continue; }
            let (mut c, mut n) = ([0u32; 3], 0);
            for (dx, dy) in [(1, 0), (w - 1, 0), (0, 1), (0, h - 1), (1, 1), (w - 1, 1), (1, h - 1), (w - 1, h - 1)] {
                let p = old[(y + dy) % h * w + (x + dx) % w];
                if p >> 24 != 0 { n += 1; for k in 0..3 { c[k] += p >> (8 * k) & 255; } }
            }
            if n > 0 { px[y * w + x] = c[0] / n | (c[1] / n) << 8 | (c[2] / n) << 16; }
        }
    }
}

/// Liest ein Bild in der Auflösung des Spiels, 16 Bit (565), oberste Zeile zuerst.
pub unsafe fn read(i: usize, w: i32, h: i32) -> Vec<u16> {
    let began = seconds();
    let mut o = vec![0u16; (w * h) as usize];
    let Some(g) = get() else { return o };
    g.resize();
    g.settle();
    if (g.small.1, g.small.2) != (w, h) {
        picture(&mut g.small.0, w, h);
        (g.small.1, g.small.2) = (w, h);
    }
    glBindFramebuffer(0x8ca8, g.targets[i & 1].frame);
    glBindFramebuffer(0x8ca9, g.small.0.frame);
    glDisable(0xc11);
    glBlitFramebuffer(0, 0, g.size.0, g.size.1, 0, 0, w, h, 0x4000, 0x2601);
    glBindFramebuffer(0x8ca8, g.small.0.frame);
    let mut up = o.clone();
    glReadPixels(0, 0, w, h, 0x1907, 0x8363, up.as_mut_ptr().cast());
    for (a, b) in o.chunks_mut(w as usize).zip(up.chunks(w as usize).rev()) { a.copy_from_slice(b); }
    g.drawing = None;
    spend(1, began);
    o
}

/// Legt die geänderten Punkte (R, G, B, A; ungeändert 0) eines Bildes in der Auflösung des Spiels darüber.
pub unsafe fn overlay(i: usize, px: &[u32], w: i32, h: i32) {
    if testing::PICK.is_some() { log!("Darübergelegt: {w}x{h}, {} Punkte", px.iter().filter(|p| **p != 0).count()); }
    let Some(g) = get() else { return };
    g.target(i);
    g.drawing = None;
    glBindTexture(0xde1, g.layer);
    glTexImage2D(0xde1, 0, 0x8058, w, h, 0, 0x1908, 0x1401, px.as_ptr());
    for (what, v) in [(0x2800, 0x2601), (0x2801, 0x2601), (0x2802, 0x812f), (0x2803, 0x812f)] { glTexParameteri(0xde1, what, v); }
    glEnable(0xbe2);
    glBlendFunc(1, 0x303);
    g.cover(g.layer, 1.0, true);
}

/// Ein ganzes Bild (R, G, B) als Textur; `t`: die vorige, 0 beim ersten Mal.
pub unsafe fn upload_picture(t: u32, px: &[u32], w: i32, h: i32) -> u32 {
    let t = if t == 0 { texture() } else { t };
    glBindTexture(0xde1, t);
    glTexImage2D(0xde1, 0, 0x8051, w, h, 0, 0x1908, 0x1401, px.as_ptr());
    for (what, v) in [(0x2800, 0x2601), (0x2801, 0x2601), (0x2802, 0x812f), (0x2803, 0x812f)] { glTexParameteri(0xde1, what, v); }
    t
}

/// Unsere eigenen Flächen über das begonnene Bild, Koordinaten in w x h; `tex` 0: ohne Textur.
pub unsafe fn quads(tex: u32, v: &[Vertex], w: f32, h: f32) {
    flush();
    let Some(g) = GL.as_mut().filter(|_| !v.is_empty()) else { return };
    glUniform2f(g.u_size, w, h);
    glEnable(0xbe2);
    glBlendFunc(0x302, 0x303);
    glUniform4i(g.u_mode, if tex != 0 { 2 } else { 0 }, 4, 0, 0);
    glUniform2f(g.u_warp, 0.0, 0.0);
    if tex != 0 { glBindTexture(0xde1, tex); }
    g.upload(v, &vec![[0.0; 4]; v.len()]);
    glDrawArrays(4, 0, v.len() as i32);
}

/// Das Bild, in das gerade gezeichnet wird.
pub struct Stage { pub frame: u32, pub size: (i32, i32), pub double: bool }
pub unsafe fn stage() -> Option<Stage> {
    flush();
    let g = GL.as_mut()?;
    g.settle();
    g.bound = false;
    g.drawing.map(|i| Stage { frame: g.targets[i & 1].frame, size: g.size, double: g.size.0 > window::picture().w() * 3 / 2 })
}
/// Zeichnet weiter am begonnenen Bild, nachdem andere etwas umgestellt haben.
pub unsafe fn resume() {
    let Some(g) = GL.as_mut() else { return };
    g.bound = false;
    if let Some(i) = g.drawing { begin(i, g.game.0, g.game.1); }
}
/// Legt ein Bild gleicher Größe mit seiner Deckkraft über das begonnene.
pub unsafe fn lay(texture: u32) {
    resume();
    let Some(g) = GL.as_ref() else { return };
    glEnable(0xbe2);
    glBlendFunc(1, 0x303);
    g.cover(texture, 1.0, false);
    resume();
}

/// Eine quadratische Texturebene aus R, G, B, A.
pub unsafe fn page(px: &[u32], side: i32) -> u32 {
    let t = texture();
    glBindTexture(0xde1, t);
    glTexImage2D(0xde1, 0, 0x8058, side, side, 0, 0x1908, 0x1401, px.as_ptr());
    glGenerateMipmap(0xde1);
    for (what, v) in [(0x2801, 0x2703), (0x2800, 0x2601), (0x2802, 0x812f), (0x2803, 0x812f)] { glTexParameteri(0xde1, what, v); }
    t
}

/// Das gezeigte Bild in der Größe des Fensters (BGRA, unterste Zeile zuerst).
pub unsafe fn snapshot() -> Option<(Vec<u32>, i32, i32)> {
    let i = ddraw::shown()?;
    let g = get()?;
    g.resize();
    g.settle();
    let p = window::picture();
    let (w, h) = (p.w(), p.h());
    let mut t = Target::default();
    picture(&mut t, w, h);
    glDisable(0xc11);
    glBindFramebuffer(0x8ca8, g.targets[i & 1].frame);
    glBindFramebuffer(0x8ca9, t.frame);
    glBlitFramebuffer(0, 0, g.size.0, g.size.1, 0, 0, w, h, 0x4000, 0x2601);
    glBindFramebuffer(0x8ca8, t.frame);
    let mut px = vec![0u32; (w * h) as usize];
    glReadPixels(0, 0, w, h, 0x80e1, 0x1401, px.as_mut_ptr());
    glDeleteFramebuffers(1, &t.frame);
    glDeleteTextures(1, &t.texture);
    g.drawing = None;
    Some((px, w, h))
}

/// Das Bild wurde neu begonnen und leuchtet noch nicht.
static mut FRESH: bool = false;

/// Lässt leuchten, was bis jetzt gezeichnet ist: die Welt, bevor Cockpit und HUD darüberkommen.
pub unsafe fn glow() {
    if !settings::glow() || hud::MENUS || at::film() || !std::mem::take(&mut FRESH) { return; }
    flush();
    let Some(g) = GL.as_mut() else { return };
    let Some(i) = g.drawing else { return };
    g.target(i);
    g.settle();
    g.dirty = g.owner.is_some();
    polish::glow(g.targets[i & 1].texture, if g.owner.is_some() { g.multi.0 } else { g.targets[i & 1].frame }, g.size.0, g.size.1);
    resume();
}

/// Zeigt ein neues Bild des Spiels, mit unserem HUD darauf.
pub unsafe fn finish(i: usize) {
    if hud::MENUS && !overlay::open() { pad::menus(); }
    if hud::MENUS { front::frame(); }
    if front::on() {
        begin(i, front::width(), 480);
        front::draw();
        present(i);
        return;
    }
    let (w, h) = ddraw::mode();
    if FRESH && settings::glow() && !hud::MENUS { begin(i, w, h); glow(); }
    if let Some(sheet) = hud::build(w as f32 / h.max(1) as f32) {
        begin(i, w, h);
        sheet.draw();
    }
    present(i);
}

/// Zeigt ein Bild im Fenster.
pub unsafe fn present(i: usize) {
    let Some(g) = get() else { return };
    g.resize();
    g.settle();
    g.drawing = None;
    let (c, p) = (client(game::WINDOW), window::picture());
    if c.b <= 0 || c.r <= 0 { return; }
    glBindFramebuffer(0x8d40, 0);
    glDisable(0xbe2);
    glDisable(0xc11);
    glViewport(0, 0, c.r, c.b);
    glClearColor(0.0, 0.0, 0.0, 1.0);
    glClear(0x4000);
    glViewport(p.l, c.b - p.b, p.w(), p.h());
    let t = g.targets[i & 1].texture;
    // im Original grobe Bildpunkte, sonst weich
    g.cover(t, settings::brightness(), false);
    if testing::due() {
        let mut px = vec![0u32; (c.r * c.b) as usize];
        glReadPixels(0, 0, c.r, c.b, 0x80e1, 0x1401, px.as_mut_ptr());
        testing::save("bild", &px, c.r, c.b, true);
    }
    testing::frame();
    let began = seconds();
    pace();
    spend(3, began);
    let began = seconds();
    SwapBuffers(g.dc);
    clock();
    spend(4, began);
    slow();
    count();
}

/// Ein einzelnes langsames Bild ins Log (GP_STATS=2): wo seine Zeit blieb.
unsafe fn slow() {
    static mut BEFORE: (f64, [f64; 7], [u32; 7]) = (0.0, [0.0; 7], [0; 7]);
    let now = seconds();
    let long = now - BEFORE.0;
    if long > 0.03 && env("GP_STATS").is_some_and(|v| v == "2") {
        let part: Vec<String> = ["Texturen", "Lesen", "Cockpit", "Takt", "Zeigen", "Sammeln", "Zeichnen"].iter().enumerate().map(|(i, n)| format!("{n} {:.1}/{}", (SPENT[i] - BEFORE.1[i]) * 1000.0, TIMES[i] - BEFORE.2[i])).collect();
        log!("Langsam: {:.1} ms, davon {}", long * 1000.0, part.join(", "));
    }
    BEFORE = (now, SPENT, TIMES);
}

/// Zeit der Grafikkarte für ein Bild in Millisekunden, Summe und Anzahl (GP_STATS).
static mut CARD: (f64, u32) = (0.0, 0);
/// Misst sie; das Ergebnis kommt ein paar Bilder später.
unsafe fn clock() {
    static mut QUERIES: [u32; 6] = [0; 6];
    static mut N: usize = 0;
    if !MEASURE { return; }
    if QUERIES[0] == 0 { glGenQueries(6, QUERIES.as_mut_ptr()); } else { glEndQuery(0x88bf); }
    N += 1;
    let q = QUERIES[N % 6];
    if N > 6 {
        let mut ns = 0;
        glGetQueryObjectuiv(q, 0x8866, &mut ns);
        CARD = (CARD.0 + ns as f64 / 1e6, CARD.1 + 1);
    }
    glBeginQuery(0x88bf, q);
}
static mut MEASURE: bool = false;
/// Geladene Texturen seit Beginn.
static mut LOADED: u32 = 0;

/// So viele Bilder je Sekunde sollen es sein.
pub unsafe fn rate() -> i32 {
    let limit = settings::frame_rate() as i32;
    if limit > 0 { limit } else { GL.as_ref().map_or(60, |g| g.hz) }
}

/// Wartet, bis das nächste Bild fällig ist.
unsafe fn pace() {
    static mut NEXT: i64 = 0;
    let mut per = 0;
    QueryPerformanceFrequency(&mut per);
    let step = per / rate().max(10) as i64;
    let mut now = ticks();
    // zu spät: nicht aufholen, sonst ruckelt es
    if NEXT < now - step || NEXT > now + 2 * step { NEXT = now; }
    while now < NEXT {
        if (NEXT - now) * 1000 / per > 1 { std::thread::sleep(std::time::Duration::from_millis(1)); } else { std::hint::spin_loop(); }
        now = ticks();
    }
    NEXT += step;
}

/// Bilder je Sekunde ins Log (GP_STATS=1).
unsafe fn count() {
    FRAMES += 1;
    let now = now_ms();
    if now - SINCE < 2000 { return; }
    if env("GP_STATS").is_some() && SINCE != 0 {
        static mut BEFORE: ([f64; 7], [u32; 7]) = ([0.0; 7], [0; 7]);
        let n = FRAMES as f64;
        let each = |i: usize| ((SPENT[i] - BEFORE.0[i]) * 1000.0 / n, (TIMES[i] - BEFORE.1[i]) as f64 / n);
        log!("Je Bild: Sammeln {:.1} ms/{:.0}, Zeichnen {:.1} ms/{:.0}, Texturen {:.1} ms, Cockpit {:.1} ms, Takt {:.1} ms, Zeigen {:.1} ms", each(5).0, each(5).1, each(6).0, each(6).1, each(0).0, each(2).0, each(3).0, each(4).0);
        BEFORE = (SPENT, TIMES);
        log!("Grafikkarte {:.2} ms je Bild, {} Texturen geladen", CARD.0 / CARD.1.max(1) as f64, LOADED);
        CARD = (0.0, 0);
        log!("{:.1} Bilder je Sekunde, {} Dreiecke je Bild", FRAMES as f64 * 1000.0 / (now - SINCE) as f64, d3d::TRIANGLES / FRAMES as usize);
    }
    (FRAMES, SINCE, d3d::TRIANGLES) = (0, now, 0);
}
