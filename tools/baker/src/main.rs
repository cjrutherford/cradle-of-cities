//! Bakes 3D models into the 2D sprite sheet that the game draws.

mod finish;
mod geometry;
mod pack;
mod render;
mod sample;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: baker <pack.json> <output>   writes <output>.png and <output>.json
       baker --sample <folder>       writes stand-in models to try it with";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--sample", folder] => samples(Path::new(folder)),
        [pack, out] if !pack.starts_with('-') => bake(Path::new(pack), out),
        _ => Err(USAGE.into()),
    };
    if let Err(message) = result {
        eprintln!("{message}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn samples(folder: &Path) -> Result<(), String> {
    for (name, data) in [
        ("workshop.glb", sample::workshop()),
        ("walker.glb", sample::walker()),
    ] {
        let path = folder.join(name);
        std::fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn bake(path: &Path, out: &str) -> Result<(), String> {
    let say = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let text = std::fs::read_to_string(path).map_err(|e| say(&e))?;
    let pack = pack::Pack::read(&text).map_err(|e| say(&e))?;
    let path = path.canonicalize().map_err(|e| say(&e))?;
    let folder: PathBuf = path.parent().unwrap_or(Path::new("/")).into();

    let mut studio = render::Studio::new(&folder);
    let mut sprites = Vec::new();
    for model in &pack.models {
        let started = std::time::Instant::now();
        let turns = studio
            .bake(model, &pack.look, pack.px_per_tile)
            .map_err(|e| format!("{}: {e}", model.name))?;
        // Smooth at half size, where a brush of a given width costs far less.
        let half = render::OVERSAMPLE as usize / 2;
        let brush = (pack.look.brush * 2.0).round() as usize;
        sprites.extend(turns.map(|t| t.shrink(half).brush(brush).shrink(2)));
        println!(
            "{} baked in {:.1} s",
            model.name,
            started.elapsed().as_secs_f32()
        );
    }

    let mut feet = Vec::new();
    for walker in &pack.walkers {
        let started = std::time::Instant::now();
        let named = |e| format!("{}: {e}", walker.name);
        let (frames, at) = studio
            .bake_walker(walker, &pack.look, pack.px_per_tile)
            .map_err(named)?;
        // Walkers are too small for the brush, which would smear their faces.
        let mut frames: Vec<_> = frames
            .iter()
            .map(|f| f.shrink(render::OVERSAMPLE as usize))
            .collect();
        feet.push(finish::trim(&mut frames, at).map_err(named)?);
        sprites.extend(frames);
        println!(
            "{} baked in {:.1} s",
            walker.name,
            started.elapsed().as_secs_f32()
        );
    }

    let sizes: Vec<[u32; 2]> = sprites.iter().map(|s| [s.w as u32, s.h as u32]).collect();
    let (size, rects) = finish::arrange(&sizes)?;
    let (w, h) = (size[0] as usize, size[1] as usize);
    let mut sheet = vec![[0u8; 4]; w * h];
    for (sprite, r) in sprites.iter().zip(&rects) {
        for (y, row) in sprite.to_srgb().chunks_exact(sprite.w).enumerate() {
            let at = (r.y as usize + y) * w + r.x as usize;
            sheet[at..at + sprite.w].copy_from_slice(row);
        }
    }
    finish::bleed(w, h, &mut sheet);

    let (for_buildings, mut rest) = rects.split_at(pack.models.len() * 4);
    let buildings = pack.models.iter().zip(for_buildings.as_chunks::<4>().0);
    let buildings = buildings.map(|(m, r)| atlas::Building {
        name: m.name.clone(),
        tiles: m.tiles,
        turns: *r,
        // `tools/picturegen/stand.py` finds it once they are painted.
        stands: None,
    });
    let walkers = pack.walkers.iter().zip(&feet).map(|(w, &feet)| {
        let headings = std::array::from_fn(|_| {
            let (frames, others) = rest.split_at(w.frames as usize);
            rest = others;
            frames.to_vec()
        });
        atlas::Walker {
            name: w.name.clone(),
            stride: w.stride,
            feet,
            headings,
        }
    });
    let list = atlas::Atlas {
        px_per_tile: pack.px_per_tile,
        size,
        buildings: buildings.collect(),
        walkers: walkers.collect(),
    };
    let png = format!("{out}.png");
    image::save_buffer(
        &png,
        sheet.as_flattened(),
        size[0],
        size[1],
        image::ColorType::Rgba8,
    )
    .map_err(|e| format!("{png}: {e}"))?;
    let json = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    std::fs::write(format!("{out}.json"), json + "\n").map_err(|e| format!("{out}.json: {e}"))?;
    println!("wrote {png}, {w}x{h}, {} sprites", rects.len());
    Ok(())
}
