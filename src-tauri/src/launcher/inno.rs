//! Liest die Daten eines Installationsprogramms aus Inno Setup ("Setup-1.bin"), ohne es zu starten.
//! Die Namen der Dateien stehen nur in der Setup.exe, deshalb erkennen wir sie am Inhalt. Das geht,
//! wenn jede Datei für sich mit LZMA2 gepackt ist.

use crate::image;
use flate2::Crc;
use lzma_rust2::Lzma2Reader;
use std::{fs::File, io::{self, BufReader, Read, Seek, SeekFrom}};

pub const MAGIC: &[u8] = b"idska32\x1a";
const CHUNK: &[u8] = b"zlb\x1a";
/// So viel vom Anfang genügt, um gleich große Dateien zu unterscheiden.
const HEAD: u64 = 65536;
const LARGEST_EXE: u64 = 8 << 20;

/// Die Dateien der Version 1.19: Name, Größe, CRC-32 der ersten 64 KB und der ganzen Datei.
const KNOWN: &[(&str, u64, u32, u32)] = &[
    ("CAM1A.MPG", 17246669, 0xbacd1bde, 0xd30b1cb1),
    ("CAM2A.MPG", 15545045, 0x628e9b95, 0x2030f3f4),
    ("CAM3A.MPG", 14796589, 0xb6902fdb, 0x91908c2c),
    ("CAM4A.MPG", 24545345, 0xc3bb70ff, 0x962c536e),
    ("CAM5A.MPG", 14982527, 0x4b8fcc2b, 0xb44a3a9d),
    ("CAM6A.MPG", 10294871, 0xc926ca62, 0x2e727ee8),
    ("CAM7A.MPG", 8982327, 0xe988da11, 0x908cae2e),
    ("DISK1.RDT", 48823844, 0x17d874f5, 0x88fb1326),
    ("DISK2.RDT", 68173052, 0xf7ae11d0, 0xca2696cb),
    ("FIGHT.DA", 22932044, 0x1055a588, 0xd65427ef),
    ("HORTA.MPG", 16871602, 0x60a81895, 0x51b42e1d),
    ("INTA.MPG", 24545345, 0x83aacb46, 0x27f43358),
    ("INTH.MPG", 44983528, 0xea250776, 0x4a0a1cd9),
    ("LANG.DAT", 4557, 0xba7ee667, 0xba7ee667),
    ("M1COM.DA", 22934396, 0xe25206eb, 0x8a923045),
    ("M1PAT.DA", 22932044, 0x3e66142f, 0x795a9a12),
    ("MENU.DA", 10576988, 0xa12c790d, 0xf6640dbd),
    ("NUFAIL.DA", 6799676, 0x837b788b, 0xbf430aea),
    ("NUMISUC.DA", 4941596, 0x6ac5e38c, 0x6c9bdc09),
    ("OUTA.MPG", 26045395, 0xac03d7c6, 0xfe3ad885),
    ("RES.RDA", 56668, 0x7ff0ce5f, 0x7ff0ce5f),
    ("RES.RDI", 701653, 0xb41062bb, 0xe14f9ec3),
    ("RES.RDR", 204, 0xfd97fd9e, 0xfd97fd9e),
    ("RES.RDT", 70210308, 0xdd68e94d, 0xb823be14),
    ("RES.RDX", 113316, 0xa211de7b, 0x9f06aff1),
    ("SPACE.DA", 22932044, 0xb0f5ffc7, 0xb8f890ce),
    ("STEALTH.DA", 22932044, 0x3af18c04, 0xa5756d66),
    ("STELTH2.DA", 24698396, 0x7d484520, 0x5e7d6b74),
    ("STR1A.MPG", 12544945, 0x29463efb, 0xd679447d),
    ("STR2A.MPG", 15561524, 0x1525e8ff, 0x6c2a778c),
    ("STR3A.MPG", 16670083, 0xe4382a75, 0x7c469ec4),
    ("STR4A.MPG", 13669983, 0x8b2b6fa9, 0xb34bc6bc),
    ("STR5A.MPG", 11232403, 0x7b36ad54, 0x84b1925e),
    ("STR6A.MPG", 20232703, 0xd8a293d4, 0x1ed6d9cf),
    ("WARPAT.DA", 22932044, 0x14424cb1, 0xff3fe89f),
    ("GPOLICE.EXE", 1487872, 0xbe47e687, 0xa075c8f8),
    ("Track02.ogg", 3499203, 0xcb8e6139, 0x3f0fad3e),
    ("Track03.ogg", 1692381, 0xf0e44aa3, 0xf3fcb772),
    ("Track04.ogg", 2286868, 0x8c37c70d, 0x3b237c29),
    ("Track05.ogg", 7462749, 0xdcf6e9f6, 0x1050a2ca),
    ("Track06.ogg", 7462323, 0x563597de, 0xa0d15bcc),
    ("Track07.ogg", 7464553, 0x359ef478, 0x35f02e4d),
    ("Track08.ogg", 7465331, 0x6ba6e119, 0x66bc3cf0),
    ("Track09.ogg", 7464913, 0x40fa810a, 0xa997fc6b),
    ("Track10.ogg", 7462384, 0xd9abaa2d, 0x73a28b16),
    ("Track11.ogg", 7926267, 0x25bfa4c7, 0x472334bc),
];

pub enum Found {
    /// Ort, Größe des Wörterbuchs und CRC-32.
    Packed(u64, u32, u32),
    Ready(Vec<u8>),
}

/// Name, Größe und Ort jeder erkannten Datei. `None`, wenn das Paket anders aufgebaut ist.
pub fn list(f: &mut File) -> io::Result<Option<Vec<(String, u64, Found)>>> {
    let end = f.metadata()?.len();
    let mut head = [0; 12];
    f.seek(SeekFrom::Start(0))?;
    f.read_exact(&mut head)?;
    let size = u32::from_le_bytes(head[8..].try_into().unwrap()) as u64;
    if size > end { return Err(io::ErrorKind::UnexpectedEof.into()); }
    let mut out: Vec<(String, u64, Found)> = vec![];
    let (mut at, mut dict_byte) = (12, 255);
    while at < size {
        let mut start = [0; 5];
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(&mut start[..2])?;
        // hinter jeder Datei kann noch ein leerer Strom stehen
        if start[0] == dict_byte && start[1] == 0 { at += 2; continue; }
        f.read_exact(&mut start[2..])?;
        if &start[..4] != CHUNK || start[4] > 30 { return Ok(None); }
        let dict = (2 | start[4] as u32 & 1) << (start[4] / 2 + 11);
        dict_byte = start[4];
        at += 5;
        let Some((length, next)) = measure(f, at)? else { return Ok(None) };
        if next > size { return Ok(None); }
        let add = |name: &str, out: &mut Vec<_>, found| if !out.iter().any(|o: &(String, u64, Found)| o.0 == name) { out.push((name.to_string(), length, found)) };
        if KNOWN.iter().any(|k| k.1 == length) {
            let sum = crc(&read(f, at, dict, length, HEAD)?);
            if let Some(k) = KNOWN.iter().find(|k| k.1 == length && k.2 == sum && k.0 != image::EXE) { add(k.0, &mut out, Found::Packed(at, dict, k.3)); }
        }
        if length <= LARGEST_EXE && read(f, at, dict, length, 2)? == b"MZ" {
            let mut exe = read(f, at, dict, length, length)?;
            // Programme stellt Inno Setup vor dem Packen um
            if !KNOWN.iter().any(|k| k.0 == image::EXE && k.3 == crc(&exe)) { restore(&mut exe); }
            if image::name(&exe).is_ok() { add(image::EXE, &mut out, Found::Ready(exe)); }
        }
        at = next;
    }
    Ok(Some(out))
}

/// Die gepackten Daten als Strom von `length` Byte.
pub fn unpack(f: &mut File, at: u64, dict: u32, length: u64) -> io::Result<impl Read + '_> {
    f.seek(SeekFrom::Start(at))?;
    // mehr Wörterbuch als Inhalt ist verschenkter Speicher
    let dict = (dict as u64).min(length.max(4096)) as u32;
    Ok(Lzma2Reader::new(BufReader::with_capacity(1 << 18, f), dict, None).take(length))
}

fn read(f: &mut File, at: u64, dict: u32, length: u64, most: u64) -> io::Result<Vec<u8>> {
    let mut d = vec![];
    unpack(f, at, dict, length)?.take(most).read_to_end(&mut d)?;
    Ok(d)
}

fn crc(d: &[u8]) -> u32 {
    let mut c = Crc::new();
    c.update(d);
    c.sum()
}

/// Entpackte Größe und Ende eines LZMA2-Stroms. Beides steht in den Köpfen seiner Stücke, entpackt
/// werden muss dafür nichts.
fn measure(f: &mut (impl Read + Seek), mut at: u64) -> io::Result<Option<(u64, u64)>> {
    let mut length = 0;
    loop {
        f.seek(SeekFrom::Start(at))?;
        let mut h = [0; 5];
        f.read_exact(&mut h[..1])?;
        if h[0] == 0 { return Ok(Some((length, at + 1))); }
        let two = |h: &[u8]| u16::from_be_bytes([h[0], h[1]]) as u64 + 1;
        match h[0] {
            1 | 2 => {
                f.read_exact(&mut h[1..3])?;
                length += two(&h[1..]);
                at += 3 + two(&h[1..]);
            }
            0x80.. => {
                f.read_exact(&mut h[1..])?;
                length += ((h[0] as u64 & 31) << 16) + two(&h[1..]);
                at += 5 + (h[0] >= 0xc0) as u64 + two(&h[3..]);
            }
            _ => return Ok(None),
        }
    }
}

/// Inno Setup schreibt die Ziele von CALL und JMP als feste Adressen, das packt besser. Hier werden
/// daraus wieder Abstände.
fn restore(d: &mut [u8]) {
    let mut i = 0;
    while i + 5 <= d.len() {
        // über die Grenze eines 64-KB-Blocks geht es nie
        if !matches!(d[i], 0xe8 | 0xe9) || i % 0x10000 > 0x10000 - 5 { i += 1; continue; }
        if matches!(d[i + 4], 0 | 255) {
            let to = u32::from_le_bytes([d[i + 1], d[i + 2], d[i + 3], 0]);
            let by = to.wrapping_sub(i as u32 + 5) & 0xff_ffff;
            if by & 0x80_0000 != 0 { d[i + 4] ^= 255; }
            d[i + 1..i + 4].copy_from_slice(&by.to_le_bytes()[..3]);
        }
        i += 5;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn laenge_aus_den_koepfen() {
        // ein rohes Stück mit 3 Byte, ein gepacktes mit 0x10005 aus 2, dann das Ende
        let d = [1, 0, 2, 7, 7, 7, 0xe1, 0, 4, 0, 1, 93, 9, 9, 0, 55];
        assert_eq!(measure(&mut io::Cursor::new(d), 0).unwrap(), Some((3 + 0x10005, 15)));
        assert_eq!(measure(&mut io::Cursor::new([5u8, 0]), 0).unwrap(), None);
        assert!(measure(&mut io::Cursor::new([1u8, 0, 2]), 0).is_err());
    }

    #[test]
    fn spruenge() {
        // CALL an Stelle 1 nach 0x10 und eines, das zurück nach 2 springt
        let mut d = [0x90, 0xe8, 0x10, 0, 0, 0, 0xe8, 2, 0, 0, 0];
        restore(&mut d);
        assert_eq!(d, [0x90, 0xe8, 0x0a, 0, 0, 0, 0xe8, 0xf7, 0xff, 0xff, 0xff]);
    }
}
