//! Draws the ground, buildings and walkers of whichever world is running.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite_render::AlphaMode2d;
use sim::rules::KindId;
use sim::town::Cover;
use sim::{Dir, Ground, TILE};

use crate::art::WalkerArt;
use crate::iso::{TILE_H, View};
use crate::play::{Marks, Play};
use crate::{Art, Begin, Look, Turns, World, art};

/// Counts changes to the map, so the ground is redrawn only when needed.
#[derive(Resource, Default)]
pub struct MapEdits(pub u32);

#[derive(Component)]
struct GroundMesh;
/// Every building and walker, as one mesh. A sprite each takes several times
/// longer, too long for a phone to show a whole city smoothly.
#[derive(Component)]
struct ThingsMesh;
#[derive(Component)]
struct MarkMesh;

/// One picture, somewhere in the town.
struct Thing {
    /// Larger is nearer the viewer, and is drawn later.
    depth: f32,
    centre: Vec2,
    size: Vec2,
    /// Which picture on the sheet.
    index: usize,
    colour: Color,
}

pub fn plugin(app: &mut App) {
    let turned = resource_changed::<Turns>;
    app.init_resource::<MapEdits>()
        .init_resource::<Marks>()
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Camera2d, Msaa::Off));
        })
        .add_systems(Begin, setup)
        .add_systems(
            Update,
            (
                draw_ground.run_if(turned.or_else(resource_changed::<MapEdits>)),
                (draw_marks.run_if(crate::playing), draw_things).chain(),
            )
                .after(Look),
        );
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    art: Res<Art>,
    old: Query<Entity, With<ThingsMesh>>,
) {
    old.iter().for_each(|e| commands.entity(e).despawn());
    let material = ColorMaterial {
        texture: Some(images.add(art.0.image.clone())),
        alpha_mode: AlphaMode2d::Blend,
        ..default()
    };
    commands.spawn((
        ThingsMesh,
        Mesh2d(meshes.add(things_mesh(&[], &art.0.layout))),
        MeshMaterial2d(materials.add(material)),
        Transform::from_xyz(0.0, 0.0, 1.0),
        // Its bounds change with every frame.
        NoFrustumCulling,
    ));
}

struct Placed {
    /// 0 in the benchmark, which marks nothing.
    id: u32,
    /// Kind and level. None is any look that fits, for the benchmark.
    look: Option<(KindId, usize)>,
    x: i32,
    y: i32,
    size: i32,
}

fn buildings(world: &World) -> Vec<Placed> {
    match world {
        World::Bench(city) => {
            let all = city.buildings.iter().map(|b| Placed {
                id: 0,
                look: None,
                x: b.x,
                y: b.y,
                size: b.size,
            });
            all.collect()
        }
        World::Game(town) => {
            let all = town.buildings().map(|(id, b)| Placed {
                id,
                look: Some((b.kind, b.level)),
                x: b.x,
                y: b.y,
                size: town.kind(b).size,
            });
            all.collect()
        }
    }
}

/// One mesh for the whole map.
fn draw_ground(
    mut commands: Commands,
    old: Query<Entity, With<GroundMesh>>,
    world: Res<World>,
    turns: Res<Turns>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    art: Res<Art>,
    mut material: Local<Option<Handle<ColorMaterial>>>,
) {
    old.iter().for_each(|e| commands.entity(e).despawn());
    let size = world.size();
    let terrains: Vec<[u8; 3]> = match &*world {
        World::Bench(_) => vec![[122, 158, 84], [164, 178, 84]],
        World::Game(town) => {
            let terrain = &town.rules().adventure.terrain;
            terrain.iter().map(|t| t.colour).collect()
        }
    };
    let tiles = (0..size * size).map(|i| (i % size, i / size));
    let mut uvs = Vec::with_capacity((size * size * 4) as usize);
    let quads = tiles.map(|(x, y)| {
        let tile = match &*world {
            World::Bench(city) => match city.ground(x, y) {
                Some(Ground::Road) => terrains.len() + art::ROAD,
                Some(Ground::Meadow) => 1,
                _ => 0,
            },
            World::Game(town) => match town.cover((x, y)) {
                Some(Cover::Road) => terrains.len() + art::ROAD,
                Some(Cover::Roadblock) => terrains.len() + art::ROADBLOCK,
                _ => town.terrain((x, y)).unwrap_or(0),
            },
        };
        let (u0, u1) = art::ground_u(tile, terrains.len());
        uvs.extend([[u0, 0.0], [u1, 0.0], [u1, 1.0], [u0, 1.0]]);
        (x, y)
    });
    let mesh =
        tile_mesh(world.view(&turns), quads).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    if art.is_changed() {
        *material = None;
    }
    let material = material
        .get_or_insert_with(|| materials.add(images.add(art::ground_atlas(&terrains))))
        .clone();
    commands.spawn((
        GroundMesh,
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(material),
    ));
}

/// A diamond for each tile.
fn tile_mesh(view: View, tiles: impl Iterator<Item = (i32, i32)>) -> Mesh {
    let (mut positions, mut indices) = (Vec::new(), Vec::new());
    for (x, y) in tiles {
        let first = positions.len() as u32;
        for (cx, cy) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
            let p = view.project((x + cx) as f32, (y + cy) as f32);
            positions.push([p.x, p.y, 0.0]);
        }
        indices.extend([0, 3, 2, 0, 2, 1].map(|i| first + i));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

/// Coloured tiles that show a plan or a selection, over the ground.
fn draw_marks(
    mut commands: Commands,
    old: Query<Entity, With<MarkMesh>>,
    world: Res<World>,
    turns: Res<Turns>,
    play: Res<Play>,
    mut marks: ResMut<Marks>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut material: Local<Option<Handle<ColorMaterial>>>,
) {
    if !play.is_changed() && !turns.is_changed() {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    let World::Game(town) = &*world else { return };
    *marks = play.marks(town);
    let tiles = &marks.tiles;
    if tiles.is_empty() {
        return;
    }
    let colours: Vec<[f32; 4]> = tiles.iter().flat_map(|&(_, c)| [c; 4]).collect();
    let mesh = tile_mesh(world.view(&turns), tiles.iter().map(|&(tile, _)| tile))
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    let material = material.get_or_insert_with(|| {
        materials.add(ColorMaterial {
            alpha_mode: AlphaMode2d::Blend,
            ..default()
        })
    });
    commands.spawn((
        MarkMesh,
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(material.clone()),
        Transform::from_xyz(0.0, 0.0, 0.5),
    ));
}

fn draw_things(
    world: Res<World>,
    art: Res<Art>,
    turns: Res<Turns>,
    play: Res<Play>,
    marks: Res<Marks>,
    fixed: Res<Time<Fixed>>,
    shown: Single<&Mesh2d, With<ThingsMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let view = world.view(&turns);
    let mut things = Vec::new();
    for (i, b) in buildings(&world).iter().enumerate() {
        let tint = 0.88 + (i % 5) as f32 * 0.03;
        let mark = marks.buildings.iter().find(|m| m.0 == b.id);
        let colour = mark.map_or(Color::srgb(tint, tint, tint), |m| m.1);
        things.push(building(b, i, colour, &art, &turns, view));
    }
    // Clock time runs on while the town is paused.
    let t = match play.speed {
        0 => 1.0,
        _ => fixed.overstep_fraction(),
    };
    walkers(&world, &art, &turns, view, t, &mut things);
    if let (World::Game(town), Some(plan)) = (&*world, &play.plan)
        && let Some((kind, (x, y))) = play.planned_building()
    {
        let planned = Placed {
            id: 0,
            look: Some((kind, 0)),
            x,
            y,
            size: town.rules().kinds[kind].size,
        };
        let colour = match town.check(plan) {
            Ok(_) => Color::srgba(0.8, 1.0, 0.8, 0.75),
            Err(_) => Color::srgba(1.0, 0.4, 0.4, 0.6),
        };
        things.push(building(&planned, 0, colour, &art, &turns, view));
    }
    things.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    let mesh = things_mesh(&things, &art.0.layout);
    if let Err(problem) = meshes.insert(shown.id(), mesh) {
        warn_once!("cannot draw the town: {problem}");
    }
}

fn building(b: &Placed, id: usize, colour: Color, art: &Art, turns: &Turns, view: View) -> Thing {
    let look = match b.look {
        None => art.0.crowd_building(b.size, id),
        Some((kind, level)) => art.0.building(kind, level),
    };
    let (index, size) = look.turn(turns.0);
    let half = b.size as f32 / 2.0;
    let (cx, cy) = (b.x as f32 + half, b.y as f32 + half);
    // The picture's bottom edge is the footprint's front corner.
    let lift = (size.y - b.size as f32 * TILE_H) / 2.0;
    Thing {
        depth: view.depth(cx, cy),
        centre: view.project(cx, cy) + Vec2::Y * lift,
        size,
        index,
        colour,
    }
}

/// `t` is how far walkers are between the last tick and the next.
fn walkers(world: &World, art: &Art, turns: &Turns, view: View, t: f32, things: &mut Vec<Thing>) {
    let between = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t) / TILE as f32;
    // Where from, where to, facing, its number, and its look.
    let mut add = |[x0, x1, y0, y1]: [i32; 4], dir: Dir, id: usize, look: &WalkerArt| {
        let (x, y) = (between(x0, x1), between(y0, y1));
        let (dx, dy) = dir.delta();
        // A different starting step for each, so that crowds do not march.
        let along = x * dx as f32 + y * dy as f32 + id as f32 * 0.37;
        let heading = dir as usize + usize::from(turns.0);
        let (size, lift) = look.shape(heading);
        things.push(Thing {
            depth: view.depth(x, y),
            centre: view.project(x, y) + lift,
            size,
            index: look.frame(heading, along),
            colour: look
                .tint
                .map_or(Color::WHITE, |[r, g, b]| Color::srgb_u8(r, g, b)),
        });
    };
    match world {
        World::Bench(city) => {
            for (n, w) in city.walkers.iter().enumerate() {
                let look = art.0.crowd_walker(n);
                add([w.prev_x, w.x, w.prev_y, w.y], w.dir, n, look);
            }
        }
        World::Game(town) => {
            for w in town.walkers() {
                let look = art.0.walker(w.looks);
                add([w.prev_x, w.x, w.prev_y, w.y], w.dir, w.id as usize, look);
            }
        }
    }
}

/// Draws these in order, the first at the back.
fn things_mesh(things: &[Thing], sheet: &TextureAtlasLayout) -> Mesh {
    let corners = things.len().max(1) * 4;
    let mut positions = Vec::with_capacity(corners);
    let mut uvs = Vec::with_capacity(corners);
    let mut colours = Vec::with_capacity(corners);
    let whole = sheet.size.as_vec2();
    for thing in things {
        let (low, high) = (
            thing.centre - thing.size / 2.0,
            thing.centre + thing.size / 2.0,
        );
        let on_sheet = sheet.textures[thing.index].as_rect();
        let (a, b) = (on_sheet.min / whole, on_sheet.max / whole);
        positions.extend([
            [low.x, low.y, 0.0],
            [high.x, low.y, 0.0],
            [high.x, high.y, 0.0],
            [low.x, high.y, 0.0],
        ]);
        uvs.extend([[a.x, b.y], [b.x, b.y], [b.x, a.y], [a.x, a.y]]);
        colours.extend([thing.colour.to_linear().to_f32_array(); 4]);
    }
    if things.is_empty() {
        // A mesh may not be empty. This has no area.
        positions.extend([[0.0; 3]; 4]);
        uvs.extend([[0.0; 2]; 4]);
        colours.extend([[0.0; 4]; 4]);
    }
    let quads = positions.len() as u32 / 4;
    let indices = (0..quads).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q * 4 + i));
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(indices.collect()))
}
