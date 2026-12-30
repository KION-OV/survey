//! Eingangsformat KIONCAM1. Header und Datensatznummer gehören zu jedem Tag.
//! Zuerst wird allein das authentifizierte Inhaltsverzeichnis entschlüsselt.
//! Erst die bewusste Übernahme darf Originalmedien im Projektdepot ablegen.
use super::{
    depot::{self, Hashes, Progress, Stage},
    Manifest, Result, Study, BLOCK, MAX_META,
};
use ring::{
    aead::{self, Aad, LessSafeKey, Nonce, UnboundKey},
    pbkdf2,
};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

const ROUNDS: u32 = 600_000;
pub const ERROR: &str = "Kennwort oder Aufnahmeprojekt ungültig. Es wurde nichts übernommen.";
const CHANGED: &str = "Die Aufnahme hat sich seit der Vorschau geändert. Erneut öffnen.";
const HEAD: usize = 48;
const TAG: usize = 16;
pub struct Preview {
    pub data: Manifest,
    path: PathBuf,
    head: [u8; HEAD],
    cipher_id: String,
    key: Zeroizing<[u8; 32]>,
}
pub struct Receipt {
    pub entry: Study,
    pub stage: Stage,
}
struct Reader {
    src: BufReader<File>,
    head: [u8; HEAD],
    size: u64,
    length: usize,
}
fn le(head: &[u8], start: usize) -> u32 {
    u32::from_le_bytes(head[start..start + 4].try_into().unwrap())
}
impl Reader {
    fn new(path: &Path) -> Result<Self> {
        let file = depot::checked_file(path)?;
        let size = file.metadata().map_err(depot::io)?.len();
        let mut src = BufReader::new(file);
        let mut head = [0; HEAD];
        src.read_exact(&mut head).map_err(|_| ERROR)?;
        let length = le(&head, 44) as usize;
        if &head[..8] != b"KIONCAM1"
            || le(&head, 8) != 1
            || le(&head, 12) != ROUNDS
            || le(&head, 16) as usize != BLOCK
            || !(TAG + 2..=MAX_META + TAG).contains(&length)
            || size < (HEAD + length) as u64
        {
            return Err(ERROR.into());
        }
        Ok(Self {
            src,
            head,
            size,
            length,
        })
    }
    fn manifest(&mut self) -> Result<Zeroizing<Vec<u8>>> {
        let mut buf = Zeroizing::new(vec![0; self.length]);
        self.src.read_exact(&mut buf).map_err(|_| ERROR)?;
        Ok(buf)
    }
    fn verify_size(&self, data: &Manifest) -> Result<()> {
        let mut bytes = (HEAD + self.length) as u64;
        for f in &data.captures {
            bytes += f.bytes + f.bytes.div_ceil(BLOCK as u64) * TAG as u64;
        }
        if self.size != bytes {
            return Err(ERROR.into());
        }
        Ok(())
    }
}
fn cipher(key: &[u8]) -> Result<LessSafeKey> {
    Ok(LessSafeKey::new(
        UnboundKey::new(&aead::AES_256_GCM, key).map_err(|_| ERROR)?,
    ))
}
fn open<'a>(
    cipher: &LessSafeKey,
    head: &[u8; HEAD],
    index: u32,
    buf: &'a mut [u8],
) -> Result<&'a [u8]> {
    let mut nonce = [0u8; 12];
    nonce[..8].copy_from_slice(&head[36..44]);
    nonce[8..].copy_from_slice(&index.to_be_bytes());
    let mut aad = [0u8; HEAD + 4];
    aad[..HEAD].copy_from_slice(head);
    aad[HEAD..].copy_from_slice(&index.to_be_bytes());
    cipher
        .open_in_place(Nonce::assume_unique_for_key(nonce), Aad::from(aad), buf)
        .map(|p| &*p)
        .map_err(|_| ERROR.into())
}
pub fn preview(path: &Path, password: Zeroizing<String>, progress: &Progress) -> Result<Preview> {
    progress.check()?;
    if password.chars().count() < 12 || password.len() > 1024 || password.trim().is_empty() {
        return Err("Kennwort mit mindestens zwölf Zeichen eingeben.".into());
    }
    let mut reader = Reader::new(path)?;
    let mut buf = reader.manifest()?;
    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(ROUNDS).unwrap(),
        &reader.head[20..36],
        password.as_bytes(),
        key.as_mut(),
    );
    drop(password);
    progress.check()?;
    let cipher_id = depot::digest(&buf);
    let json = open(&cipher(key.as_ref())?, &reader.head, 0, &mut buf)?;
    let data: Manifest = serde_json::from_slice(json).map_err(|_| ERROR)?;
    data.validate()?;
    reader.verify_size(&data)?;
    Ok(Preview {
        data,
        path: path.into(),
        head: reader.head,
        cipher_id,
        key,
    })
}

fn signature(ext: &str, b: &[u8]) -> bool {
    let tag = b.get(4..8).unwrap_or_default();
    match ext {
        "jpg" | "jpeg" => b.starts_with(b"\xff\xd8\xff"),
        "png" => b.starts_with(b"\x89PNG\r\n\x1a\n"),
        "mp4" | "heic" | "heif" => tag == b"ftyp",
        "mov" => matches!(tag, b"ftyp" | b"wide" | b"moov" | b"mdat" | b"free"),
        "webm" => b.starts_with(b"\x1a\x45\xdf\xa3"),
        "ply" => b.starts_with(b"ply\n") || b.starts_with(b"ply\r\n"),
        "las" | "laz" => b.starts_with(b"LASF"),
        "e57" => b.starts_with(b"ASTM-E57"),
        "xyz" => !b.contains(&0) && b.iter().any(u8::is_ascii_digit),
        _ => false,
    }
}
impl Preview {
    pub fn stage(self, project: &Path, progress: &Progress) -> Result<Receipt> {
        progress.check()?;
        let mut reader = Reader::new(&self.path)?;
        if self.head != reader.head || depot::digest(&reader.manifest()?) != self.cipher_id {
            return Err(CHANGED.into());
        }
        reader.verify_size(&self.data)?;
        progress.start(self.data.total());
        let cy = cipher(self.key.as_ref())?;
        let mut buf = Zeroizing::new(vec![0; BLOCK + TAG]);
        let mut stage = Stage::new(project);
        let mut hashes = BTreeMap::new();
        let mut i = 0u32;
        for f in &self.data.captures {
            let mut chunk = Hashes::default();
            let mut left = f.bytes;
            let (tmp, mut file) = stage.create()?;
            while left > 0 {
                progress.check()?;
                let n = left.min(BLOCK as u64) as usize;
                i = i.checked_add(1).ok_or(ERROR)?;
                reader
                    .src
                    .read_exact(&mut buf[..n + TAG])
                    .map_err(|_| ERROR)?;
                let clear = open(&cy, &self.head, i, &mut buf[..n + TAG])?;
                if left == f.bytes && !signature(&f.ext, &clear[..clear.len().min(512)]) {
                    return Err(format!("Dateityp von „{}“ stimmt nicht.", f.name));
                }
                chunk.update(clear);
                file.write_all(clear).map_err(depot::io)?;
                left -= n as u64;
                progress.add(n);
            }
            let hash = chunk.finish(f)?;
            file.sync_all().map_err(depot::io)?;
            drop(file);
            stage.schedule(tmp, &hash, f, progress)?;
            hashes.insert(f.id.clone(), hash);
        }
        progress.check()?;
        if reader.src.read(&mut [0]).map_err(depot::io)? != 0 {
            return Err(CHANGED.into());
        }
        let entry = Study {
            data: self.data,
            hashes,
        };
        entry.validate()?;
        Ok(Receipt { entry, stage })
    }
}
