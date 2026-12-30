//! Verbindet die Importe des Spiels: die meisten gehen direkt an Windows, die in `ours` an uns.
//! GP_TRACE=1 schreibt jeden Aufruf ins Log.

use crate::{mem::*, native::*, *};
use std::path::PathBuf;

const QUIET: [&str; 19] = ["EnterCriticalSection", "LeaveCriticalSection", "TlsGetValue", "GetLastError", "SetLastError", "GetCurrentThreadId",
    "timeGetTime", "GetTickCount", "PeekMessageA", "ReadFile", "SetFilePointer", "Sleep", "WaitForSingleObject", "WaitForMultipleObjects",
    "TranslateMessage", "DispatchMessageA", "DefWindowProcA", "SetEvent", "WaitMessage"];

fn ours(name: &str) -> Option<usize> {
    Some(match name {
        "GetModuleHandleA" => module_handle as usize,
        "GetModuleFileNameA" => module_file_name as usize,
        "GetModuleFileNameW" => module_file_name_w as usize,
        "GetCommandLineA" => command_line as usize,
        "GetCommandLineW" => command_line_w as usize,
        "GetCurrentDirectoryA" => current_directory as usize,
        "GetVersion" => version as usize,
        "VirtualProtect" => virtual_protect as usize,
        "GlobalMemoryStatus" => memory_status as usize,
        "ExitProcess" => exit_process as usize,
        "CreateFileA" => create_file as usize,
        "DeleteFileA" => delete_file as usize,
        "MoveFileA" => move_file as usize,
        "GetFileAttributesA" => file_attributes as usize,
        "CreateThread" => create_thread as usize,
        "FindResourceA" => find_resource as usize,
        "LoadResource" => load_resource as usize,
        "SizeofResource" => sizeof_resource as usize,
        "LoadIconA" => load_icon as usize,
        "LoadImageA" => load_image as usize,
        "CreateWindowExA" => window::create as usize,
        "GetClientRect" => window::client_rect as usize,
        "ClientToScreen" => window::to_screen as usize,
        "GetSystemMetrics" => window::metrics as usize,
        "ShowWindow" => window::show as usize,
        "ShowCursor" => window::show_cursor as usize,
        "SetCursor" => window::set_cursor as usize,
        "SystemParametersInfoA" => window::parameters as usize,
        "DialogBoxParamA" => window::dialog as usize,
        "MessageBoxA" => message_box as usize,
        "mciSendCommandA" => music::command as usize,
        "joyGetNumDevs" => zero as usize,
        "auxGetNumDevs" => music::aux_count as usize,
        "auxGetDevCapsA" => music::aux_caps as usize,
        "auxSetVolume" => music::aux_set as usize,
        "auxGetVolume" => music::aux_get as usize,
        "RegOpenKeyExA" => registry::open_key as usize,
        "RegCreateKeyA" => registry::create_key as usize,
        "RegCreateKeyExA" => registry::create_key_ex as usize,
        "RegCloseKey" => registry::close_key as usize,
        "RegQueryValueExA" => registry::query_value as usize,
        "RegEnumValueA" => registry::enum_value as usize,
        "RegSetValueExA" => registry::set_value as usize,
        "DirectDrawCreate" => ddraw::create as usize,
        "DirectDrawEnumerateA" => ddraw::enumerate as usize,
        "DirectInputCreateA" => dinput::create as usize,
        _ => return None,
    })
}

/// `by`: der Name oder die Nummer, wie Windows sie haben will.
pub unsafe fn resolve(dll: &str, name: &str, by: usize) -> Result<usize, String> {
    let f = ours(name).unwrap_or_else(|| GetProcAddress(LoadLibraryA(format!("{dll}\0").as_ptr()), by));
    if f == 0 { return Err(format!("{dll}: {name} fehlt")); }
    let trace = env("GP_TRACE").is_some_and(|t| t == "1") && !QUIET.contains(&name);
    Ok(if trace { tracer(name, f) } else { f })
}

static mut TRACED: Vec<String> = vec![];

/// Ein kleines Stück Maschinencode, das den Aufruf meldet und dann weiterspringt.
unsafe fn tracer(name: &str, target: usize) -> usize {
    let c = code(32);
    TRACED.push(name.into());
    slice::<u8>(c, 7).copy_from_slice(&[0x60, 0x8d, 0x44, 0x24, 0x20, 0x50, 0x68]); // pushad; lea eax, [esp+32]; push eax; push id
    wr(c + 7, TRACED.len() as i32 - 1);
    wr(c + 11, 0xe8u8); // call on_trace
    wr(c + 12, (on_trace as usize).wrapping_sub(c + 16));
    wr(c + 16, 0x61u8); // popad
    jump(c + 17, target);
    c
}

unsafe extern "system" fn on_trace(id: i32, sp: *const [u32; 5]) {
    let e = GetLastError();
    let [from, a, b, c, d] = *sp;
    log!("  {}({a:x}, {b:x}, {c:x}, {d:x}) von {from:x}", TRACED[id as usize]);
    SetLastError(e);
}

// ---- Hilfen ------------------------------------------------------------------------------------

unsafe fn put(buf: *mut u8, s: &str, size: i32) -> i32 {
    if buf.is_null() || size <= 0 { return 0; }
    let n = s.len().min(size as usize - 1);
    std::ptr::copy_nonoverlapping(s.as_ptr(), buf, n);
    *buf.add(n) = 0;
    n as i32
}

/// Ein Pfad des Spiels ("C:\GPOLICE\RES.RDI") im Spielordner; auch der einer CD ("D:\...").
pub fn host_path(p: &str) -> PathBuf {
    let p = if p.as_bytes().get(1) == Some(&b':') { &p[2..] } else { p };
    let mut o = game::dir().to_path_buf();
    // nie aus dem Spielordner hinaus
    o.extend(p.split(['\\', '/']).filter(|s| !matches!(*s, "" | "." | "..")).skip_while(|s| s.eq_ignore_ascii_case("GPOLICE")));
    o
}

unsafe fn host(name: *const u8) -> Vec<u16> {
    wide(&host_path(&text(name)).to_string_lossy())
}

// ---- Die Funktionen ----------------------------------------------------------------------------

unsafe extern "system" fn module_handle(name: *const u8) -> H {
    if name.is_null() { image::BASE } else { GetModuleHandleA(name) }
}

const FILE_NAME: &str = "C:\\GPOLICE\\GPOLICE.EXE\0";

unsafe extern "system" fn module_file_name(_module: H, buf: *mut u8, size: i32) -> i32 {
    put(buf, FILE_NAME.trim_end_matches('\0'), size)
}
unsafe extern "system" fn module_file_name_w(_module: H, buf: *mut u16, size: i32) -> i32 {
    let name = FILE_NAME.trim_end_matches('\0');
    if buf.is_null() || size as usize <= name.len() { return 0; }
    for (i, c) in FILE_NAME.encode_utf16().enumerate() { *buf.add(i) = c; }
    name.len() as i32
}
unsafe extern "system" fn command_line() -> *const u8 {
    FILE_NAME.as_ptr()
}
unsafe extern "system" fn command_line_w() -> *const u16 {
    static W: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    W.get_or_init(|| FILE_NAME.encode_utf16().collect()).as_ptr()
}
unsafe extern "system" fn current_directory(size: i32, buf: *mut u8) -> i32 {
    put(buf, registry::FOLDER, size)
}
/// Windows 98.
unsafe extern "system" fn version() -> u32 {
    0xc0000a04
}
/// Das Spiel macht seinen Code beschreibbar und nähme ihm dabei das Recht, ausgeführt zu werden.
/// Bei uns ist er ohnehin beides.
unsafe extern "system" fn virtual_protect(_at: usize, _size: usize, _new: u32, old: *mut u32) -> i32 {
    if !old.is_null() { *old = PAGE_RWX; }
    1
}
/// So viel, wie ein guter Rechner damals hatte: bei Gigabyte rechnet das Spiel ins Minus.
unsafe extern "system" fn memory_status(s: *mut [u32; 8]) {
    let m = 1 << 20;
    *s = [32, 25, 256 * m, 192 * m, 512 * m, 448 * m, 2047 * m, 1900 * m];
}

unsafe extern "system" fn load_icon(_module: H, _name: usize) -> usize { 0 }
unsafe extern "system" fn load_image(_module: H, _name: usize, _kind: u32, _w: i32, _h: i32, _flags: u32) -> usize { 0 }
unsafe extern "system" fn zero() -> i32 { 0 }

unsafe extern "system" fn exit_process(code: u32) {
    game::exit(code);
}

unsafe extern "system" fn create_file(name: *const u8, access: u32, share: u32, _sa: H, disp: u32, flags: u32, template: H) -> isize {
    let h = CreateFileW(host(name).as_ptr(), access, share | 1, 0, disp, flags, template);
    let e = GetLastError();
    if h == -1 { log!("Datei fehlt: {} ({e})", text(name)); }
    SetLastError(e);
    h
}
unsafe extern "system" fn delete_file(name: *const u8) -> i32 {
    DeleteFileW(host(name).as_ptr())
}
unsafe extern "system" fn move_file(from: *const u8, to: *const u8) -> i32 {
    MoveFileExW(host(from).as_ptr(), host(to).as_ptr(), 0)
}
unsafe extern "system" fn file_attributes(name: *const u8) -> u32 {
    GetFileAttributesW(host(name).as_ptr())
}

unsafe extern "system" fn create_thread(sa: H, stack: usize, start: usize, arg: usize, flags: u32, id: *mut u32) -> H {
    let mut own = 0;
    let h = CreateThread(sa, stack, start, arg, flags | 4, &mut own);
    if !id.is_null() { *id = own; }
    if h == 0 { return 0; }
    SetThreadAffinityMask(h, game::CORE);
    if flags & 4 == 0 { ResumeThread(h); }
    h
}

// Windows kennt die Ressourcen der EXE nicht, weil wir sie selbst geladen haben.
unsafe extern "system" fn find_resource(_module: H, name: usize, kind: usize) -> usize {
    log!("Ressource {name:x} {kind:x} verlangt");
    0
}
unsafe extern "system" fn load_resource(_module: H, r: usize) -> usize { r }
unsafe extern "system" fn sizeof_resource(_module: H, _r: usize) -> u32 { 0 }

unsafe extern "system" fn message_box(hwnd: H, body: *const u8, title: *const u8, kind: u32) -> i32 {
    let (body, title) = (text(body), text(title));
    log!("Meldung des Spiels: {title}: {body}");
    // eine andere Scheibe: die haben wir vielleicht auch importiert
    let disc = body.to_ascii_lowercase().find("disc ").and_then(|i| body.as_bytes().get(i + 5)).map_or(0, |c| c.wrapping_sub(b'0') as usize);
    if (1..=9).contains(&disc) && music::insert(disc) { return if kind & 15 == 5 { 4 } else { 1 }; }
    // im Test ohne Rückfrage weiter
    if env("GP_BATCH").is_some() { return if matches!(kind & 15, 3 | 4) { 6 } else { 1 }; }
    MessageBoxW(hwnd, wide(&body).as_ptr(), wide(&title).as_ptr(), kind)
}
