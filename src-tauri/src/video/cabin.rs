//! Zeichnet unser Cockpit: ein eigenes 3D-Modell mit Tiefe und Licht über das Bild des Spiels. Beleuchtet
//! wird es von dem, was vor der Scheibe zu sehen ist: das fertige Bild der Stadt dient, stark verkleinert,
//! als Umgebung für Licht und Spiegelungen.

use crate::{gl::{self, *}, render, settings};

/// Ein Eckpunkt: Ort und Normale im Blick (x rechts, y oben, z voraus); Stoff, Schein der Leuchtkanten,
/// Abdunklung, Lage längs der Kante.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Point { pub p: [f32; 3], pub n: [f32; 3], pub m: [f32; 4] }

/// Wie das Modell in diesem Bild aussieht.
pub struct Look {
    /// Breite des Bildes bei 480 Zeilen, und die Brennweite in Zeilen.
    pub width: f32, pub focal: f32,
    /// Verschiebung des Modells und seine Drehung um die Blickrichtung (Bogenmaß).
    pub shift: [f32; 4],
    /// Farbe und Stärke der Leuchtkanten.
    pub light: [f32; 4],
    pub time: f32,
}

struct Cabin { program: u32, at: [i32; 4], array: u32, buffer: u32, count: i32, fine: u32, parts: [u32; 2], flat: render::Target, world: render::Target, size: (i32, i32, i32) }
static mut CABIN: Option<Cabin> = None;
static mut FAILED: bool = false;

/// So groß ist das verkleinerte Bild der Stadt.
const WORLD: (i32, i32) = (256, 128);

const VERTEX: &str = "#version 330
layout(location=0) in vec3 p; layout(location=1) in vec3 n; layout(location=2) in vec4 m;
uniform vec4 view; uniform vec4 shift;
out vec3 at; out vec3 own; out vec3 normal; out vec4 stuff;
void main() {
    vec3 q = p + shift.xyz;
    float c = cos(shift.w), s = sin(shift.w);
    vec2 e = vec2(q.x * c + q.y * s, q.y * c - q.x * s) * view.y;
    gl_Position = vec4(e.x / (view.x * 0.5), e.y / 240.0, (q.z - 1.0) * 0.8 * q.z, q.z);
    at = q; own = p; normal = n; stuff = m;
}";
const FRAGMENT: &str = "#version 330
in vec3 at; in vec3 own; in vec3 normal; in vec4 stuff;
uniform vec4 view; uniform vec4 light; uniform sampler2D world;
out vec4 o;
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5); }
// was in dieser Richtung zu sehen ist: vorn die Stadt, hinten die dunkle Kabine
vec3 around(vec3 d, float soft) {
    vec2 uv = 0.5 + vec2(d.x * 0.42, d.y * 0.62) / (abs(d.z) + 0.55);
    vec3 front = textureLod(world, clamp(uv, 0.03, 0.97), soft).rgb;
    vec3 above = textureLod(world, vec2(0.5, 0.85), 6.0).rgb;
    return front * smoothstep(-0.35, 0.35, d.z) + above * max(d.y, 0.0) * 0.5;
}
void main() {
    vec3 v = -normalize(at), n = normalize(normal);
    if (dot(n, v) < 0.0) n = -n;
    int kind = int(stuff.x + 0.5);
    float edge = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 4.0);
    vec3 r = reflect(-v, n);
    vec3 all = textureLod(world, vec2(0.5), 8.0).rgb;
    vec3 c;
    if (kind == 2) {
        c = mix(light.rgb, vec3(1.0), 0.35) * (0.25 + 0.9 * light.a);
    } else if (kind == 3) {
        // Glas: fast schwarz, spiegelt schwach, von oben ein Schimmer
        c = vec3(0.012, 0.022, 0.040) + light.rgb * 0.035 * (0.4 + stuff.w);
        c += around(r, 3.0) * (0.05 + 0.5 * edge) + vec3(0.05, 0.07, 0.10) * smoothstep(0.55, 1.0, stuff.w) * 0.6;
    } else {
        vec3 base = vec3(0.105, 0.120, 0.150);
        float gloss = 0.22, soft = 4.0;
        if (kind == 1) {
            // Kohlefaser: Köper aus zwei Fadenrichtungen
            vec2 g = own.xz * view.y * vec2(0.42, 0.42) + own.yy * view.y * vec2(0.0, 0.42);
            vec2 f = fract(g); float over = mod(floor(g.x) + floor(g.y), 4.0) < 2.0 ? 1.0 : 0.0;
            float bend = over > 0.5 ? f.x : f.y;
            float fade = clamp(1.5 - fwidth(g.x) * 1.5, 0.0, 1.0);
            base = vec3(0.060, 0.068, 0.082) * mix(1.0, mix(0.55, 1.5, over) * (0.75 + 0.5 * sin(bend * 3.1416)), fade);
            gloss = 0.30; soft = 3.0;
        } else if (kind == 4) { base = vec3(0.040, 0.045, 0.055); gloss = 0.05; soft = 5.0; }
        else if (kind == 5) {
            // Bleche: Fugen, daneben Nieten
            vec2 q = own.xy / own.z * view.y;
            float px = fwidth(q.x), x = (fract(q.x / 58.0) - 0.5) * 58.0;
            float seam = 1.0 - smoothstep(0.35, 0.35 + px, abs(x));
            float lit = 1.0 - smoothstep(0.35, 0.35 + px, abs(x - 0.7));
            vec2 k = vec2(abs(x) - 4.0, (fract(q.y / 15.0) - 0.5) * 15.0);
            float d = length(k), rivet = 1.0 - smoothstep(0.9, 0.9 + px, d);
            base = vec3(0.125, 0.140, 0.170) * (0.95 + 0.10 * hash(floor(q * vec2(0.6, 7.0))));
            base *= 1.0 + 0.6 * lit - 0.8 * seam + rivet * (0.35 + 0.5 * k.y);
            gloss = 0.26;
        } else base *= 0.96 + 0.08 * hash(floor(own.xy * view.y * vec2(0.35, 6.0)));
        float sky = max(dot(n, normalize(vec3(-0.25, 0.85, 0.35))), 0.0);
        vec3 lit = vec3(0.42, 0.50, 0.62) + around(n, 5.5) * 1.6 + (all * 1.3 + vec3(0.55, 0.62, 0.72)) * sky;
        c = base * lit + around(r, soft) * (gloss + 0.6 * edge) * (0.35 + 0.65 * sky);
        c += vec3(0.30, 0.36, 0.45) * edge * 0.25;
        c += light.rgb * light.a * stuff.y * (0.16 + base * 2.2);
        c *= stuff.z;
    }
    o = vec4(min(c, 1.0), 1.0);
}";

unsafe fn open() -> Result<Cabin, String> {
    let program = gl::program(VERTEX, FRAGMENT)?;
    let (array, buffer) = (make(glGenVertexArrays), make(glGenBuffers));
    glBindVertexArray(array);
    glBindBuffer(0x8892, buffer);
    for (i, (n, at)) in [(3, 0), (3, 12), (4, 24)].into_iter().enumerate() {
        glEnableVertexAttribArray(i as u32);
        glVertexAttribPointer(i as u32, n, 0x1406, 0, 40, at);
    }
    Ok(Cabin {
        program, array, buffer, count: 0, at: [c"view", c"shift", c"light", c"world"].map(|n| uniform(program, n)),
        fine: make(glGenFramebuffers), parts: [make(glGenRenderbuffers), make(glGenRenderbuffers)], flat: Default::default(), world: Default::default(), size: (0, 0, 0),
    })
}

/// Übersetzt die Programme vorab; im Flug stünde das Bild dafür einen Augenblick still.
pub unsafe fn prepare() {
    if CABIN.is_some() || FAILED || !settings::modern_cockpit() { return; }
    match open() { Ok(c) => CABIN = Some(c), Err(e) => { FAILED = true; log!("Cockpit: {e}"); } }
}

/// Zeichnet das Modell in das begonnene Bild; `mesh` nur, wenn es sich geändert hat.
pub unsafe fn draw(mesh: Option<&[Point]>, look: &Look) -> bool {
    let Some(stage) = render::stage().filter(|_| !FAILED) else { return false };
    prepare();
    let Some(c) = CABIN.as_mut() else { return false };
    let (w, h) = stage.size;
    // bei doppelter Auflösung sind die Kanten schon glatt
    let samples = if stage.double { 0 } else { 4 };
    if c.size != (w, h, samples) {
        c.size = (w, h, samples);
        glBindFramebuffer(0x8d40, c.fine);
        for (part, format, slot) in [(c.parts[0], 0x8058, 0x8ce0), (c.parts[1], 0x81a6, 0x8d00)] {
            glBindRenderbuffer(0x8d41, part);
            glRenderbufferStorageMultisample(0x8d41, samples, format, w, h);
            glFramebufferRenderbuffer(0x8d40, slot, 0x8d41, part);
        }
        render::picture(&mut c.flat, w, h);
        render::picture(&mut c.world, WORLD.0, WORLD.1);
        glBindTexture(0xde1, c.world.texture);
        glTexParameteri(0xde1, 0x2801, 0x2703);
    }
    glDisable(0xc11);
    glDisable(0xbe2);
    glBindFramebuffer(0x8ca8, stage.frame);
    glBindFramebuffer(0x8ca9, c.world.frame);
    glBlitFramebuffer(0, 0, w, h, 0, 0, WORLD.0, WORLD.1, 0x4000, 0x2601);
    glBindTexture(0xde1, c.world.texture);
    glGenerateMipmap(0xde1);

    glBindFramebuffer(0x8d40, c.fine);
    glViewport(0, 0, w, h);
    glClearColor(0.0, 0.0, 0.0, 0.0);
    glClear(0x4100);
    glEnable(0xb71);
    glBindVertexArray(c.array);
    glBindBuffer(0x8892, c.buffer);
    if let Some(m) = mesh {
        glBufferData(0x8892, size_of_val(m) as isize, m.as_ptr().cast(), 0x88e4);
        c.count = m.len() as i32;
    }
    glUseProgram(c.program);
    let four = |at: i32, v: [f32; 4]| glUniform4f(at, v[0], v[1], v[2], v[3]);
    four(c.at[0], [look.width, look.focal, look.time, 0.0]);
    four(c.at[1], look.shift);
    four(c.at[2], look.light);
    glUniform1i(c.at[3], 0);
    glDrawArrays(4, 0, c.count);
    glDisable(0xb71);
    glBindFramebuffer(0x8ca8, c.fine);
    glBindFramebuffer(0x8ca9, c.flat.frame);
    glBlitFramebuffer(0, 0, w, h, 0, 0, w, h, 0x4000, 0x2600);
    render::lay(c.flat.texture);
    true
}
