//! Adventures that the player brings in from files. They are copied, so that
//! they stay when the file goes, and are listed with the game's own.

use bevy::prelude::*;
use package::Package;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::play::{Leaving, Play};
use crate::{Games, World, saves};

type Answer = Result<Package, String>;

/// Files are read beside the game, which goes on meanwhile.
#[derive(Resource)]
pub struct Desk {
    send: Sender<Answer>,
    answers: Mutex<Receiver<Answer>>,
}

impl Default for Desk {
    fn default() -> Self {
        let (send, answers) = channel();
        Self {
            send,
            answers: Mutex::new(answers),
        }
    }
}

impl Desk {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(&self, read: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static) {
        let send = self.send.clone();
        std::thread::spawn(move || {
            // Nobody listens any more once the game closes.
            let _ = send.send(read().and_then(|bytes| take_in(&bytes)));
        });
    }

    /// Brings in what the workshop sends.
    pub fn fetch(&self, request: ehttp::Request) {
        let send = self.send.clone();
        crate::workshop::ask(request, move |answer| match answer {
            Err(problem) => {
                let _ = send.send(Err(problem));
            }
            // This runs beside the game too.
            #[cfg(not(target_arch = "wasm32"))]
            Ok((_, bytes)) => {
                let _ = send.send(take_in(&bytes));
            }
            #[cfg(target_arch = "wasm32")]
            Ok((_, bytes)) => wasm_bindgen_futures::spawn_local(async move {
                let _ = send.send(take_in(&bytes).await);
            }),
        });
    }

    /// Lets the player choose a file in the browser.
    #[cfg(target_arch = "wasm32")]
    pub fn choose(&self) {
        let send = self.send.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let answer = match saves::store::chosen().await {
                Ok(None) => return,
                Ok(Some(bytes)) => take_in(&bytes).await,
                Err(problem) => Err(problem),
            };
            let _ = send.send(answer);
        });
    }
}

fn check(bytes: &[u8]) -> Answer {
    let package = Package::read_with(bytes, crate::sound::shipped())?;
    crate::new_town(package.adventure.clone())
        .map_err(|problem| format!("This adventure cannot be played yet. {problem}"))?;
    Ok(package)
}

fn not_kept(problem: String) -> String {
    format!("It cannot be kept: {problem}")
}

/// Checks the adventure and copies it.
#[cfg(not(target_arch = "wasm32"))]
fn take_in(bytes: &[u8]) -> Answer {
    let package = check(bytes)?;
    saves::take_in(&package).map_err(not_kept)?;
    Ok(package)
}

#[cfg(target_arch = "wasm32")]
async fn take_in(bytes: &[u8]) -> Answer {
    let package = check(bytes)?;
    saves::take_in(&package).await.map_err(not_kept)?;
    Ok(package)
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Desk>()
        .add_systems(Update, answer.run_if(crate::playing));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(Startup, asked_for);
    #[cfg(any(target_os = "android", target_arch = "wasm32"))]
    app.add_systems(Update, pick.run_if(|play: Res<Play>| play.picks));
    #[cfg(target_os = "android")]
    app.add_systems(
        Update,
        look_for_files.run_if(bevy::time::common_conditions::on_real_timer(
            std::time::Duration::from_millis(300),
        )),
    );
}

#[cfg(not(target_arch = "wasm32"))]
/// Desktop only: `--open FILE` does what picking a file does on a phone.
fn asked_for(desk: Res<Desk>) {
    if let Some(path) = crate::after("--open") {
        desk.open(move || std::fs::read(&path).map_err(|e| format!("{path}: {e}")));
    }
}

#[cfg(target_os = "android")]
fn look_for_files(desk: Res<Desk>, mut play: ResMut<Play>) {
    if let Some(file) = crate::android::file() {
        play.notice = Some("Opening the file...".into());
        desk.open(move || crate::android::read(&file, package::LARGEST));
    }
}

/// The player asked to choose a file.
#[cfg(any(target_os = "android", target_arch = "wasm32"))]
fn pick(#[cfg(target_arch = "wasm32")] desk: Res<Desk>, mut play: ResMut<Play>) {
    if std::mem::take(&mut play.picks) {
        #[cfg(target_os = "android")]
        crate::android::pick();
        #[cfg(target_arch = "wasm32")]
        desk.choose();
    }
}

fn answer(desk: Res<Desk>, mut games: ResMut<Games>, mut play: ResMut<Play>, world: Res<World>) {
    // The town is about to change, and the next answer can wait.
    if world.town().is_none() || crate::play::is_leaving(&play) {
        return;
    }
    let answer = desk.answers.lock().ok().and_then(|a| a.try_recv().ok());
    match answer {
        None => {}
        Some(Ok(package)) => {
            info!("OPENED {}", package.adventure.name);
            play.leaving = Leaving::To(games.bring(package));
        }
        Some(Err(problem)) => {
            error!("NOT OPENED: {problem}");
            // The workshop would hide the notice.
            play.shopping = false;
            play.notice = Some(format!("The adventure was not opened. {problem}"));
        }
    }
}

impl Games {
    /// Which version of this adventure was brought in, if it was.
    pub fn version(&self, name: &str, author: &str) -> Option<i32> {
        let brought = self.all[self.ours..].iter().map(|g| &g.adventure);
        let mut same = brought.filter(|a| a.name == name && a.author == author);
        same.next().map(|a| a.version)
    }

    /// Lists the adventure and tells its position. A newer version of one that
    /// was brought in before takes its place.
    fn bring(&mut self, package: Package) -> usize {
        let who = |a: &content::Adventure| (a.name.clone(), a.author.clone());
        let new = who(&package.adventure);
        let brought = &self.all[self.ours..];
        let same = brought.iter().position(|g| who(&g.adventure) == new);
        // Its files are read from their copies when they are needed.
        let game = Package::from(package.adventure);
        match same {
            Some(i) => self.all[self.ours + i] = game,
            None => self.all.push(game),
        }
        same.map_or(self.all.len() - 1, |i| self.ours + i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winning_leads_on_through_the_games_own_adventures() {
        let all: Vec<Package> = crate::games().into_iter().map(Package::from).collect();
        let ours = all.len();
        let mut games = Games { all, now: 0, ours };
        let mut names = Vec::new();
        while let Some((next, name)) = games.next() {
            names.push(name.to_string());
            games.now = next;
        }
        let order = [
            "The Terraces",
            "The Vine Road",
            "The Lion of the Hills",
            "The Black Sails",
        ];
        assert_eq!(names, order);
    }

    #[test]
    fn an_adventure_brought_in_never_replaces_the_games_own() {
        let all: Vec<Package> = crate::games().into_iter().map(Package::from).collect();
        let (ours, own) = (all.len(), all[0].clone());
        let mut games = Games { all, now: 0, ours };
        let mut brought = own.clone();
        brought.adventure.description = "Mine".into();
        assert_eq!(games.bring(brought.clone()), ours);
        assert_eq!(games.all[0], own);
        assert_ne!(games.slot(0), games.slot(ours));

        brought.adventure.description = "Better".into();
        assert_eq!(games.bring(brought.clone()), ours, "a newer version");
        assert_eq!(games.all[ours], brought);
        brought.adventure.name = "Other".into();
        assert_eq!(games.bring(brought.clone()), ours + 1);
        let mut theirs = brought.clone();
        theirs.adventure.author = "Somebody else".into();
        assert_eq!(games.bring(theirs), ours + 2, "of the same name");
        assert_ne!(games.slot(ours + 1), games.slot(ours + 2));
        games.all.pop();
        for name in ["冒険", "城市"] {
            brought.adventure.name = name.into();
            games.bring(brought.clone());
        }
        assert_ne!(games.slot(ours + 2), games.slot(ours + 3));
    }

    #[test]
    fn what_cannot_be_played_is_refused_before_it_is_kept() {
        let mut adventure = crate::games().remove(0);
        adventure.buildings.clear();
        let bytes = crate::with_sounds(adventure).write().unwrap();
        assert!(take_in(&bytes).unwrap_err().contains("cannot be played"));
        assert!(take_in(b"hello").is_err());
    }

    #[test]
    fn removing_an_adventure_leaves_what_the_others_need() {
        use crate::saves::{store, taken_in};
        let games: Vec<Package> = crate::games().into_iter().map(Package::from).collect();
        let (ours, first) = (games.len(), games[0].clone());
        let mut all = Games {
            all: games,
            now: 0,
            ours,
        };
        let image = |name: &str| {
            let image = format!("{name}.png");
            store::write_bytes(&format!("pictures/{image}"), b"picture").unwrap();
            content::Picture {
                id: format!("own-{name}"),
                name: name.into(),
                files: vec![image],
                size: 100,
                walk: None,
                story: false,
            }
        };
        for (name, own) in [("One", ["shared", "one"]), ("Two", ["shared", "two"])] {
            let mut adventure = first.adventure.clone();
            adventure.name = name.into();
            adventure.pictures = own.map(image).into();
            store::write(
                &format!("{}.town", {
                    all.bring(Package::from(adventure.clone()));
                    all.slot(all.all.len() - 1)
                }),
                "town",
            )
            .unwrap();
            crate::saves::take_in(&Package::from(adventure)).unwrap();
        }
        let kept = |name: &str| store::read_bytes(name).is_some();
        let (one, two) = (all.slot(ours), all.slot(ours + 1));

        all.remove(0);
        assert_eq!(all.all.len(), ours + 2, "the game's own stay");
        all.remove(ours);
        assert!(!kept(&format!("{one}.town")) && kept(&format!("{two}.town")));
        assert!(!kept("pictures/one.png"));
        assert!(kept("pictures/shared.png") && kept("pictures/two.png"));
        let left = taken_in();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].adventure.name, "Two");
        let folder = store::folder().unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        // Fails while another test still uses it.
        let _ = std::fs::remove_dir(folder.parent().unwrap());
    }
}
