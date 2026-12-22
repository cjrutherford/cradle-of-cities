//! Opening, saving and playtesting: whatever reaches outside the window.
//!
//! The system's own file dialogs answer later, so answers come through a
//! channel. In a browser, opening asks for an upload and saving downloads.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use bevy::prelude::Resource;
use bevy::tasks::IoTaskPool;
use content::Adventure;
use rfd::{AsyncFileDialog, FileHandle};

/// Kept so that Save can write where the file came from. Browsers never say.
#[cfg(not(target_arch = "wasm32"))]
type Origin = std::path::PathBuf;
#[cfg(target_arch = "wasm32")]
type Origin = ();

pub enum Answer {
    Opened(Box<Adventure>, String),
    Saved(Box<Adventure>, String),
    Failed(String),
    Cancelled,
}

struct Reply {
    answer: Answer,
    origin: Option<Origin>,
}

#[derive(Resource)]
pub struct Files {
    origin: Option<Origin>,
    sender: Sender<Reply>,
    // Only one system reads it, but Bevy wants resources to be shareable.
    receiver: Mutex<Receiver<Reply>>,
    pub busy: bool,
}

impl Default for Files {
    fn default() -> Self {
        let (sender, receiver) = channel();
        Self {
            origin: None,
            sender,
            receiver: Mutex::new(receiver),
            busy: false,
        }
    }
}

fn dialog() -> AsyncFileDialog {
    AsyncFileDialog::new().add_filter("Adventure", &["json"])
}

impl Files {
    /// The next Save asks where.
    pub fn forget(&mut self) {
        self.origin = None;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn at(path: &str) -> Self {
        Self {
            origin: Some(path.into()),
            ..Self::default()
        }
    }

    pub fn answer(&mut self) -> Option<Answer> {
        let reply = self.receiver.get_mut().ok()?.try_recv().ok()?;
        self.busy = false;
        if reply.origin.is_some() {
            self.origin = reply.origin;
        }
        Some(reply.answer)
    }

    pub fn open(&mut self) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let sender = self.sender.clone();
        let work = async move {
            let reply = match dialog().pick_file().await {
                None => Reply {
                    answer: Answer::Cancelled,
                    origin: None,
                },
                Some(file) => {
                    let bytes = file.read().await;
                    match read(&bytes) {
                        Ok(adventure) => Reply {
                            answer: Answer::Opened(Box::new(adventure), file.file_name()),
                            origin: origin(&file),
                        },
                        Err(problem) => Reply {
                            answer: Answer::Failed(format!("{}: {problem}", file.file_name())),
                            origin: None,
                        },
                    }
                }
            };
            let _ = sender.send(reply);
        };
        IoTaskPool::get().spawn(work).detach();
    }

    pub fn save(&mut self, adventure: &Adventure, ask: bool) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let known = self.origin.clone().filter(|_| !ask);
        let (sender, adventure) = (self.sender.clone(), adventure.clone());
        let work = async move {
            let text = adventure.write();
            let reply = match known {
                Some(origin) => write_again(origin, &text),
                None => write_new(&adventure.name, &text).await,
            };
            let reply = match reply {
                Ok(Some((name, origin))) => Reply {
                    answer: Answer::Saved(Box::new(adventure), name),
                    origin,
                },
                Ok(None) => Reply {
                    answer: Answer::Cancelled,
                    origin: None,
                },
                Err(problem) => Reply {
                    answer: Answer::Failed(format!("Not saved: {problem}")),
                    origin: None,
                },
            };
            let _ = sender.send(reply);
        };
        IoTaskPool::get().spawn(work).detach();
    }
}

type Written = Result<Option<(String, Option<Origin>)>, String>;

fn read(bytes: &[u8]) -> Result<Adventure, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "this is not a text file.".to_string())?;
    Adventure::read(text)
}

async fn write_new(name: &str, text: &str) -> Written {
    let plain = |c: char| if c.is_alphanumeric() { c } else { '-' };
    let name: String = name.trim().to_lowercase().chars().map(plain).collect();
    let name = if name.is_empty() { "adventure" } else { &name };
    let dialog = dialog().set_file_name(format!("{name}.json"));
    let Some(file) = dialog.save_file().await else {
        return Ok(None);
    };
    #[cfg(not(target_arch = "wasm32"))]
    return write_again(file.path().to_path_buf(), text);
    #[cfg(target_arch = "wasm32")]
    {
        let written = file.write(text.as_bytes()).await;
        written.map_err(|e| format!("{e:?}"))?;
        Ok(Some((file.file_name(), None)))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn origin(file: &FileHandle) -> Option<Origin> {
    Some(file.path().to_path_buf())
}

#[cfg(target_arch = "wasm32")]
fn origin(_: &FileHandle) -> Option<Origin> {
    None
}

/// Writes beside the file first, so that a full disk never costs the old one.
#[cfg(not(target_arch = "wasm32"))]
fn write_again(path: Origin, text: &str) -> Written {
    // Through a link, so that the link itself survives.
    let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    let mut beside = real.clone().into_os_string();
    beside.push(".saving");
    let written = std::fs::write(&beside, text).and_then(|()| std::fs::rename(&beside, &real));
    if let Err(problem) = written {
        let _ = std::fs::remove_file(&beside);
        return Err(format!("{}: {problem}", path.display()));
    }
    let name = path.file_name().unwrap_or(path.as_os_str());
    Ok(Some((name.to_string_lossy().into_owned(), Some(path))))
}

#[cfg(target_arch = "wasm32")]
fn write_again((): Origin, _: &str) -> Written {
    Err("browsers cannot save over a file.".into())
}

// ---- Playtest ----
//
// The Studio contains the whole game. It starts itself a second time in that
// role, so the game cannot disturb what is being edited.

#[cfg(not(target_arch = "wasm32"))]
const PLAY: &str = "--play";

#[cfg(not(target_arch = "wasm32"))]
pub fn play(adventure: &Adventure) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut game = Command::new(program)
        .arg(PLAY)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut input = game.stdin.take().ok_or("the game takes no input")?;
    let text = adventure.write();
    std::thread::spawn(move || {
        let _ = input.write_all(text.as_bytes());
        drop(input);
        // So that the system can forget it once it has ended.
        let _ = game.wait();
    });
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn to_play() -> Option<Result<Adventure, String>> {
    use std::io::Read;
    std::env::args().any(|a| a == PLAY).then(|| {
        let mut text = String::new();
        let mut input = std::io::stdin().take(content::LARGEST_FILE as u64 + 1);
        input.read_to_string(&mut text).map_err(|e| e.to_string())?;
        Adventure::read(&text)
    })
}

/// In a browser the second role is a second tab, found by what is in its address.
#[cfg(target_arch = "wasm32")]
const PLAY_TAB: &str = "?play";
#[cfg(target_arch = "wasm32")]
const PLAY_KEY: &str = "jank-city-builder-playtest";

#[cfg(target_arch = "wasm32")]
fn storage() -> Result<web_sys::Storage, String> {
    let window = web_sys::window().ok_or("no window")?;
    let storage = window.local_storage().ok().flatten();
    storage.ok_or_else(|| "this browser keeps no data for the page.".into())
}

#[cfg(target_arch = "wasm32")]
pub fn play(adventure: &Adventure) -> Result<(), String> {
    let full = "the adventure does not fit in the browser's storage.";
    storage()?
        .set_item(PLAY_KEY, &adventure.write())
        .map_err(|_| full.to_string())?;
    let window = web_sys::window().ok_or("no window")?;
    match window.open_with_url_and_target(PLAY_TAB, "_blank") {
        Ok(Some(_)) => Ok(()),
        _ => Err("the browser blocked the new tab. Allow pop-ups for this page.".into()),
    }
}

#[cfg(target_arch = "wasm32")]
pub fn to_play() -> Option<Result<Adventure, String>> {
    let search = web_sys::window()?.location().search().ok()?;
    (search == PLAY_TAB).then(|| {
        let text = storage()?.get_item(PLAY_KEY).ok().flatten();
        Adventure::read(&text.ok_or("there is nothing to playtest.")?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_replaces_the_file_and_leaves_nothing_beside_it() {
        let folder = std::env::temp_dir().join(format!("studio-save-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("a.json");
        let adventure = crate::empty();
        std::fs::write(&path, "old").unwrap();
        let written = write_again(path.clone(), &adventure.write()).unwrap();
        assert_eq!(written, Some(("a.json".into(), Some(path.clone()))));
        assert_eq!(read(&std::fs::read(&path).unwrap()), Ok(adventure));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        assert!(write_again(folder.join("none/a.json"), "").is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
