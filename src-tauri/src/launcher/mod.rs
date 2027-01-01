//! Der Launcher: Import der Spieldaten, Auswahl der Fassung, Einstellungen, Tastenbelegung und Start. Die Oberfläche liegt in ../ui.

pub mod archive;
pub mod inno;
pub mod host;
pub mod import;
pub mod start;

use crate::{controls::{self, Keys, ROWS}, image, lang::{self, tr}, native::{env, H}, registry, settings};
use serde::Serialize;
use std::{path::{Path, PathBuf}, sync::Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};

#[derive(Default)]
struct Folder(Mutex<Option<PathBuf>>);

/// In unserem Ordner: der gewählte Spielordner, die Fenstergröße, die importierten Fassungen.
const REMEMBERED: &str = "spielordner.txt";
const SIZE: &str = "fenster.txt";
const LANGUAGE: &str = "sprache.txt";
const GAMES: &str = "spiele";
/// Wohin die Spieldaten kommen: "programm" oder "benutzer"; ohne Datei entscheidet `beside`.
const PLACE: &str = "ablage.txt";
/// Der Ordner neben dem Programm.
const GAMEDATA: &str = "gamedata";

#[derive(Serialize)]
struct View {
    /// "de" oder "en".
    language: &'static str,
    folder: Option<String>,
    /// Die erkannte Fassung oder was fehlt.
    version: Option<&'static str>,
    problem: Option<String>,
    versions: Vec<Version>,
    /// Die Spieldaten liegen neben dem Programm, und in welchem Ordner.
    beside: bool,
    place: String,
    /// Name und Wert, wie in registry.txt.
    values: Vec<(&'static str, u32)>,
    keys: Vec<Row>,
    /// Was von den CDs da ist, in Worten.
    extras: Vec<String>,
}

#[derive(Serialize)]
struct Version { name: String, folder: String }

#[derive(Serialize)]
struct Row { action: usize, text: &'static str, keys: [u8; 2], names: [String; 2] }

fn rows(keys: &Keys) -> Vec<Row> {
    ROWS.iter().map(|&(action, text)| Row {
        action, text: tr(text), keys: keys[action], names: keys[action].map(controls::name),
    }).collect()
}

/// Musik und Filme sind Zugaben: das Spiel läuft auch ohne.
fn extras(dir: &Path) -> Vec<String> {
    let files = |d: &Path, end: &str| std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(end)).count();
    let songs: Vec<usize> = (1..=2).map(|n| files(&dir.join(format!("cd{n}")), ".wav")).collect();
    let films = files(dir, ".mpg");
    let mut all = vec![];
    for (i, n) in songs.iter().enumerate().filter(|s| *s.1 > 0) { all.push(format!("CD {}: {n} {}", i + 1, tr("Musikstücke"))); }
    if films > 0 { all.push(format!("{films} {}", tr("Filme"))); }
    if all.is_empty() { all.push(tr("Ohne CD-Musik und Filme").into()); }
    all
}

/// Unser Ordner in den Anwendungsdaten des Benutzers.
fn data(app: &AppHandle) -> Option<PathBuf> {
    // zum Prüfen, ohne den echten anzufassen
    env("GP_DATA").map(PathBuf::from).or_else(|| app.path().app_local_data_dir().ok())
}

/// Zuerst hieß das Projekt GPolice: was dessen Ordner enthält und hier noch fehlt, zieht um.
fn move_in() {
    let Some(new) = env("GP_DATA").map(PathBuf::from).or_else(|| Some(PathBuf::from(env("LOCALAPPDATA")?).join("callistoredux.launcher"))) else { return };
    let old = new.with_file_name("gpolice.launcher");
    if !old.is_dir() || std::fs::create_dir_all(&new).is_err() { return; }
    // der gemerkte Spielordner zuletzt: er kann in den Spielen liegen
    for name in [GAMES, SIZE, LANGUAGE, REMEMBERED] {
        if !old.join(name).exists() || new.join(name).exists() { continue; }
        // etwa weil die alte Fassung noch läuft; der nächste Start versucht es wieder
        if std::fs::rename(old.join(name), new.join(name)).is_err() { return; }
    }
    if let Ok(text) = std::fs::read_to_string(new.join(REMEMBERED)) {
        if let Ok(rest) = Path::new(&text).strip_prefix(&old) { write(&new.join(REMEMBERED), &new.join(rest).to_string_lossy()); }
    }
    // übrig ist nur noch der Zwischenspeicher der Oberfläche
    let _ = std::fs::remove_dir_all(old.join("EBWebView"));
    let _ = std::fs::remove_dir(old);
}

/// Die beiden Orte für importierte Fassungen: neben dem Programm und in den Anwendungsdaten.
fn places(app: &AppHandle) -> [Option<PathBuf>; 2] {
    [std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join(GAMEDATA))), data(app).map(|d| d.join(GAMES))]
}

/// Liegt das Programm dort, wo es bleibt und wo wir schreiben dürfen? Direkt aus einer ZIP gestartet
/// liegt es im Ordner für vorübergehende Dateien.
fn settled() -> bool {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().and_then(|d| d.canonicalize().ok())) else { return false };
    std::env::temp_dir().canonicalize().is_ok_and(|t| !dir.starts_with(t)) && import::writable(&dir)
}

/// Kommen die Spieldaten neben das Programm? Solange nichts gewählt ist: ja, außer es geht dort nicht
/// oder es gibt schon welche in den Anwendungsdaten (bis 0.1.2 der einzige Ort).
fn beside(app: &AppHandle) -> bool {
    match data(app).and_then(|d| std::fs::read_to_string(d.join(PLACE)).ok()).as_deref().map(str::trim) {
        Some("programm") => true,
        Some("benutzer") => false,
        _ => {
            static SETTLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            places(app)[1].as_ref().is_none_or(|p| import::installed(p).is_empty()) && *SETTLED.get_or_init(settled)
        }
    }
}

fn write(file: &Path, text: &str) {
    let _ = std::fs::create_dir_all(file.parent().unwrap());
    let _ = std::fs::write(file, text);
}

fn view(folder: Option<&Path>) -> View {
    let mut v = View { language: lang::code(), folder: folder.map(|f| f.display().to_string()), version: None, problem: None, versions: vec![], beside: false, place: String::new(), values: vec![], keys: vec![], extras: vec![] };
    let Some(dir) = folder else {
        v.problem = Some(tr("Importiere die Spieldaten von deiner CD, aus einem Abbild oder einem Ordner.").into());
        return v;
    };
    match image::identify(&dir.join(image::EXE)) {
        Ok(name) => v.version = Some(tr(name)),
        Err(e) => { v.problem = Some(e); return v; }
    }
    registry::open(dir);
    v.values = settings::ALL.iter().enumerate().map(|(i, s)| (s.0, settings::stored(i))).collect();
    v.extras = extras(dir);
    v.keys = rows(&controls::stored());
    v
}

/// Fassungen zur Auswahl: importierte und der Spielordner neben dem Programm.
fn versions(app: &AppHandle, now: Option<&Path>) -> Vec<Version> {
    let places = places(app);
    let list = |i: usize| places[i].as_ref().map(|p| import::installed(p)).unwrap_or_default();
    let here = !beside(app) as usize;
    let mut all = list(here);
    let imported = all.len();
    all.extend(list(1 - here));
    let elsewhere = all.len();
    for p in start::find_game().into_iter().chain(now.map(Path::to_path_buf)) {
        if !all.contains(&p) { all.push(p); }
    }
    all.iter().enumerate().filter_map(|(i, p)| {
        let name = image::identify(&p.join(image::EXE)).ok()?;
        Some(Version { name: if i < imported { tr(name).into() } else { format!("{} {}", tr(name), tr(if i < elsewhere { "(anderer Speicherort)" } else { "(eigener Ordner)" })) }, folder: p.display().to_string() })
    }).collect()
}

fn answer(app: &AppHandle) -> View {
    let state = app.state::<Folder>();
    let now = state.0.lock().unwrap().clone();
    let mut v = view(now.as_deref());
    v.versions = versions(app, now.as_deref());
    v.beside = beside(app);
    v.place = places(app)[!v.beside as usize].as_ref().map(|p| p.display().to_string()).unwrap_or_default();
    if v.version.is_some() { shape(); }
    v
}

/// Das Fenster im Bildformat der gewählten Fassung.
fn shape() {
    host::shape(settings::shape(settings::stored(0) != 0, settings::stored(settings::index(settings::FORMAT))));
}

fn choose_folder(app: &AppHandle, p: PathBuf) {
    if let Some(d) = data(app) { write(&d.join(REMEMBERED), &p.to_string_lossy()); }
    *app.state::<Folder>().0.lock().unwrap() = Some(p);
}

#[tauri::command]
fn load(app: AppHandle) -> View {
    answer(&app)
}

/// Stellt die Sprache um und merkt sie sich.
#[tauri::command]
fn set_language(app: AppHandle, code: String) -> View {
    lang::choose(&code);
    if let Some(d) = data(&app) { write(&d.join(LANGUAGE), lang::code()); }
    answer(&app)
}

/// Eine der Fassungen aus der Liste.
#[tauri::command]
fn select(app: AppHandle, folder: String) -> Result<View, String> {
    let p = PathBuf::from(folder);
    image::identify(&p.join(image::EXE))?;
    choose_folder(&app, p);
    Ok(answer(&app))
}

/// Benutzt einen Ordner dort, wo er ist.
#[tauri::command]
async fn choose(app: AppHandle, window: WebviewWindow) -> Result<View, String> {
    let picked = rfd::AsyncFileDialog::new().set_parent(&window).set_title(tr("Ordner mit GPOLICE.EXE wählen")).pick_folder().await;
    if let Some(p) = picked {
        // auch der Ordner darüber ist recht
        let p = p.path().to_path_buf();
        let p = [p.clone(), p.join("GPOLICE"), p.join("G-Police")].into_iter().find(|d| d.join(image::EXE).is_file()).unwrap_or(p);
        choose_folder(&app, p);
    }
    Ok(answer(&app))
}

/// Import oder Umzug, nie beides zugleich.
static BUSY: Mutex<()> = Mutex::new(());

/// Meldet der Oberfläche den Fortschritt in Prozent.
fn teller(app: &AppHandle) -> impl FnMut(u64, u64) + Send + 'static {
    let (app, mut last) = (app.clone(), u64::MAX);
    move |done, total| {
        let now = done * 100 / total.max(1);
        if now != last { let _ = app.emit("import", now); }
        last = now;
    }
}

/// Wählt den Ort für die Spieldaten; was wir schon importiert haben, zieht mit allen Spielständen um.
/// Gibt es eine Fassung am neuen Ort schon, bleiben beide, wo sie sind.
#[tauri::command]
async fn set_place(app: AppHandle, beside: bool) -> Result<View, String> {
    let unreachable = || tr("Der Ordner für die Spieldaten ist nicht erreichbar.").to_string();
    let [program, user] = places(&app);
    let (from, to) = if beside { (user, program) } else { (program, user) };
    let (from, to) = (from.ok_or_else(unreachable)?, to.ok_or_else(unreachable)?);
    if beside && !to.parent().is_some_and(import::writable) { return Err(tr("In den Ordner des Programms lässt sich nicht schreiben.").into()); }
    let (mut tell, mover) = (teller(&app), app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let _only = BUSY.try_lock().map_err(|_| tr("Es läuft schon ein Import.").to_string())?;
        for old in import::installed(&from) {
            let Some(new) = import::relocate(&old, &to, &mut tell)? else { continue };
            let chosen = mover.state::<Folder>().0.lock().unwrap().as_deref() == Some(&old);
            if chosen { choose_folder(&mover, new); }
        }
        let _ = std::fs::remove_dir(&from); // nur wenn er leer ist
        Ok::<_, String>(())
    }).await.map_err(|e| e.to_string())??;
    if let Some(d) = data(&app) { write(&d.join(PLACE), if beside { "programm" } else { "benutzer" }); }
    Ok(answer(&app))
}

/// Importiert die Spieldaten: "file" und "folder" fragen nach, sonst ist es ein Pfad.
#[tauri::command]
async fn import_game(app: AppHandle, window: WebviewWindow, from: String) -> Result<View, String> {
    let ask = rfd::AsyncFileDialog::new().set_parent(&window);
    let picked = match from.as_str() {
        "file" => ask.set_title(tr("CD-Abbild oder ZIP wählen")).add_filter(tr("CD-Abbild oder ZIP"), &["iso", "bin", "cue", "img", "zip"]).add_filter(tr("Alle Dateien"), &["*"]).pick_file().await,
        "folder" => ask.set_title(tr("Ordner mit den Spieldaten wählen")).pick_folder().await,
        path => Some(PathBuf::from(path).into()),
    };
    let Some(picked) = picked.map(|p| p.path().to_path_buf()) else { return Ok(answer(&app)) };
    let near = beside(&app);
    let root = places(&app)[!near as usize].clone().ok_or(tr("Der Ordner für die Spieldaten ist nicht erreichbar."))?;
    if near && !root.parent().is_some_and(import::writable) { return Err(tr("In den Ordner des Programms lässt sich nicht schreiben.").into()); }
    let now = app.state::<Folder>().0.lock().unwrap().clone();
    // die zweite CD gehört zur gewählten Fassung, aber nur, wenn wir sie selbst importiert haben
    let now = now.filter(|n| n.starts_with(&root));
    let mut tell = teller(&app);
    let folder = tauri::async_runtime::spawn_blocking(move || {
        let _only = BUSY.try_lock().map_err(|_| tr("Es läuft schon ein Import.").to_string())?;
        import::run(&picked, &root, now.as_deref(), &mut tell)
    }).await.map_err(|e| e.to_string())??;
    // die eigenen Einstellungen und Tasten gelten auch für die neue Fassung
    let old = app.state::<Folder>().0.lock().unwrap().clone();
    for name in ["registry.txt"] {
        if let Some(old) = old.as_ref().map(|o| o.join(name)).filter(|o| o.is_file() && !folder.join(name).exists()) { let _ = std::fs::copy(old, folder.join(name)); }
    }
    choose_folder(&app, folder);
    Ok(answer(&app))
}

/// Ändert einen Wert; unbekannte Namen gibt es nicht.
#[tauri::command]
fn set(name: String, value: u32) -> Result<(), String> {
    if !settings::ALL.iter().any(|s| s.0 == name) { return Err(format!("{name} ist keine Einstellung")); }
    registry::set_number(&name, value);
    registry::save();
    if name == settings::FORMAT || name == settings::ALL[0].0 { shape(); }
    Ok(())
}

/// Belegt einen Platz (Taste 0 leert ihn); liefert die Belegung und einen Hinweis.
#[tauri::command]
fn assign(action: usize, slot: usize, key: u8) -> Result<(Vec<Row>, String), String> {
    if action >= controls::COUNT || slot > 1 { return Err(tr("Diese Aktion gibt es nicht").into()); }
    let mut keys = controls::stored();
    let mut note = String::new();
    if key == 0 { keys[action][slot] = 0; } else if let Some(was) = controls::assign(&mut keys, action, slot, key) {
        note = controls::was(key, was);
    }
    controls::store(&keys);
    Ok((rows(&keys), note))
}

#[tauri::command]
fn default_keys() -> Vec<Row> {
    controls::store(&controls::DEFAULTS);
    rows(&controls::DEFAULTS)
}

/// Startet das Spiel in unserem Fenster und liest danach neu ein, was im Spiel geändert wurde.
#[tauri::command]
async fn play(app: AppHandle, window: WebviewWindow, folder: State<'_, Folder>) -> Result<View, String> {
    let dir = folder.0.lock().unwrap().clone().ok_or(tr("Kein Spielordner gewählt"))?;
    lang::store();
    let result = tauri::async_runtime::spawn_blocking(move || start::play(&dir, host::handle())).await;
    if host::ended() {
        let _ = window.close();
    }
    let code = result.map_err(|e| e.to_string())??;
    // ein Absturz; schließt man das Fenster, endet das Spiel mit -1
    if code >> 28 == 0xc { return Err(format!("{} ({code:x})", tr("Das Spiel wurde unerwartet beendet. Näheres steht in callistoredux.log im Spielordner."))); }
    Ok(answer(&app))
}

pub fn run() -> i32 {
    move_in();
    let app = tauri::Builder::default()
        .manage(Folder::default())
        .setup(|app| {
            let read = |name: &str| data(app.handle()).and_then(|d| std::fs::read_to_string(d.join(name)).ok());
            lang::choose(&read(LANGUAGE).unwrap_or_default());
            let saved = read(REMEMBERED).map(PathBuf::from).filter(|p| p.join(image::EXE).is_file());
            let found = saved.or_else(start::find_game).or_else(|| places(app.handle()).into_iter().flatten().flat_map(|p| import::installed(&p)).next());
            // das Format vor der Größe
            if let Some(dir) = &found { registry::open(dir); }
            shape();
            *app.state::<Folder>().0.lock().unwrap() = found;
            let window = app.get_webview_window("main").ok_or("Fenster fehlt")?;
            host::adopt(window.hwnd()?.0 as H, &read(SIZE).unwrap_or_default());
            Ok(())
        })
        .on_window_event(|window, event| if let WindowEvent::CloseRequested { .. } = event {
            if let Some(d) = data(window.app_handle()) { write(&d.join(SIZE), &host::size()); }
        })
        .invoke_handler(tauri::generate_handler![load, set_language, select, choose, set_place, import_game, set, assign, default_keys, play])
        .run(tauri::generate_context!());
    match app {
        Ok(()) => 0,
        Err(e) => start::fail(&format!("{} {e}", tr("Der Launcher lässt sich nicht öffnen:"))),
    }
}
