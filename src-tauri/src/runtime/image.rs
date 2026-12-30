//! Die originale GPOLICE.EXE: in den Speicher legen und ihre Importe verbinden.

use crate::{imports, lang::tr, mem::*, native::*};
use sha2::{Digest, Sha256};
use std::{path::Path, sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed}};

pub const EXE: &str = "GPOLICE.EXE";
pub const BASE: usize = 0x400000;
/// Platz, den der Launcher reserviert: mehr, als jede bekannte Fassung braucht.
pub const ROOM: usize = 0x500000;

const DEMO: &str = "bca6fe5714c58a189fcf2209af87e19fb6032089dcde98a06cc685b497cf13a2";

static KNOWN: AtomicBool = AtomicBool::new(false);
static FULL: AtomicBool = AtomicBool::new(false);
static SIZE: AtomicUsize = AtomicUsize::new(0);

/// Kennen wir die Adressen dieser Fassung? Sonst bleibt alles aus, was in den Spielcode eingreift.
pub fn known() -> bool {
    KNOWN.load(Relaxed)
}
/// Version 1.19, die Vollversion.
pub fn full() -> bool {
    FULL.load(Relaxed)
}
pub fn contains(at: usize) -> bool {
    (BASE..BASE + SIZE.load(Relaxed)).contains(&at)
}

/// Erkennt die Fassung, ohne sie zu laden (für den Launcher).
pub fn identify(exe: &Path) -> Result<&'static str, String> {
    name(&std::fs::read(exe).map_err(|_| tr("GPOLICE.EXE wurde in diesem Ordner nicht gefunden.").to_string())?)
}

pub fn name(d: &[u8]) -> Result<&'static str, String> {
    let sha: String = Sha256::digest(d).iter().map(|b| format!("{b:02x}")).collect();
    if sha == DEMO { return Ok("Demo 1.0"); }
    // Version 1.19 erkennen wir am Zeitstempel und der Größe: ihre Datei gibt es leicht verändert
    if header(d).is_some_and(|h| h.stamp == 0x347060c2 && h.size == 0x445000) { return Ok("Version 1.19"); }
    // eine andere Fassung: 32-Bit-Windows-Programm von Psygnosis an der üblichen Adresse
    let ok = header(d).is_some_and(|h| h.base == BASE && h.size <= ROOM) && find(d, b"SOFTWARE\\Psygnosis\\Studios\\G-Police");
    if ok { Ok("Unbekannte Fassung") } else { Err(tr("Diese Fassung von GPOLICE.EXE wird nicht unterstützt.").into()) }
}

fn find(d: &[u8], what: &[u8]) -> bool {
    d.windows(what.len()).any(|w| w.eq_ignore_ascii_case(what))
}

fn u32_at(d: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize)
}
fn u16_at(d: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?) as usize)
}

struct Header { stamp: usize, base: usize, size: usize, entry: usize, head: usize, imports: usize, sections: Vec<[usize; 4]> }

fn header(d: &[u8]) -> Option<Header> {
    let pe = u32_at(d, 0x3c)?;
    if d.get(pe..pe + 6)? != b"PE\0\0\x4c\x01" { return None; }
    let opt = pe + 24;
    let first = opt + u16_at(d, pe + 20)?;
    // im Speicher ab, in der Datei ab, Länge in der Datei, Länge im Speicher
    let sections = (0..u16_at(d, pe + 6)?).map(|i| {
        let s = first + 40 * i;
        Some([u32_at(d, s + 12)?, u32_at(d, s + 20)?, u32_at(d, s + 16)?, u32_at(d, s + 8)?])
    }).collect::<Option<_>>()?;
    Some(Header { stamp: u32_at(d, pe + 8)?, base: u32_at(d, opt + 28)?, size: u32_at(d, opt + 56)?, entry: u32_at(d, opt + 16)?, head: u32_at(d, opt + 60)?, imports: u32_at(d, opt + 104)?, sections })
}

/// Lädt die EXE und liefert ihren Einsprungpunkt und den Namen der Fassung.
pub unsafe fn load(path: &Path) -> Result<(usize, &'static str), String> {
    let d = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = name(&d)?;
    KNOWN.store(name != "Unbekannte Fassung", Relaxed);
    FULL.store(name == "Version 1.19", Relaxed);
    let broken = || tr("GPOLICE.EXE ist beschädigt.").to_string();
    let h = header(&d).ok_or_else(broken)?;
    if VirtualAlloc(BASE, h.size, MEM_COMMIT, PAGE_RWX) != BASE {
        return Err(format!("{} {}", tr("Der Speicher bei 0x400000 ist nicht verfügbar. Fehler"), GetLastError()));
    }
    SIZE.store(h.size, Relaxed);
    for [to, from, n, _] in h.sections.iter().copied().chain([[0, 0, h.head, 0]]) {
        if from == 0 && to != 0 { continue; } // .bss: nur Platz, in der Datei steht nichts
        let n = n.min(d.len().saturating_sub(from));
        if to.checked_add(n).is_none_or(|end| end > h.size) { return Err(broken()); }
        if n > 0 { std::ptr::copy_nonoverlapping(d[from..].as_ptr(), (BASE + to) as *mut u8, n); }
    }
    bind(BASE + h.imports)?;
    Ok((BASE + h.entry, name))
}

unsafe fn bind(mut e: usize) -> Result<(), String> {
    while rd::<u32>(e + 12) != 0 {
        let dll = text((BASE + rd::<usize>(e + 12)) as *const u8);
        let first = rd::<usize>(e);
        let mut slot = BASE + rd::<usize>(e + 16);
        let mut names = if first != 0 { BASE + first } else { slot };
        while rd::<u32>(names) != 0 {
            let n = rd::<u32>(names);
            let raw = (n & 0x7fffffff) as usize;
            let (name, by) = if n & 0x80000000 != 0 { (format!("#{raw}"), raw) } else { (text((BASE + raw + 2) as *const u8), BASE + raw + 2) };
            wr(slot, imports::resolve(&dll, &name, by)?);
            names += 4;
            slot += 4;
        }
        e += 20;
    }
    Ok(())
}
