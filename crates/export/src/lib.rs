//! Makes a creator's game into something that others can start: a folder for a web
//! page, a program, an app for phones, or a project for Xcode.
//!
//! Nothing is compiled. For each target there is a prebuilt runtime, which
//! `tools/build-runtimes.sh` makes. It is the game itself, with gaps where the name,
//! the icon and the adventures go. This fills the gaps, and signs Android apps with
//! the creator's own key, on the creator's own computer.

#![forbid(unsafe_code)]

mod android;
pub mod key;
mod manifest;
mod sign;

use std::io::{Cursor, Read, Write};

use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use package::game::{self, About, Game};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub use key::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Web,
    Windows,
    Mac,
    Linux,
    Android,
    Iphone,
}

impl Target {
    pub const ALL: [Target; 6] = [
        Target::Web,
        Target::Windows,
        Target::Mac,
        Target::Linux,
        Target::Android,
        Target::Iphone,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Target::Web => "Web page",
            Target::Windows => "Windows",
            Target::Mac => "Mac",
            Target::Linux => "Linux",
            Target::Android => "Android",
            Target::Iphone => "iPhone and iPad",
        }
    }

    /// What the creator gets, and what is left for them to do.
    pub fn about(self) -> &'static str {
        match self {
            Target::Web => {
                "A folder for a web server or a site that hosts games. It cannot be \
                 played by opening the page from a disk."
            }
            Target::Windows => {
                "A folder with a program, for 64-bit Windows. Windows warns people \
                 about it unless you sign it."
            }
            Target::Mac => {
                "An app for every Mac. Macs refuse to open it at first unless you sign \
                 it with an Apple developer account."
            }
            Target::Linux => "A folder with a program, for 64-bit Linux on Intel and AMD.",
            Target::Android => {
                "An app to install from a file, signed with your own key. Google wants you \
                 to register the id and the key with it: in 2027 most phones refuse apps \
                 without that. Google Play takes another kind of file, which cannot be \
                 made here yet."
            }
            Target::Iphone => {
                "A project for Xcode. Building it needs a Mac and your own Apple account. Apple \
                 wants games made with a tool like this to come from whoever made what is in \
                 them, and decides itself what it accepts."
            }
        }
    }

    /// The runtime's file.
    pub fn runtime(self) -> &'static str {
        match self {
            Target::Web => "web.zip",
            Target::Windows => "windows.zip",
            Target::Mac => "mac.zip",
            Target::Linux => "linux.zip",
            Target::Android => "android.apk",
            Target::Iphone => "iphone.zip",
        }
    }

    /// What to call the result.
    pub fn file(self, about: &About) -> String {
        let plain = plain(&about.name).to_lowercase().replace(' ', "-");
        match self {
            Target::Android => format!("{plain}.apk"),
            _ => format!("{plain}-{}", self.runtime()),
        }
    }
}

/// Fills a runtime with this game. `icon` is a square PNG. Only Android needs the key.
pub fn export(
    target: Target,
    runtime: &[u8],
    game: &Game,
    icon: &[u8],
    key: Option<&Key>,
) -> Result<Vec<u8>, String> {
    let data = game.write()?;
    game::check_icon(icon).map_err(|e| format!("The icon: {e}"))?;
    let icon = package::picture::decode(icon)?;
    match target {
        Target::Android => {
            let key = key.ok_or("An Android app needs a key to sign it with.")?;
            let app = android::fill(runtime, &game.about, &data, &icon)?;
            sign::sign(&app, key)
        }
        _ => fill(runtime, &game.about, &data, &icon),
    }
}

/// What a creator's file of a whole game holds beside the game.
const PICTURE: &str = "icon.png";

/// Everything about a game but the key, to go on with it another day.
pub fn keep(game: &Game, icon: &[u8]) -> Result<Vec<u8>, String> {
    let mut to = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(zip::DateTime::default());
    for (name, bytes) in [(game::FILE, &game.write()?[..]), (PICTURE, icon)] {
        to.start_file(name, options).map_err(|e| e.to_string())?;
        to.write_all(bytes).map_err(|e| e.to_string())?;
    }
    Ok(to.finish().map_err(|e| e.to_string())?.into_inner())
}

/// Reads what `keep` made.
pub fn kept(file: &[u8]) -> Result<(Game, Vec<u8>), String> {
    let bad = "This is not a game that the Studio saved.";
    let mut zip = ZipArchive::new(Cursor::new(file)).map_err(|_| bad)?;
    let mut entry = |name: &str, most: usize| {
        let file = zip.by_name(name).map_err(|_| bad.to_string())?;
        let mut bytes = Vec::new();
        let mut file = file.take(most as u64 + 1);
        file.read_to_end(&mut bytes).map_err(|_| bad.to_string())?;
        match bytes.len() > most {
            true => Err(format!("{name} in this file is too large.")),
            false => Ok(bytes),
        }
    };
    let game = Game::read(&entry(game::FILE, game::MOST * package::LARGEST)?)?;
    let icon = entry(PICTURE, package::LARGEST)?;
    game::check_icon(&icon).map_err(|e| format!("The icon: {e}"))?;
    Ok((game, icon))
}

/// Letters, digits and spaces, which every system takes as the name of a file.
fn plain(name: &str) -> String {
    let keep = |c: char| {
        if c.is_alphanumeric() || c == '-' {
            c
        } else {
            ' '
        }
    };
    let words: String = name.chars().map(keep).collect();
    let name = words.split_whitespace().collect::<Vec<_>>().join(" ");
    match name.is_empty() {
        true => "Game".into(),
        false => name,
    }
}

fn escaped(text: &str) -> String {
    let mut all = String::new();
    for c in text.chars() {
        match c {
            '&' => all.push_str("&amp;"),
            '<' => all.push_str("&lt;"),
            '>' => all.push_str("&gt;"),
            '"' => all.push_str("&quot;"),
            c => all.push(c),
        }
    }
    all
}

type Runtime<'a> = ZipArchive<Cursor<&'a [u8]>>;

fn open(runtime: &[u8]) -> Result<Runtime<'_>, String> {
    ZipArchive::new(Cursor::new(runtime)).map_err(|e| format!("The runtime is not readable: {e}"))
}

/// The next file of a runtime, or nothing for a folder.
fn next(zip: &mut Runtime, i: usize) -> Result<Option<(String, u32, Vec<u8>)>, String> {
    let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
    if file.is_dir() {
        return Ok(None);
    }
    let mode = file.unix_mode().unwrap_or(0o644) & 0o777;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let name = file.name().map_err(|e| e.to_string())?.to_string();
    Ok(Some((name, mode, bytes)))
}

/// Everything but Android: the words in double braces, the icons and the game itself.
fn fill(runtime: &[u8], about: &About, data: &[u8], icon: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut from = open(runtime)?;
    let mut to = ZipWriter::new(Cursor::new(Vec::new()));
    let words = |text: &str, name: &str| {
        (text.replace("{{NAME}}", name))
            .replace("{{ID}}", &about.id)
            .replace("{{VERSION}}", &about.version.to_string())
    };
    let mut filled = false;
    for i in 0..from.len() {
        let Some((path, mode, bytes)) = next(&mut from, i)? else {
            continue;
        };
        let (_, file) = path.rsplit_once('/').unwrap_or(("", &path));
        let bytes = match file.rsplit_once('.').map_or("", |f| f.1) {
            _ if file == game::FILE => {
                filled = true;
                data.to_vec()
            }
            "html" | "plist" | "pbxproj" => {
                let text = String::from_utf8(bytes).map_err(|_| format!("{file} is not text"))?;
                words(&text, &escaped(&about.name)).into_bytes()
            }
            "icns" => icns(icon)?,
            // Apple refuses icons that can be seen through.
            "png" if file == "icon-1024.png" => png(&opaque(&square(icon, 1024)))?,
            "png" if file == PICTURE => png(&square(icon, 256))?,
            "exe" => with_icon(&bytes, icon)?,
            _ => bytes,
        };
        let how = match file {
            game::FILE => CompressionMethod::Stored,
            _ => CompressionMethod::Deflated,
        };
        let options = SimpleFileOptions::default()
            .compression_method(how)
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(mode);
        let path = words(&path, &plain(&about.name));
        to.start_file(path, options).map_err(|e| e.to_string())?;
        to.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    match filled {
        true => Ok(to.finish().map_err(|e| e.to_string())?.into_inner()),
        false => Err("The runtime has no place for a game.".into()),
    }
}

fn square(icon: &RgbaImage, side: u32) -> RgbaImage {
    match icon.width() == side {
        true => icon.clone(),
        false => imageops::resize(icon, side, side, FilterType::Lanczos3),
    }
}

/// On white.
fn opaque(icon: &RgbaImage) -> DynamicImage {
    let mut under = RgbaImage::from_pixel(icon.width(), icon.height(), Rgba([255; 4]));
    imageops::overlay(&mut under, icon, 0, 0);
    DynamicImage::ImageRgba8(under).into_rgb8().into()
}

fn png(image: &(impl Clone + Into<DynamicImage>)) -> Result<Vec<u8>, String> {
    let mut bytes = Cursor::new(Vec::new());
    let image: DynamicImage = image.clone().into();
    image
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(bytes.into_inner())
}

/// What Macs use: PNGs one after the other, each with a mark that tells its size.
fn icns(icon: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut all = Vec::new();
    for (mark, side) in [
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic09", 512),
        (b"ic10", 1024),
    ] {
        let png = png(&square(icon, side))?;
        all.extend(mark);
        all.extend((png.len() as u32 + 8).to_be_bytes());
        all.extend(png);
    }
    let mut file = b"icns".to_vec();
    file.extend((all.len() as u32 + 8).to_be_bytes());
    file.extend(all);
    Ok(file)
}

fn with_icon(program: &[u8], icon: &RgbaImage) -> Result<Vec<u8>, String> {
    let told = |e: &dyn std::fmt::Display| format!("The icon does not go into the program: {e}");
    let mut image = editpe::Image::parse(program).map_err(|e| told(&e))?;
    let mut inside = image.resource_directory().cloned().unwrap_or_default();
    let icon = DynamicImage::ImageRgba8(square(icon, 256));
    inside.set_main_icon(&icon).map_err(|e| told(&e))?;
    image.set_resource_directory(inside).map_err(|e| told(&e))?;
    Ok(image.data().to_vec())
}

#[cfg(test)]
mod tests;
