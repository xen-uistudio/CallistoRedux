//! Zwei Verschönerungen auf der Grafikkarte: Texturen schärfer hochrechnen und Helles leuchten lassen.

use crate::{gl::{self, *}, settings};

const VERTEX: &str = "#version 330
out vec2 uv;
void main() { uv = vec2(gl_VertexID & 1, gl_VertexID >> 1); gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0); }";

// Jeder neue Punkt entsteht aus 4x4 alten. Das Gewicht folgt der Kante, an der er liegt: längs wird
// gemittelt, quer dazu bleibt sie hart. Nichts wird heller oder dunkler als die vier nächsten Punkte.
// size: Breite, Höhe, am Rand anhalten (1) oder von vorn (0), Vergrößerung
const SHARP: &str = "#version 330
uniform sampler2D tex; uniform ivec4 size; out vec4 o;
vec4 at(ivec2 p) {
    p = size.z != 0 ? clamp(p, ivec2(0), size.xy - 1) : (p % size.xy + size.xy) % size.xy;
    return texelFetch(tex, p, 0);
}
float wave(float x) { x *= 3.14159265; return x < 0.001 ? 1.0 : sin(x) / x; }
void main() {
    vec2 q = gl_FragCoord.xy / float(size.w) - 0.5;
    ivec2 b = ivec2(floor(q)); vec2 f = q - vec2(b);
    vec4 s[16]; float l[16];
    for (int i = 0; i < 16; i++) {
        s[i] = at(b + ivec2(i & 3, i >> 2) - 1);
        l[i] = dot(s[i], vec4(0.33, 0.50, 0.17, 0.5));
    }
    vec3 g = vec3(0.0);
    for (int i = 0; i < 4; i++) {
        int k = 5 + (i & 1) + (i >> 1) * 4;
        vec2 d = vec2(l[k + 1] - l[k - 1], l[k + 4] - l[k - 4]) * 0.5;
        vec2 n = mix(1.0 - f, f, vec2(i & 1, i >> 1));
        g += vec3(d.x * d.x, d.y * d.y, d.x * d.y) * n.x * n.y;
    }
    float sum = g.x + g.y, root = sqrt((g.x - g.y) * (g.x - g.y) + 4.0 * g.z * g.z);
    vec2 a = vec2(g.x - g.y + root, 2.0 * g.z);
    a = dot(a, a) > 1e-9 ? normalize(a) : g.y > g.x ? vec2(0.0, 1.0) : vec2(1.0, 0.0);
    float edge = root / (sum + 1e-4) * smoothstep(0.0002, 0.006, sum);
    vec2 stretch = mix(vec2(1.0), vec2(1.12, 0.55), edge);
    vec4 c = vec4(0.0); float w = 0.0;
    for (int i = 0; i < 16; i++) {
        vec2 d = vec2(i & 3, i >> 2) - 1.0 - f;
        float r = length(vec2(dot(d, a), dot(d, vec2(-a.y, a.x))) * stretch);
        float k = r < 2.0 ? wave(r) * wave(r * 0.5) : 0.0;
        c += s[i] * k; w += k;
    }
    vec4 low = min(min(s[5], s[6]), min(s[9], s[10])), high = max(max(s[5], s[6]), max(s[9], s[10]));
    o = clamp(c / w, low, high);
}";

// mode 0: nur das Helle, auf ein Viertel verkleinert; 1: verkleinern; 2: weich vergrößern; 3: nur auflegen
const GLOW: &str = "#version 330
in vec2 uv; uniform sampler2D tex; uniform vec2 texel; uniform int mode; uniform vec2 power; out vec4 o;
vec3 at(float x, float y) { return texture(tex, uv + vec2(x, y) * texel).rgb; }
vec3 bright(vec3 c) {
    float m = max(c.r, max(c.g, c.b)), low = min(c.r, min(c.g, c.b));
    // kräftige Farben (Neon, Feuer) leuchten früher als helles Grau
    return c * smoothstep(0.45, 1.0, m + (m - low) * 0.25);
}
void main() {
    vec3 c = vec3(0.0);
    if (mode == 0) c = (bright(at(-1.0, -1.0)) + bright(at(1.0, -1.0)) + bright(at(-1.0, 1.0)) + bright(at(1.0, 1.0))) * 0.25;
    else if (mode == 1) c = at(0.0, 0.0) * 0.5 + (at(-1.0, -1.0) + at(1.0, -1.0) + at(-1.0, 1.0) + at(1.0, 1.0)) * 0.125;
    else if (mode == 3) c = at(0.0, 0.0);
    else c = at(0.0, 0.0) * 0.25 + (at(-1.0, 0.0) + at(1.0, 0.0) + at(0.0, -1.0) + at(0.0, 1.0)) * 0.125
        + (at(-1.0, -1.0) + at(1.0, -1.0) + at(-1.0, 1.0) + at(1.0, 1.0)) * 0.0625;
    o = vec4(c * power.x, 0.0);
}";

const STEPS: usize = 6;
/// Wie viel der nächstgröbere Schein zum feineren beiträgt, und wie stark alles zusammen wirkt.
const WIDE: f32 = 0.85;
const STRENGTH: f32 = 0.26;

struct Polish { array: u32, sharp: u32, s_size: i32, glow: u32, g_texel: i32, g_mode: i32, g_power: i32, frame: u32, steps: [(u32, i32, i32); STEPS], size: (i32, i32) }
static mut POLISH: Option<Polish> = None;
static mut FAILED: bool = false;

unsafe fn open() -> Result<Polish, String> {
    let (sharp, glow) = (gl::program(VERTEX, SHARP)?, gl::program(VERTEX, GLOW)?);
    let steps = std::array::from_fn(|_| (texture(), 0, 0));
    Ok(Polish {
        array: make(glGenVertexArrays), sharp, s_size: uniform(sharp, c"size"), glow,
        g_texel: uniform(glow, c"texel"), g_mode: uniform(glow, c"mode"), g_power: uniform(glow, c"power"), frame: make(glGenFramebuffers), steps, size: (0, 0),
    })
}

/// Übersetzt die Programme vorab.
pub unsafe fn prepare() {
    if POLISH.is_some() || FAILED || settings::original() { return; }
    match open() { Ok(p) => POLISH = Some(p), Err(e) => { FAILED = true; log!("Leuchten und Texturen: {e}"); } }
}

/// So viel größer wird eine Textur.
fn times(w: i32, h: i32) -> i32 {
    match w.max(h) { 0..=256 => 4, 257..=512 => 2, _ => 1 }
}

/// Rechnet die Textur `from` hoch nach `to`. Danach ist ein anderes Bild, Programm und Feld gebunden.
pub unsafe fn sharpen(from: u32, to: u32, w: i32, h: i32, clamp: bool) -> bool {
    let n = times(w, h);
    let Some(p) = POLISH.as_ref().filter(|_| n > 1) else { return false };
    glBindTexture(0xde1, to);
    glTexImage2D(0xde1, 0, 0x8058, w * n, h * n, 0, 0x1908, 0x1401, std::ptr::null());
    glBindFramebuffer(0x8d40, p.frame);
    glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, to, 0);
    glViewport(0, 0, w * n, h * n);
    glDisable(0xbe2);
    glDisable(0xc11);
    glUseProgram(p.sharp);
    glUniform4i(p.s_size, w, h, clamp as i32, n);
    glBindVertexArray(p.array);
    glBindTexture(0xde1, from);
    for (what, v) in [(0x2800, 0x2600), (0x2801, 0x2600)] { glTexParameteri(0xde1, what, v); }
    glDrawArrays(5, 0, 4);
    glBindTexture(0xde1, to);
    true
}

/// Legt den Schein des Bildes `from` (w x h) über das Bild `to`.
pub unsafe fn glow(from: u32, to: u32, w: i32, h: i32) {
    let Some(p) = POLISH.as_mut() else { return };
    if p.size != (w, h) {
        p.size = (w, h);
        for (i, s) in p.steps.iter_mut().enumerate() {
            (s.1, s.2) = ((w >> (i + 2)).max(1), (h >> (i + 2)).max(1));
            glBindTexture(0xde1, s.0);
            glTexImage2D(0xde1, 0, 0x8c3a, s.1, s.2, 0, 0x1907, 0x1406, std::ptr::null());
            for (what, v) in [(0x2800, 0x2601), (0x2801, 0x2601), (0x2802, 0x812f), (0x2803, 0x812f)] { glTexParameteri(0xde1, what, v); }
        }
    }
    glDisable(0xbe2);
    glDisable(0xc11);
    glUseProgram(p.glow);
    glBindVertexArray(p.array);
    glBindFramebuffer(0x8d40, p.frame);
    let pass = |texture: u32, (tw, th): (i32, i32), mode: i32, power: f32| {
        glBindTexture(0xde1, texture);
        glUniform2f(p.g_texel, 1.0 / tw as f32, 1.0 / th as f32);
        glUniform1i(p.g_mode, mode);
        glUniform2f(p.g_power, power, 0.0);
        glDrawArrays(5, 0, 4);
    };
    let into = |s: (u32, i32, i32)| { glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, s.0, 0); glViewport(0, 0, s.1, s.2); };
    for i in 0..STEPS {
        into(p.steps[i]);
        if i == 0 { pass(from, (w, h), 0, 1.0); } else { let s = p.steps[i - 1]; pass(s.0, (s.1, s.2), 1, 1.0); }
    }
    glEnable(0xbe2);
    glBlendFunc(1, 1);
    for i in (0..STEPS - 1).rev() {
        into(p.steps[i]);
        let s = p.steps[i + 1];
        pass(s.0, (s.1, s.2), 2, WIDE);
    }
    glBindFramebuffer(0x8d40, to);
    glViewport(0, 0, w, h);
    // je heller der Grund, desto weniger kommt dazu: nichts brennt aus
    glBlendFunc(1, 0x301);
    let s = p.steps[0];
    pass(s.0, (s.1, s.2), 3, STRENGTH);
}
