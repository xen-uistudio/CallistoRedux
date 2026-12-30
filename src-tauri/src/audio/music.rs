//! Ein CD-Laufwerk aus den importierten Musikspuren: beantwortet die MCI-Befehle des Spiels. Ohne
//! importierte Spuren gehen sie an Windows, also an eine echte CD im Laufwerk.
//!
//! Je Scheibe ein Ordner cd1, cd2 im Spielordner: inhalt.txt mit "Spur Anfang Länge Art" je Zeile
//! (in CD-Rahmen, 75 je Sekunde) und die Musik als spurNN.wav.

use crate::{native::*, *};
use std::{fs::File, io::{Read, Seek, SeekFrom}, sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, sync::Arc};

const DEVICE: u32 = 0x4750;
const RATE: usize = 176400;
const FRAME: usize = 2352;

#[derive(Clone, Copy)]
struct Track { start: u32, len: u32, music: bool }

static mut DISC: usize = 1;
static mut TRACKS: Vec<Track> = vec![];
static mut LOADED: bool = false;
/// Das Zeitformat, das das Spiel eingestellt hat: 2 Minuten:Sekunden:Rahmen, 10 mit Spur davor.
static mut FORMAT: u32 = 2;
static mut PLAYING: Option<Player> = None;
static VOLUME: AtomicU32 = AtomicU32::new(100);

struct Player { track: usize, from: u32, stop: Arc<AtomicBool>, done: Arc<AtomicBool>, at: Arc<AtomicU32> }

#[link(name = "winmm")]
extern "system" {
    fn mciSendCommandA(device: u32, msg: u32, flags: u32, p: *mut u32) -> u32;
    fn waveOutOpen(h: *mut H, device: u32, format: *const u8, callback: usize, inst: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(h: H, b: *mut [usize; 8], size: u32) -> u32;
    fn waveOutUnprepareHeader(h: H, b: *mut [usize; 8], size: u32) -> u32;
    fn waveOutWrite(h: H, b: *mut [usize; 8], size: u32) -> u32;
    fn waveOutReset(h: H) -> u32;
    fn waveOutClose(h: H) -> u32;
}

unsafe fn load() {
    LOADED = true;
    let list = std::fs::read_to_string(game::dir().join(format!("cd{DISC}")).join("inhalt.txt")).unwrap_or_default();
    TRACKS = list.lines().filter_map(|l| {
        let mut p = l.split_whitespace().skip(1);
        Some(Track { start: p.next()?.parse().ok()?, len: p.next()?.parse().ok()?, music: p.next()? == "musik" })
    }).collect();
    log!("Musik: Scheibe {DISC}, {} Spuren", TRACKS.len());
}

/// Das Spiel verlangt eine andere Scheibe. Wahr: wir haben sie.
pub unsafe fn insert(disc: usize) -> bool {
    if !game::dir().join(format!("cd{disc}")).join("inhalt.txt").is_file() || LOADED && DISC == disc { return false; }
    stop();
    DISC = disc;
    load();
    !TRACKS.is_empty()
}

/// Lautstärke in Prozent.
pub fn volume(percent: u32) {
    VOLUME.store(percent.min(100), Relaxed);
}

fn msf(frames: u32) -> u32 {
    frames / 4500 | (frames / 75 % 60) << 8 | (frames % 75) << 16
}
fn frames(msf: u32) -> u32 {
    (msf & 0xff) * 4500 + (msf >> 8 & 0xff) * 75 + (msf >> 16 & 0xff)
}

pub unsafe extern "system" fn command(device: u32, msg: u32, flags: u32, p: *mut u32) -> u32 {
    if !LOADED { load(); }
    if TRACKS.is_empty() { return mciSendCommandA(device, msg, flags, p); }
    let track = |n: u32| TRACKS.get((n as usize).wrapping_sub(1)).copied();
    match msg {
        0x803 => *p.add(1) = DEVICE,                                  // MCI_OPEN
        0x804 | 0x808 | 0x809 => stop(),                              // CLOSE, STOP, PAUSE
        0x80d => if flags & 0x400 != 0 { FORMAT = *p.add(1); },       // SET
        0x806 => {                                                    // PLAY
            let (from, to) = (*p.add(1), *p.add(2));
            let n = from & 0xff;
            let Some(t) = track(n).filter(|t| t.music) else { return 0x105 };
            let begin = frames(from >> 8).min(t.len);
            let end = if flags & 8 != 0 && to & 0xff == n { frames(to >> 8).min(t.len) } else { t.len };
            play(n as usize, begin, end);
        }
        0x814 => {                                                    // STATUS
            let one = if flags & 0x10 != 0 { track(*p.add(3)) } else { None };
            *p.add(1) = match (*p.add(2), one) {
                (1, Some(t)) => msf(t.len),
                (1, None) => msf(TRACKS.iter().map(|t| t.len).sum()),
                (2, Some(t)) => msf(t.start),
                (2, None) => match &PLAYING {
                    Some(m) if FORMAT == 10 => m.track as u32 | msf(m.from + m.at.load(Relaxed)) << 8,
                    Some(m) => msf(track(m.track as u32).map_or(0, |t| t.start) + m.from + m.at.load(Relaxed)),
                    None => 1,
                },
                (3, _) => TRACKS.len() as u32,
                (4, _) => if PLAYING.as_ref().is_some_and(|m| !m.done.load(Relaxed)) { 526 } else { 525 },
                (5 | 7, _) => 1,
                (6, _) => FORMAT,
                (8, _) => PLAYING.as_ref().map_or(1, |m| m.track as u32),
                (0x4001, t) => if t.is_some_and(|t| t.music) { 1088 } else { 1089 },
                _ => 0,
            };
        }
        _ => {}
    }
    0
}

unsafe fn stop() {
    if let Some(m) = PLAYING.take() { m.stop.store(true, Relaxed); }
}

unsafe fn play(track: usize, from: u32, to: u32) {
    stop();
    let file = game::dir().join(format!("cd{DISC}")).join(format!("spur{track:02}.wav"));
    let Ok(mut f) = File::open(&file) else { log!("Musik fehlt: {}", file.display()); return };
    log!("Musik: Spur {track}");
    let m = Player { track, from, stop: Arc::default(), done: Arc::default(), at: Arc::default() };
    let (stop, done, at) = (m.stop.clone(), m.done.clone(), m.at.clone());
    PLAYING = Some(m);
    std::thread::spawn(move || unsafe {
        let _ = f.seek(SeekFrom::Start(44 + from as u64 * FRAME as u64));
        stream(&mut f.take(to.saturating_sub(from) as u64 * FRAME as u64), &stop, &at);
        done.store(true, Relaxed);
    });
}

/// Spielt 16 Bit, Stereo, 44100 Hz über vier Puffer zu je einer Achtelsekunde.
unsafe fn stream(f: &mut impl Read, stop: &AtomicBool, at: &AtomicU32) {
    const PART: usize = RATE / 8 & !3;
    let mut format = [0u8; 18];
    for (o, v) in [(0, 1u32 | 2 << 16), (4, 44100), (8, RATE as u32), (12, 4 | 16 << 16)] { format[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
    let mut h = 0;
    if waveOutOpen(&mut h, u32::MAX, format.as_ptr(), 0, 0, 0) != 0 { log!("Musik: kein Wiedergabegerät"); return; }
    let mut data = vec![vec![0i16; PART / 2]; 4];
    let mut heads = [[0usize; 8]; 4];
    let mut played = 0;
    let mut end = false;
    for i in (0..4).cycle() {
        // frei ist ein Puffer, der noch nie oder schon fertig gespielt ist (WHDR_DONE)
        while heads[i][4] & 0x10 != 0 && !stop.load(Relaxed) { std::thread::sleep(std::time::Duration::from_millis(10)); }
        if heads[i][4] & 2 != 0 {
            waveOutUnprepareHeader(h, &mut heads[i], 32);
            played += PART;
            at.store((played / FRAME) as u32, Relaxed);
        }
        heads[i] = [0; 8];
        if stop.load(Relaxed) || end && heads.iter().all(|b| b[4] & 0x10 == 0) { break; }
        if end { continue; }
        let bytes = slice::from_raw_parts_mut(data[i].as_mut_ptr().cast::<u8>(), PART);
        let mut n = 0;
        while n < PART { match f.read(&mut bytes[n..]) { Ok(k) if k > 0 => n += k, _ => break } }
        if n == 0 { end = true; continue; }
        let v = VOLUME.load(Relaxed) as i32;
        for s in data[i].iter_mut() { *s = (*s as i32 * v / 100) as i16; }
        heads[i][0] = data[i].as_ptr() as usize;
        heads[i][1] = n & !3;
        waveOutPrepareHeader(h, &mut heads[i], 32);
        waveOutWrite(h, &mut heads[i], 32);
    }
    waveOutReset(h);
    for b in heads.iter_mut().filter(|b| b[4] & 2 != 0) { waveOutUnprepareHeader(h, b, 32); }
    waveOutClose(h);
}

// ---- Die Lautstärke der CD, wie sie das Spiel einstellt ----------------------------------------

pub unsafe extern "system" fn aux_count() -> u32 { 1 }
/// AUXCAPSA: ein CD-Regler mit getrennter Lautstärke links und rechts.
pub unsafe extern "system" fn aux_caps(_id: usize, caps: *mut u8, size: u32) -> u32 {
    let mut c = [0u8; 48];
    c[8..10].copy_from_slice(b"CD");
    (c[40], c[44]) = (1, 3);
    std::ptr::copy_nonoverlapping(c.as_ptr(), caps, size.min(48) as usize);
    0
}
pub unsafe extern "system" fn aux_set(_id: usize, v: u32) -> u32 {
    volume(((v & 0xffff) * 100).div_ceil(0xffff));
    0
}
pub unsafe extern "system" fn aux_get(_id: usize, v: *mut u32) -> u32 {
    *v = VOLUME.load(Relaxed) * 0xffff / 100 * 0x10001;
    0
}

use std::slice;
