//! Exports without the Studio, for those who prefer it and for the checks.
//! `export TARGET RUNTIME-FOLDER GAME-FOLDER OUT-FOLDER`, where the game's folder has
//! `game.json`, `icon.png`, `1.city` and so on, and for Android `key.pem`.

use std::path::Path;

use export::{Key, Target};
use package::Package;
use package::game::{About, Game};

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn run() -> Result<String, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [target, runtimes, from, to] = &args[..] else {
        return Err("usage: export TARGET RUNTIME-FOLDER GAME-FOLDER OUT-FOLDER".into());
    };
    let is = |t: &Target| t.runtime().split('.').next() == Some(target);
    let target = Target::ALL.into_iter().find(is);
    let target = target.ok_or("TARGET is web, windows, mac, linux, android or iphone")?;
    let from = Path::new(from);
    let about = read(&from.join("game.json"))?;
    let about: About = serde_json::from_slice(&about).map_err(|e| format!("game.json: {e}"))?;
    let mut adventures = Vec::new();
    for i in 1.. {
        let path = from.join(format!("{i}.city"));
        if !path.exists() {
            break;
        }
        adventures.push(Package::read(&read(&path)?)?);
    }
    let game = Game { about, adventures };
    let key = from.join("key.pem");
    if target == Target::Android && !key.exists() {
        std::fs::write(&key, Key::new(&game.about.id)?.write()?).map_err(|e| e.to_string())?;
        eprintln!("Made a key at {}. Keep it: updates need it.", key.display());
    }
    let key = match target {
        Target::Android => Some(Key::read(&String::from_utf8_lossy(&read(&key)?))?),
        _ => None,
    };
    let runtime = read(&Path::new(runtimes).join(target.runtime()))?;
    let icon = read(&from.join("icon.png"))?;
    let made = export::export(target, &runtime, &game, &icon, key.as_ref())?;
    let to = Path::new(to).join(target.file(&game.about));
    std::fs::write(&to, made).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(to.display().to_string())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(made) => {
            println!("{made}");
            std::process::ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            std::process::ExitCode::FAILURE
        }
    }
}
