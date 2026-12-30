//! Die Registry des Spiels als registry.txt im Spielordner. Die echte Windows-Registry bleibt
//! unberührt.
//!
//! Dateiformat und Aufbau nach src/platform/advapi32.rs von future_rust_cop (MIT, Copyright (c)
//! 2026 RadiatorTwo), über Precinct Redux; siehe third_party/future_rust_cop-LICENSE.txt.

use crate::native::text;
use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}, sync::Mutex};

const ROOT: &str = r"HKEY_LOCAL_MACHINE\SOFTWARE\Psygnosis\Studios\G-Police";
/// Unser eigener Schlüssel darin.
const OWN: &str = r"HKEY_LOCAL_MACHINE\SOFTWARE\Psygnosis\Studios\G-Police\Launcher";
/// Fragt das Spiel, um japanische Systeme zu erkennen.
const CODEPAGE: &str = r"HKEY_LOCAL_MACHINE\System\CurrentControlSet\control\Nls\Codepage";
/// Der Spielordner, wie ihn das Spiel sieht.
pub const FOLDER: &str = r"C:\GPOLICE";
const NOT_FOUND: i32 = 2;
const MORE_DATA: i32 = 234;
const NO_MORE: i32 = 259;

struct Value { name: String, kind: u32, data: Vec<u8> }
#[derive(Default)]
struct Key { path: String, values: BTreeMap<String, Value> }

#[derive(Default)]
struct Store {
    file: PathBuf,
    /// Groß- und Kleinschreibung zählt nicht: geordnet nach der großgeschriebenen Form.
    keys: BTreeMap<String, Key>,
    open: Option<HashMap<u32, String>>,
    next: u32,
}

static STORE: Mutex<Store> = Mutex::new(Store { file: PathBuf::new(), keys: BTreeMap::new(), open: None, next: 0x1000 });

fn upper(s: &str) -> String {
    s.to_ascii_uppercase()
}
fn latin(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u8).chain([0]).collect()
}

impl Key {
    fn set(&mut self, name: &str, kind: u32, data: Vec<u8>) {
        let v = self.values.entry(upper(name)).or_insert_with(|| Value { name: name.into(), kind, data: vec![] });
        (v.kind, v.data) = (kind, data);
    }
}

impl Store {
    fn key(&mut self, path: &str) -> &mut Key {
        self.keys.entry(upper(path)).or_insert_with(|| Key { path: path.into(), values: BTreeMap::new() })
    }

    fn save(&self) {
        let mut o = String::new();
        for k in self.keys.values().filter(|k| k.path != CODEPAGE) {
            o += &format!("[{}]\n", k.path);
            for v in k.values.values() {
                let d = &v.data;
                let body = d.split_last().filter(|(z, b)| **z == 0 && b.iter().all(|&c| c >= 32));
                let t = match (v.kind, <[u8; 4]>::try_from(d.as_slice()), body) {
                    (4, Ok(n), _) => format!("dword:{:08x}", u32::from_le_bytes(n)),
                    (1, _, Some((_, b))) => format!("sz:{}", b.iter().map(|&c| c as char).collect::<String>()),
                    (kind, ..) => format!("hex({kind}):{}", d.iter().map(|b| format!("{b:02x}")).collect::<String>()),
                };
                o += &format!("{} = {t}\n", v.name);
            }
            o += "\n";
        }
        if let Err(e) = std::fs::write(&self.file, o) {
            crate::log!("registry.txt nicht gespeichert: {e}");
        }
    }

    fn path_of(&self, h: u32, sub: &str) -> Option<String> {
        let b = match h {
            0x80000000 => "HKEY_CLASSES_ROOT",
            0x80000001 => "HKEY_CURRENT_USER",
            0x80000002 => "HKEY_LOCAL_MACHINE",
            _ => self.open.as_ref()?.get(&h)?,
        };
        let s = sub.trim_matches('\\');
        Some(if s.is_empty() { b.into() } else { format!("{b}\\{s}") })
    }

    fn exists(&self, p: &str) -> bool {
        let p = upper(p);
        let below = format!("{p}\\");
        !p.contains('\\') || self.keys.keys().any(|k| *k == p || k.starts_with(&below))
    }

    fn handle(&mut self, p: String) -> u32 {
        self.next += 4;
        self.open.get_or_insert_default().insert(self.next, p);
        self.next
    }
}

fn parse(v: &str) -> Option<(u32, Vec<u8>)> {
    if let Some(n) = v.strip_prefix("dword:") {
        return Some((4, u32::from_str_radix(n, 16).ok()?.to_le_bytes().to_vec()));
    }
    if let Some(s) = v.strip_prefix("sz:") { return Some((1, latin(s))); }
    let (kind, hex) = v.strip_prefix("hex(")?.split_once("):")?;
    let data = (0..hex.len() / 2).map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect::<Option<_>>()?;
    Some((kind.parse().ok()?, data))
}

/// Liest registry.txt aus dem Spielordner.
pub fn open(dir: &Path) {
    let mut s = STORE.lock().unwrap();
    s.file = dir.join("registry.txt");
    s.keys.clear();
    let bytes = std::fs::read(&s.file).unwrap_or_default();
    let all = String::from_utf8_lossy(&bytes);
    let mut path = None;
    for line in all.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(p) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            s.key(p);
            path = Some(p);
        } else if let (Some(p), Some((name, v))) = (path, line.split_once('=')) {
            if let Some((kind, data)) = parse(v.trim()) { s.key(p).set(name.trim(), kind, data); }
        }
    }
    // hat sonst das Installationsprogramm eingetragen
    s.key(ROOT).set("Path", 1, latin(FOLDER));
    s.key(CODEPAGE).set("ACP", 1, latin("1252"));
}

pub fn save() {
    STORE.lock().unwrap().save();
}

/// Einer unserer eigenen Werte.
pub fn number(name: &str) -> Option<u32> {
    let s = STORE.lock().unwrap();
    let v = s.keys.get(&upper(OWN))?.values.get(&upper(name))?;
    Some(u32::from_le_bytes(v.data.as_slice().try_into().ok()?))
}

pub fn set_number(name: &str, value: u32) {
    STORE.lock().unwrap().key(OWN).set(name, 4, value.to_le_bytes().to_vec());
}

// ---- Die Funktionen für das Spiel --------------------------------------------------------------

pub unsafe extern "system" fn open_key(h: u32, sub: *const u8, _options: u32, _access: u32, result: *mut u32) -> i32 {
    let mut s = STORE.lock().unwrap();
    match s.path_of(h, &text(sub)).filter(|p| s.exists(p)) {
        Some(p) => { *result = s.handle(p); 0 }
        None => NOT_FOUND,
    }
}

pub unsafe extern "system" fn create_key(h: u32, sub: *const u8, result: *mut u32) -> i32 {
    create_key_ex(h, sub, 0, 0, 0, 0, 0, result, std::ptr::null_mut())
}

#[allow(clippy::too_many_arguments)]
pub unsafe extern "system" fn create_key_ex(h: u32, sub: *const u8, _r: u32, _cls: usize, _options: u32, _access: u32, _sa: usize, result: *mut u32, disp: *mut u32) -> i32 {
    let mut s = STORE.lock().unwrap();
    let Some(p) = s.path_of(h, &text(sub)) else { return NOT_FOUND };
    if !disp.is_null() { *disp = if s.exists(&p) { 2 } else { 1 }; }
    s.key(&p);
    *result = s.handle(p);
    0
}

pub unsafe extern "system" fn close_key(h: u32) -> i32 {
    if let Some(o) = STORE.lock().unwrap().open.as_mut() { o.remove(&h); }
    0
}

unsafe fn give(v: &Value, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32 {
    if !kind.is_null() { *kind = v.kind; }
    if size.is_null() { return 0; }
    let room = std::mem::replace(&mut *size, v.data.len() as u32) as usize;
    if data.is_null() { return 0; }
    if room < v.data.len() { return MORE_DATA; }
    std::ptr::copy_nonoverlapping(v.data.as_ptr(), data, v.data.len());
    0
}

pub unsafe extern "system" fn query_value(h: u32, name: *const u8, _r: usize, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32 {
    let s = STORE.lock().unwrap();
    let Some(p) = s.path_of(h, "") else { return NOT_FOUND };
    match s.keys.get(&upper(&p)).and_then(|k| k.values.get(&upper(&text(name)))) { Some(v) => give(v, kind, data, size), None => NOT_FOUND }
}

#[allow(clippy::too_many_arguments)]
pub unsafe extern "system" fn enum_value(h: u32, i: u32, name: *mut u8, name_size: *mut u32, _r: usize, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32 {
    let s = STORE.lock().unwrap();
    let Some(p) = s.path_of(h, "") else { return NOT_FOUND };
    let Some(v) = s.keys.get(&upper(&p)).and_then(|k| k.values.values().nth(i as usize)) else { return NO_MORE };
    let n = latin(&v.name);
    if (*name_size as usize) < n.len() { return MORE_DATA; }
    std::ptr::copy_nonoverlapping(n.as_ptr(), name, n.len());
    *name_size = n.len() as u32 - 1;
    give(v, kind, data, size)
}

pub unsafe extern "system" fn set_value(h: u32, name: *const u8, _r: u32, kind: u32, data: *const u8, size: u32) -> i32 {
    let name = text(name);
    let mut s = STORE.lock().unwrap();
    let Some(p) = s.path_of(h, "") else { return NOT_FOUND };
    let mut d = if size == 0 { vec![] } else { std::slice::from_raw_parts(data, size as usize).to_vec() };
    // das Spiel misst manche Texte, bevor es sie verlängert; Windows 95 nahm sie trotzdem ganz
    if kind == 1 && !data.is_null() { d = std::ffi::CStr::from_ptr(data.cast()).to_bytes_with_nul().to_vec(); }
    s.key(&p).set(&name, kind, d);
    s.save();
    0
}
