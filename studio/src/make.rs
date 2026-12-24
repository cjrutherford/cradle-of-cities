//! The window that makes a game of the creator's own: a web page, a program, or an
//! app. The `export` crate does the work, from prebuilt runtimes, and nothing leaves
//! the creator's computer.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use bevy::prelude::Resource;
use bevy::tasks::{ConditionalSendFuture, IoTaskPool};
use bevy_egui::egui::{self, RichText, Ui};
use content::Adventure;
use export::{Key, Target};
use package::game::{self, About, Game};
use package::{ENDING, Package, picture};
use rfd::AsyncFileDialog;

/// The file that keeps a game to go on with.
const KEPT: &str = "game";

enum Answer {
    Icon(Vec<u8>),
    Add(Box<Package>),
    Opened(Box<Game>, Vec<u8>),
    Key(Arc<Key>, String),
    /// Something is written, and this tells what.
    Done(String),
    Cancelled,
}

type Reply = Result<Answer, String>;

#[derive(Resource)]
pub struct Maker {
    pub open: bool,
    /// What it is doing, if anything.
    pub busy: Option<&'static str>,
    about: About,
    /// Whether the name is the adventure's, because nobody has given another.
    same_name: bool,
    icon: Option<Vec<u8>>,
    shown: Option<egui::TextureHandle>,
    /// Those that come after the one that is open.
    others: Vec<Package>,
    key: Option<(Arc<Key>, String)>,
    target: Target,
    said: Option<Result<String, String>>,
    send: Sender<Reply>,
    answers: Mutex<Receiver<Reply>>,
}

impl Default for Maker {
    fn default() -> Self {
        let (send, answers) = channel();
        Self {
            open: false,
            busy: None,
            about: About {
                name: String::new(),
                id: String::new(),
                version: 1,
            },
            same_name: true,
            icon: None,
            shown: None,
            others: Vec::new(),
            key: None,
            target: Target::Web,
            said: None,
            send,
            answers: Mutex::new(answers),
        }
    }
}

impl Maker {
    /// One at a time.
    fn work(
        &mut self,
        what: &'static str,
        work: impl ConditionalSendFuture<Output = Reply> + 'static,
    ) {
        if self.busy.is_some() {
            return;
        }
        (self.busy, self.said) = (Some(what), None);
        let send = self.send.clone();
        let work = async move {
            let _ = send.send(work.await);
        };
        IoTaskPool::get().spawn(work).detach();
    }

    /// Takes what has been answered.
    pub fn tend(&mut self) {
        let answer = self.answers.get_mut().ok().and_then(|a| a.try_recv().ok());
        if let Some(answer) = answer {
            self.busy = None;
            self.take(answer);
        }
    }

    fn take(&mut self, answer: Reply) {
        match answer {
            Ok(Answer::Icon(icon)) => self.set_icon(icon),
            Ok(Answer::Add(package)) => self.others.push(*package),
            Ok(Answer::Opened(game, icon)) => {
                self.about = game.about;
                self.same_name = false;
                self.others = game.adventures;
                self.set_icon(icon);
            }
            Ok(Answer::Key(key, file)) => self.key = Some((key, file)),
            Ok(Answer::Done(what)) => self.said = Some(Ok(what)),
            Ok(Answer::Cancelled) => {}
            Err(problem) => self.said = Some(Err(problem)),
        }
    }

    fn set_icon(&mut self, icon: Vec<u8>) {
        self.icon = Some(icon);
        self.shown = None;
    }

    /// The one that is open, and after it the others. One with the same name is an
    /// older state of it, such as from a file.
    fn game(&self, first: Package) -> Game {
        let name = first.adventure.name.clone();
        let others = self.others.iter().filter(|p| p.adventure.name != name);
        Game {
            about: self.about.clone(),
            adventures: std::iter::once(first).chain(others.cloned()).collect(),
        }
    }

    /// Why it cannot be made yet.
    fn missing(&self, ready: bool) -> Vec<&'static str> {
        let mut all = self.about.problems();
        if !ready {
            all.push("The open adventure has errors. They are listed at the bottom.");
        }
        if self.icon.is_none() {
            all.push("Choose an icon.");
        }
        all
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        ready: bool,
        adventure: &Adventure,
        package: impl Fn() -> Package,
    ) {
        if self.same_name && self.about.name != adventure.name {
            self.about.name.clone_from(&adventure.name);
        }
        let mut open = self.open;
        egui::Window::new("Make a game")
            .open(&mut open)
            .default_width(460.0)
            .default_pos([560.0, 50.0])
            .collapsible(false)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.add_enabled_ui(self.busy.is_none(), |ui| {
                    self.show_about(ui);
                    ui.separator();
                    self.show_adventures(ui, adventure);
                    ui.separator();
                    self.show_target(ui, ready, &package);
                });
                if let Some(what) = self.busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(what);
                    });
                }
                match &self.said {
                    Some(Ok(what)) => ui.label(RichText::new(what).strong()),
                    Some(Err(why)) => ui.colored_label(ui.visuals().error_fg_color, why),
                    None => return,
                };
            });
        self.open = open;
    }

    fn show_about(&mut self, ui: &mut Ui) {
        ui.label("Your adventures as a game of their own, which needs nothing from us.");
        if ui.button("Open a saved game").clicked() {
            self.work("Opening...", open_game());
        }
        egui::Grid::new("about").num_columns(2).show(ui, |ui| {
            ui.label("Name");
            if ui.text_edit_singleline(&mut self.about.name).changed() {
                self.same_name = false;
            }
            ui.end_row();
            ui.label("Id");
            ui.add(egui::TextEdit::singleline(&mut self.about.id).hint_text("org.example.mygame"));
            ui.end_row();
            ui.label("Version");
            ui.add(egui::DragValue::new(&mut self.about.version).range(1..=2_000_000_000));
            ui.end_row();
            ui.label("Icon");
            ui.horizontal(|ui| {
                self.show_icon(ui);
                if ui.button("Choose image").clicked() {
                    self.work("Reading...", pick_icon());
                }
            });
            ui.end_row();
        });
        ui.weak(
            "The id tells your game from every other. Never change it once people have the \
             game, and raise the version each time you give them a new one.",
        );
    }

    fn show_icon(&mut self, ui: &mut Ui) {
        let Some(icon) = &self.icon else { return };
        if self.shown.is_none()
            && let Ok(image) = picture::decode(icon)
        {
            let size = [image.width() as usize, image.height() as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, &image);
            self.shown = Some(ui.ctx().load_texture("icon", image, Default::default()));
        }
        if let Some(shown) = &self.shown {
            ui.add(egui::Image::new(shown).fit_to_exact_size([48.0, 48.0].into()));
        }
    }

    fn show_adventures(&mut self, ui: &mut Ui, first: &Adventure) {
        ui.label(format!("It begins with “{}”, which is open.", first.name));
        let mut gone = None;
        for (i, other) in self.others.iter().enumerate() {
            if other.adventure.name == first.name {
                continue;
            }
            ui.horizontal(|ui| {
                ui.label(format!("Then “{}”", other.adventure.name));
                if ui.small_button("Take out").clicked() {
                    gone = Some(i);
                }
            });
        }
        if let Some(i) = gone {
            self.others.remove(i);
        }
        let room = self.others.len() + 1 < game::MOST;
        if ui
            .add_enabled(room, egui::Button::new("Add an adventure"))
            .clicked()
        {
            self.work("Reading...", pick_adventure());
        }
    }

    fn show_target(&mut self, ui: &mut Ui, ready: bool, package: &impl Fn() -> Package) {
        ui.horizontal_wrapped(|ui| {
            for target in Target::ALL {
                ui.selectable_value(&mut self.target, target, target.name());
            }
        });
        ui.label(self.target.about());
        if self.target == Target::Android {
            self.show_key(ui);
        }
        let mut missing: Vec<String> = self.missing(ready).into_iter().map(Into::into).collect();
        let kept = missing.is_empty();
        if self.target == Target::Android && self.key.is_none() {
            missing.push("Make a key, or choose the one you have.".into());
        }
        missing.extend(no_runtime(self.target));
        for what in &missing {
            ui.colored_label(ui.visuals().warn_fg_color, what);
        }
        ui.horizontal(|ui| {
            let can = |ui: &mut Ui, yes, text| ui.add_enabled(yes, egui::Button::new(text));
            let make = can(ui, missing.is_empty(), "Make it").clicked();
            let keep = can(ui, kept, "Save this game")
                .on_hover_text("Keeps all of this but the key, to go on with it later")
                .clicked();
            let Some(icon) = self.icon.clone().filter(|_| make || keep) else {
                return;
            };
            let game = self.game(package());
            match make {
                true => {
                    let key = self.key.as_ref().map(|k| k.0.clone());
                    self.work("Making it...", make_game(self.target, game, icon, key));
                }
                false => self.work("Saving...", save_game(game, icon)),
            }
        });
    }

    fn show_key(&mut self, ui: &mut Ui) {
        ui.label(
            "Phones take a new version only if the same key signed it. Keep a copy of the \
             file in a safe place, and give it to nobody: we cannot replace it.",
        );
        ui.horizontal(|ui| {
            // It says whose it is, so there has to be an id.
            let id = self.about.problems().is_empty();
            let new = ui.add_enabled(id, egui::Button::new("Make a key"));
            let new = new.on_disabled_hover_text("Give the game a name and an id first");
            if new.clicked() {
                self.work("Making a key...", new_key(self.about.id.clone()));
            }
            if ui.button("Choose a key").clicked() {
                self.work("Reading...", pick_key());
            }
            if let Some((_, file)) = &self.key {
                ui.label(format!("Signs with {file}."));
            }
        });
    }
}

/// Asks for one file, and gives its name and what is in it.
async fn pick(what: &str, endings: &[&str]) -> Option<(String, Vec<u8>)> {
    let dialog = AsyncFileDialog::new().add_filter(what, endings);
    let file = dialog.pick_file().await?;
    Some((file.file_name(), file.read().await))
}

async fn pick_icon() -> Reply {
    let Some((name, icon)) = pick("PNG image", &["png"]).await else {
        return Ok(Answer::Cancelled);
    };
    game::check_icon(&icon).map_err(|e| format!("{name}: {e}"))?;
    Ok(Answer::Icon(icon))
}

async fn pick_adventure() -> Reply {
    let Some((name, bytes)) = pick("Adventure", &[ENDING, "json"]).await else {
        return Ok(Answer::Cancelled);
    };
    let package =
        Package::read_with(&bytes, app::sound::shipped()).map_err(|e| format!("{name}: {e}"))?;
    Ok(Answer::Add(Box::new(package)))
}

async fn open_game() -> Reply {
    let Some((name, bytes)) = pick("Game", &[KEPT]).await else {
        return Ok(Answer::Cancelled);
    };
    let (game, icon) = export::kept(&bytes).map_err(|e| format!("{name}: {e}"))?;
    Ok(Answer::Opened(Box::new(game), icon))
}

async fn pick_key() -> Reply {
    let Some((name, bytes)) = pick("Key", &["pem"]).await else {
        return Ok(Answer::Cancelled);
    };
    let key = Key::read(&String::from_utf8_lossy(&bytes)).map_err(|e| format!("{name}: {e}"))?;
    Ok(Answer::Key(Arc::new(key), name))
}

/// Used only once it is in a file, so that nobody signs with a key they cannot keep.
async fn new_key(id: String) -> Reply {
    let key = Key::new(&id)?;
    let written = write(&format!("{id}.pem"), key.write()?.as_bytes()).await?;
    Ok(match written {
        Some(name) => Answer::Key(Arc::new(key), name),
        None => Answer::Cancelled,
    })
}

async fn save_game(game: Game, icon: Vec<u8>) -> Reply {
    let name = Target::Web.file(&game.about);
    let name = name.trim_end_matches("-web.zip");
    let written = write(&format!("{name}.{KEPT}"), &export::keep(&game, &icon)?).await?;
    Ok(written.map_or(Answer::Cancelled, |n| Answer::Done(format!("Saved {n}."))))
}

async fn make_game(target: Target, game: Game, icon: Vec<u8>, key: Option<Arc<Key>>) -> Reply {
    let runtime = runtime(target).await?;
    let made = export::export(target, &runtime, &game, &icon, key.as_deref())?;
    let written = write(&target.file(&game.about), &made).await?;
    Ok(written.map_or(Answer::Cancelled, |n| Answer::Done(format!("Made {n}."))))
}

/// Asks where, and gives the name that was chosen.
async fn write(name: &str, bytes: &[u8]) -> Result<Option<String>, String> {
    let Some(file) = AsyncFileDialog::new().set_file_name(name).save_file().await else {
        return Ok(None);
    };
    let name = file.file_name();
    let written = file.write(bytes).await;
    written.map_err(|e| format!("{name} is not written: {e:?}"))?;
    #[cfg(unix)]
    if name.ends_with(".pem") {
        use std::os::unix::fs::PermissionsExt;
        // On a computer that others use too, only its owner may read a key.
        let only = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(file.path(), only).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(Some(name))
}

/// Where the runtimes are: beside the Studio, or where `JANK_RUNTIMES` says.
#[cfg(not(target_arch = "wasm32"))]
fn place(target: Target) -> std::path::PathBuf {
    let beside = || Some(std::env::current_exe().ok()?.parent()?.join("runtimes"));
    let set = std::env::var_os("JANK_RUNTIMES").map(Into::into);
    let folder: std::path::PathBuf = set.or_else(beside).unwrap_or_default();
    folder.join(target.runtime())
}

/// Says so before anybody tries. A browser only finds out by asking.
#[cfg(not(target_arch = "wasm32"))]
fn no_runtime(target: Target) -> Option<String> {
    let place = place(target);
    let what = "The part of the Studio that makes this is not here. It belongs at";
    (!place.exists()).then(|| format!("{what} {}.", place.display()))
}

#[cfg(not(target_arch = "wasm32"))]
async fn runtime(target: Target) -> Result<Vec<u8>, String> {
    let place = place(target);
    std::fs::read(&place).map_err(|e| format!("{}: {e}", place.display()))
}

#[cfg(target_arch = "wasm32")]
fn no_runtime(_: Target) -> Option<String> {
    None
}

#[cfg(target_arch = "wasm32")]
async fn runtime(target: Target) -> Result<Vec<u8>, String> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;
    let gone = || "This site does not have what makes this. Use the Studio for desktops.";
    let window = web_sys::window().ok_or("no window")?;
    let place = format!("runtimes/{}", target.runtime());
    let reply = JsFuture::from(window.fetch_with_str(&place)).await;
    let reply: web_sys::Response = reply.map_err(|_| gone())?.dyn_into().map_err(|_| gone())?;
    if !reply.ok() {
        return Err(gone().into());
    }
    let bytes = JsFuture::from(reply.array_buffer().map_err(|_| gone())?).await;
    Ok(js_sys::Uint8Array::new(&bytes.map_err(|_| gone())?).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Package {
        let mut adventure = crate::starter();
        adventure.name = name.into();
        Package::new(adventure, app::sound::shipped())
    }

    fn icon() -> Vec<u8> {
        let mut png = std::io::Cursor::new(Vec::new());
        let image = image::RgbaImage::from_pixel(256, 256, image::Rgba([90, 20, 20, 255]));
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        png.into_inner()
    }

    #[test]
    fn a_saved_game_goes_on_with_what_is_open_now() {
        let mut maker = Maker::default();
        assert_eq!(maker.missing(true).len(), 3);
        maker.about.name = "Olives".into();
        maker.about.id = "org.example.olives".into();
        assert_eq!(maker.missing(true), ["Choose an icon."]);
        maker.take(Ok(Answer::Icon(icon())));
        maker.take(Ok(Answer::Add(Box::new(named("Pylos")))));
        assert!(maker.missing(true).is_empty() && !maker.missing(false).is_empty());

        let file = export::keep(&maker.game(named("Troy")), &icon()).unwrap();
        let (game, icon) = export::kept(&file).unwrap();
        let mut later = Maker::default();
        later.take(Ok(Answer::Opened(Box::new(game), icon)));
        assert_eq!(later.about, maker.about);
        // Troy has changed since, and must not be in it twice.
        let mut troy = named("Troy");
        troy.adventure.description = "Changed".into();
        let game = later.game(troy.clone());
        assert_eq!(game.adventures, [troy, named("Pylos")]);
        assert!(export::kept(b"something else").is_err());
    }
}
