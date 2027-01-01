//! Der Spielprozess: lädt die EXE und springt in ihren Code.

use crate::{image, mem::*, native::*, *};
use std::path::{Path, PathBuf};

/// Ordner mit GPOLICE.EXE und den RES-Dateien.
pub static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// Das Hauptfenster des Spiels.
pub static mut WINDOW: H = 0;

/// Alle Threads des Spiels auf demselben Prozessorkern: es stammt aus der Zeit mit nur einem,
/// gleichzeitig laufende Threads kennt es nicht. Deshalb kommen auch unsere eigenen Daten, die nur
/// diese Threads anfassen, ohne Sperren aus.
pub static mut CORE: usize = 1 << 2;

/// Der Kern für das Spiel: Viele Prozessoren mischen schnelle und sparsame, wir brauchen einen schnellen.
/// Nicht den ersten, dort landen die Unterbrechungen von Windows.
fn choose(mut all: Vec<Core>) -> Option<u32> {
    all.retain(|c| c.index < 32);
    let best = all.iter().map(|c| c.class).max()?;
    all.retain(|c| c.class == best);
    all.dedup_by_key(|c| c.core);
    all.get(1).or(all.first()).map(|c| c.index as u32)
}

/// Nummer für Windows, wirklicher Kern (zwei Nummern können sich einen teilen), Klasse: je höher, desto schneller.
struct Core { index: u8, core: u8, class: u8 }

unsafe fn cores() -> Vec<Core> {
    let mut n = 0;
    GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut n, 0, 0);
    let mut b = vec![0u8; n as usize];
    if n == 0 || GetSystemCpuSetInformation(b.as_mut_ptr(), n, &mut n, 0, 0) == 0 { return vec![]; }
    // SYSTEM_CPU_SET_INFORMATION: 32 Byte, ab 12 die Gruppe
    b.chunks_exact(32).filter(|c| c[12] == 0).map(|c| Core { index: c[14], core: c[15], class: c[18] }).collect()
}

pub fn dir() -> &'static Path {
    DIR.get().unwrap()
}

pub fn run(folder: &Path) -> i32 {
    DIR.set(folder.into()).unwrap();
    log::open(&folder.join("callistoredux.log"));
    std::panic::set_hook(Box::new(|p| {
        start::fail(&format!("{} {p}", lang::tr("Interner Fehler:")));
    }));
    match unsafe { prepare(folder) } {
        Ok(entry) => {
            let t = std::thread::Builder::new().name("Spiel".into()).stack_size(16 << 20).spawn(move || unsafe {
                if let Some(n) = choose(cores()) { CORE = 1 << n; }
                // zum Prüfen mehrerer Spiele zugleich
                if let Some(n) = env("GP_CORE").and_then(|n| n.parse::<u32>().ok()).filter(|n| *n < 32) { CORE = 1 << n; }
                if SetThreadAffinityMask(GetCurrentThread(), CORE) == 0 { CORE = 1; SetThreadAffinityMask(GetCurrentThread(), CORE); }
                log!("Prozessorkern {}", CORE.trailing_zeros());
                CoInitializeEx(0, 2 /* ein Bereich je Thread, wie das Spiel es erwartet */);
                std::mem::transmute::<usize, extern "system" fn()>(entry)();
            });
            let _ = t.expect("Spielthread").join();
            0
        }
        Err(e) => start::fail(&e),
    }
}

unsafe fn prepare(folder: &Path) -> Result<usize, String> {
    AddVectoredExceptionHandler(1, on_exception as usize);
    registry::open(folder);
    lang::load();
    let (entry, version) = image::load(&folder.join(image::EXE))?;
    log!("{} geladen: {version}", image::EXE);
    SetProcessDpiAwarenessContext(-4); // echte Bildpunkte statt der von Windows hochgerechneten
    timeBeginPeriod(1);
    // unser Fenster steckt in dem des Launchers: Windows hielte uns sonst für ein Programm im Hintergrund und drosselte
    SetProcessInformation(GetCurrentProcess(), 4, [1, 1, 0].as_ptr(), 12);
    settings::load();
    controls::load();
    window::install();
    pilot::install();
    pause_menu::install();
    front::install();
    hud::install();
    smooth::install();
    wide::install();
    far::install();
    testing::start();
    Ok(entry)
}

pub unsafe fn exit(code: u32) {
    log!("Spiel beendet ({})", code as i32);
    registry::save();
    TerminateProcess(GetCurrentProcess(), code);
}

/// Das obere Ende des Stapels dieses Threads.
pub unsafe fn stack_end() -> usize {
    let end: usize;
    std::arch::asm!("mov {}, fs:[4]", out(reg) end, options(nostack, readonly, preserves_flags));
    end
}

/// Unser eigenes Programm im Speicher.
const OURS: std::ops::Range<usize> = 0x20000000..0x24000000;

/// Schreibt Abstürze im Spielcode und in unserem ins Log (greift nicht ein).
unsafe extern "system" fn on_exception(p: *const [usize; 2]) -> i32 {
    let [rec, ctx] = *p;
    let r = |o: usize| rd::<u32>(ctx + o);
    let (code, eip) = (rd::<u32>(rec), r(0xb8) as usize);
    if (image::contains(eip) || OURS.contains(&eip)) && code >= 0xc0000000 {
        // nicht über das Ende des Stapels hinaus: manche Threads des Spiels haben fast nichts darauf
        let (from, end): (usize, usize) = (r(0xc4) as usize, stack_end());
        let stack: Vec<String> = (from..end.min(from + 800)).step_by(4).map(|at| rd::<u32>(at)).filter(|v| (0x401000..0x4f8000).contains(v) || OURS.contains(&(*v as usize))).take(14).map(|v| format!("{v:x}")).collect();
        let access = if rd::<u32>(rec + 16) > 1 { rd::<u32>(rec + 24) } else { 0 };
        log!("Ausnahme {code:08x} bei {eip:x} (Zugriff {access:x}) eax={:x} ecx={:x} edx={:x} ebx={:x} esi={:x} edi={:x} ebp={:x} Stapel: {}",
            r(0xb0), r(0xac), r(0xa8), r(0xa4), r(0xa0), r(0x9c), r(0xb4), stack.join(" "));
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_core() {
        let list = |c: &[(u8, u8, u8)]| c.iter().map(|&(index, core, class)| Core { index, core, class }).collect::<Vec<_>>();
        // Core Ultra 7 155H: 0, 1 und ab 10 schnell, dazwischen sparsam
        assert_eq!(choose(list(&[(0, 0, 1), (1, 0, 1), (2, 2, 0), (3, 3, 0), (10, 10, 1), (11, 10, 1), (12, 12, 1)])), Some(10));
        // lauter gleiche, je zwei Nummern
        assert_eq!(choose(list(&[(0, 0, 0), (1, 0, 0), (2, 2, 0), (3, 2, 0)])), Some(2));
        assert_eq!(choose(list(&[(0, 0, 0)])), Some(0));
        assert_eq!(choose(vec![]), None);
    }
}
