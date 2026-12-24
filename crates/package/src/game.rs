//! A game of a creator's own: some adventures, and what the finished game is called.
//!
//! The export puts it beside a prebuilt program as `game.data`, and the program then
//! plays this and nothing else.

use std::collections::BTreeSet;
use std::io::{Cursor, Write};

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::{LARGEST, Package, entry, open, picture};

/// What the file is called beside the program.
pub const FILE: &str = "game.data";
const ABOUT: &str = "game.json";
/// Room for a campaign or two. Every one of them is read before the game begins.
pub const MOST: usize = 12;
/// Icons are drawn at most this large, by the App Store.
pub const ICON: u32 = 1024;
const SMALLEST_ICON: u32 = 256;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct About {
    pub name: String,
    /// Tells it from every other app, such as `org.example.mygame`. It must stay the
    /// same, or phones take a new version for another game.
    pub id: String,
    /// Counts up, because phones refuse to go back.
    pub version: i32,
}

impl About {
    /// What is wrong with it, for whoever fills it in.
    pub fn problems(&self) -> Vec<&'static str> {
        let mut wrong = Vec::new();
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 50 || self.name.chars().any(char::is_control) {
            wrong.push("The name needs 1 to 50 letters.");
        }
        if !is_id(&self.id) {
            wrong.push(
                "The id needs two or more words with dots between them, such as org.example.mygame. \
                 Each word begins with a small letter and has only small letters and digits.",
            );
        }
        if !(1..=2_000_000_000).contains(&self.version) {
            wrong.push("The version must be 1 or more.");
        }
        wrong
    }
}

fn is_id(id: &str) -> bool {
    let word = |w: &str| {
        w.starts_with(|c: char| c.is_ascii_lowercase())
            && (w.chars()).all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    };
    id.len() <= 100 && id.contains('.') && id.split('.').all(word)
}

/// Checks that a picture can be the game's icon.
pub fn check_icon(png: &[u8]) -> Result<(), String> {
    let (wide, high) = picture::size(png)?;
    match wide == high && wide >= SMALLEST_ICON {
        true => picture::decode(png).map(|_| ()),
        false => Err(format!(
            "An icon is square and at least {SMALLEST_ICON} pixels wide. This one is {wide} by {high}."
        )),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub about: About,
    /// The first is the one to begin with.
    pub adventures: Vec<Package>,
}

impl Game {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut zip = open(bytes)?;
        let about = entry(&mut zip, ABOUT, 1 << 16)?;
        let about: About = serde_json::from_slice(&about).map_err(|e| e.to_string())?;
        let count = (0..MOST).take_while(|i| zip.index_for_name(&name(*i)).is_some());
        let adventures = (0..count.count())
            .map(|i| Package::read(&entry(&mut zip, &name(i), LARGEST)?))
            .collect::<Result<_, _>>()?;
        let game = Self { about, adventures };
        game.check().map(|()| game)
    }

    fn check(&self) -> Result<(), String> {
        if let Some(problem) = self.about.problems().first() {
            return Err(problem.to_string());
        }
        if self.adventures.is_empty() || self.adventures.len() > MOST {
            return Err(format!("A game has 1 to {MOST} adventures."));
        }
        // Players must tell them apart, and their towns are kept by name.
        let mut names = BTreeSet::new();
        for package in &self.adventures {
            let name = &package.adventure.name;
            if !names.insert(name.trim().to_lowercase()) {
                return Err(format!("Two of the adventures are called “{name}”."));
            }
        }
        Ok(())
    }

    /// The same game always gives the same bytes.
    pub fn write(&self) -> Result<Vec<u8>, String> {
        self.check()?;
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        // The packages are small already.
        let plain = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .last_modified_time(zip::DateTime::default());
        let mut add = |name: &str, bytes: &[u8]| {
            zip.start_file(name, plain).map_err(|e| e.to_string())?;
            zip.write_all(bytes).map_err(|e| e.to_string())
        };
        add(
            ABOUT,
            &serde_json::to_vec(&self.about).map_err(|e| e.to_string())?,
        )?;
        for (i, package) in self.adventures.iter().enumerate() {
            add(&name(i), &package.write()?)?;
        }
        Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
    }
}

fn name(i: usize) -> String {
    format!("{}.{}", i + 1, crate::ENDING)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        let read = |text| Package::from(content::Adventure::read(text).unwrap());
        Game {
            about: About {
                name: "Olive & Stone".into(),
                id: "org.example.olive".into(),
                version: 3,
            },
            adventures: vec![
                read(include_str!("../../../adventures/terraces.json")),
                read(include_str!("../../../adventures/vine-road.json")),
            ],
        }
    }

    #[test]
    fn a_game_comes_back_as_it_was() {
        let bytes = game().write().unwrap();
        assert_eq!(Game::read(&bytes).unwrap(), game());
        assert_eq!(game().write().unwrap(), bytes);
        assert!(Game::read(&bytes[..bytes.len() / 2]).is_err());
    }

    #[test]
    fn what_cannot_be_a_game_is_refused() {
        let with = |change: fn(&mut Game)| {
            let mut game = game();
            change(&mut game);
            game.write().unwrap_err()
        };
        assert!(with(|g| g.about.name = " ".into()).contains("name"));
        for id in [
            "olive",
            "Org.example",
            "org..x",
            "org.1x",
            "org.a-b",
            "",
            "org.é",
        ] {
            assert!(!is_id(id), "{id}");
        }
        assert!(with(|g| g.about.version = 0).contains("version"));
        assert!(with(|g| g.adventures.clear()).contains("1 to 12"));
        assert!(with(|g| g.adventures[1] = g.adventures[0].clone()).contains("Two of"));
    }
}
