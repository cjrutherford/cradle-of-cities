//! An adventure and the pictures it brings along, in one file.
//!
//! The file is an ordinary zip with `adventure.json` and `pictures/*.png`, so
//! that anyone can look inside. Packages come from strangers: nothing is
//! unpacked that the adventure does not name, and everything has a limit.

#![forbid(unsafe_code)]

pub mod game;
pub mod listing;
pub mod picture;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use content::Adventure;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The ending of its name.
pub const ENDING: &str = "city";
/// The largest file worth opening.
pub const LARGEST: usize = 32 * 1024 * 1024;
const ADVENTURE: &str = "adventure.json";

/// Images as PNG, by the names that the adventure gives them. A name stands for
/// one image for ever, so these never change; copies share the bytes.
pub type Files = BTreeMap<String, Arc<[u8]>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub adventure: Adventure,
    pub files: Files,
}

impl From<Adventure> for Package {
    fn from(adventure: Adventure) -> Self {
        Self {
            adventure,
            files: Files::new(),
        }
    }
}

/// The names of all image files that the adventure needs.
pub fn needed(adventure: &Adventure) -> impl Iterator<Item = &str> {
    let files = adventure.pictures.iter().flat_map(|p| &p.files);
    files.map(String::as_str)
}

/// How far down a sheet the adventure's pictures reach, of `picture::ROOM`. Those
/// of the story are shown one at a time, so they are not on the sheet.
pub fn room(adventure: &Adventure, files: &Files) -> Result<u32, String> {
    let on_sheet = adventure.pictures.iter().filter(|p| !p.story);
    let names: BTreeSet<&str> = on_sheet.flat_map(|p| &p.files).map(|f| &**f).collect();
    let files = names.into_iter().filter_map(|n| Some((n, files.get(n)?)));
    let size =
        |(name, file): (&str, &Arc<[u8]>)| picture::size(file).map_err(|e| format!("{name}: {e}"));
    let sizes = files.map(size).collect::<Result<Vec<_>, _>>()?;
    Ok(picture::pack(&sizes).1)
}

impl Package {
    /// Takes from `files` what the adventure needs.
    pub fn new(adventure: Adventure, files: &Files) -> Self {
        let has = |name: &str| Some((name.to_string(), files.get(name)?.clone()));
        let files = needed(&adventure).filter_map(has).collect();
        Self { adventure, files }
    }

    /// Reads a package, or an adventure by itself.
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > LARGEST {
            return Err("The file is too large to be an adventure.".into());
        }
        let mut package = Self::from(match bytes.starts_with(b"PK") {
            false => adventure(bytes)?,
            true => {
                let mut zip = open(bytes)?;
                let bytes = entry(&mut zip, ADVENTURE, content::LARGEST_FILE)?;
                adventure(&bytes)?
            }
        });
        let names: BTreeSet<_> = needed(&package.adventure).map(String::from).collect();
        if names.is_empty() {
            return Ok(package);
        }
        if !bytes.starts_with(b"PK") {
            return Err("Its pictures are missing. They come with it in a package.".into());
        }
        let mut zip = open(bytes)?;
        let mut left = LARGEST;
        for name in names {
            let file = entry(&mut zip, &path(&name), left.min(picture::LARGEST))?;
            left -= file.len();
            package.files.insert(name, file.into());
        }
        // The sizes come first, because they are cheap to find out.
        if room(&package.adventure, &package.files)? > picture::ROOM {
            return Err("Its pictures take more room than there is.".into());
        }
        for (name, file) in &package.files {
            picture::size(file).map_err(|e| format!("{name}: {e}"))?;
            picture::decode(file).map_err(|e| format!("{name}: {e}"))?;
        }
        Ok(package)
    }

    /// The same package always gives the same bytes.
    pub fn write(&self) -> Result<Vec<u8>, String> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        // PNG is small already.
        let plain = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .last_modified_time(zip::DateTime::default());
        let packed = plain.compression_method(CompressionMethod::Deflated);
        let text = self.adventure.write();
        let mut add = |name: &str, how, bytes: &[u8]| {
            zip.start_file(name, how).map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())
        };
        add(ADVENTURE, packed, text.as_bytes())?;
        for (name, file) in &self.files {
            add(&path(name), plain, file)?;
        }
        let bytes = zip.finish().map_err(|e| e.to_string())?.into_inner();
        match bytes.len() > LARGEST {
            true => Err("the pictures are too large together.".into()),
            false => Ok(bytes),
        }
    }
}

fn path(name: &str) -> String {
    format!("pictures/{name}")
}

fn adventure(bytes: &[u8]) -> Result<Adventure, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "This is not an adventure.")?;
    Adventure::read(text)
}

type Zip<'a> = ZipArchive<Cursor<&'a [u8]>>;

fn open(bytes: &[u8]) -> Result<Zip<'_>, String> {
    ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Not a readable package: {e}"))
}

/// What the package says about its size is not believed.
fn entry(zip: &mut Zip, name: &str, most: usize) -> Result<Vec<u8>, String> {
    let file = zip
        .by_name(name)
        .map_err(|_| format!("{name} is missing."))?;
    let mut bytes = Vec::new();
    file.take(most as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{name}: {e}"))?;
    match bytes.len() > most {
        true => Err(format!("{name} is too large.")),
        false => Ok(bytes),
    }
}

#[cfg(test)]
mod tests;
