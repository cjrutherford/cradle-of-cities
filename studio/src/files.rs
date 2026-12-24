//! Opening, saving and playtesting: whatever reaches outside the window.
//!
//! The system's own file dialogs answer later, so answers come through a
//! channel. In a browser, opening asks for an upload and saving downloads.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use bevy::prelude::Resource;
use bevy::tasks::IoTaskPool;
use content::Adventure;
use package::picture::{self, Ready};
use package::{ENDING, Package, sound};
use rfd::{AsyncFileDialog, FileHandle};

use crate::forms::voice::Words;

/// Kept so that Save can write where the file came from. Browsers never say.
#[cfg(not(target_arch = "wasm32"))]
type Origin = std::path::PathBuf;
#[cfg(target_arch = "wasm32")]
type Origin = ();

/// Where an image goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Each one becomes a new picture.
    New,
    /// One side of the picture with this id.
    Side(String, usize),
    /// Each one becomes a new picture of the story, or the picture with this id.
    Story(Option<String>),
    /// The steps of the picture with this id, from this side on.
    Steps {
        id: String,
        side: usize,
        sides: usize,
        steps: usize,
    },
}

/// Makes chosen files ready for where they go.
pub fn bring(slot: &Slot, mut images: Vec<(String, Vec<u8>)>) -> Vec<Brought> {
    let &Slot::Steps { sides, steps, .. } = slot else {
        let prepare = match slot {
            Slot::Story(_) => picture::prepare_story,
            _ => picture::prepare,
        };
        let ready = |(name, bytes): (String, Vec<u8>)| (name, prepare(&bytes));
        return images.into_iter().map(ready).collect();
    };
    if images.is_empty() {
        return Vec::new();
    }
    // Shorter names first, so that step 10 comes after step 9.
    images.sort_by_key(|(name, _)| (name.len(), name.clone()));
    let (names, images): (Vec<_>, Vec<_>) = images.into_iter().unzip();
    match picture::prepare_steps(&images, steps, sides) {
        Ok(all) => {
            let named = |ready| (names[0].clone(), Ok(ready));
            all.into_iter().map(named).collect()
        }
        Err(problem) => vec![(names[0].clone(), Err(problem))],
    }
}

/// An image's file name, and the image or what is wrong with it.
pub type Brought = (String, Result<Ready, String>);

/// A sound's file name, and what it is called from now on, or what is wrong with it.
pub type Recorded = (String, Result<(String, Arc<[u8]>), String>);

pub enum Answer {
    Opened(Box<Package>, String),
    Pictures(Slot, Vec<Brought>),
    /// For these words, which read so when the file was asked for.
    Voice(Words, String, Recorded),
    /// New sounds, or one for the sound with this id.
    Sounds(Option<String>, Vec<Recorded>),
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
    AsyncFileDialog::new().add_filter("Adventure", &[ENDING, "json"])
}

fn recordings() -> AsyncFileDialog {
    AsyncFileDialog::new().add_filter("Ogg Vorbis sound", &["ogg", "oga"])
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
                    match Package::read_with(&bytes, app::sound::shipped()) {
                        Ok(package) => Reply {
                            answer: Answer::Opened(Box::new(package), file.file_name()),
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

    pub fn import(&mut self, slot: Slot) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let sender = self.sender.clone();
        let work = async move {
            let dialog = AsyncFileDialog::new().add_filter("PNG image", &["png"]);
            let picked = match slot {
                Slot::New | Slot::Steps { .. } | Slot::Story(None) => dialog.pick_files().await,
                Slot::Side(..) | Slot::Story(Some(_)) => dialog.pick_file().await.map(|f| vec![f]),
            };
            let mut images = Vec::new();
            for file in picked.unwrap_or_default() {
                images.push((file.file_name(), file.read().await));
            }
            let brought = bring(&slot, images);
            let answer = match brought.is_empty() {
                true => Answer::Cancelled,
                false => Answer::Pictures(slot, brought),
            };
            let _ = sender.send(Reply {
                answer,
                origin: None,
            });
        };
        IoTaskPool::get().spawn(work).detach();
    }

    /// Asks for new sounds, or for one for the sound with this id.
    pub fn sound(&mut self, of: Option<String>) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let sender = self.sender.clone();
        let work = async move {
            let picked = match of {
                None => recordings().pick_files().await,
                Some(_) => recordings().pick_file().await.map(|f| vec![f]),
            };
            let mut brought = Vec::new();
            for file in picked.unwrap_or_default() {
                brought.push((file.file_name(), sound::prepare(file.read().await)));
            }
            let answer = match brought.is_empty() {
                true => Answer::Cancelled,
                false => Answer::Sounds(of, brought),
            };
            let _ = sender.send(Reply {
                answer,
                origin: None,
            });
        };
        IoTaskPool::get().spawn(work).detach();
    }

    /// Asks for a recording of these words.
    pub fn voice(&mut self, words: Words, says: String) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let sender = self.sender.clone();
        let work = async move {
            let answer = match recordings().pick_file().await {
                None => Answer::Cancelled,
                Some(file) => {
                    let ready = sound::prepare(file.read().await);
                    Answer::Voice(words, says, (file.file_name(), ready))
                }
            };
            let _ = sender.send(Reply {
                answer,
                origin: None,
            });
        };
        IoTaskPool::get().spawn(work).detach();
    }

    pub fn save(&mut self, package: Package, ask: bool) {
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let known = self.origin.clone().filter(|_| !ask);
        let sender = self.sender.clone();
        let work = async move {
            let reply = match known {
                Some(origin) => write_again(origin, &package),
                None => write_new(&package).await,
            };
            let reply = match reply {
                Ok(Some((name, origin))) => Reply {
                    answer: Answer::Saved(Box::new(package.adventure), name),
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

/// Plain text if the file is to be called `.json`, or else a package.
fn bytes(package: &Package, name: &str) -> Result<Vec<u8>, String> {
    if !name.to_lowercase().ends_with(".json") {
        return package.write();
    }
    // Those that come with the game are found again.
    let known = app::sound::shipped();
    match package::needed(&package.adventure).all(|f| known.contains_key(f)) {
        true => Ok(package.adventure.write().into_bytes()),
        false => Err(format!(
            "a .json file cannot hold pictures or sounds. Use “Save as” and a name that ends in .{ENDING}."
        )),
    }
}

async fn write_new(package: &Package) -> Written {
    let name = &package.adventure.name;
    let plain = |c: char| if c.is_alphanumeric() { c } else { '-' };
    let name: String = name.trim().to_lowercase().chars().map(plain).collect();
    let name = if name.is_empty() { "adventure" } else { &name };
    let dialog = dialog().set_file_name(format!("{name}.{ENDING}"));
    let Some(file) = dialog.save_file().await else {
        return Ok(None);
    };
    #[cfg(not(target_arch = "wasm32"))]
    return write_again(file.path().to_path_buf(), package);
    #[cfg(target_arch = "wasm32")]
    {
        let written = file.write(&bytes(package, &file.file_name())?).await;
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
fn write_again(path: Origin, package: &Package) -> Written {
    let bytes = bytes(package, &path.to_string_lossy())?;
    // Through a link, so that the link itself survives.
    let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
    let mut beside = real.clone().into_os_string();
    beside.push(".saving");
    let written = std::fs::write(&beside, bytes).and_then(|()| std::fs::rename(&beside, &real));
    if let Err(problem) = written {
        let _ = std::fs::remove_file(&beside);
        return Err(format!("{}: {problem}", path.display()));
    }
    let name = path.file_name().unwrap_or(path.as_os_str());
    Ok(Some((name.to_string_lossy().into_owned(), Some(path))))
}

#[cfg(target_arch = "wasm32")]
fn write_again((): Origin, _: &Package) -> Written {
    Err("browsers cannot save over a file.".into())
}

// ---- Playtest ----
//
// The Studio contains the whole game. It starts itself a second time in that
// role, so the game cannot disturb what is being edited.

#[cfg(not(target_arch = "wasm32"))]
const PLAY: &str = "--play";

#[cfg(not(target_arch = "wasm32"))]
pub fn play(package: &Package) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let bytes = package.write()?;
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut game = Command::new(program)
        .arg(PLAY)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut input = game.stdin.take().ok_or("the game takes no input")?;
    std::thread::spawn(move || {
        let _ = input.write_all(&bytes);
        drop(input);
        // So that the system can forget it once it has ended.
        let _ = game.wait();
    });
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn to_play() -> Option<Result<Package, String>> {
    use std::io::Read;
    std::env::args().any(|a| a == PLAY).then(|| {
        let mut bytes = Vec::new();
        let mut input = std::io::stdin().take(package::LARGEST as u64 + 1);
        input.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Package::read(&bytes)
    })
}

/// In a browser the second role is a second tab. Its address says where in the
/// browser's memory this one has put the package.
#[cfg(target_arch = "wasm32")]
const PLAY_TAB: &str = "?play";

#[cfg(target_arch = "wasm32")]
fn told(problem: wasm_bindgen::JsValue) -> String {
    format!("{problem:?}")
}

#[cfg(target_arch = "wasm32")]
pub fn play(package: &Package) -> Result<(), String> {
    use web_sys::{Blob, Url};
    // The last one, which its own tab has long since read.
    static LAST: Mutex<Option<String>> = Mutex::new(None);
    let bytes = js_sys::Uint8Array::from(package.write()?.as_slice());
    let blob = Blob::new_with_u8_array_sequence(&js_sys::Array::of1(&bytes)).map_err(told)?;
    let url = Url::create_object_url_with_blob(&blob).map_err(told)?;
    let last = LAST.lock().map_err(|e| e.to_string())?.replace(url.clone());
    if let Some(last) = last {
        let _ = Url::revoke_object_url(&last);
    }
    let window = web_sys::window().ok_or("no window")?;
    match window.open_with_url_and_target(&format!("{PLAY_TAB}#{url}"), "_blank") {
        Ok(Some(_)) => Ok(()),
        _ => Err("the browser blocked the new tab. Allow pop-ups for this page.".into()),
    }
}

/// Where the package to play is, if this tab is for playing.
#[cfg(target_arch = "wasm32")]
pub fn to_play() -> Option<String> {
    let here = web_sys::window()?.location();
    (here.search().ok()? == PLAY_TAB).then(|| here.hash().unwrap_or_default())
}

#[cfg(target_arch = "wasm32")]
pub async fn fetch(hash: String) -> Result<Package, String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let window = web_sys::window().ok_or("no window")?;
    let gone = || "There is nothing to playtest. Click Playtest in the Studio again.".to_string();
    // Only what a tab of this very site has put there, never something from
    // elsewhere that a link could name.
    let ours = format!("blob:{}/", window.location().origin().map_err(told)?);
    let url = hash.strip_prefix('#').filter(|u| u.starts_with(&ours));
    let reply = JsFuture::from(window.fetch_with_str(url.ok_or_else(gone)?)).await;
    let reply: web_sys::Response = reply.map_err(|_| gone())?.dyn_into().map_err(told)?;
    let bytes = JsFuture::from(reply.array_buffer().map_err(told)?).await;
    Package::read(&js_sys::Uint8Array::new(&bytes.map_err(told)?).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_replaces_the_file_and_leaves_nothing_beside_it() {
        let folder = std::env::temp_dir().join(format!("studio-save-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let package = Package::from(crate::empty());
        for name in ["a.json", "a.city"] {
            let path = folder.join(name);
            std::fs::write(&path, "old").unwrap();
            let written = write_again(path.clone(), &package).unwrap();
            assert_eq!(written, Some((name.into(), Some(path.clone()))));
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(bytes.starts_with(b"{"), name == "a.json");
            assert_eq!(Package::read(&bytes).as_ref(), Ok(&package));
        }
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        assert!(write_again(folder.join("none/a.json"), &package).is_err());

        // Text cannot hold pictures, and trying must not cost the old file.
        let mut package = package;
        package.adventure.pictures.push(content::Picture {
            id: "own-a".into(),
            name: "a".into(),
            files: vec!["a.png".into()],
            size: 100,
            walk: None,
            story: false,
        });
        let path = folder.join("a.json");
        let before = std::fs::read(&path).unwrap();
        let problem = write_again(path.clone(), &package).unwrap_err();
        assert!(problem.contains(".city"), "{problem}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
