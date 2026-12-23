//! The pack file: which models to bake, and the look they share.

use serde::Deserialize;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    pub px_per_tile: u32,
    pub look: Look,
    #[serde(default)]
    pub models: Vec<Model>,
    #[serde(default)]
    pub walkers: Vec<Walker>,
}

/// Belongs to the content pack, not the engine. Colours are sRGB, 0 to 1.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub sun: [f32; 3],
    pub sun_strength: f32,
    /// Direction towards the sun as seen on screen: right, up, towards the viewer.
    pub sun_from: [f32; 3],
    pub sky: [f32; 3],
    pub sky_strength: f32,
    /// How strongly brush strokes vary the colour. 0 turns them off.
    pub strokes: f32,
    /// Brush size in finished pixels, for the smoothing pass. 0 turns it off.
    pub brush: f32,
    /// Used only on models that arrive without colours of their own.
    pub roof: [f32; 3],
    pub wall: [f32; 3],
    pub stone: [f32; 3],
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub name: String,
    /// Path to a .glb or .gltf file, relative to the pack file.
    pub file: String,
    pub tiles: u32,
    /// Degrees to turn the model about its vertical axis, after straightening.
    #[serde(default)]
    pub rotate: f32,
    /// Line the walls up with the grid. Generated models arrive at any angle.
    #[serde(default)]
    pub straighten: bool,
    /// Rest it on its widest flat underside. Some generated models lean.
    #[serde(default)]
    pub level: bool,
    /// Degrees to tip it about x and z instead, for one with no flat underside.
    #[serde(default)]
    pub tilt: [f32; 2],
    /// Share of the height to cut away from below. Some generated models have
    /// scraps of the picture's shadow hanging under the ground.
    #[serde(default)]
    pub cut: f32,
    /// Share of the footprint's width that the model fills.
    #[serde(default = "default_fill")]
    pub fill: f32,
}

/// An animated model that faces +z, as glTF characters do. The clip must walk on
/// the spot.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walker {
    pub name: String,
    pub file: String,
    /// Height in tiles.
    pub height: f32,
    /// Tiles walked in one pass of the clip.
    pub stride: f32,
    /// Sprites per pass of the clip, for each of the four headings.
    pub frames: u32,
    /// Name of the animation. Not needed if the file has only one.
    #[serde(default)]
    pub clip: Option<String>,
    #[serde(default)]
    pub rotate: f32,
}

fn default_fill() -> f32 {
    0.94
}

impl Pack {
    pub fn read(text: &str) -> Result<Self, String> {
        let pack: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if !(16..=512).contains(&pack.px_per_tile) || !pack.px_per_tile.is_multiple_of(4) {
            return Err("px_per_tile must be a multiple of 4 from 16 to 512".into());
        }
        if pack.models.is_empty() && pack.walkers.is_empty() {
            return Err("the pack lists nothing to bake".into());
        }
        for m in &pack.models {
            if !(1..=8).contains(&m.tiles) || !(0.1..=1.0).contains(&m.fill) {
                return Err(format!("{}: tiles must be 1-8 and fill 0.1-1", m.name));
            }
        }
        for w in &pack.walkers {
            let sizes = (0.1..=4.0).contains(&w.height) && (0.05..=8.0).contains(&w.stride);
            if !sizes || !(1..=32).contains(&w.frames) {
                return Err(format!(
                    "{}: height must be 0.1-4, stride 0.05-8 and frames 1-32",
                    w.name
                ));
            }
        }
        Ok(pack)
    }
}

#[cfg(test)]
mod tests {
    use super::Pack;

    #[test]
    fn the_example_is_valid_and_mistakes_are_named() {
        let example = include_str!("../example/pack.json");
        assert!(Pack::read(example).is_ok());
        let typo = example.replace("\"brush\"", "\"brsh\"");
        assert!(Pack::read(&typo).err().unwrap().contains("brsh"));
        let huge = example.replace("\"tiles\": 4", "\"tiles\": 40");
        assert!(Pack::read(&huge).err().unwrap().contains("workshop_large"));
    }
}
