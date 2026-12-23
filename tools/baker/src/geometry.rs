//! Fits models to footprints and matches the game's isometric projection.
//!
//! One unit is one tile. The game's x is X here, its y is Z, and up is Y.

use crate::pack::Model;
use std::f32::consts::{FRAC_PI_2, SQRT_2};

use bevy::math::{Quat, Vec2, Vec3};

/// A 2:1 diamond needs the camera 30 degrees above the horizon.
const SIN: f32 = 0.5;
const COS: f32 = 0.866_025_4;

pub fn to_camera() -> Vec3 {
    Vec3::new(COS / SQRT_2, SIN, COS / SQRT_2)
}

pub fn screen_right() -> Vec3 {
    Vec3::new(1.0 / SQRT_2, 0.0, -1.0 / SQRT_2)
}

pub fn screen_up() -> Vec3 {
    Vec3::new(-SIN / SQRT_2, COS, -SIN / SQRT_2)
}

/// Rotation of the model that matches a quarter turn of the game's view.
pub fn turn(turns: u8) -> Quat {
    Quat::from_rotation_y(-FRAC_PI_2 * f32::from(turns))
}

/// The turn that makes a model facing +z face +x, +y, -x or -y on the map.
pub fn heading_turn(heading: u8) -> u8 {
    (heading + 3) % 4
}

/// The part of the world that one sprite shows.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Sprite size in finished pixels.
    pub px: [u32; 2],
    /// The same area in world units.
    pub world: Vec2,
    /// Point at the middle of the sprite.
    pub centre: Vec3,
}

pub fn frame(tiles: u32, height: f32, px_per_tile: u32) -> Frame {
    let unit = px_per_tile as f32 / SQRT_2;
    let w = tiles * px_per_tile;
    let h = tiles * px_per_tile / 2 + (height * COS * unit).ceil() as u32 + 1;
    let world = Vec2::new(w as f32, h as f32) / unit;
    let corner = Vec3::new(tiles as f32 / 2.0, 0.0, tiles as f32 / 2.0);
    Frame {
        px: [w, h],
        world,
        centre: corner + screen_up() * world.y / 2.0,
    }
}

/// Room for a walker standing at the origin, and the pixels from the bottom of
/// the sprite up to its feet. `reach` is how far it stretches to any side.
pub fn walker_frame(reach: f32, height: f32, px_per_tile: u32) -> (Frame, u32) {
    let unit = px_per_tile as f32 / SQRT_2;
    let half = (reach * unit).ceil() as u32;
    let below = (reach * SIN * unit).ceil() as u32;
    let above = ((height * 1.1 * COS + reach * SIN) * unit).ceil() as u32;
    let px = [half * 2, below + above];
    let frame = Frame {
        px,
        world: Vec2::new(px[0] as f32, px[1] as f32) / unit,
        centre: screen_up() * (above as f32 - below as f32) / 2.0 / unit,
    };
    (frame, below)
}

#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub rotation: Quat,
    pub scale: f32,
    pub translation: Vec3,
    /// Height of the fitted model.
    pub height: f32,
    /// Half its width or depth, whichever is larger.
    pub reach: f32,
}

fn upright(points: &[Vec3], model: &Model) -> Quat {
    if model.level {
        level(points)
    } else {
        tilt(model.tilt[0], model.tilt[1])
    }
}

/// Cut away what is below the model's `cut`, and give the triangles that are
/// left. Those that cross the cut are flattened onto it.
pub fn cut(points: &mut [Vec3], triangles: &[[u32; 3]], model: &Model) -> Vec<[u32; 3]> {
    let upright = upright(points, model);
    let (min, max) = bounds(points, upright);
    let floor = min.y + (max.y - min.y) * model.cut;
    let below: Vec<bool> = points.iter().map(|&p| (upright * p).y < floor).collect();
    let mut kept = triangles.to_vec();
    kept.retain(|t| !t.iter().all(|&i| below[i as usize]));
    let mut used = vec![false; points.len()];
    for &i in kept.iter().flatten() {
        used[i as usize] = true;
    }
    let spare = kept.first().map_or(0, |t| t[0] as usize);
    for i in 0..points.len() {
        if below[i] {
            let mut p = upright * points[i];
            p.y = floor;
            points[i] = upright.inverse() * p;
        }
    }
    let rest = points.get(spare).copied().unwrap_or_default();
    for (p, _) in points.iter_mut().zip(used).filter(|(_, used)| !used) {
        *p = rest;
    }
    kept
}

/// Turn, scale and move a model so that it stands centred on its footprint.
pub fn fit(points: &[Vec3], model: &Model) -> Fit {
    let upright = upright(points, model);
    let levelled: Vec<Vec3> = points.iter().map(|&p| upright * p).collect();
    let extra = if model.straighten {
        straight(&levelled)
    } else {
        0.0
    };
    let rotation = Quat::from_rotation_y(extra + model.rotate.to_radians()) * upright;
    let (tiles, fill) = (model.tiles, model.fill);
    stand(points, rotation, |size| {
        tiles as f32 * fill / size.x.max(size.z)
    })
}

/// The same, but scaled to a height.
pub fn fit_height(points: &[Vec3], height: f32, degrees: f32) -> Fit {
    let rotation = Quat::from_rotation_y(degrees.to_radians());
    stand(points, rotation, |size| height / size.y)
}

fn stand(points: &[Vec3], rotation: Quat, scale: impl Fn(Vec3) -> f32) -> Fit {
    let (min, max) = bounds(points, rotation);
    let size = max - min;
    let scale = scale(size);
    let middle = (min + max) / 2.0;
    Fit {
        rotation,
        scale,
        translation: -Vec3::new(middle.x, min.y, middle.z) * scale,
        height: size.y * scale,
        reach: size.x.max(size.z) * scale / 2.0,
    }
}

fn bounds(points: &[Vec3], rotation: Quat) -> (Vec3, Vec3) {
    points
        .iter()
        .map(|&p| rotation * p)
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p), hi.max(p))
        })
}

fn tilt(x: f32, z: f32) -> Quat {
    Quat::from_rotation_x(x.to_radians()) * Quat::from_rotation_z(z.to_radians())
}

/// The tilt that lets a model rest on its widest flat underside.
fn level(points: &[Vec3]) -> Quat {
    let (min, max) = bounds(points, Quat::IDENTITY);
    let near = (max - min).max_element() * 0.015;
    let rest = |rotation: Quat| {
        let (min, _) = bounds(points, rotation);
        let touching: Vec<Vec3> = points
            .iter()
            .map(|&p| rotation * p)
            .filter(|p| p.y < min.y + near)
            .collect();
        let gap: f32 = touching.iter().map(|p| p.y - min.y).sum();
        let (lo, hi) = bounds(&touching, Quat::IDENTITY);
        (hi.x - lo.x) * (hi.z - lo.z) * (1.0 - 0.1 * gap / near / touching.len() as f32)
    };
    let best = |middle: (f32, f32), step: f32| {
        (-30..=30)
            .flat_map(|x| (-30..=30).map(move |z| (x as f32 * step, z as f32 * step)))
            .map(|(x, z)| (middle.0 + x, middle.1 + z))
            .map(|(x, z)| ((x, z), rest(tilt(x, z))))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(middle, |(at, _)| at)
    };
    let (x, z) = best(best((0.0, 0.0), 1.0), 0.05);
    tilt(x, z)
}

/// The smallest turn that gives the tightest rectangle around the plan.
fn straight(points: &[Vec3]) -> f32 {
    let area = |degrees: f32| {
        let (min, max) = bounds(points, Quat::from_rotation_y(degrees.to_radians()));
        (max.x - min.x) * (max.z - min.z)
    };
    let best = (-90..90)
        .map(|half| half as f32 / 2.0)
        .map(|d| (d, area(d) * (1.0 + d.abs() * 1e-5)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    best.map_or(0.0, |(d, _)| d.to_radians())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(level: bool) -> Model {
        Model {
            name: String::new(),
            file: String::new(),
            tiles: 2,
            rotate: 0.0,
            straighten: true,
            level,
            tilt: [0.0; 2],
            cut: 0.0,
            fill: 1.0,
        }
    }

    #[test]
    fn a_tilted_model_is_set_level() {
        // A slab with a hut in one corner, leaning two ways.
        let slab = [(-2.0, 2.0), (0.0, 0.2), (-2.0, 2.0)];
        let hut = [(1.0, 1.8), (0.2, 1.4), (1.0, 1.8)];
        let lean = Quat::from_rotation_x(0.35) * Quat::from_rotation_z(-0.2);
        let points: Vec<Vec3> = [slab, hut]
            .iter()
            .flat_map(|[x, y, z]| {
                (0..8).map(|i| {
                    let side =
                        |(lo, hi): (f32, f32), bit: i32| if i >> bit & 1 == 0 { lo } else { hi };
                    lean * Vec3::new(side(*x, 0), side(*y, 1), side(*z, 2))
                })
            })
            .collect();
        let f = fit(&points, &model(true));
        let up = f.rotation * lean * Vec3::Y;
        assert!(up.y > 0.9999, "still leaning: {up}");
    }

    /// Position in finished pixels, from the sprite's bottom centre, y up.
    fn pixel(p: Vec3, tiles: u32, height: f32, ppt: u32) -> Vec2 {
        let f = frame(tiles, height, ppt);
        let d = p - f.centre;
        let unit = ppt as f32 / SQRT_2;
        Vec2::new(d.dot(screen_right()), d.dot(screen_up())) * unit
            + Vec2::new(0.0, f.px[1] as f32 / 2.0)
    }

    /// The same formulas as the game's `View::turn` and `View::project`.
    fn game(turns: u8, x: f32, y: f32, ppt: f32) -> Vec2 {
        let (x, y) = match turns {
            0 => (x, y),
            1 => (-y, x),
            2 => (-x, -y),
            _ => (y, -x),
        };
        Vec2::new((x - y) * ppt / 2.0, -(x + y) * ppt / 4.0)
    }

    #[test]
    fn ground_points_land_where_the_game_draws_them() {
        for turns in 0..4 {
            for (x, y) in [(0.0, 0.0), (1.0, 1.0), (-1.0, 0.5), (0.3, -0.9)] {
                let at = pixel(turn(turns) * Vec3::new(x, 0.0, y), 2, 1.7, 128);
                let want = game(turns, x, y, 128.0) - game(0, 1.0, 1.0, 128.0);
                assert!(at.distance(want) < 0.01, "{turns}: {at} is not {want}");
            }
        }
    }

    #[test]
    fn a_walker_is_framed_around_its_feet() {
        let (f, below) = walker_frame(0.4, 0.6, 128);
        let feet = -f.centre;
        let unit = 128.0 / SQRT_2;
        let up = feet.dot(screen_up()) * unit + f.px[1] as f32 / 2.0;
        assert!((up - below as f32).abs() < 0.01);
        assert!(feet.dot(screen_right()).abs() < 1e-5);
    }

    #[test]
    fn a_view_turn_moves_each_heading_on_by_one() {
        let ahead = [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z];
        for heading in 0..4 {
            let faced = turn(heading_turn(heading)) * Vec3::Z;
            assert!(faced.distance(ahead[usize::from(heading)]) < 1e-5);
        }
    }

    #[test]
    fn camera_axes_are_square_to_each_other() {
        assert!((screen_right().cross(screen_up()) - to_camera()).length() < 1e-5);
    }

    #[test]
    fn scraps_under_the_ground_are_cut_away() {
        // A wall from the ground up, a tab that crosses the cut, and a scrap
        // hanging below and far to the side.
        let mut points = [
            [0.0, 4.0, 0.0],
            [2.0, 4.0, 0.0],
            [0.0, 10.0, 0.0],
            [1.0, 3.0, 0.0],
            [9.0, 0.0, 0.0],
            [9.0, 1.0, 0.0],
            [8.0, 0.0, 0.0],
        ]
        .map(Vec3::from);
        let triangles = [[0, 1, 2], [0, 1, 3], [4, 5, 6]];
        let mut model = model(false);
        model.cut = 0.35;
        let kept = cut(&mut points, &triangles, &model);
        assert_eq!(kept, triangles[..2]);
        let (min, max) = bounds(&points, Quat::IDENTITY);
        assert!((min.y - 3.5).abs() < 1e-5 && max.x == 2.0);
    }

    #[test]
    fn a_crooked_model_is_straightened_and_stands_on_the_ground() {
        let turned = Quat::from_rotation_y(0.5);
        let points: Vec<Vec3> = (0..8)
            .map(|i| {
                Vec3::new(
                    (i & 1) as f32 * 4.0,
                    (i >> 1 & 1) as f32,
                    (i >> 2) as f32 * 2.0,
                )
            })
            .map(|p| turned * p + Vec3::new(9.0, 3.0, -5.0))
            .collect();
        let f = fit(&points, &model(false));
        let placed: Vec<Vec3> = points
            .iter()
            .map(|&p| f.rotation * p * f.scale + f.translation)
            .collect();
        let (min, max) = bounds(&placed, Quat::IDENTITY);
        assert!(min.y.abs() < 1e-3 && (max.y - f.height).abs() < 1e-3);
        assert!((min.x + max.x).abs() < 1e-3 && (min.z + max.z).abs() < 1e-3);
        assert!((max.x - min.x).max(max.z - min.z) < 2.001);
        assert!((max.x - min.x).min(max.z - min.z) < 1.03, "still crooked");
    }
}
