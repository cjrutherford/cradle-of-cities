//! M0 spike: can Bevy draw a busy isometric city on every platform we want?

mod art;
mod bench;
mod iso;

use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::input::touch::Touches;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{PresentMode, PrimaryWindow};
use bevy::winit::WinitSettings;

use bench::Bench;
use iso::{TILE_H, TILE_W, View};
use sim::{City, Ground, TICKS_PER_SECOND, TILE};

const MAP_SIZE: i32 = 128;
const WALKERS: usize = 1_500;
const SEED: u64 = 2026;
/// Side of the turn button in the bottom right corner, in logical pixels.
const TURN_BUTTON: f32 = 88.0;

#[derive(Resource)]
struct Town(City);

#[derive(Resource)]
struct Turns(u8);

#[derive(Resource)]
struct Art(art::Sheet);

/// Where the player is looking. Kept apart from the Bevy camera entity.
#[derive(Resource)]
pub struct Camera {
    centre: Vec2,
    /// World pixels per logical screen pixel.
    scale: f32,
    pub show_all: bool,
}

/// Time spent inside `City::step`.
#[derive(Resource, Default)]
pub struct SimCost {
    seconds: f64,
    ticks: u32,
}

impl SimCost {
    pub fn mean_us(&self) -> f64 {
        self.seconds * 1e6 / f64::from(self.ticks.max(1))
    }
}

/// Desktop only: `--shot FILE` saves a picture, checks it and exits.
#[derive(Resource)]
struct Shot(String);

#[derive(Component)]
struct GroundMesh;
#[derive(Component)]
struct BuildingSprite(usize);
#[derive(Component)]
struct WalkerSprite(usize);
#[derive(Component)]
struct Hud;

#[bevy_main]
pub fn main() {
    let args: Vec<String> = std::env::args().collect();
    let after = |flag: &str| {
        let at = args.iter().position(|a| a == flag)?;
        args.get(at + 1).cloned()
    };
    let window = Window {
        title: "Jank City Builder (M0)".into(),
        canvas: Some("#game".into()),
        fit_canvas_to_parent: true,
        // Uncapped shows how much room is left; phones and browsers cap anyway.
        present_mode: match args.iter().any(|a| a == "--uncapped") {
            true => PresentMode::AutoNoVsync,
            false => PresentMode::AutoVsync,
        },
        ..default()
    };

    let art = match after("--art").map(|prefix| baked_art(&prefix)) {
        None => art::Sheet::placeholders(),
        Some(Ok(sheet)) => sheet,
        Some(Err(problem)) => {
            eprintln!("--art: {problem}");
            std::process::exit(1);
        }
    };

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    }))
    .insert_resource(WinitSettings::continuous())
    .insert_resource(ClearColor(Color::srgb(0.20, 0.38, 0.48)))
    .insert_resource(Time::<Fixed>::from_hz(f64::from(TICKS_PER_SECOND)))
    .insert_resource(Town(City::generate(MAP_SIZE, WALKERS, SEED)))
    .insert_resource(Art(art))
    .insert_resource(Turns(
        after("--turn").and_then(|t| t.parse().ok()).unwrap_or(0),
    ))
    .insert_resource(Camera {
        centre: Vec2::new(0.0, -(MAP_SIZE as f32) * TILE_H / 2.0),
        scale: after("--zoom").and_then(|z| z.parse().ok()).unwrap_or(1.0),
        show_all: false,
    })
    .init_resource::<SimCost>()
    .init_resource::<Bench>()
    .add_systems(Startup, (check_simulation, setup))
    .add_systems(FixedUpdate, step_town)
    .add_systems(
        Update,
        (
            control,
            draw_ground.run_if(resource_changed::<Turns>),
            place_buildings.run_if(resource_changed::<Turns>),
            place_walkers,
            place_camera,
            write_hud,
        )
            .chain(),
    );
    match after("--shot") {
        Some(path) => app
            .insert_resource(Shot(path))
            .add_systems(Update, take_shot),
        None => app.add_systems(Update, bench::run.before(place_camera)),
    };
    app.run();
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    main();
}

/// Desktop only: `--art PREFIX` uses the baker's PREFIX.json and PREFIX.png.
fn baked_art(prefix: &str) -> Result<art::Sheet, String> {
    let read = |ending: &str| {
        let path = format!("{prefix}.{ending}");
        std::fs::read(&path).map_err(|e| format!("{path}: {e}"))
    };
    let list = String::from_utf8(read("json")?).map_err(|e| e.to_string())?;
    art::Sheet::placeholders().with_baked(&list, &read("png")?)
}

fn check_simulation() {
    let got = sim::reference_checksum();
    match got == sim::REFERENCE_CHECKSUM {
        true => info!("CHECKSUM ok {got:#018x}"),
        false => error!("CHECKSUM MISMATCH {got:#018x}"),
    }
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    town: Res<Town>,
    art: Res<Art>,
) {
    let image = images.add(art.0.image.clone());
    let layout = layouts.add(art.0.layout.clone());
    commands.spawn((Camera2d, Msaa::Off));

    let sprite = |index: usize, color: Color| Sprite {
        color,
        ..Sprite::from_atlas_image(
            image.clone(),
            TextureAtlas {
                layout: layout.clone(),
                index,
            },
        )
    };
    for i in 0..town.0.buildings.len() {
        let tint = 0.88 + (i % 5) as f32 * 0.03;
        commands.spawn((BuildingSprite(i), sprite(0, Color::srgb(tint, tint, tint))));
    }
    let tunics = [
        Color::srgb(1.0, 1.0, 1.0),
        Color::srgb(0.95, 0.55, 0.45),
        Color::srgb(0.50, 0.70, 0.95),
        Color::srgb(0.95, 0.85, 0.45),
    ];
    for i in 0..town.0.walkers.len() {
        let look = art.0.walker(i);
        let tint = match look.tint {
            true => tunics[i % tunics.len()],
            false => Color::WHITE,
        };
        let sprite = Sprite {
            custom_size: Some(look.size),
            ..sprite(0, tint)
        };
        commands.spawn((WalkerSprite(i), sprite));
    }
    info!(
        "TOWN {MAP_SIZE}x{MAP_SIZE} buildings={} walkers={}",
        town.0.buildings.len(),
        town.0.walkers.len()
    );

    commands.spawn((
        Hud,
        Text::default(),
        TextFont::from_font_size(14.0),
        Node {
            position_type: PositionType::Absolute,
            top: px(44),
            left: px(12),
            padding: UiRect::all(px(8)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(12),
            bottom: px(12),
            width: px(TURN_BUTTON - 12.0),
            height: px(TURN_BUTTON - 12.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
        children![(Text::new("Turn"), TextFont::from_font_size(18.0))],
    ));
}

fn step_town(mut town: ResMut<Town>, mut cost: ResMut<SimCost>) {
    let start = Instant::now();
    town.0.step();
    cost.seconds += start.elapsed().as_secs_f64();
    cost.ticks += 1;
}

fn view(turns: &Turns) -> View {
    View {
        turns: turns.0,
        map_size: MAP_SIZE as f32,
    }
}

/// One mesh for the whole map, rebuilt only when the view turns.
fn draw_ground(
    mut commands: Commands,
    old: Query<Entity, With<GroundMesh>>,
    town: Res<Town>,
    turns: Res<Turns>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    old.iter().for_each(|e| commands.entity(e).despawn());
    let view = view(&turns);
    let tiles = (MAP_SIZE * MAP_SIZE) as usize;
    let mut positions = Vec::with_capacity(tiles * 4);
    let mut uvs = Vec::with_capacity(tiles * 4);
    let mut indices = Vec::with_capacity(tiles * 6);
    for y in 0..MAP_SIZE {
        for x in 0..MAP_SIZE {
            let (u0, u1) = art::ground_u(match town.0.ground(x, y) {
                Some(Ground::Road) => 2,
                Some(Ground::Meadow) => 1,
                _ => 0,
            });
            let first = positions.len() as u32;
            for (cx, cy) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                let p = view.project((x + cx) as f32, (y + cy) as f32);
                positions.push([p.x, p.y, 0.0]);
                uvs.push([if cx == 0 { u0 } else { u1 }, cy as f32]);
            }
            indices.extend([0, 3, 2, 0, 2, 1].map(|i| first + i));
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices));
    commands.spawn((
        GroundMesh,
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(materials.add(images.add(art::ground_atlas()))),
    ));
}

fn place_buildings(
    town: Res<Town>,
    art: Res<Art>,
    turns: Res<Turns>,
    mut sprites: Query<(&BuildingSprite, &mut Sprite, &mut Transform)>,
) {
    let view = view(&turns);
    for (id, mut sprite, mut transform) in &mut sprites {
        let b = town.0.buildings[id.0];
        let (index, size) = art.0.building(b.size, id.0).turn(turns.0);
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = index;
        }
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
    town: Res<Town>,
    art: Res<Art>,
    turns: Res<Turns>,
    fixed: Res<Time<Fixed>>,
    mut sprites: Query<(&WalkerSprite, &mut Sprite, &mut Transform)>,
) {
    let view = view(&turns);
    let t = fixed.overstep_fraction();
    let between = |a: i32, b: i32| (a as f32 + (b - a) as f32 * t) / TILE as f32;
    for (id, mut sprite, mut transform) in &mut sprites {
        let w = town.0.walkers[id.0];
        let (x, y) = (between(w.prev_x, w.x), between(w.prev_y, w.y));
        let look = art.0.walker(id.0);
        let (dx, dy) = w.dir.delta();
        // A different starting step for each, so that crowds do not march.
        let along = x * dx as f32 + y * dy as f32 + id.0 as f32 * 0.37;
        let index = look.frame(w.dir as usize + usize::from(turns.0), along);
        if let Some(atlas) = &mut sprite.texture_atlas
            && atlas.index != index
        {
            atlas.index = index;
        }
        let feet = view.project(x, y);
        transform.translation = (feet + look.lift).extend(1.0 + view.depth(x, y));
    }
}

/// Drag to pan, pinch or scroll to zoom, tap the button or press R to turn.
fn control(
    mut camera: ResMut<Camera>,
    mut turns: ResMut<Turns>,
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    touches: Res<Touches>,
) {
    let on_button =
        |p: Vec2| p.x > window.width() - TURN_BUTTON && p.y > window.height() - TURN_BUTTON;
    let clicked =
        mouse.just_pressed(MouseButton::Left) && window.cursor_position().is_some_and(on_button);
    let tapped = touches.iter_just_pressed().any(|t| on_button(t.position()));
    if clicked || tapped || keys.just_pressed(KeyCode::KeyR) {
        turns.0 = (turns.0 + 1) % 4;
        // Keep looking at the same place after the turn.
        let (a, b) = (
            camera.centre.x / (TILE_W / 2.0),
            -camera.centre.y / (TILE_H / 2.0),
        );
        let (x, y) = ((a + b) / 2.0, (b - a) / 2.0);
        camera.centre = View {
            turns: 1,
            map_size: MAP_SIZE as f32,
        }
        .project(x, y);
    }

    let mut pan = Vec2::ZERO;
    let mut zoom = 1.0;
    if mouse.pressed(MouseButton::Left) {
        pan += motion.delta;
    }
    let fingers: Vec<_> = touches.iter().collect();
    match fingers[..] {
        [one] => pan += one.delta(),
        [a, b] => {
            pan += (a.delta() + b.delta()) / 2.0;
            let before = a.previous_position().distance(b.previous_position());
            let now = a.position().distance(b.position());
            if before > 1.0 && now > 1.0 {
                zoom = before / now;
            }
        }
        _ => {}
    }
    let lines = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 100.0,
    };
    zoom *= 0.88_f32.powf(lines);
    if pan != Vec2::ZERO || zoom != 1.0 {
        let scale = camera.scale;
        camera.centre += Vec2::new(-pan.x, pan.y) * scale;
        camera.scale = (scale * zoom).clamp(0.4, 12.0);
    }
}

fn place_camera(
    camera: Res<Camera>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut target: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let (transform, projection) = &mut *target;
    let (centre, scale) = if camera.show_all {
        let map = Vec2::new(TILE_W, TILE_H) * MAP_SIZE as f32;
        let fit = map / window.size().max(Vec2::ONE);
        (Vec2::new(0.0, -map.y / 2.0), fit.max_element() * 1.02)
    } else {
        (camera.centre, camera.scale)
    };
    transform.translation = centre.extend(transform.translation.z);
    if let Projection::Orthographic(ortho) = &mut **projection {
        ortho.scale = scale;
    }
}

fn write_hud(
    time: Res<Time<Real>>,
    bench: Res<Bench>,
    mut hud: Single<&mut Text, With<Hud>>,
    mut window: Local<(f32, u32)>,
) {
    window.0 += time.delta_secs();
    window.1 += 1;
    if window.0 < 0.5 {
        return;
    }
    let fps = window.1 as f32 / window.0;
    *window = (0.0, 0);
    let state = if bench.finished() {
        "done"
    } else {
        "measuring..."
    };
    hud.0 = format!("{fps:.0} fps  {WALKERS} walkers  {state}\n{}", bench.report);
}

fn take_shot(mut commands: Commands, shot: Res<Shot>, mut frame: Local<u32>) {
    *frame += 1;
    if *frame != 90 {
        return;
    }
    let path = shot.0.clone();
    commands.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            exit.write(match save_and_check(&captured.image, &path) {
                Ok(colours) => {
                    info!("SHOT ok {path} colours={colours}");
                    AppExit::Success
                }
                Err(problem) => {
                    error!("SHOT FAILED {problem}");
                    AppExit::error()
                }
            });
        },
    );
}

/// QuickRTS once called rendering done while drawing a flat fill. Never again:
/// a city has many colours, and no single one covers the screen.
fn save_and_check(image: &Image, path: &str) -> Result<usize, String> {
    let picture = image
        .clone()
        .try_into_dynamic()
        .map_err(|e| e.to_string())?
        .to_rgb8();
    picture.save(path).map_err(|e| e.to_string())?;
    let mut counts = std::collections::HashMap::new();
    for pixel in picture.pixels() {
        *counts.entry(pixel.0).or_insert(0_usize) += 1;
    }
    let total = picture.pixels().len();
    let commonest = counts.values().max().copied().unwrap_or(0);
    if counts.len() < 40 || commonest * 2 > total {
        return Err(format!(
            "{} colours, commonest {commonest}/{total}",
            counts.len()
        ));
    }
    Ok(counts.len())
}
