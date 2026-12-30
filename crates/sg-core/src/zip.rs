//! A small reader for .zip files, enough for content packs (docs/MODDING.md): the central directory, and entries that are
//! stored, deflated, Deflate64 (crate::inflate64), BZip2, LZMA or PPMd (crate::unpack). The archive is in memory
//! ([`Zip::open`]), or stays on the disk and its entries are read from there when they are asked for ([`Zip::open_file`]).
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};

/// Where the archive's bytes are.
enum Data {
    Memory(Vec<u8>),
    /// The open file and its length.
    #[cfg(not(target_arch = "wasm32"))]
    File(std::sync::Mutex<std::fs::File>, usize),
}

impl Data {
    fn len(&self) -> usize {
        match self {
            Data::Memory(d) => d.len(),
            #[cfg(not(target_arch = "wasm32"))]
            Data::File(_, n) => *n,
        }
    }

    /// The `n` bytes at `at`; None when they are not all there.
    fn get(&self, at: usize, n: usize) -> Option<Cow<'_, [u8]>> {
        let end = at.checked_add(n).filter(|&e| e <= self.len())?;
        match self {
            Data::Memory(d) => Some(Cow::Borrowed(&d[at..end])),
            #[cfg(not(target_arch = "wasm32"))]
            Data::File(f, _) => {
                use std::io::{Read, Seek, SeekFrom};
                let mut f = f.lock().ok()?;
                let mut d = vec![0; n];
                f.seek(SeekFrom::Start(at as u64)).ok()?;
                f.read_exact(&mut d).ok()?;
                Some(Cow::Owned(d))
            }
        }
    }
}

pub struct Zip {
    data: Data,
    /// Entry name (as stored, forward slashes) -> (method, compressed size, uncompressed size, local header offset).
    entries: BTreeMap<String, (u16, usize, usize, usize)>,
    /// Entry name -> its Unix permission bits, for entries made on a Unix system (a Mac's `ditto`, Info-ZIP).
    modes: BTreeMap<String, u32>,
    /// Entry name in lower case -> the name.
    lower: HashMap<String, String>,
}

fn u16le(d: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?) as usize)
}
fn u32le(d: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize)
}

/// The checksum of zip entries (CRC-32).
pub fn crc32(d: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// The high half of the DOS code page 437, which old Windows zippers wrote names in.
const CP437: &str =
    "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// An entry's name (`raw`, its general purpose `flags` and `extra` field from the central directory) with forward
/// slashes and without a leading "/" or "./": the Info-ZIP Unicode path in the extra field when it has one, UTF-8 when
/// the flag says so or it reads as UTF-8 (a Mac's and 7-Zip's zips), else CP437. The same as web/files.js sgZipName.
pub fn entry_name(raw: &[u8], flags: u16, extra: &[u8]) -> String {
    let mut x = 0;
    let mut name = None;
    while x + 4 <= extra.len() {
        let (id, n) = (u16le(extra, x).unwrap_or(0), u16le(extra, x + 2).unwrap_or(0));
        if id == 0x7075 && n >= 5 && x + 4 + n <= extra.len() && extra[x + 4] == 1 && u32le(extra, x + 5) == Some(crc32(raw) as usize) {
            name = Some(String::from_utf8_lossy(&extra[x + 9..x + 4 + n]).into_owned());
        }
        x += 4 + n;
    }
    let name = name.unwrap_or_else(|| match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) if flags & 0x800 != 0 => String::from_utf8_lossy(raw).into_owned(),
        Err(_) => raw.iter().map(|&b| if b < 128 { b as char } else { CP437.chars().nth(b as usize - 128).unwrap_or('?') }).collect(),
    });
    let dir = name.ends_with('/') || name.ends_with('\\');
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|c| !c.is_empty() && *c != ".").collect();
    let mut out = parts.join("/");
    if dir && !out.is_empty() {
        out.push('/');
    }
    out
}

impl Zip {
    /// Reads the central directory. Errors name what is wrong with the file.
    pub fn open(data: Vec<u8>) -> Result<Zip, String> {
        Zip::of(Data::Memory(data))
    }

    /// The same for an archive that stays on the disk, open for as long as this is kept.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_file(path: &std::path::Path) -> Result<Zip, String> {
        let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let n = f.metadata().map_err(|e| e.to_string())?.len() as usize;
        Zip::of(Data::File(std::sync::Mutex::new(f), n))
    }

    fn of(all: Data) -> Result<Zip, String> {
        if all.len() < 22 {
            return Err("not a zip file (too short)".into());
        }
        // the end of central directory record: the last "PK\5\6" (a comment of up to 64 KiB may follow it)
        let lowest = all.len().saturating_sub(22 + 0xffff);
        let tail = all.get(lowest, all.len() - lowest).ok_or("cannot read the file")?;
        let eocd = (0..=tail.len() - 22)
            .rev()
            .find(|&e| tail[e..e + 4] == [0x50, 0x4b, 0x05, 0x06])
            .ok_or("not a zip file (no central directory)")?;
        let count = u16le(&tail, eocd + 10).ok_or("bad zip")?;
        let at = u32le(&tail, eocd + 16).ok_or("bad zip")?;
        let data = (lowest + eocd).checked_sub(at).and_then(|n| all.get(at, n)).ok_or("bad zip")?;
        let mut p = 0;
        let mut entries = BTreeMap::new();
        let mut modes = BTreeMap::new();
        for _ in 0..count {
            if data.get(p..p + 4) != Some(&[0x50, 0x4b, 0x01, 0x02]) {
                return Err("bad zip central directory".into());
            }
            let bad = || "bad zip central directory".to_string();
            let method = u16le(&data, p + 10).ok_or_else(bad)? as u16;
            let csize = u32le(&data, p + 20).ok_or_else(bad)?;
            let usize_ = u32le(&data, p + 24).ok_or_else(bad)?;
            let (nlen, xlen, clen) =
                (u16le(&data, p + 28).ok_or_else(bad)?, u16le(&data, p + 30).ok_or_else(bad)?, u16le(&data, p + 32).ok_or_else(bad)?);
            let local = u32le(&data, p + 42).ok_or_else(bad)?;
            let flags = u16le(&data, p + 8).ok_or_else(bad)? as u16;
            let name = entry_name(
                data.get(p + 46..p + 46 + nlen).ok_or_else(bad)?,
                flags,
                data.get(p + 46 + nlen..p + 46 + nlen + xlen).ok_or_else(bad)?,
            );
            // "version made by"'s high byte 3: Unix, whose mode is the external attributes' high half
            let unix = u16le(&data, p + 4).ok_or_else(bad)? >> 8 == 3;
            let mode = (u32le(&data, p + 38).ok_or_else(bad)? >> 16) as u32 & 0o7777;
            p += 46 + nlen + xlen + clen;
            if !name.ends_with('/') {
                if unix && mode != 0 {
                    modes.insert(name.clone(), mode);
                }
                entries.insert(name, (method, csize, usize_, local));
            }
        }
        let mut lower = HashMap::new();
        for n in entries.keys() {
            lower.entry(n.to_lowercase()).or_insert_with(|| n.clone());
        }
        drop((tail, data));
        Ok(Zip { data: all, entries, modes, lower })
    }

    /// The names of the files in the archive (folders are left out), sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// The entry of this name in any case (the first, sorted, when several differ in case alone).
    pub fn find(&self, name: &str) -> Option<&str> {
        self.lower.get(&name.to_lowercase()).map(String::as_str)
    }

    /// Adds `name` as another name of the entry `of`, unless there is one of that name. False when there is no `of`.
    pub fn link(&mut self, name: &str, of: &str) -> bool {
        let Some(&e) = self.entries.get(of) else { return false };
        if self.find(name).is_none() {
            self.entries.insert(name.to_string(), e);
            self.lower.insert(name.to_lowercase(), name.to_string());
        }
        true
    }

    /// An entry's Unix permission bits (0o755 for a program), when the archive was made on a Unix system.
    pub fn unix_mode(&self, name: &str) -> Option<u32> {
        self.modes.get(name).copied()
    }

    /// The contents of an entry, by its exact name. None when it is missing, uses a method crate::unpack does not know,
    /// or is damaged.
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let &(method, csize, size, local) = self.entries.get(name)?;
        let head = self.data.get(local, 30)?;
        if head[..4] != [0x50, 0x4b, 0x03, 0x04] {
            return None;
        }
        let start = local + 30 + u16le(&head, 26)? + u16le(&head, 28)?;
        let body = self.data.get(start, csize)?;
        match method {
            0 => Some(body.into_owned()),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(&body, size.max(1) * 2 + 1024).ok(),
            // Deflate64 (Windows' zipper for big files), BZip2, LZMA, PPMd (7-Zip's stronger settings)
            m => crate::unpack::unpack(m, &body, size).ok(),
        }
    }
}

/// Writes a zip with the given (name, contents) entries, deflated. For tests and tools.
pub fn write(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    let crc = crc32;
    for (name, body) in files {
        let z = miniz_oxide::deflate::compress_to_vec(body, 6);
        let offset = out.len() as u32;
        let head = |sig: u32, central: bool| {
            let mut h = Vec::new();
            h.extend_from_slice(&sig.to_le_bytes());
            if central {
                h.extend_from_slice(&20u16.to_le_bytes());
            }
            h.extend_from_slice(&20u16.to_le_bytes()); // version needed
            h.extend_from_slice(&0u16.to_le_bytes()); // flags
            h.extend_from_slice(&8u16.to_le_bytes()); // deflate
            h.extend_from_slice(&[0; 4]); // time, date
            h.extend_from_slice(&crc(body).to_le_bytes());
            h.extend_from_slice(&(z.len() as u32).to_le_bytes());
            h.extend_from_slice(&(body.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes()); // extra
            if central {
                h.extend_from_slice(&[0; 6]); // comment length, disk, internal attributes
                h.extend_from_slice(&[0; 4]); // external attributes
                h.extend_from_slice(&offset.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4b50, false));
        out.extend_from_slice(&z);
        central.extend(head(0x0201_4b50, true));
    }
    let cd = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd.to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn zip_round_trip() {
        let z = super::write(&[("a/pack.toml", b"hello"), ("a/gfx/x.png", &[7u8; 300])]);
        let zip = super::Zip::open(z).unwrap();
        assert_eq!(zip.names().collect::<Vec<_>>(), ["a/gfx/x.png", "a/pack.toml"]);
        assert_eq!(zip.read("a/pack.toml").unwrap(), b"hello");
        assert_eq!(zip.read("a/gfx/x.png").unwrap(), vec![7u8; 300]);
        assert!(zip.read("missing").is_none());
        assert!(super::Zip::open(b"not a zip at all, sorry, no".to_vec()).is_err());
    }

    #[test]
    fn a_zip_on_the_disk_reads_as_one_in_memory() {
        let dir = std::env::temp_dir().join(format!("opensgolf-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.zip");
        std::fs::write(&p, super::write(&[("a/pack.toml", b"hello"), ("a/gfx/x.png", &[7u8; 300])])).unwrap();
        let zip = super::Zip::open_file(&p).unwrap();
        assert_eq!(zip.names().collect::<Vec<_>>(), ["a/gfx/x.png", "a/pack.toml"]);
        assert_eq!(zip.read("a/gfx/x.png").unwrap(), vec![7u8; 300]);
        assert!(zip.read("missing").is_none());
        std::fs::write(&p, b"not a zip at all, sorry, no").unwrap();
        assert!(super::Zip::open_file(&p).is_err());
        _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_in_any_encoding() {
        assert_eq!(super::entry_name(b"SimGolf\\Sounds\\a.wav", 0, &[]), "SimGolf/Sounds/a.wav");
        assert_eq!(super::entry_name(b"./SimGolf//Flics/", 0, &[]), "SimGolf/Flics/");
        assert_eq!(super::entry_name(b"/x/caf\x82.wav", 0, &[]), "x/caf\u{e9}.wav");
        assert_eq!(super::entry_name("na\u{ef}ve".as_bytes(), 0x800, &[]), "na\u{ef}ve");
        let mut extra = vec![0x75, 0x70, 5 + 3, 0, 1];
        extra.extend(super::crc32(b"x?").to_le_bytes());
        extra.extend("x\u{e9}".as_bytes());
        assert_eq!(super::entry_name(b"x?", 0, &extra), "x\u{e9}");
    }

    #[test]
    fn unix_modes_are_read() {
        let mut z = super::write(&[("app/run", b"#!/bin/sh"), ("app/notes.txt", b"hi")]);
        assert_eq!(super::Zip::open(z.clone()).unwrap().unix_mode("app/run"), None, "made on no Unix system");
        // the first central entry made on Unix (version made by 0x0314) with mode 0o100755
        let cd = u32::from_le_bytes(z[z.len() - 6..z.len() - 2].try_into().unwrap()) as usize;
        z[cd + 4..cd + 6].copy_from_slice(&0x0314u16.to_le_bytes());
        z[cd + 38..cd + 42].copy_from_slice(&(0o100755u32 << 16).to_le_bytes());
        let zip = super::Zip::open(z).unwrap();
        assert_eq!(zip.unix_mode("app/run"), Some(0o755));
        assert_eq!(zip.unix_mode("app/notes.txt"), None);
        assert_eq!(zip.read("app/run").unwrap(), b"#!/bin/sh");
    }
}
