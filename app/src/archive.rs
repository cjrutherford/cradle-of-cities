//! Manual snapshots are independent of the per-adventure autosave.
use crate::{Games, World, play::Play, saves::store};
use bevy::prelude::*;
use sim::town::Town;
use std::sync::{Mutex, mpsc};

pub const SLOTS: [&str; 3] = ["Harbor", "Citadel", "Gardens"];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Save(usize),
    Load(usize),
    Delete(usize),
    Export(usize),
    Import,
}

fn key(i: usize) -> String {
    format!("manual-{i}.save")
}
pub fn clear() -> Result<(), String> {
    for i in 0..SLOTS.len() {
        store::remove_save(&key(i))?;
    }
    Ok(())
}
pub fn read(i: usize) -> Result<String, String> {
    store::read(&key(i)).ok_or_else(|| "That slot is empty.".into())
}
pub fn label(i: usize) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Name {
        name: String,
    }
    #[derive(serde::Deserialize)]
    struct Info {
        adventure: Name,
        #[serde(default)]
        chapter: usize,
        tick: u64,
    }
    let text = read(i).ok()?;
    Some(match serde_json::from_str::<Info>(&text) {
        Ok(s) => format!(
            "{} · Chapter {} · Day {}",
            s.adventure.name,
            s.chapter.saturating_add(1),
            1 + s.tick / content::TICKS_PER_DAY as u64
        ),
        Err(_) => "Unreadable save".into(),
    })
}

pub fn validate(games: &Games, text: &str) -> Result<(usize, Town), String> {
    if text.len() > package::LARGEST {
        return Err("That save is too large.".into());
    }
    let town = Town::load(text)?;
    if crate::story::is_unbegun(&town) {
        return Err("This town hasn't started yet.".into());
    }
    let a = &town.rules().adventure;
    let game = games
        .all
        .iter()
        .position(|p| p.adventure.name == a.name && p.adventure.author == a.author)
        .ok_or_else(|| format!("Install the adventure “{}” first.", a.name))?;
    Ok((game, town))
}

fn free() -> Result<usize, String> {
    (0..SLOTS.len())
        .find(|&i| read(i).is_err())
        .ok_or_else(|| "Free a slot before importing a town.".into())
}
fn import(games: &Games, text: String) -> Result<String, String> {
    let i = free()?;
    validate(games, &text)?;
    store::write(&key(i), &text)?;
    Ok(format!(
        "Imported into {}. Select it to load the town.",
        SLOTS[i]
    ))
}
type Reply = Result<Option<String>, String>;
#[derive(Resource)]
struct Transfers(mpsc::Sender<Reply>, Mutex<mpsc::Receiver<Reply>>);
pub fn plugin(app: &mut App) {
    let (tx, rx) = mpsc::channel();
    app.insert_resource(Transfers(tx, Mutex::new(rx)))
        .add_systems(Update, handle);
}
fn handle(mut play: ResMut<Play>, games: Res<Games>, world: Res<World>, transfers: Res<Transfers>) {
    #[cfg(target_os = "android")]
    if play.stage() == Some(crate::story::Stage::Saves)
        && let Some(uri) = crate::android::saved_file()
    {
        let tx = transfers.0.clone();
        std::thread::spawn(move || {
            let _ = tx.send(
                crate::android::read(&uri, package::LARGEST)
                    .and_then(decode)
                    .map(Some),
            );
        });
    }
    if let Ok(reply) = transfers.1.lock().unwrap().try_recv()
        && play.stage() == Some(crate::story::Stage::Saves)
    {
        play.notice = Some(match reply {
            Ok(Some(text)) => import(&games, text).unwrap_or_else(|e| e),
            Ok(None) => "Town exported.".into(),
            Err(e) => e,
        });
    }
    if play.archive.is_none() {
        return;
    }
    let Some(op) = play.archive.take() else {
        return;
    };
    let Some(town) = world.town() else { return };
    let result = match op {
        Op::Save(i) if !crate::story::is_unbegun(town) => {
            let text = town.save();
            if text.len() > package::LARGEST {
                Err("That town is too large.".into())
            } else {
                store::write(&key(i), &text).map(|_| format!("Saved in {}.", SLOTS[i]))
            }
        }
        Op::Delete(i) => store::remove_save(&key(i)).map(|_| format!("{} is empty.", SLOTS[i])),
        Op::Export(i) => read(i).and_then(|text| transfer(&transfers, Some(text))),
        Op::Import => free().and_then(|_| transfer(&transfers, None)),
        _ => Err("Begin a town before saving.".into()),
    };
    if matches!(play.stage(), Some(crate::story::Stage::Slot(_))) {
        play.stages.pop();
    }
    let message = result.unwrap_or_else(|e| e);
    play.notice = (!message.is_empty()).then_some(message);
}

fn decode(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "Choose a .town save file.".into())
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android", target_os = "ios")))]
fn transfer(transfers: &Transfers, text: Option<String>) -> Result<String, String> {
    use std::io::Read;
    let tx = transfers.0.clone();
    std::thread::spawn(move || {
        let dialog = rfd::FileDialog::new().add_filter("Saved town", &["town"]);
        let result = if let Some(text) = text {
            let Some(path) = dialog.set_file_name("Cradle.town").save_file() else {
                return;
            };
            std::fs::write(path, text)
                .map(|_| None)
                .map_err(|e| e.to_string())
        } else {
            let Some(path) = dialog.pick_file() else {
                return;
            };
            let mut bytes = Vec::new();
            std::fs::File::open(path)
                .and_then(|f| f.take(package::LARGEST as u64 + 1).read_to_end(&mut bytes))
                .map_err(|e| e.to_string())
                .and_then(|_| decode(bytes))
                .map(Some)
        };
        let _ = tx.send(result);
    });
    Ok(String::new())
}
#[cfg(target_arch = "wasm32")]
fn transfer(transfers: &Transfers, text: Option<String>) -> Result<String, String> {
    if let Some(text) = text {
        store::download(&text)?;
        return Ok("Download requested.".into());
    }
    let tx = transfers.0.clone();
    wasm_bindgen_futures::spawn_local(async move {
        let answer = match store::chosen().await {
            Ok(None) => return,
            Ok(Some(bytes)) => decode(bytes).map(Some),
            Err(e) => Err(e),
        };
        let _ = tx.send(answer);
    });
    Ok(String::new())
}
#[cfg(target_os = "android")]
fn transfer(_: &Transfers, text: Option<String>) -> Result<String, String> {
    crate::android::transfer(text.as_deref()).map(|_| String::new())
}

#[cfg(target_os = "ios")]
fn transfer(transfers: &Transfers, text: Option<String>) -> Result<String, String> {
    use std::io::{Read, Write};
    let home = std::env::var_os("HOME").ok_or("Documents unavailable.")?;
    let dir = std::path::PathBuf::from(home).join("Documents");
    if let Some(text) = text {
        let name = format!(
            "Cradle-{}.town",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        );
        std::fs::File::create_new(dir.join(&name))
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .map_err(|e| e.to_string())?;
        return Ok(format!("Exported {name} to Files."));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(dir.join("Import.town"))
        .and_then(|f| f.take(package::LARGEST as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| "In Files, put Import.town in the game's folder first.")?;
    let _ = transfers.0.send(decode(bytes).map(Some));
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        play::{Action, Leaving},
        saves::Keeper,
        story::Stage,
    };
    use bevy::ecs::system::RunSystemOnce;
    use package::Package;

    fn library() -> Games {
        Games {
            all: crate::games()
                .into_iter()
                .take(2)
                .map(Package::from)
                .collect(),
            now: 0,
            ours: 2,
        }
    }

    fn started(games: &Games, i: usize) -> Town {
        let mut town = crate::new_town(games.all[i].adventure.clone()).unwrap();
        town.step();
        town
    }

    #[test]
    fn import_checks_towns_and_never_overwrites_slots() {
        let mut games = library();
        let text = started(&games, 1).save();
        assert!(import(&games, "broken".into()).is_err());
        for i in 0..SLOTS.len() {
            assert_eq!(free().unwrap(), i);
            import(&games, text.clone()).unwrap();
            assert_eq!(read(i).unwrap(), text);
            assert!(label(i).unwrap().contains(&games.all[1].adventure.name));
        }
        assert!(import(&games, started(&games, 0).save()).is_err());
        assert_eq!(read(0).unwrap(), text);
        crate::saves::reset(&games).unwrap();
        assert!(SLOTS.iter().enumerate().all(|(i, _)| read(i).is_err()));
        games.all.pop();
        assert!(import(&games, text).is_err());
    }

    #[test]
    fn manual_save_confirm_cancel_restore_and_delete() {
        let games = library();
        let mut town = started(&games, 0);
        let old = started(&games, 1);
        let slot = games.slot(0);
        let other = games.slot(1);
        let mut play = Play::default();
        play.stages = vec![Stage::Saves, Stage::Slot(0)];
        play.act(Action::Archive(Op::Save(0)), &mut town);
        let mut app = App::new();
        app.init_schedule(crate::Begin)
            .insert_resource(games)
            .insert_resource(World::Game(town))
            .insert_resource(Keeper::new(&slot))
            .insert_resource(play)
            .insert_resource(crate::draw::MapEdits(0))
            .insert_resource(crate::Turns(0))
            .insert_resource(crate::Camera {
                centre: Vec2::ZERO,
                scale: 1.0,
                show_all: false,
            })
            .init_resource::<crate::story::Eye>()
            .init_resource::<Time<Fixed>>()
            .add_plugins(plugin);
        // Test storage is scoped to the calling thread.
        app.world_mut().run_system_once(handle).unwrap();
        let original = read(0).unwrap();
        let mut play = app.world_mut().remove_resource::<Play>().unwrap();
        let mut town = old;
        for op in [Op::Save(0), Op::Delete(0), Op::Load(0)] {
            play.act(Action::Archive(op), &mut town);
            assert!(play.asks());
            play.act(Action::Cancel, &mut town);
            assert_eq!(play.leaving, Leaving::No);
            assert!(play.archive.is_none());
            assert_eq!(read(0).unwrap(), original);
        }
        play.act(Action::Archive(Op::Save(0)), &mut town);
        play.act(Action::Confirm, &mut town);
        assert_eq!(play.archive.take(), Some(Op::Save(0)));
        play.act(Action::Archive(Op::Load(0)), &mut town);
        play.act(Action::Confirm, &mut town);
        assert_eq!(play.leaving, Leaving::Restore(0));
        let world = app.world_mut();
        world.resource_mut::<Games>().now = 1;
        world.insert_resource(Keeper::new(&other));
        world.insert_resource(World::Game(town));
        world.insert_resource(play);
        crate::try_change_town(world).unwrap();
        assert_eq!(world.resource::<Games>().now, 0);
        assert_eq!(world.resource::<Keeper>().town().unwrap().ticks(), 1);
        assert!(crate::saves::is_begun(&other));
        let mut play = world.remove_resource::<Play>().unwrap();
        let mut game = world.resource_mut::<World>();
        let World::Game(town) = &mut *game else {
            panic!()
        };
        play.act(Action::Archive(Op::Delete(0)), town);
        play.act(Action::Confirm, town);
        world.insert_resource(play);
        // Test storage is scoped to the calling thread.
        app.world_mut().run_system_once(handle).unwrap();
        assert!(read(0).is_err());
        assert!(crate::saves::is_begun(&slot));
    }
}
