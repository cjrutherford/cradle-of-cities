//! Draws the ground, buildings and walkers of whichever world is running.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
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
/// Shows the n-th building, or the building being planned.
#[derive(Component, Clone, Copy, PartialEq)]
enum BuildingSprite {
    Standing(usize),
    Planned,
}
#[derive(Component)]
struct WalkerSprite(usize);
#[derive(Component)]
struct MarkMesh;

/// All sprites use one texture.
#[derive(Resource)]
struct Atlas(Sprite);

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
                (
                    draw_marks.run_if(crate::playing),
                    add_sprites,
                    ApplyDeferred,
                    place_buildings,
                    place_walkers,
                )
                    .chain(),
            )
                .after(Look),
        );
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    art: Res<Art>,
    buildings: Query<Entity, With<BuildingSprite>>,
    walkers: Query<Entity, With<WalkerSprite>>,
) {
    let old = buildings.iter().chain(&walkers);
    old.for_each(|e| commands.entity(e).despawn());
    let sprite = Sprite::from_atlas_image(
        images.add(art.0.image.clone()),
        TextureAtlas {
            layout: layouts.add(art.0.layout.clone()),
            index: 0,
        },
    );
    commands.spawn((BuildingSprite::Planned, sprite.clone(), Visibility::Hidden));
    commands.insert_resource(Atlas(sprite));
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

fn building_count(world: &World) -> usize {
    match world {
        World::Bench(city) => city.buildings.len(),
        World::Game(town) => town.buildings().count(),
    }
}

/// Sprites are added as the town grows. Spare ones are hidden, not removed.
fn add_sprites(
    mut commands: Commands,
    world: Res<World>,
    atlas: Res<Atlas>,
    mut made: Local<(usize, usize)>,
) {
    if atlas.is_changed() {
        *made = (0, 0);
    }
    let buildings = building_count(&world);
    let walkers = match &*world {
        World::Bench(city) => city.walkers.len(),
        World::Game(town) => town.walkers().len(),
    };
    while made.0 < buildings {
        commands.spawn((BuildingSprite::Standing(made.0), atlas.0.clone()));
        made.0 += 1;
    }
    while made.1 < walkers {
        commands.spawn((WalkerSprite(made.1), atlas.0.clone()));
        made.1 += 1;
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
            alpha_mode: bevy::sprite_render::AlphaMode2d::Blend,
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

fn place_buildings(
    world: Res<World>,
    art: Res<Art>,
    turns: Res<Turns>,
    play: Res<Play>,
    marks: Res<Marks>,
    mut sprites: Query<(
        &BuildingSprite,
        &mut Sprite,
        &mut Transform,
        &mut Visibility,
    )>,
    mut placed_before: Local<bool>,
) {
    // The benchmark's buildings never change.
    let still = matches!(*world, World::Bench(_));
    if still && *placed_before && !turns.is_changed() {
        return;
    }
    *placed_before = true;
    let view = world.view(&turns);
    let standing = buildings(&world);
    let (planned, allowed) = match (&*world, &play.plan) {
        (World::Game(town), Some(plan)) => {
            let planned = play.planned_building().map(|(kind, (x, y))| Placed {
                id: 0,
                look: Some((kind, 0)),
                x,
                y,
                size: town.rules().kinds[kind].size,
            });
            (planned, town.check(plan).is_ok())
        }
        _ => (None, false),
    };
    for (which, mut sprite, mut transform, mut visibility) in &mut sprites {
        let (b, id, colour) = match *which {
            BuildingSprite::Standing(i) => {
                let tint = 0.88 + (i % 5) as f32 * 0.03;
                let b = standing.get(i);
                let mark = |b: &Placed| marks.buildings.iter().find(|m| m.0 == b.id);
                let mark = b.and_then(mark).map(|m| m.1);
                (b, i, mark.unwrap_or(Color::srgb(tint, tint, tint)))
            }
            BuildingSprite::Planned if allowed => {
                (planned.as_ref(), 0, Color::srgba(0.8, 1.0, 0.8, 0.75))
            }
            BuildingSprite::Planned => (planned.as_ref(), 0, Color::srgba(1.0, 0.4, 0.4, 0.6)),
        };
        let shown = match b {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        };
        visibility.set_if_neq(shown);
        let Some(b) = b else { continue };
        let art = match b.look {
            None => art.0.crowd_building(b.size, id),
            Some((kind, level)) => art.0.building(kind, level),
        };
        let (index, size) = art.turn(turns.0);
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = index;
        }
        sprite.color = colour;
        sprite.custom_size = Some(size);
        let half = b.size as f32 / 2.0;
        let (cx, cy) = (b.x as f32 + half, b.y as f32 + half);
        // The sprite's bottom edge is the footprint's front corner.
        let lift = (size.y - b.size as f32 * TILE_H) / 2.0;
        let ground = view.project(cx, cy);
        transform.translation = (ground + Vec2::Y * lift).extend(1.0 + view.depth(cx, cy));
    }
}

fn place_walkers(
    world: Res<World>,
    art: Res<Art>,
    turns: Res<Turns>,
    play: Res<Play>,
    fixed: Res<Time<Fixed>>,
    mut sprites: Query<(&WalkerSprite, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    const WHITE: Color = Color::WHITE;
    let view = world.view(&turns);
    // Clock time runs on while the town is paused.
    let t = match play.speed {
        0 => 1.0,
        _ => fixed.overstep_fraction(),
    };
    let between = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t) / TILE as f32;
    for (n, mut sprite, mut transform, mut visibility) in &mut sprites {
        // Where from, where to, facing, its number, and its look.
        let found: Option<([i32; 4], Dir, usize, &WalkerArt)> = match &*world {
            World::Bench(city) => city.walkers.get(n.0).map(|w| {
                let look = art.0.crowd_walker(n.0);
                ([w.prev_x, w.x, w.prev_y, w.y], w.dir, n.0, look)
            }),
            World::Game(town) => town.walkers().get(n.0).map(|w| {
                let look = art.0.walker(w.looks);
                ([w.prev_x, w.x, w.prev_y, w.y], w.dir, w.id as usize, look)
            }),
        };
        let shown = match found {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        };
        visibility.set_if_neq(shown);
        let Some(([x0, x1, y0, y1], dir, id, look)) = found else {
            continue;
        };
        let (x, y) = (between(x0, x1), between(y0, y1));
        let (dx, dy) = dir.delta();
        // A different starting step for each, so that crowds do not march.
        let along = x * dx as f32 + y * dy as f32 + id as f32 * 0.37;
        let index = look.frame(dir as usize + usize::from(turns.0), along);
        let colour = look.tint.map_or(WHITE, |[r, g, b]| Color::srgb_u8(r, g, b));
        if sprite.color != colour || sprite.custom_size != Some(look.size) {
            sprite.color = colour;
            sprite.custom_size = Some(look.size);
        }
        if let Some(atlas) = &mut sprite.texture_atlas
            && atlas.index != index
        {
            atlas.index = index;
        }
        let feet = view.project(x, y);
        transform.translation = (feet + look.lift).extend(1.0 + view.depth(x, y));
    }
}
