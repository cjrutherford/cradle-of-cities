//! A creator's own game, exported from the Studio. The program is the same; what
//! makes it another game is the file `game.data` that comes with it. Then it plays
//! those adventures and nothing else, and keeps its towns apart from other games'.

use package::game::Game;
use std::sync::OnceLock;

/// Its name and id, or nothing in the game itself. Set once, before it begins.
static ABOUT: OnceLock<(String, String)> = OnceLock::new();

pub fn name() -> Option<&'static str> {
    ABOUT.get().map(|about| about.0.as_str())
}

// Android keeps what an app saves apart itself, and tests save nothing.
#[cfg(any(target_arch = "wasm32", not(any(target_os = "android", test))))]
pub fn id() -> Option<&'static str> {
    ABOUT.get().map(|about| about.1.as_str())
}

/// The game that came with the program, if one did.
pub fn game() -> Option<Result<Game, String>> {
    let game = Game::read(&bytes()?);
    if let Ok(Game { about, .. }) = &game {
        let _ = ABOUT.set((about.name.clone(), about.id.clone()));
    }
    Some(game)
}

/// `--game FILE` tries one out.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn bytes() -> Option<Vec<u8>> {
    let beside = || {
        let folder = std::env::current_exe().ok()?.parent()?.to_path_buf();
        // Apps on a Mac keep everything but the program in a folder of its own.
        let folder = match cfg!(target_os = "macos") {
            true => folder.parent()?.join("Resources"),
            false => folder,
        };
        Some(folder.join(package::game::FILE))
    };
    let path = crate::after("--game").map(Into::into).or_else(beside)?;
    std::fs::read(path).ok()
}

#[cfg(target_os = "android")]
fn bytes() -> Option<Vec<u8>> {
    use std::io::Read;
    let assets = bevy::android::ANDROID_APP.get()?.asset_manager();
    let name = std::ffi::CString::new(package::game::FILE).ok()?;
    let mut bytes = Vec::new();
    assets.open(&name)?.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// Fetched before the game begins, because pages answer only later.
#[cfg(target_arch = "wasm32")]
pub static FETCHED: OnceLock<Vec<u8>> = OnceLock::new();

#[cfg(target_arch = "wasm32")]
fn bytes() -> Option<Vec<u8>> {
    FETCHED.get().cloned()
}
