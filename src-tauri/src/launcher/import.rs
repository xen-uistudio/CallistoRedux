//! Holt die Spieldateien aus einem CD-Abbild, einer ZIP, einem Setup-Paket oder einem Ordner. Jede Fassung bekommt einen
//! eigenen Ordner; Spielstände und Einstellungen darin bleiben erhalten. Die Musik der CD kommt als
//! WAV nach cd1 oder cd2, für die zweite CD genügt ein weiterer Import.

use crate::{archive::{self, Archive, INSTALLER}, image, lang::tr};
use std::{fs, io::{self, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}};

/// Ohne diese läuft das Spiel nicht.
const NEEDED: [&str; 5] = ["RES.RDA", "RES.RDI", "RES.RDR", "RES.RDT", "RES.RDX"];
/// Gehört dem Spieler: nur übernehmen, wo es noch fehlt.
const OWN: [&str; 3] = ["GPOLICE.CFG", "GPOLICE.SAV", "registry.txt"];
const IMAGES: [&str; 5] = [".cue", ".iso", ".bin", ".img", ".zip"];
const RAW: u64 = 2352;
/// Auf der fünften Spur unterscheiden sich die beiden CDs: so lang (in Rahmen) ist sie auf der zweiten.
const FIFTH_ON_TWO: i64 = 0x9bb;

type Tell<'a> = &'a mut dyn FnMut(u64, u64);

/// Zählt mit, wie viel geschrieben ist.
struct Counted<'a, 'b> { to: fs::File, done: &'a mut u64, total: u64, tell: &'a mut (dyn FnMut(u64, u64) + 'b) }

impl Write for Counted<'_, '_> {
    fn write(&mut self, d: &[u8]) -> io::Result<usize> {
        let n = self.to.write(d)?;
        *self.done += n as u64;
        (self.tell)(*self.done, self.total);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> { self.to.flush() }
}

/// Der angefangene Import; verschwindet am Ende in jedem Fall wieder.
struct Work(PathBuf);
impl Drop for Work {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

/// Eine Spur der CD: Anfang und Länge in Rahmen, und wo sie in welcher Datei liegt.
#[derive(Debug, PartialEq)]
struct Track { file: PathBuf, at: u64, start: u32, len: u32, music: bool }

fn is(a: &str, b: &str) -> bool { a.eq_ignore_ascii_case(b) }
fn ends(name: &str, with: &str) -> bool { name.to_ascii_lowercase().ends_with(with) }
fn harmless(name: &str) -> bool { !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || "_-. ".contains(c)) }
fn failed(e: impl std::fmt::Display) -> String { format!("{} {e}", tr("Der Import ist fehlgeschlagen:")) }

/// Der Ordner im Archiv, in dem das Programm liegt, mit den Spieldaten daneben, falls es mehrere gibt.
fn game(a: &Archive) -> Option<String> {
    let has = |dir: &str, name: &str| a.entries.iter().any(|e| { let (d, n) = e.split(); is(d, dir) && is(n, name) });
    let mut dirs: Vec<String> = a.entries.iter().map(|e| e.split()).filter(|e| is(e.1, image::EXE)).map(|e| e.0.to_string()).collect();
    dirs.sort_by_key(|d| !has(d, NEEDED[0]));
    dirs.into_iter().next()
}

fn films(a: &Archive) -> bool {
    a.entries.iter().any(|e| ends(&e.path, ".mpg"))
}

/// Eine CUE-Datei, Zeile für Zeile. `length`: die Größe einer Datei in Byte.
fn read_cue(cue: &Path, text: &str, length: &dyn Fn(&Path) -> u64) -> Vec<Track> {
    struct Raw { file: usize, music: bool, sector: u64, pause: u32, at: Option<u32>, before: Option<u32> }
    let time = |s: &str| {
        let mut p = s.split(':').map(|n| n.parse::<u32>().ok());
        Some((p.next()?? * 60 + p.next()??) * 75 + p.next()??)
    };
    let (mut files, mut raw): (Vec<PathBuf>, Vec<Raw>) = (vec![], vec![]);
    for l in text.lines().map(str::trim) {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.first().map(|w| w.to_ascii_uppercase()).as_deref() {
            Some("FILE") => {
                let name = if let Some(q) = l.split('"').nth(1) { q } else { w.get(1).copied().unwrap_or("") };
                // nur neben der CUE-Datei
                files.push(cue.with_file_name(Path::new(name).file_name().unwrap_or_default()));
            }
            Some("TRACK") if !files.is_empty() => {
                let kind = w.get(2).copied().unwrap_or("").to_ascii_uppercase();
                let sector = kind.split_once('/').and_then(|k| k.1.parse().ok()).unwrap_or(RAW);
                raw.push(Raw { file: files.len() - 1, music: kind == "AUDIO", sector, pause: 0, at: None, before: None });
            }
            Some("PREGAP") => if let Some(r) = raw.last_mut() { r.pause = w.get(1).and_then(|t| time(t)).unwrap_or(0); },
            Some("INDEX") => if let (Some(r), Some(t)) = (raw.last_mut(), w.get(2).and_then(|t| time(t))) {
                match w[1].parse() { Ok(0) => r.before = Some(t), Ok(1) => r.at = Some(t), _ => {} }
            },
            _ => {}
        }
    }
    let mut out = vec![];
    // 150 Rahmen Vorlauf hat jede CD
    let (mut base, mut last) = (150u32, usize::MAX);
    for (i, r) in raw.iter().enumerate() {
        let Some(at) = r.at else { continue };
        if last != usize::MAX && r.file != last { base += (length(&files[last]) / raw[i - 1].sector.max(1)) as u32; }
        last = r.file;
        base += r.pause;
        let frames = (length(&files[r.file]) / r.sector.max(1)) as u32;
        let end = raw.get(i + 1).filter(|n| n.file == r.file).and_then(|n| n.before.or(n.at)).unwrap_or(frames);
        out.push(Track { file: files[r.file].clone(), at: at as u64 * r.sector, start: base + at, len: end.saturating_sub(at), music: r.music });
    }
    out
}

fn tracks(cue: &Path) -> Vec<Track> {
    let text = String::from_utf8_lossy(&fs::read(cue).unwrap_or_default()).into_owned();
    read_cue(cue, &text, &|f| fs::metadata(f).map_or(0, |m| m.len()))
}

/// Welche der beiden CDs das ist, an der Lage der Spuren erkannt.
fn disc(t: &[Track]) -> Option<usize> {
    if t.len() < 6 { return None; }
    let fifth = t[5].start as i64 - t[4].start as i64 - 150;
    Some(if (fifth - FIFTH_ON_TWO).abs() < 160 { 2 } else { 1 })
}

fn wav_head(bytes: u32) -> Vec<u8> {
    let mut h = b"RIFF".to_vec();
    h.extend((bytes + 36).to_le_bytes());
    h.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    h.extend(44100u32.to_le_bytes());
    h.extend(176400u32.to_le_bytes());
    h.extend(b"\x04\0\x10\0data");
    h.extend(bytes.to_le_bytes());
    h
}

/// Schreibt inhalt.txt und die Musik nach `to`.
fn music(t: &[Track], to: &Path, tell: Tell) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let total: u64 = t.iter().filter(|t| t.music).map(|t| t.len as u64 * RAW).sum();
    let mut done = 0;
    let mut list = String::new();
    for (i, t) in t.iter().enumerate() {
        list += &format!("{} {} {} {}\n", i + 1, t.start, t.len, if t.music { "musik" } else { "daten" });
        if !t.music { continue; }
        let mut from = fs::File::open(&t.file)?;
        from.seek(SeekFrom::Start(t.at))?;
        let bytes = t.len as u64 * RAW;
        let mut to = fs::File::create(to.join(format!("spur{:02}.wav", i + 1)))?;
        to.write_all(&wav_head(bytes as u32))?;
        io::copy(&mut io::BufReader::with_capacity(1 << 20, from.take(bytes)), &mut Counted { to, done: &mut done, total, tell })?;
    }
    fs::write(to.join("inhalt.txt"), list)
}

/// Öffnet, was der Benutzer gewählt hat; ein Abbild in einer ZIP oder einem Ordner wird mit geöffnet.
/// Liefert auch die CUE-Datei, wenn es eine gibt.
fn unwrap(from: &Path, work: &Path, tell: Tell) -> Result<(Archive, Option<PathBuf>), String> {
    let mut from = from.to_path_buf();
    for level in 0..3 {
        let mut a = archive::open(&from).map_err(|e| e.to_string())?;
        // neben einer BIN liegt meist ihre CUE
        let cue = [from.clone(), from.with_extension("cue")].into_iter().find(|p| ends(&p.to_string_lossy(), ".cue") && p.is_file());
        if game(&a).is_some() || films(&a) && !from.is_dir() || level == 2 { return Ok((a, cue)); }
        let Some(inner) = IMAGES.iter().find_map(|x| a.entries.iter().position(|e| ends(&e.path, x))) else { return Ok((a, cue)) };
        if from.is_dir() {
            from = from.join(a.entries[inner].path.replace('/', "\\"));
            continue;
        }
        // eine CUE braucht alles, was neben ihr liegt
        let dir = a.entries[inner].split().0.to_string();
        let all: Vec<usize> = if ends(&a.entries[inner].path, ".cue") {
            (0..a.entries.len()).filter(|&i| is(a.entries[i].split().0, &dir) && harmless(a.entries[i].split().1)).collect()
        } else { vec![inner] };
        let to = work.join(format!("abbild{level}"));
        fs::create_dir_all(&to).map_err(failed)?;
        let total = all.iter().map(|&i| a.entries[i].size).sum();
        let mut done = 0;
        for i in all {
            let name = if i == inner { format!("abbild{}", &a.entries[i].path[a.entries[i].path.len() - 4..]) } else { a.entries[i].split().1.to_string() };
            a.copy(i, &mut Counted { to: fs::File::create(to.join(&name)).map_err(failed)?, done: &mut done, total, tell }).map_err(failed)?;
            if i == inner { from = to.join(name); }
        }
    }
    unreachable!()
}

/// Importiert nach `root`\<Fassung> und liefert diesen Ordner. Ohne Programm darin (die zweite CD) geht es
/// in den Ordner `now`. `tell` bekommt erledigte und gesamte Byte.
pub fn run(from: &Path, root: &Path, now: Option<&Path>, tell: Tell) -> Result<PathBuf, String> {
    let work = Work(root.join("import.teil"));
    let _ = fs::remove_dir_all(&work.0); // Rest eines abgebrochenen Imports
    fs::create_dir_all(&work.0).map_err(failed)?;
    let (mut a, cue) = unwrap(from, &work.0, tell)?;
    let tracks = cue.map(|c| tracks(&c)).unwrap_or_default();

    // was wohin kommt; bei gleichem Namen gewinnt der erste Fundort
    let mut plan: Vec<(usize, String)> = vec![];
    let target = if let Some(base) = game(&a) {
        let at = a.entries.iter().position(|e| { let (d, n) = e.split(); is(d, &base) && is(n, image::EXE) }).unwrap();
        if a.entries[at].size > 8 << 20 { return Err(tr("Diese Fassung von GPOLICE.EXE wird nicht unterstützt.").into()); }
        let mut exe = vec![];
        a.copy(at, &mut exe).map_err(failed)?;
        let target = root.join(image::name(&exe)?);
        plan.push((at, image::EXE.into()));
        for near in [true, false] {
            for (i, e) in a.entries.iter().enumerate() {
                let (d, name) = e.split();
                if is(d, &base) != near || e.size == 0 || !harmless(name) { continue; }
                let wanted = NEEDED.iter().any(|n| is(n, name)) || near && OWN.iter().any(|n| is(n, name)) && !target.join(name).exists();
                if wanted && !plan.iter().any(|p| is(&p.1, name)) { plan.push((i, name.into())); }
            }
        }
        let missing: Vec<&str> = NEEDED.into_iter().filter(|m| !plan.iter().any(|p| is(&p.1, m))).collect();
        if !missing.is_empty() { return Err(format!("{} {}", tr("Die Spieldaten sind unvollständig. Es fehlt:"), missing.join(", "))); }
        target
    } else if films(&a) || tracks.iter().any(|t| t.music) {
        now.ok_or(tr("Das sieht nach der zweiten CD aus. Importiere zuerst die erste."))?.to_path_buf()
    } else if a.entries.iter().any(|e| ends(&e.path, ".cab") || is(e.split().1, "SETUP.EXE")) {
        return Err(tr(INSTALLER).into());
    } else {
        return Err(tr("Darin ist kein G-Police zu finden (GPOLICE.EXE fehlt).").into());
    };
    for (i, e) in a.entries.iter().enumerate() {
        let name = e.split().1;
        let useful = [".mpg", ".rdt", ".da"].iter().any(|x| ends(name, x)) || is(name, "LANG.DAT");
        if useful && e.size > 0 && harmless(name) && !plan.iter().any(|p| is(&p.1, name)) { plan.push((i, name.into())); }
    }

    let new = work.0.join("neu");
    fs::create_dir_all(&new).map_err(failed)?;
    let total: u64 = plan.iter().map(|p| a.entries[p.0].size).sum();
    let mut done = 0;
    for (i, to) in &plan {
        a.copy(*i, &mut Counted { to: fs::File::create(new.join(to)).map_err(failed)?, done: &mut done, total, tell }).map_err(|e| format!("{} ({to})", failed(e)))?;
    }
    // Version 1.19 hat auf beiden CDs die gleiche Musik, dort verrät es die Datei DISKn.RDT
    let has = |name: &str| a.entries.iter().any(|e| is(e.split().1, name));
    let disc = if has("DISK2.RDT") && !has("DISK1.RDT") { 2 } else { disc(&tracks).unwrap_or(if game(&a).is_some() { 1 } else { 2 }) };
    let mut songs: Vec<(usize, usize)> = a.entries.iter().enumerate().filter_map(|(i, e)| Some((song(e.split().1)?, i))).collect();
    songs.sort();
    let on_disc = tracks.iter().any(|t| t.music);
    let has_music = on_disc || !songs.is_empty();
    if on_disc { music(&tracks, &new.join("cd"), tell).map_err(failed)?; }
    else if has_music { music_from_ogg(&mut a, &songs, &new.join("cd"), tell)?; }

    // erst jetzt, wo alles vollständig da ist, kommt es an seinen Platz
    fs::create_dir_all(&target).map_err(failed)?;
    for (_, to) in &plan { fs::rename(new.join(to), target.join(to)).map_err(failed)?; }
    if has_music {
        let to = target.join(format!("cd{disc}"));
        fs::create_dir_all(&to).map_err(failed)?;
        for f in fs::read_dir(new.join("cd")).map_err(failed)?.flatten() { fs::rename(f.path(), to.join(f.file_name())).map_err(failed)?; }
    }
    Ok(target)
}

/// Die importierten Fassungen.
pub fn installed(root: &Path) -> Vec<PathBuf> {
    let mut all: Vec<_> = fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|d| d.join(image::EXE).is_file()).collect();
    all.sort();
    all
}

/// Dürfen wir in diesem Ordner Dateien anlegen?
pub fn writable(dir: &Path) -> bool {
    let probe = dir.join(format!("callisto-{}.tmp", std::process::id()));
    let ok = fs::OpenOptions::new().write(true).create_new(true).open(&probe).is_ok();
    let _ = fs::remove_file(probe);
    ok
}

/// Bringt eine Fassung nach `root` und liefert ihren neuen Ordner; None, wenn es sie dort schon gibt.
/// Auf einem anderen Laufwerk wird kopiert und das Alte erst gelöscht, wenn alles vollständig da ist.
pub fn relocate(from: &Path, root: &Path, tell: Tell) -> Result<Option<PathBuf>, String> {
    let moved = |e: io::Error| format!("{} {e}", tr("Der Umzug der Spieldaten ist fehlgeschlagen:"));
    let to = root.join(from.file_name().unwrap_or_default());
    if to.exists() { return Ok(None); }
    fs::create_dir_all(root).map_err(moved)?;
    match fs::rename(from, &to) {
        Ok(()) => return Ok(Some(to)),
        Err(e) if e.raw_os_error() == Some(17) => {} // ERROR_NOT_SAME_DEVICE
        Err(e) => return Err(moved(e)),
    }
    copy_then_remove(from, &to, root, tell).map_err(moved)?;
    Ok(Some(to))
}

fn copy_then_remove(from: &Path, to: &Path, root: &Path, tell: Tell) -> io::Result<()> {
    let (mut dirs, mut files) = (vec![PathBuf::new()], vec![]);
    let mut i = 0;
    while i < dirs.len() {
        for e in fs::read_dir(from.join(&dirs[i]))? {
            let e = e?;
            let (at, about) = (dirs[i].join(e.file_name()), e.metadata()?);
            if about.is_dir() { dirs.push(at); } else { files.push((at, about.len())); }
        }
        i += 1;
    }
    let work = Work(root.join("umzug.teil"));
    let _ = fs::remove_dir_all(&work.0);
    for d in &dirs { fs::create_dir_all(work.0.join(d))?; }
    let (total, mut done) = (files.iter().map(|f| f.1).sum(), 0);
    for (f, size) in &files {
        let mut out = Counted { to: fs::File::create(work.0.join(f))?, done: &mut done, total, tell };
        let n = io::copy(&mut io::BufReader::with_capacity(1 << 20, fs::File::open(from.join(f))?), &mut out)?;
        out.to.sync_all()?;
        if n != *size { return Err(io::Error::other(f.display().to_string())); }
    }
    fs::rename(&work.0, to)?;
    // bleibt etwas liegen, ist es nur doppelt
    let _ = fs::remove_dir_all(from);
    Ok(())
}

/// "Track07.ogg" ist Spur 7: so liegt die CD-Musik neuerer Ausgaben im Spielordner.
fn song(name: &str) -> Option<usize> {
    let n = name.to_ascii_lowercase().strip_prefix("track")?.strip_suffix(".ogg")?.parse().ok()?;
    (2..=99).contains(&n).then_some(n)
}

/// Wie `music`, aber aus OGG-Dateien. Jede reicht bis zum Anfang der nächsten Spur, also mit deren
/// Vorlauf; die Lage der Spuren ergibt sich daraus. Die Datenspur davor ist nicht dabei.
fn music_from_ogg(a: &mut Archive, songs: &[(usize, usize)], to: &Path, tell: Tell) -> Result<(), String> {
    fs::create_dir_all(to).map_err(failed)?;
    let total: u64 = songs.iter().map(|s| a.entries[s.1].size).sum();
    let (mut done, mut start) = (0, 300u32);
    let mut list = String::from("1 150 0 daten\n");
    for (i, &(track, at)) in songs.iter().enumerate() {
        if track != i + 2 { return Err(failed(format!("Track{:02}.ogg?", i + 2))); }
        let mut packed = vec![];
        a.copy(at, &mut packed).map_err(failed)?;
        let size = packed.len() as u64;
        let mut ogg = lewton::inside_ogg::OggStreamReader::new(io::Cursor::new(packed)).map_err(failed)?;
        let head = (ogg.ident_hdr.audio_channels, ogg.ident_hdr.audio_sample_rate);
        if head != (2, 44100) { return Err(failed(format!("Track{track:02}.ogg {head:?}"))); }
        let file = to.join(format!("spur{track:02}.wav"));
        let mut out = io::BufWriter::with_capacity(1 << 20, fs::File::create(&file).map_err(failed)?);
        out.write_all(&wav_head(0)).map_err(failed)?;
        let mut bytes = 0u32;
        while let Some(p) = ogg.read_dec_packet_itl().map_err(failed)? {
            let raw: Vec<u8> = p.iter().flat_map(|s| s.to_le_bytes()).collect();
            bytes += raw.len() as u32;
            out.write_all(&raw).map_err(failed)?;
        }
        out.seek(SeekFrom::Start(0)).map_err(failed)?;
        out.write_all(&wav_head(bytes)).map_err(failed)?;
        out.flush().map_err(failed)?;
        let len = (bytes as u64 / RAW) as u32;
        list += &format!("{track} {start} {len} musik\n");
        start += len;
        done += size;
        tell(done, total);
    }
    fs::write(to.join("inhalt.txt"), list).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUE: &str = "FILE \"gp.bin\" BINARY\n  TRACK 01 MODE1/2352\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    INDEX 00 00:10:00\n    INDEX 01 00:12:00\n  TRACK 03 AUDIO\n    INDEX 01 01:00:00\n";

    #[test]
    fn eine_datei() {
        let t = read_cue(Path::new("x/gp.cue"), CUE, &|_| 6000 * RAW);
        assert_eq!(t.iter().map(|t| (t.start, t.len, t.music)).collect::<Vec<_>>(), [(150, 750, false), (1050, 3600, true), (4650, 1500, true)]);
        assert_eq!(t[1].at, 900 * RAW);
    }

    #[test]
    fn mehrere_dateien() {
        let cue = "FILE a.bin BINARY\nTRACK 01 MODE1/2048\nINDEX 01 00:00:00\nFILE b.bin BINARY\nTRACK 02 AUDIO\nPREGAP 00:02:00\nINDEX 01 00:00:00\n";
        let t = read_cue(Path::new("x.cue"), cue, &|f| if f.ends_with("a.bin") { 1000 * 2048 } else { 300 * RAW });
        assert_eq!((t[1].start, t[1].len, t[1].at), (150 + 1000 + 150, 300, 0));
    }

    #[test]
    fn umzug() {
        let base = std::env::temp_dir().join(format!("callisto-umzug-{}", std::process::id()));
        let (old, root) = (base.join("alt").join("Version 1.19"), base.join("neu"));
        let fill = || { fs::create_dir_all(old.join("cd1")).unwrap(); fs::write(old.join("GPOLICE.SAV"), "stand").unwrap(); fs::write(old.join("cd1").join("inhalt.txt"), "1").unwrap(); };
        let there = |d: &Path| fs::read(d.join("GPOLICE.SAV")).is_ok_and(|s| s == b"stand") && d.join("cd1").join("inhalt.txt").is_file();
        fill();
        let to = relocate(&old, &root, &mut |_, _| {}).unwrap().unwrap();
        assert!(there(&to) && !old.exists());
        // am Ziel gibt es sie schon: nichts wird angefasst
        fill();
        assert_eq!(relocate(&old, &root, &mut |_, _| {}), Ok(None));
        assert!(there(&old) && there(&to));
        // der Weg über Laufwerke hinweg
        let (mut last, other) = ((0, 0), base.join("fern"));
        fs::create_dir_all(&other).unwrap();
        copy_then_remove(&old, &other.join("Version 1.19"), &other, &mut |d, t| last = (d, t)).unwrap();
        assert!(there(&other.join("Version 1.19")) && !old.exists() && !other.join("umzug.teil").exists());
        assert_eq!(last, (6, 6));
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn ogg_namen() {
        assert_eq!(song("Track02.ogg"), Some(2));
        assert_eq!([song("Track01.ogg"), song("Track2.wav"), song("Musik.ogg")], [None; 3]);
    }

    #[test]
    fn zweite_cd() {
        let make = |lens: &[u32]| {
            let mut start = 150;
            lens.iter().map(|l| { let t = Track { file: "x".into(), at: 0, start, len: *l, music: true }; start += l + 150; t }).collect::<Vec<_>>()
        };
        assert_eq!(disc(&make(&[0x24cbb, 0x1a73, 0x569, 0x835, 0xb4b, 0x291b])), Some(1));
        assert_eq!(disc(&make(&[0x24cbb, 0x1a73, 0x569, 0x835, 0x9bb, 0x291b])), Some(2));
        assert_eq!(disc(&[]), None);
    }
}
