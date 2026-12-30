//! Zugriff auf den Speicher des Spiels: Werte, Funktionen und Umleitungen.

use crate::native::*;

pub unsafe fn rd<T: Copy>(at: usize) -> T {
    (at as *const T).read_unaligned()
}
pub unsafe fn wr<T>(at: usize, v: T) {
    (at as *mut T).write_unaligned(v)
}

/// Ein Stück Speicher als veränderlicher Bereich.
pub unsafe fn slice<'a, T>(at: usize, n: usize) -> &'a mut [T] {
    std::slice::from_raw_parts_mut(at as *mut T, n)
}

/// Die Funktion an einer Adresse, im Aufrufstil des Spiels (cdecl).
#[macro_export]
macro_rules! func {
    ($at:expr, fn($($t:ty),*) $(-> $r:ty)?) => {
        std::mem::transmute::<usize, unsafe extern "C" fn($($t),*) $(-> $r)?>($at)
    };
}

/// Ausführbarer Speicher für kleine Stücke Maschinencode.
pub unsafe fn code(size: usize) -> usize {
    VirtualAlloc(0, size, MEM_COMMIT | MEM_RESERVE, PAGE_RWX)
}

pub unsafe fn jump(at: usize, to: usize) {
    wr(at, 0xe9u8);
    wr(at + 1, to.wrapping_sub(at + 5) as i32);
}

/// Lenkt eine Funktion um, deren erste Befehle zusammen `n` Byte lang sind; liefert das Original.
pub unsafe fn detour(f: usize, n: usize, to: usize) -> usize {
    let t = code(32);
    std::ptr::copy_nonoverlapping(f as *const u8, t as *mut u8, n);
    jump(t + n, f + n);
    jump(f, to);
    t
}

// Das Spiel übergibt Werte in eax, edx, ebx, ecx; der Aufgerufene erhält alle Register außer eax.
std::arch::global_asm!(
    ".globl _gp_call",
    "_gp_call:",
    "push ebx",
    "mov eax, [esp+12]",
    "mov edx, [esp+16]",
    "mov ebx, [esp+20]",
    "mov ecx, [esp+24]",
    "call dword ptr [esp+8]",
    "pop ebx",
    "ret",
);
extern "C" {
    /// Ruft eine Funktion des Spiels auf: Adresse, eax, edx, ebx, ecx; liefert eax.
    pub fn gp_call(f: usize, a: usize, d: usize, b: usize, c: usize) -> usize;
}

/// Eine eigene Funktion, wie das Spiel sie aufrufen kann.
pub type Ours = unsafe extern "C" fn(a: usize, d: usize, b: usize, c: usize) -> usize;

/// Hülle, damit das Spiel `f` mit seiner Art der Übergabe aufrufen kann.
pub unsafe fn callable(f: Ours) -> usize {
    let t = code(32);
    // push ecx; push ebx; push edx; push eax; call f; add esp, 4; pop edx; pop ebx; pop ecx; ret
    slice::<u8>(t, 4).copy_from_slice(&[0x51, 0x53, 0x52, 0x50]);
    jump(t + 4, f as usize);
    wr(t + 4, 0xe8u8);
    slice::<u8>(t + 9, 7).copy_from_slice(&[0x83, 0xc4, 4, 0x5a, 0x5b, 0x59, 0xc3]);
    t
}

/// Ruft `f` vor einer Funktion des Spiels auf, ohne sie zu verändern; `n` wie bei detour.
pub unsafe fn before(at: usize, n: usize, f: Ours) {
    let t = code(32);
    let original = detour(at, n, t);
    // pushad; push ecx; push ebx; push edx; push eax; call f; add esp, 16; popad; jmp original
    slice::<u8>(t, 5).copy_from_slice(&[0x60, 0x51, 0x53, 0x52, 0x50]);
    jump(t + 5, f as usize);
    wr(t + 5, 0xe8u8);
    slice::<u8>(t + 10, 4).copy_from_slice(&[0x83, 0xc4, 16, 0x61]);
    jump(t + 14, original);
}

/// Lenkt einen einzelnen Aufruf (e8) um; falsch, wenn dort nicht der erwartete steht.
pub unsafe fn replace_call(at: usize, expected: usize, f: Ours) -> bool {
    if rd::<u8>(at) != 0xe8 || at.wrapping_add(5).wrapping_add(rd::<i32>(at + 1) as usize) != expected { return false; }
    let to = callable(f);
    wr(at + 1, to.wrapping_sub(at + 5) as i32);
    true
}
