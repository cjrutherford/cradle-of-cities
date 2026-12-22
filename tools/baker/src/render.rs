//! Renders models off screen, one sprite per quarter turn of the view.

use std::f32::consts::PI;
use std::path::Path;

use bevy::app::PluginsState;
use bevy::asset::{UnapprovedPathMode, embedded_asset};
use bevy::camera::{Exposure, RenderTarget, ScalingMode};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, GlobalAmbientLight};
use bevy::mesh::VertexAttributeValues;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::render_resource::{AsBindGroup, ShaderType, TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::shader::ShaderRef;
use bevy::tasks::tick_global_task_pools_on_main_thread;
use bevy::window::ExitCondition;
use bevy::world_serialization::WorldInstanceReady;

use crate::finish::Pixels;
use crate::geometry::{self, Frame};
use crate::pack::{Look, Model};

/// Renders are this many times larger than the finished sprite, each way.
pub const OVERSAMPLE: u32 = 4;
/// Loading or drawing one model must not take more updates than this.
const PATIENCE: usize = 20_000;

type Painted = ExtendedMaterial<StandardMaterial, Paint>;

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct Paint {
    #[uniform(100)]
    values: PaintValues,
}

#[derive(ShaderType, Clone)]
struct PaintValues {
    roof: Vec4,
    wall: Vec4,
    stone: Vec4,
    how: Vec4,
}

impl MaterialExtension for Paint {
    fn fragment_shader() -> ShaderRef {
        "embedded://baker/paint.wesl".into()
    }
}

#[derive(Resource, Default)]
struct Ready(bool);

#[derive(Resource, Default)]
struct Shot(Option<Image>);

pub struct Studio {
    app: App,
}

fn colour([r, g, b]: [f32; 3]) -> Color {
    Color::srgb(r, g, b)
}

impl Studio {
    /// `folder` is where model paths start from.
    pub fn new(folder: &Path) -> Self {
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .set(RenderPlugin {
                    synchronous_pipeline_compilation: true,
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: folder.to_string_lossy().into_owned(),
                    unapproved_path_mode: UnapprovedPathMode::Allow,
                    ..default()
                }),
        );
        embedded_asset!(app, "paint.wesl");
        app.add_plugins(MaterialPlugin::<Painted>::default())
            .insert_resource(DirectionalLightShadowMap { size: 4096 })
            .init_resource::<Ready>()
            .init_resource::<Shot>()
            .add_observer(|_: On<WorldInstanceReady>, mut ready: ResMut<Ready>| ready.0 = true)
            .add_observer(|shot: On<ScreenshotCaptured>, mut to: ResMut<Shot>| {
                to.0 = Some(shot.image.clone());
            });
        while app.plugins_state() == PluginsState::Adding {
            tick_global_task_pools_on_main_thread();
        }
        app.finish();
        app.cleanup();
        Self { app }
    }

    pub fn bake(
        &mut self,
        model: &Model,
        look: &Look,
        px_per_tile: u32,
    ) -> Result<[Pixels; 4], String> {
        let root = self.load(&model.file)?;
        let points = self.points(root);
        if points.len() < 3 {
            return Err("the model has no triangles".into());
        }
        let fit = geometry::fit(
            &points,
            model.tiles,
            model.fill,
            model.rotate,
            model.straighten,
        );
        *self.app.world_mut().get_mut::<Transform>(root).unwrap() = Transform {
            translation: fit.translation,
            rotation: fit.rotation,
            scale: Vec3::splat(fit.scale),
        };
        self.paint(root, look, fit.height);
        let frame = geometry::frame(model.tiles, fit.height, px_per_tile);
        let mut turns = Vec::new();
        for turn in 0..4 {
            turns.push(self.shoot(look, &frame, turn, fit.height + model.tiles as f32)?);
        }
        self.app.world_mut().despawn(root);
        turns.try_into().map_err(|_| "expected four turns".into())
    }

    fn load(&mut self, file: &str) -> Result<Entity, String> {
        self.app.world_mut().resource_mut::<Ready>().0 = false;
        let path = GltfAssetLabel::Scene(0).from_asset(file.to_owned());
        let scene = self.app.world().resource::<AssetServer>().load(path);
        let root = self
            .app
            .world_mut()
            .spawn(WorldAssetRoot(scene.clone()))
            .id();
        for _ in 0..PATIENCE {
            self.app.update();
            let world = self.app.world();
            if let Some(error) = world.resource::<AssetServer>().get_load_state(&scene)
                && error.is_failed()
            {
                return Err(format!("cannot load {file}: {error:?}"));
            }
            if world.resource::<Ready>().0 {
                // One more update settles the transforms.
                self.app.update();
                return Ok(root);
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Err(format!("gave up loading {file}"))
    }

    fn parts(&self, root: Entity) -> Vec<Entity> {
        let world = self.app.world();
        let mut found = Vec::new();
        let mut open = vec![root];
        while let Some(e) = open.pop() {
            if world.get::<Mesh3d>(e).is_some() {
                found.push(e);
            }
            if let Some(children) = world.get::<Children>(e) {
                open.extend(children.iter());
            }
        }
        found
    }

    /// Every vertex, in the model's own space.
    fn points(&self, root: Entity) -> Vec<Vec3> {
        let world = self.app.world();
        let meshes = world.resource::<Assets<Mesh>>();
        let mut points = Vec::new();
        for part in self.parts(root) {
            let to_model = world
                .get::<GlobalTransform>(part)
                .copied()
                .unwrap_or_default();
            let mesh = world.get::<Mesh3d>(part).and_then(|m| meshes.get(&m.0));
            if let Some(VertexAttributeValues::Float32x3(v)) =
                mesh.and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
            {
                points.extend(v.iter().map(|&p| to_model.transform_point(Vec3::from(p))));
            }
        }
        points
    }

    fn paint(&mut self, root: Entity, look: &Look, height: f32) {
        let linear = |c| colour(c).to_linear().to_vec4();
        for part in self.parts(root) {
            let world = self.app.world();
            let old = world.get::<MeshMaterial3d<StandardMaterial>>(part);
            let base = old.and_then(|m| world.resource::<Assets<StandardMaterial>>().get(&m.0));
            let mesh = world.get::<Mesh3d>(part).map(|m| &m.0);
            let tinted = mesh
                .and_then(|m| world.resource::<Assets<Mesh>>().get(m))
                .is_some_and(|m| m.contains_attribute(Mesh::ATTRIBUTE_COLOR));
            let base = base.cloned().unwrap_or_default();
            let plain = !tinted
                && base.base_color_texture.is_none()
                && base.base_color == StandardMaterial::default().base_color;
            let material = Painted {
                base: StandardMaterial {
                    perceptual_roughness: 1.0,
                    metallic: 0.0,
                    reflectance: 0.0,
                    double_sided: true,
                    cull_mode: None,
                    ..base
                },
                extension: Paint {
                    values: PaintValues {
                        roof: linear(look.roof),
                        wall: linear(look.wall),
                        stone: linear(look.stone),
                        how: Vec4::new(look.strokes, f32::from(u8::from(plain)), height, 9.0),
                    },
                },
            };
            let world = self.app.world_mut();
            let material = world.resource_mut::<Assets<Painted>>().add(material);
            world
                .entity_mut(part)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert(MeshMaterial3d(material));
        }
    }

    /// The model stays still; the camera and the sun go round it together, so the
    /// light always comes from the same side of the screen.
    fn shoot(
        &mut self,
        look: &Look,
        frame: &Frame,
        turn: u8,
        reach: f32,
    ) -> Result<Pixels, String> {
        let [w, h] = frame.px.map(|n| n * OVERSAMPLE);
        let back = Transform::from_rotation(geometry::turn(turn).inverse());
        let camera =
            Transform::from_translation(frame.centre + geometry::to_camera() * reach * 4.0)
                .looking_to(-geometry::to_camera(), Vec3::Y);
        let [right, up, near] = look.sun_from;
        let sun = geometry::screen_right() * right
            + geometry::screen_up() * up
            + geometry::to_camera() * near;
        let world = self.app.world_mut();
        world.insert_resource(GlobalAmbientLight {
            color: colour(look.sky),
            brightness: 1.2 * look.sky_strength,
            ..default()
        });
        let mut image = Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None);
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        let image = world.resource_mut::<Assets<Image>>().add(image);
        // At this exposure a strength of 1 shows a fully lit surface in its own colour.
        let camera = world
            .spawn((
                Camera3d::default(),
                Camera {
                    clear_color: Color::NONE.into(),
                    ..default()
                },
                RenderTarget::Image(image.clone().into()),
                Tonemapping::None,
                DebandDither::Disabled,
                Exposure { ev100: 0.0 },
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::Fixed {
                        width: frame.world.x,
                        height: frame.world.y,
                    },
                    near: 0.0,
                    far: reach * 8.0,
                    ..OrthographicProjection::default_3d()
                }),
                back * camera,
            ))
            .id();
        let sun = world
            .spawn((
                DirectionalLight {
                    color: colour(look.sun),
                    illuminance: 1.2 * PI * look.sun_strength,
                    shadow_maps_enabled: true,
                    ..default()
                },
                CascadeShadowConfigBuilder {
                    num_cascades: 1,
                    minimum_distance: 0.0,
                    maximum_distance: reach * 8.0,
                    ..default()
                }
                .build(),
                back * Transform::default().looking_to(-sun, Vec3::Y),
            ))
            .id();
        // The first frames upload meshes, textures and shaders.
        for _ in 0..4 {
            self.app.update();
        }
        self.app.world_mut().resource_mut::<Shot>().0 = None;
        self.app.world_mut().spawn(Screenshot::image(image));
        let mut taken = None;
        for _ in 0..PATIENCE {
            self.app.update();
            taken = self.app.world_mut().resource_mut::<Shot>().0.take();
            if taken.is_some() {
                break;
            }
        }
        self.app.world_mut().despawn(camera);
        self.app.world_mut().despawn(sun);
        let bytes = taken
            .and_then(|i| i.data)
            .ok_or("no picture came back from the renderer")?;
        let pixels = Pixels::from_srgb(w as usize, h as usize, &bytes);
        if pixels.coverage() < 0.05 {
            return Err(format!("turn {turn} came out almost empty"));
        }
        Ok(pixels)
    }
}
