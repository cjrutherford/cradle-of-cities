//! Draws the ground, buildings and walkers of whichever world is running.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::sprite_render::AlphaMode2d;
use sim::rules::{GoodId, KindId};
use sim::town::{Cover, Town};
use sim::{Dir, Ground, TILE};

use crate::art::WalkerArt;
use crate::ground::{self, Kind};
use crate::iso::{TILE_H, View};
use crate::play::{Marks, Play, Tool};
use crate::relief::{CORNERS, LEVEL, SIDES};
use crate::trips::Trip;
use crate::{Art, Begin, Look, Turns, World};

mod effects;
mod field;

/// Counts changes to the map, so the ground is redrawn only when needed.
#[derive(Resource, Default)]
pub struct MapEdits(pub u32);

#[derive(Component)]
struct GroundMesh;
/// Every building and walker, as one mesh. A sprite each takes several times
/// longer, too long for a phone to show a whole city smoothly.
#[derive(Component)]
pub struct ThingsMesh;
#[derive(Component)]
struct MarkMesh;
#[derive(Component)]
struct GridMesh;

/// One picture, somewhere in the town.
struct Thing {
    /// Larger is nearer the viewer, and is drawn later.
    depth: f32,
    /// The depth of what it stands on, at its sides and at its middle, so that
    /// hills hide what is behind them. A building has a corner in the middle.
    front: [f32; 2],
    centre: Vec2,
    size: Vec2,
    /// Which picture on the sheet.
    index: usize,
    colour: Color,
}

/// The pictures of buildings and walkers, as the graphics card has them.
#[derive(Resource)]
pub struct Drawn(pub Handle<Image>);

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
                draw_grid.run_if(crate::playing),
            )
                .after(Look),
        );
}

/// Only the renderer needs the pixel buffer. Keep dimensions for UV lookup.
fn take_texture(source: &mut Image) -> Image {
    let data = source.data.take();
    Image {
        data,
        ..source.clone()
    }
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut art: ResMut<Art>,
    old: Query<Entity, With<ThingsMesh>>,
) {
    old.iter().for_each(|e| commands.entity(e).despawn());
    let image = images.add(take_texture(&mut art.0.image));
    commands.insert_resource(Drawn(image.clone()));
    commands.insert_resource(effects::Effects::default());
    let material = ColorMaterial {
        texture: Some(image),
        alpha_mode: AlphaMode2d::Blend,
        ..default()
    };
    commands.spawn((
        ThingsMesh,
        Mesh2d(meshes.add(things_mesh(&[], &art.0.layout, false))),
        MeshMaterial2d(materials.add(material)),
        Transform::from_xyz(0.0, 0.0, 0.1),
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
        World::Field(_) => Vec::new(),
    }
}

/// Shade the shared map corner, so turns and tile boundaries never move the
/// light. Only the built-in ground gets a wash; imported paintings keep their palette.
fn street_light(town: &Town, kind: Kind, x: i32, y: i32, light: f32) -> [f32; 4] {
    let adventure = &town.rules().adventure;
    let neutral = [light, light, light, 1.0];
    let sprite = |i: usize| adventure.terrain[i].sprite.as_str();
    let surface = match kind {
        Kind::Terrain(i) => sprite(i),
        Kind::Road | Kind::Roadblock => &adventure.rules.road_sprite,
        _ => return neutral,
    };
    if !matches!(
        surface,
        "grass" | "meadow" | "stony" | "road" | "forest" | "water" | "wildflowers"
    ) {
        return neutral;
    }
    let mut water = false;
    let mut land = false;
    let mut woods = false;
    let mut verge = false;
    let mut transition = false;
    for (dx, dy) in CORNERS {
        let at = (x - dx, y - dy);
        match town.cover(at) {
            Some(Cover::Building(_) | Cover::Gate(_)) => {
                return [0.54 * light, 0.59 * light, 0.72 * light, 1.0];
            }
            Some(Cover::Road | Cover::Roadblock) => verge = true,
            Some(Cover::Empty) => {
                let neighbour = town.terrain(at).map(sprite);
                water |= neighbour == Some("water");
                land |= neighbour != Some("water");
                woods |= neighbour == Some("forest");
                // Bring either side of a field edge towards the same dry olive.
                transition |= matches!(
                    (surface, neighbour),
                    ("grass", Some("meadow" | "stony")) | ("meadow" | "stony", Some("grass"))
                );
            }
            None => {}
        }
    }
    // The river lightens at its banks. A narrow ochre margin on land
    // keeps the water boundary readable at city scale.
    if surface == "water" {
        return if land {
            [2.1 * light, 1.95 * light, 1.48 * light, 1.0]
        } else {
            neutral
        };
    }
    if matches!(surface, "grass" | "wildflowers" | "meadow" | "stony") {
        if water {
            return [1.85 * light, 1.24 * light, 1.08 * light, 1.0];
        }
        if woods {
            return [0.45 * light, 0.62 * light, 0.63 * light, 1.0];
        }
    }
    if transition {
        return match surface {
            "grass" => [1.38 * light, 1.04 * light, 1.08 * light, 1.0],
            "meadow" => [0.55 * light, 0.80 * light, 0.88 * light, 1.0],
            _ => [0.69 * light, 0.90 * light, 0.56 * light, 1.0],
        };
    }
    if surface != "grass" {
        return neutral;
    }
    if verge {
        return [1.14 * light, 0.87 * light, 0.78 * light, 1.0];
    }
    // Broad patches break up the eight-tile texture repeat.
    let (u, v) = (x as f32, y as f32);
    let sun = (0.52 * u + 0.31 * v).sin() * (0.23 * u - 0.43 * v).cos();
    [
        light * (0.93 + 0.17 * sun),
        light * (1.04 + 0.09 * sun),
        light * (1.16 - 0.13 * sun),
        1.0,
    ]
}

/// Round a bend towards the odd quadrant. All four faces use the same
/// map-space point. Leave roads, occupied plots, imports and map edges square.
fn bank_offset(town: &Town, x: i32, y: i32) -> Vec2 {
    let mut wet = [false; 4];
    for (i, (dx, dy)) in CORNERS.into_iter().enumerate() {
        let at = (x - dx, y - dy);
        if town.cover(at) != Some(Cover::Empty) {
            return Vec2::ZERO;
        }
        let Some(index) = town.terrain(at) else {
            return Vec2::ZERO;
        };
        wet[i] = match town.rules().adventure.terrain[index].sprite.as_str() {
            "water" => true,
            "grass" | "stony" | "meadow" | "forest" | "wildflowers" => false,
            _ => return Vec2::ZERO,
        };
    }
    bend(wet)
}

fn bend(wet: [bool; 4]) -> Vec2 {
    let count = wet.iter().filter(|&&w| w).count();
    if count == 1 || count == 3 {
        for (water, (dx, dy)) in wet.into_iter().zip(CORNERS) {
            if water == (count == 1) {
                return Vec2::new(0.5 - dx as f32, 0.5 - dy as f32) * 0.46;
            }
        }
    }
    Vec2::ZERO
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
    mut art: ResMut<Art>,
    mut material: Local<Option<Handle<ColorMaterial>>>,
) {
    old.iter().for_each(|e| commands.entity(e).despawn());
    let (size, art_changed) = (world.size(), art.is_changed());
    let art = &mut art.bypass_change_detection().1;
    let tiles = (0..size * size).map(|i| (i % size, i / size));
    let view = world.view(&turns);
    let mut uvs = Vec::with_capacity((size * size * 4) as usize);
    let mut ground = Quads::new(&world);
    for (x, y) in tiles {
        let kind = match &*world {
            World::Bench(city) => match city.ground(x, y) {
                Some(Ground::Road) => Kind::Road,
                Some(Ground::Meadow) => Kind::Terrain(1),
                _ => Kind::Terrain(0),
            },
            World::Game(town) => match town.cover((x, y)) {
                Some(Cover::Road) if town.water((x, y)) => Kind::Bridge {
                    along_y: town.is_road((x, y - 1)),
                },
                Some(Cover::Road | Cover::Gate(_)) => Kind::Road,
                Some(Cover::Roadblock) => Kind::Roadblock,
                _ => Kind::Terrain(town.terrain((x, y)).unwrap_or(0)),
            },
            World::Field(_) => Kind::Terrain(terrain(&world, (x, y))),
        };
        uvs.extend(CORNERS.map(|corner| art.tile_uv(kind, (x, y), on_picture((x, y), corner))));
        ground.tile(&world, view, (x, y));
        if !ground.flat || matches!(&*world, World::Game(_)) {
            let corners = world.corners((x, y));
            let sloping = corners.iter().any(|c| *c != corners[0]);
            let light = 1.0 + 0.04 * corners[0] - if sloping { 0.08 } else { 0.0 };
            if let World::Game(town) = &*world {
                if ground.flat {
                    let start = ground.positions.len() - 4;
                    for (i, (dx, dy)) in CORNERS.into_iter().enumerate() {
                        let (cx, cy) = (x + dx, y + dy);
                        let offset = bank_offset(town, cx, cy);
                        if offset != Vec2::ZERO {
                            let p = view.project(cx as f32 + offset.x, cy as f32 + offset.y);
                            ground.positions[start + i] = [p.x, p.y, 0.0];
                        }
                    }
                }
                ground.colours.extend(
                    CORNERS.map(|(dx, dy)| street_light(town, kind, x + dx, y + dy, light)),
                );
            } else {
                ground.light(light);
            }
            if ground.flat {
                continue;
            }
            // Without a picture they are of the ground itself, even under a road.
            let kind = Kind::Cliff(terrain(&world, (x, y)));
            for (light, places) in ground.cliffs(&world, view, (x, y)) {
                uvs.extend(places.map(|place| art.uv(kind, place)));
                ground.light(light);
            }
        }
    }
    let colours = std::mem::take(&mut ground.colours);
    let mut mesh = ground
        .mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    if !colours.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    }
    if art_changed {
        *material = None;
    }
    let material = material
        .get_or_insert_with(|| {
            materials.add(ColorMaterial {
                texture: Some(images.add(take_texture(&mut art.image))),
                // Opaque things hide by depth what is drawn after them.
                alpha_mode: AlphaMode2d::Opaque,
                ..default()
            })
        })
        .clone();
    commands.spawn((
        GroundMesh,
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(material),
    ));
}

/// By position in the adventure's terrains. Not what is built there.
fn terrain(world: &World, (x, y): (i32, i32)) -> usize {
    let found = match world {
        World::Bench(_) => None,
        World::Game(town) => town.terrain((x, y)),
        World::Field(_) => world.field().and_then(|(town, _, place)| {
            let symbol = place.map.ground(x, y)?;
            let mut all = town.rules().adventure.terrain.iter();
            all.position(|t| t.symbol == symbol)
        }),
    };
    found.unwrap_or(0)
}

/// Where a tile's corner is on a picture of ground, in tiles.
fn on_picture((x, y): (i32, i32), (cx, cy): (i32, i32)) -> [f32; 2] {
    let on = |tile: i32, corner: i32| (tile.rem_euclid(ground::TILES) + corner) as f32;
    [on(x, cx), on(y, cy)]
}

/// Four-cornered pieces of ground. How far up a corner is drawn depends on its
/// height, and how near it is to the viewer on its place alone.
#[derive(Default)]
struct Quads {
    /// On a flat map nothing hides anything, and all of it is equally near.
    flat: bool,
    positions: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
}

impl Quads {
    fn new(world: &World) -> Self {
        let flat = world.is_flat();
        Self { flat, ..default() }
    }

    fn tile(&mut self, world: &World, view: View, tile: (i32, i32)) {
        for (corner, level) in world.corners(tile).into_iter().enumerate() {
            self.corner(view, tile, corner, level);
        }
    }

    fn corner(&mut self, view: View, (x, y): (i32, i32), corner: usize, level: f32) {
        let (cx, cy) = CORNERS[corner];
        let (x, y) = ((x + cx) as f32, (y + cy) as f32);
        let p = view.project(x, y);
        let depth = if self.flat { 0.0 } else { view.depth(x, y) };
        self.positions.push([p.x, p.y + level * LEVEL, depth]);
    }

    /// Lights the piece added last.
    fn light(&mut self, light: f32) {
        self.colours.extend([[light, light, light, 1.0]; 4]);
    }

    /// The sides that face the viewer where the next tile lies lower. Returns
    /// how light each is, and where its corners are on a picture of a cliff.
    fn cliffs(&mut self, world: &World, view: View, tile: (i32, i32)) -> Vec<(f32, [[f32; 2]; 4])> {
        let corners = world.corners(tile);
        let mut cliffs = Vec::new();
        for ((dx, dy), ends, theirs) in SIDES {
            let turned = (view.turn(dx as f32, dy as f32), view.turn(0.0, 0.0));
            let (right, left) = (turned.0.0 - turned.1.0, turned.0.1 - turned.1.1);
            if right + left < 0.0 {
                continue;
            }
            let next = world.corners((tile.0 + dx, tile.1 + dy));
            let (top, foot) = (ends.map(|c| corners[c]), theirs.map(|c| next[c]));
            if top[0] <= foot[0] && top[1] <= foot[1] {
                continue;
            }
            let piece = [
                (ends[0], top[0]),
                (ends[1], top[1]),
                (ends[1], foot[1].min(top[1])),
                (ends[0], foot[0].min(top[0])),
            ];
            let places = piece.map(|(corner, level)| {
                self.corner(view, tile, corner, level);
                let [x, y] = on_picture(tile, CORNERS[corner]);
                let along = if dx == 0 { x } else { y };
                let down = (content::Map::HIGHEST as f32 - level) * ground::PER_LEVEL;
                [along, down]
            });
            cliffs.push((if right > 0.0 { 0.55 } else { 0.7 }, places));
        }
        cliffs
    }

    /// A line along each side, within the tile.
    fn outline(&mut self, world: &World, view: View, tile: (i32, i32)) {
        // Of the way to the middle.
        const WIDTH: f32 = 0.07;
        let first = self.positions.len();
        self.tile(world, view, tile);
        let outer: [Vec3; 4] = std::array::from_fn(|i| self.positions[first + i].into());
        self.positions.truncate(first);
        let middle = outer.iter().sum::<Vec3>() / 4.0;
        let inner = outer.map(|p| p.lerp(middle, WIDTH));
        for i in 0..4 {
            let j = (i + 1) % 4;
            let piece = [outer[i], outer[j], inner[j], inner[i]];
            self.positions.extend(piece.map(|p| p.to_array()));
        }
    }

    /// A thick line along one side, within the tile, in front of everything.
    fn side(&mut self, world: &World, view: View, tile: (i32, i32), side: usize) {
        const WIDTH: f32 = 0.3;
        // As near as the nearest corner of the map.
        let near = if self.flat { 0.0 } else { 2.0 * view.map_size };
        let first = self.positions.len();
        self.tile(world, view, tile);
        let outer: [Vec3; 4] = std::array::from_fn(|i| self.positions[first + i].into());
        self.positions.truncate(first);
        let middle = outer.iter().sum::<Vec3>() / 4.0;
        let (a, b) = (outer[side], outer[(side + 1) % 4]);
        let piece = [a, b, b.lerp(middle, WIDTH), a.lerp(middle, WIDTH)];
        self.positions
            .extend(piece.map(|p| p.with_z(near).to_array()));
    }

    fn mesh(self) -> Mesh {
        let first = (0..self.positions.len() as u32).step_by(4);
        let indices = first.flat_map(|first| [0, 3, 2, 0, 2, 1].map(|i| first + i));
        let indices = Indices::U32(indices.collect());
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_indices(indices)
    }
}

/// The tiles, and which of them nothing can stand on, while a tool is in hand.
fn draw_grid(
    mut commands: Commands,
    old: Query<Entity, With<GridMesh>>,
    world: Res<World>,
    turns: Res<Turns>,
    play: Res<Play>,
    edits: Res<MapEdits>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut shown: Local<bool>,
) {
    const LINE: [f32; 4] = [0.1, 0.06, 0.0, 0.45];
    const BLOCKED: [f32; 4] = [0.3, 0.0, 0.0, 0.35];
    let show = play.tool != Tool::Look;
    if show == *shown && !turns.is_changed() && !edits.is_changed() {
        return;
    }
    *shown = show;
    old.iter().for_each(|e| commands.entity(e).despawn());
    let World::Game(town) = &*world else { return };
    if !show {
        return;
    }
    let (size, view) = (world.size(), world.view(&turns));
    let mut quads = Quads::new(&world);
    let mut colours = Vec::new();
    for tile in (0..size * size).map(|i| (i % size, i / size)) {
        quads.outline(&world, view, tile);
        colours.extend([LINE; 16]);
        let terrain = town.terrain(tile).unwrap_or(0);
        if !town.is_road(tile) && !town.rules().adventure.terrain[terrain].buildable {
            quads.tile(&world, view, tile);
            colours.extend([BLOCKED; 4]);
        }
    }
    let mesh = quads
        .mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    commands.spawn((
        GridMesh,
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(materials.add(ColorMaterial {
            alpha_mode: AlphaMode2d::Blend,
            ..default()
        })),
        Transform::from_xyz(0.0, 0.0, 0.03),
    ));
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
    // On a battlefield what is marked moves.
    let moves = matches!(*world, World::Field(_));
    if !play.is_changed() && !turns.is_changed() && !moves {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    *marks = match &*world {
        World::Bench(_) => return,
        World::Game(town) => play.marks(town),
        World::Field(_) => field::marks(&world, &play),
    };
    let tiles = &marks.tiles;
    if tiles.is_empty() {
        return;
    }
    let material = material
        .get_or_insert_with(|| {
            materials.add(ColorMaterial {
                alpha_mode: AlphaMode2d::Blend,
                ..default()
            })
        })
        .clone();
    // Over everything, so that nothing hides what a planned building touches.
    if !marks.edges.is_empty() {
        let view = world.view(&turns);
        let mut quads = Quads::new(&world);
        for &(tile, side, _) in &marks.edges {
            quads.side(&world, view, tile, side);
        }
        let colours: Vec<[f32; 4]> = marks.edges.iter().flat_map(|e| [e.2; 4]).collect();
        let mesh = quads
            .mesh()
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours);
        commands.spawn((
            MarkMesh,
            Mesh2d(meshes.add(mesh)),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, 0.2),
        ));
    }
    let colours: Vec<[f32; 4]> = tiles.iter().flat_map(|&(_, c)| [c; 4]).collect();
    let mut quads = Quads::new(&world);
    for &(tile, _) in tiles {
        quads.tile(&world, world.view(&turns), tile);
    }
    let mesh = quads
        .mesh()
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    commands.spawn((
        MarkMesh,
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(material),
        Transform::from_xyz(0.0, 0.0, 0.05),
    ));
}

fn draw_things(
    mut effects: ResMut<effects::Effects>,
    world: Res<World>,
    art: Res<Art>,
    turns: Res<Turns>,
    play: Res<Play>,
    marks: Res<Marks>,
    clock: Res<Time<Real>>,
    fixed: Res<Time<Fixed>>,
    shown: Single<&Mesh2d, With<ThingsMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let view = world.view(&turns);
    let mut things = Vec::new();
    let mut combat = Combat::default();
    if let World::Game(town) = &*world {
        effects.update(town, &play, clock.delta_secs());
        effects.landscape(&world, view, art.0.ball(), &mut things);
    }
    for (i, b) in buildings(&world).iter().enumerate() {
        let tint = 0.88 + (i % 5) as f32 * 0.03;
        // Coverage visits buildings in ID order and can mark the entire city.
        let mark = if play.coverage.is_some() {
            marks
                .buildings
                .binary_search_by_key(&b.id, |m| m.0)
                .ok()
                .map(|i| &marks.buildings[i])
        } else {
            marks.buildings.iter().find(|m| m.0 == b.id)
        };
        let colour = mark.map_or(Color::srgb(tint, tint, tint), |m| m.1);
        let colour = colour.with_alpha(finished(&world, b.id));
        let mut shape = building(&world, b, i, colour, &art, &turns);
        if let World::Game(town) = &*world
            && let Some((done, days)) = town.construction(b.id)
        {
            let above_base = (shape.size.y - b.size as f32 * TILE_H).max(0.0);
            let lower = above_base * (1.0 - done as f32 / days as f32);
            shape.size.y -= lower;
            shape.centre.y -= lower * 0.5;
        }
        if matches!(&*world, World::Game(_)) {
            effects.feedback(b.id, &mut shape, mark.is_none(), art.0.ball(), &mut things);
        }
        if let World::Game(town) = &*world {
            combat.fort(town, b, things.len());
        }
        things.push(shape);
    }
    let t = play.within_step(fixed.overstep_fraction());
    let now = (t, clock.elapsed_secs());
    field::things(&world, &art, &turns, now, &play, &mut things, &mut combat);
    let t = match &*world {
        World::Game(town) => lulled(town, t),
        _ => t,
    };
    let speaks = play.heard.as_ref().map(|h| h.id);
    walkers(&world, &art, &turns, (view, t, speaks), &mut things);
    if let World::Game(town) = &*world {
        soldiers(
            &world,
            town,
            &art,
            &turns,
            (t, clock.elapsed_secs()),
            &play,
            &mut things,
            &mut combat,
        );
        things.extend(flames(&world, town, &art, &turns, clock.elapsed_secs()));
        goods_on_the_way(
            &world,
            town,
            &art,
            view,
            &play.trips,
            clock.elapsed_secs(),
            &mut things,
        );
    }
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
        things.push(building(&world, &planned, 0, colour, &art, &turns));
    }
    combat.finish(&mut things, &art, 2.0 * view.map_size + 4.0);
    things.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    let mesh = things_mesh(&things, &art.0.layout, !world.is_flat());
    if let Err(problem) = meshes.insert(shown.id(), mesh) {
        warn_once!("cannot draw the town: {problem}");
    }
}

/// While a battle is fought elsewhere, many of its moments are one of the town's.
fn lulled(town: &Town, t: f32) -> f32 {
    let Some(gone) = town.lull() else { return t };
    let war = town.rules().adventure.war.as_ref();
    let each = war.map_or(0, |w| w.field.town);
    ((gone as f32 + each as f32 * t) / 100.0).min(1.0)
}

/// How solid it looks. A building site becomes so as its goods arrive.
fn finished(world: &World, id: u32) -> f32 {
    let World::Game(town) = world else {
        return 1.0;
    };
    if let Some((done, days)) = town.construction(id) {
        return 0.40 + 0.2 * (done * 3 / days) as f32;
    }
    let site = town.site(id).zip(town.building(id));
    let Some((missing, b)) = site else { return 1.0 };
    let all = town
        .kind(b)
        .site
        .as_ref()
        .map_or(0, |s| s.goods.iter().sum());
    let missing: i32 = missing.iter().sum();
    0.35 + 0.45 * (1.0 - missing as f32 / all.max(1) as f32)
}

fn building(
    world: &World,
    b: &Placed,
    id: usize,
    colour: Color,
    art: &Art,
    turns: &Turns,
) -> Thing {
    let view = world.view(turns);
    let (look, facing) = match b.look {
        None => (art.0.crowd_building(b.size, id), 0),
        Some((kind, level)) => art.0.placed(kind, level, b.x, b.y),
    };
    let angle = turns.0.wrapping_add(facing);
    let (index, size) = look.turn(angle);
    let half = b.size as f32 / 2.0;
    let (cx, cy) = (b.x as f32 + half, b.y as f32 + half);
    // From the middle of the footprint to its nearest corner, and up again to
    // the middle of the picture.
    let lift = (size.y - b.size as f32 * TILE_H) / 2.0;
    // Not its middle, where a road's slope could be while it is only planned.
    let level = world.height((b.x, b.y));
    let lift = lift + level as f32 * LEVEL;
    let depth = view.depth(cx, cy);
    Thing {
        depth,
        front: [depth, depth + b.size as f32],
        centre: view.project(cx, cy) + Vec2::Y * lift + look.shift(angle),
        size,
        index,
        colour,
    }
}

/// Whoever the player tapped.
const CHOSEN: Color = Color::srgb(1.0, 0.95, 0.45);

/// `t` is how far walkers are between the last tick and the next, and `speaks`
/// is who was tapped.
fn walkers(
    world: &World,
    art: &Art,
    turns: &Turns,
    (view, t, speaks): (View, f32, Option<u32>),
    things: &mut Vec<Thing>,
) {
    let between = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t) / TILE as f32;
    // Where from, where to, facing, its number, and its look.
    let mut add = |[x0, x1, y0, y1]: [i32; 4], dir: Dir, id: usize, look: &WalkerArt| {
        let (x, y) = (between(x0, x1), between(y0, y1));
        let (dx, dy) = dir.delta();
        // A different starting step for each, so that crowds do not march.
        let along = x * dx as f32 + y * dy as f32 + id as f32 * 0.37;
        let heading = dir as usize + usize::from(turns.0);
        let (size, lift) = look.shape(heading);
        let depth = view.depth(x, y);
        things.push(Thing {
            depth,
            // Half the way to the next tile, so that its feet stay whole.
            front: [depth + 0.25; 2],
            centre: world.place(view, x, y) + lift,
            size,
            index: look.frame(heading, along),
            colour: match look.tint {
                _ if speaks == Some(id as u32) => CHOSEN,
                Some([r, g, b]) => Color::srgb_u8(r, g, b),
                None => Color::WHITE,
            },
        });
    };
    match world {
        World::Field(_) => {}
        World::Bench(city) => {
            for (n, w) in city.walkers.iter().enumerate() {
                let look = art.0.crowd_walker(n);
                add([w.prev_x, w.x, w.prev_y, w.y], w.dir, n, look);
            }
        }
        World::Game(town) => {
            let mut balls = Vec::new();
            for w in town.walkers() {
                let look = art.0.walker(w.looks);
                add([w.prev_x, w.x, w.prev_y, w.y], w.dir, w.id as usize, look);
                let loads: Vec<_> = w.carried().map(|(good, _)| good).collect();
                let (x, y) = (between(w.prev_x, w.x), between(w.prev_y, w.y));
                let (size, lift) = look.shape(w.dir as usize + usize::from(turns.0));
                let head = world.place(view, x, y) + Vec2::Y * (lift.y + size.y / 2.0 + 5.0);
                for (i, &good) in loads.iter().enumerate() {
                    let aside = (i as f32 - (loads.len() - 1) as f32 / 2.0) * 7.0;
                    let at = head + Vec2::X * aside;
                    balls.push((at, view.depth(x, y), good));
                }
            }
            for (at, depth, good) in balls {
                ball(town, art, good, at, depth, things);
            }
        }
    }
}

/// Keep strength and direction together, above scenery and other ranks.
struct Badge {
    at: Vec2,
    wide: f32,
    left: f32,
    colour: Color,
    direction: Option<Vec2>,
}

impl Badge {
    fn bounds(&self) -> Rect {
        let mut area = Rect::from_center_size(self.at, Vec2::new(self.wide + 6.0, 10.0));
        if self.direction.is_some() {
            area.max.y += 15.0;
        }
        area
    }

    fn place(&mut self, occupied: &[Rect]) -> Rect {
        let mut area = self.bounds();
        // Work from the lowest rank up, leaving the front row anchored.
        for other in occupied {
            if !area.intersect(*other).is_empty() {
                self.at.y += other.max.y - area.min.y + 1.0;
                area = self.bounds();
            }
        }
        area
    }
}

#[derive(Default)]
struct Combat {
    forts: Vec<usize>,
    gates: Vec<usize>,
    ranks: Vec<usize>,
    badges: Vec<Badge>,
}

impl Combat {
    fn fort(&mut self, town: &Town, placed: &Placed, index: usize) {
        if let Some((kind, _)) = placed.look
            && let Some(defence) = town.rules().adventure.buildings[kind].defence
        {
            if defence.gate {
                self.gates.push(index);
            } else {
                self.forts.push(index);
            }
        }
    }

    fn reveal(&self, things: &mut [Thing]) {
        for &index in &self.forts {
            let fort = &things[index];
            let covers = |&i: &usize| {
                let target = &things[i];
                let delta = (target.centre - fort.centre).abs();
                target.depth < fort.depth
                    && delta.x < fort.size.x * 0.45
                    && delta.y < fort.size.y * 0.45
            };
            if self.gates.iter().chain(&self.ranks).any(covers) {
                things[index].colour = fort.colour.with_alpha(fort.colour.alpha() * 0.26);
            }
        }
    }

    fn finish(mut self, things: &mut Vec<Thing>, art: &Art, depth: f32) {
        self.reveal(things);
        self.badges.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
        let mut occupied = Vec::with_capacity(self.badges.len());
        for mut badge in self.badges {
            let bounds = badge.place(&occupied);
            let slot = occupied.partition_point(|r| r.max.y <= bounds.max.y);
            occupied.insert(slot, bounds);
            bar(
                things,
                art,
                badge.at,
                depth,
                badge.wide,
                badge.left,
                badge.colour,
            );
            if let Some(dir) = badge.direction {
                facing(things, art, badge.at, depth, dir);
            }
        }
    }
}

/// How much of something is left.
fn bar(
    things: &mut Vec<Thing>,
    art: &Art,
    at: Vec2,
    depth: f32,
    wide: f32,
    left: f32,
    colour: Color,
) {
    const RIM: Color = Color::srgb(0.16, 0.1, 0.07);
    for (wide, high, colour) in [(wide + 4.0, 8.0, RIM), (wide * left, 4.5, colour)] {
        things.push(Thing {
            depth,
            front: [depth + 0.5; 2],
            centre: at,
            size: Vec2::new(wide, high),
            index: art.0.ball(),
            colour,
        });
    }
}

/// Point in the projected direction of travel, clear of the strength bar.
fn facing(things: &mut Vec<Thing>, art: &Art, over: Vec2, depth: f32, forward: Vec2) {
    let tip = over + Vec2::Y * 12.0 + forward * 2.5;
    for (diameter, colour) in [(5.0, Color::srgb(0.16, 0.1, 0.07)), (3.0, CHOSEN)] {
        for n in -3_i32..=3 {
            let offset = forward.perp() * n as f32 - forward * n.abs() as f32;
            things.push(Thing {
                depth: depth + 0.1,
                front: [depth + 0.6; 2],
                centre: tip + offset * 1.6,
                size: Vec2::splat(diameter),
                index: art.0.ball(),
                colour,
            });
        }
    }
}

/// Each squad as a block of men, fewer as they fall, with a ball over them that
/// tells whose they are. What is being broken has a bar for what still stands.
fn soldiers(
    world: &World,
    town: &Town,
    art: &Art,
    turns: &Turns,
    (t, seconds): (f32, f32),
    play: &Play,
    things: &mut Vec<Thing>,
    combat: &mut Combat,
) {
    const ROW: i32 = 3;
    const APART: f32 = 0.27;
    const FRONT: f32 = 0.3;
    let view = world.view(turns);
    let rules = town.rules();
    for (i, b) in buildings(world).iter().enumerate() {
        let sound = town.soundness(b.id);
        if sound < 100 {
            let on = building(world, b, i, Color::WHITE, art, turns);
            let at = on.centre + Vec2::Y * (on.size.y / 2.0 + 4.0);
            let wide = 24.0 * b.size as f32;
            combat.badges.push(Badge {
                at,
                wide,
                left: sound as f32 / 100.0,
                colour: Color::srgb(1.0, 0.52, 0.38),
                direction: None,
            });
        }
    }
    for squad in town.squads() {
        let troop = &rules.adventure.troops[squad.troop];
        let look = art.0.walker(rules.troops[squad.troop]);
        let between = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t) / TILE as f32;
        let (x, y) = (
            between(squad.prev_x, squad.x),
            between(squad.prev_y, squad.y),
        );
        let (dx, dy) = squad.dir.delta();
        let (dx, dy) = (dx as f32, dy as f32);
        let heading = squad.dir as usize + usize::from(turns.0);
        let (size, lift) = look.shape(heading);
        let chosen = play.squad == Some(squad.id);
        let moving = (squad.prev_x, squad.prev_y) != (squad.x, squad.y);
        let most = troop.squad.min(ROW * ROW);
        let men = (squad.count * most + troop.squad - 1) / troop.squad;
        for i in 0..men.clamp(1, most) {
            // Rows across the way they face, the first in front.
            let across = (i % ROW - ROW / 2) as f32 * APART;
            let mut along = (ROW / 2 - i / ROW) as f32 * APART;
            if squad.strikes && !play.stands() {
                along += (seconds * 9.0 + i as f32 * 1.7).sin().max(0.0) * 0.16;
            }
            let (x, y) = (x + dx * along - dy * across, y + dy * along + dx * across);
            let depth = view.depth(x, y);
            combat.ranks.push(things.len());
            things.push(Thing {
                depth,
                front: [depth + FRONT; 2],
                centre: world.place(view, x, y) + lift,
                size,
                index: look.march(heading, x * dx + y * dy, i, moving),
                colour: match (chosen, look.tint) {
                    (true, _) => CHOSEN,
                    (false, Some([r, g, b])) => Color::srgb_u8(r, g, b),
                    (false, None) => Color::WHITE,
                },
            });
        }
        let over = world.place(view, x, y) + Vec2::Y * (lift.y + size.y / 2.0 + 9.0);
        let side = match squad.foe {
            true => Color::srgb(0.9, 0.2, 0.15),
            false => Color::srgb(0.3, 0.6, 1.0),
        };
        let left = squad.count as f32 / troop.squad as f32;
        combat.badges.push(Badge {
            at: over,
            wide: 22.0,
            left: left.min(1.0),
            colour: side,
            direction: chosen
                .then(|| (view.project(x + dx, y + dy) - view.project(x, y)).normalize()),
        });
    }
}

/// Flames rise from what a hazard has struck, in its own colour, and end in smoke.
fn flames(world: &World, town: &Town, art: &Art, turns: &Turns, seconds: f32) -> Vec<Thing> {
    const STEPS: i32 = 11;
    const PUFFS: i32 = 7;
    let mut all = Vec::new();
    for (i, b) in buildings(world).iter().enumerate() {
        let Some((hazard, _)) = town.struck(b.id) else {
            continue;
        };
        let [r, g, blue] = town.rules().adventure.hazards[hazard].colour;
        let colour = Color::srgb_u8(r, g, blue).to_linear();
        let on = building(world, b, i, Color::WHITE, art, turns);
        let wide = b.size as f32 * TILE_H;
        let foot = on.centre - Vec2::new(0.0, on.size.y * 0.12);
        let mut ball = |at: Vec2, size: f32, colour: LinearRgba| {
            all.push(Thing {
                depth: on.depth,
                front: on.front.map(|f| f + 0.2),
                centre: at,
                size: Vec2::splat(size),
                index: art.0.ball(),
                colour: colour.into(),
            });
        };
        match town.rules().adventure.hazards[hazard].kind {
            content::HazardKind::Illness => {
                let top = on.centre + Vec2::Y * (on.size.y / 2.0 + 5.0);
                for d in [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                    ball(top + d * 5.0, 8.0, colour);
                }
                continue;
            }
            content::HazardKind::Collapse => {
                for n in -3..=3 {
                    let up = (seconds * 0.55 + n as f32 * 0.31).fract();
                    ball(
                        foot + Vec2::new(n as f32 * wide * 0.1, up * 20.0),
                        12.0 + up * 10.0,
                        colour.with_alpha(1.0 - up),
                    );
                }
                continue;
            }
            content::HazardKind::Fire => {}
        }
        for n in 0..PUFFS {
            let up = (seconds * 0.22 + n as f32 / PUFFS as f32).fract();
            let aside = (n as f32 * 2.4 + up * 3.0).sin() * wide * 0.2;
            let at = foot + Vec2::new(aside + up * 14.0, 26.0 + up * 62.0);
            let grey = LinearRgba::rgb(0.05, 0.045, 0.045);
            let alpha = 0.55 * (1.0 - up) * (up * 6.0).min(1.0);
            ball(at, 14.0 + up * 22.0, grey.with_alpha(alpha));
        }
        // Tongues of flame, each a pile of balls that narrows and sways.
        let tongues = 2 + b.size;
        let hot = LinearRgba::rgb(1.0, 0.82, 0.25);
        for (thick, shade) in [(1.0, colour), (0.5, hot)] {
            for n in 0..tongues {
                let own = ((n * 7919 + b.id as i32 * 104_729) % 1000) as f32 / 1000.0;
                let aside = ((n as f32 + 0.5) / tongues as f32 - 0.5) * wide * 1.1;
                let beat = (seconds * (5.0 + own * 3.0) + own * 40.0).sin();
                let high = (30.0 + own * 16.0 + beat * 5.0) * (0.4 + thick * 0.6);
                for step in 0..STEPS {
                    let up = step as f32 / (STEPS - 1) as f32;
                    let sway = (seconds * 6.0 + own * 30.0 - up * 3.0).sin() * up * 5.0;
                    let at = foot + Vec2::new(aside + sway, up * high);
                    let size = (17.0 * (1.0 - up).powf(0.7) + 1.5) * thick;
                    ball(at, size, shade.with_alpha(0.92));
                }
            }
        }
    }
    all
}

/// A ball in a good's colour, with a dark rim. The sheet's ball is white.
fn ball(town: &Town, art: &Art, good: GoodId, centre: Vec2, depth: f32, things: &mut Vec<Thing>) {
    let [r, g, b] = town.rules().adventure.goods[good].colour;
    let rim = Color::srgb(0.16, 0.1, 0.07);
    for (size, colour) in [(9.0, rim), (6.5, Color::srgb_u8(r, g, b))] {
        things.push(Thing {
            depth,
            front: [depth + 0.3; 2],
            centre,
            size: Vec2::splat(size),
            index: art.0.ball(),
            colour,
        });
    }
}

/// Along the ways to and from the chosen building, balls run as the goods do.
fn goods_on_the_way(
    world: &World,
    town: &Town,
    art: &Art,
    view: View,
    trips: &[Trip],
    seconds: f32,
    things: &mut Vec<Thing>,
) {
    const APART: f32 = 2.0;
    const TILES_A_SECOND: f32 = 2.0;
    // Over everything, so that nothing hides the way.
    const FRONT: f32 = 900.0;
    let goods = town.rules().adventure.goods.len() as f32;
    for trip in trips {
        let long = trip.path.len() as f32 - 1.0;
        // Counted from the chosen building, so that ways that join run as one.
        // Goods that share a way take turns.
        let turn = trip.flow.good as f32 / goods * APART;
        let start = match trip.arrives {
            true => long,
            false => 0.0,
        };
        let mut along = (seconds * TILES_A_SECOND + turn + start).rem_euclid(APART);
        while along <= long {
            let (i, part) = (along as usize, along.fract());
            let (a, b) = (trip.path[i], trip.path[(i + 1).min(trip.path.len() - 1)]);
            let between = |a: i32, b: i32| a as f32 + (b - a) as f32 * part + 0.5;
            let at = world.place(view, between(a.0, b.0), between(a.1, b.1));
            ball(town, art, trip.flow.good, at + Vec2::Y * 3.0, FRONT, things);
            along += APART;
        }
    }
}

/// Draws these in order, the first at the back. In a hilly town each is drawn as
/// two halves, which meet at the front corner.
fn things_mesh(things: &[Thing], sheet: &TextureAtlasLayout, hilly: bool) -> Mesh {
    let corners = things.len().max(1) * if hilly { 8 } else { 4 };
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
        let colour = thing.colour.to_linear().to_f32_array();
        let mut piece = |[x0, x1]: [f32; 2], [u0, u1]: [f32; 2], [z0, z1]: [f32; 2]| {
            positions.extend([
                [x0, low.y, z0],
                [x1, low.y, z1],
                [x1, high.y, z1],
                [x0, high.y, z0],
            ]);
            uvs.extend([[u0, b.y], [u1, b.y], [u1, a.y], [u0, a.y]]);
            colours.extend([colour; 4]);
        };
        if hilly {
            let (x, u) = (thing.centre.x, (a.x + b.x) / 2.0);
            let [side, middle] = thing.front;
            piece([low.x, x], [a.x, u], [side, middle]);
            piece([x, high.x], [u, b.x], [middle, side]);
        } else {
            piece([low.x, high.x], [a.x, b.x], [0.0; 2]);
        }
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

#[cfg(test)]
mod street_tests {
    use super::*;

    #[test]
    fn texture_upload_moves_the_pixels_and_preserves_uv_dimensions() {
        let mut source = crate::art::Canvas::new(UVec2::new(32, 16)).into_image();
        crate::art::add_smaller_copies(&mut source);
        let pixels = source.data.as_ref().unwrap().as_ptr();
        let uploaded = take_texture(&mut source);
        assert!(source.data.is_none());
        assert_eq!(uploaded.data.as_ref().unwrap().as_ptr(), pixels);
        assert_eq!(source.size(), uploaded.size());
        assert_eq!(uploaded.texture_descriptor.mip_level_count, 5);
    }

    #[test]
    fn crowded_badges_clear_arrows_without_moving_sideways() {
        let mut occupied = Vec::new();
        for x in [0.0, 4.0, -8.0, 100.0] {
            let mut badge = Badge {
                at: Vec2::new(x, 20.0),
                wide: 22.0,
                left: 1.0,
                colour: CHOSEN,
                direction: Some(Vec2::X),
            };
            let area = badge.place(&occupied);
            assert_eq!(badge.at.x, x);
            assert!(occupied.iter().all(|r| area.intersect(*r).is_empty()));
            if x == 100.0 {
                assert_eq!(badge.at.y, 20.0);
            }
            occupied.push(area);
        }
    }

    #[test]
    fn only_a_fort_in_front_of_a_gate_or_rank_fades() {
        let sprite = |depth, x| Thing {
            depth,
            front: [depth; 2],
            centre: Vec2::new(x, 0.0),
            size: Vec2::splat(64.0),
            index: 0,
            colour: Color::WHITE,
        };
        let mut things = [
            sprite(1.0, 0.0),
            sprite(2.0, 0.0),
            sprite(3.0, 0.0),
            sprite(3.0, 100.0),
            sprite(2.0, 200.0),
            sprite(3.0, 200.0),
        ];
        let combat = Combat {
            forts: vec![0, 2, 3, 5],
            gates: vec![1],
            ranks: vec![4],
            ..default()
        };
        combat.reveal(&mut things);
        assert_eq!(
            things.map(|thing| thing.colour.alpha() < 1.0),
            [false, false, true, false, false, true]
        );
    }

    #[test]
    fn river_bends_round_in_both_directions_without_moving_straight_banks() {
        for i in 0..4 {
            let mut wet = [false; 4];
            wet[i] = true;
            let d = bend(wet);
            assert_eq!(d, bend(wet.map(|w| !w)));
            assert!(d.length() < 0.5);
            assert_eq!(
                d.signum(),
                Vec2::new(
                    1.0 - 2.0 * CORNERS[i].0 as f32,
                    1.0 - 2.0 * CORNERS[i].1 as f32
                )
            );
            wet[(i + 1) % 4] = true;
            assert_eq!(bend(wet), Vec2::ZERO);
        }
    }

    #[test]
    fn ground_lighting_respects_imports_and_building_footprints() {
        let mut game = crate::games().remove(0);
        game.terrain[0].sprite.clear();
        let mut town = Town::new(game, 1).unwrap();
        crate::demo::run(&mut town, 150);
        // The first house stands at (18, 33), beside the road.
        assert!(matches!(town.cover((18, 33)), Some(Cover::Building(_))));
        assert_eq!(
            street_light(&town, Kind::Terrain(0), 18, 33, 0.9),
            [0.9, 0.9, 0.9, 1.0]
        );
        let shade = street_light(&town, Kind::Road, 18, 33, 1.0);
        assert!(shade[0] < shade[2] && shade[2] < 1.0);
        assert_eq!(street_light(&town, Kind::Road, 0, 0, 1.0), [1.0; 4]);
    }
}
