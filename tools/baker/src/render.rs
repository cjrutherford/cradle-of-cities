//! Renders models off screen, one sprite per quarter turn of the view.

use std::f32::consts::PI;
use std::path::Path;

use bevy::animation::graph::AnimationNodeIndex;
use bevy::app::PluginsState;
use bevy::asset::{LoadState, UnapprovedPathMode, embedded_asset};
use bevy::camera::{Exposure, RenderTarget, ScalingMode};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::gltf::Gltf;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, GlobalAmbientLight};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, VertexAttributeValues};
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
use crate::geometry::{self, Fit, Frame};
use crate::pack::{Look, Model, Walker};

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

#[derive(Clone, Copy)]
enum Surface {
    Building,
    Walker,
}

struct Clip {
    player: Entity,
    node: AnimationNodeIndex,
    seconds: f32,
}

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
        let (root, _) = self.load(&model.file)?;
        if model.cut > 0.0 {
            self.cut(root, model)?;
        }
        let points = self.points(root)?;
        let fit = geometry::fit(&points, model);
        self.place(root, &fit);
        self.paint(root, look, Surface::Building);
        let frame = geometry::frame(model.tiles, fit.height, px_per_tile);
        let mut turns = Vec::new();
        for turn in 0..4 {
            turns.push(self.shoot(look, &frame, turn, fit.height + model.tiles as f32)?);
        }
        self.app.world_mut().despawn(root);
        turns.try_into().map_err(|_| "expected four turns".into())
    }

    /// Frames for each heading in turn, and where the feet are in all of them,
    /// in finished pixels from the left and bottom.
    pub fn bake_walker(
        &mut self,
        walker: &Walker,
        look: &Look,
        px_per_tile: u32,
    ) -> Result<(Vec<Pixels>, [u32; 2]), String> {
        let (root, file) = self.load(&walker.file)?;
        let points = self.points(root)?;
        let fit = geometry::fit_height(&points, walker.height, walker.rotate);
        self.place(root, &fit);
        self.paint(root, look, Surface::Walker);
        let clip = self.start_clip(root, &file, walker.clip.as_deref())?;
        // Room for limbs to swing beyond the resting pose.
        let reach = (fit.reach * 1.4).max(fit.height * 0.7);
        let (frame, below) = geometry::walker_frame(reach, fit.height, px_per_tile);
        let mut sprites = Vec::new();
        for heading in 0..4 {
            for i in 0..walker.frames {
                self.pose(&clip, i as f32 / walker.frames as f32);
                let turn = geometry::heading_turn(heading);
                sprites.push(self.shoot(look, &frame, turn, fit.height + reach)?);
            }
        }
        self.app.world_mut().despawn(root);
        Ok((sprites, [frame.px[0] / 2, below]))
    }

    fn place(&mut self, root: Entity, fit: &Fit) {
        self.app.world_mut().entity_mut(root).insert(Transform {
            translation: fit.translation,
            rotation: fit.rotation,
            scale: Vec3::splat(fit.scale),
        });
    }

    fn load(&mut self, file: &str) -> Result<(Entity, Handle<Gltf>), String> {
        let gltf: Handle<Gltf> = self
            .app
            .world()
            .resource::<AssetServer>()
            .load(file.to_owned());
        self.app.world_mut().resource_mut::<Ready>().0 = false;
        let mut root = None;
        for _ in 0..PATIENCE {
            self.app.update();
            let world = self.app.world_mut();
            let state = world.resource::<AssetServer>().load_state(&gltf);
            if let LoadState::Failed(error) = state {
                return Err(format!("cannot load {file}: {error}"));
            }
            if root.is_none()
                && let Some(loaded) = world.resource::<Assets<Gltf>>().get(&gltf)
            {
                let scene = loaded.default_scene.as_ref().or(loaded.scenes.first());
                let scene = scene.cloned().ok_or(format!("{file} has no scene"))?;
                root = Some(world.spawn(WorldAssetRoot(scene)).id());
            }
            if let Some(root) = root
                && world.resource::<Ready>().0
            {
                // One more update settles the transforms.
                self.app.update();
                return Ok((root, gltf));
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Err(format!("gave up loading {file}"))
    }

    fn start_clip(
        &mut self,
        root: Entity,
        file: &Handle<Gltf>,
        name: Option<&str>,
    ) -> Result<Clip, String> {
        let world = self.app.world_mut();
        let gltf = world.resource::<Assets<Gltf>>().get(file);
        let gltf = gltf.ok_or("the file was unloaded")?;
        let clip = match name {
            Some(name) => gltf.named_animations.get(name).cloned(),
            None if gltf.animations.len() == 1 => Some(gltf.animations[0].clone()),
            None => None,
        };
        let clip = clip.ok_or_else(|| {
            let mut names: Vec<_> = gltf.named_animations.keys().map(|n| &**n).collect();
            names.sort_unstable();
            format!("set \"clip\" to one of its animations: {names:?}")
        })?;
        let seconds = world
            .resource::<Assets<AnimationClip>>()
            .get(&clip)
            .map_or(0.0, AnimationClip::duration);
        let (graph, node) = AnimationGraph::from_clip(clip);
        let graph = world.resource_mut::<Assets<AnimationGraph>>().add(graph);
        let player = self
            .family(root)
            .into_iter()
            .find(|&e| self.app.world().get::<AnimationPlayer>(e).is_some())
            .ok_or("the model has nothing to animate")?;
        let world = self.app.world_mut();
        world.entity_mut(player).insert(AnimationGraphHandle(graph));
        Ok(Clip {
            player,
            node,
            seconds,
        })
    }

    /// Hold the model at one moment of its clip.
    fn pose(&mut self, clip: &Clip, share: f32) {
        let world = self.app.world_mut();
        if let Some(mut player) = world.get_mut::<AnimationPlayer>(clip.player) {
            player
                .play(clip.node)
                .set_speed(0.0)
                .set_seek_time(clip.seconds * share);
        }
    }

    /// The entity and everything below it.
    fn family(&self, root: Entity) -> Vec<Entity> {
        let mut found = vec![root];
        let mut next = 0;
        while let Some(&e) = found.get(next) {
            if let Some(children) = self.app.world().get::<Children>(e) {
                found.extend(children.iter());
            }
            next += 1;
        }
        found
    }

    fn parts(&self, root: Entity) -> Vec<Entity> {
        let mut parts = self.family(root);
        parts.retain(|&e| self.app.world().get::<Mesh3d>(e).is_some());
        parts
    }

    fn cut(&mut self, root: Entity, model: &Model) -> Result<(), String> {
        let mut points = self.points(root)?;
        let [part] = self.parts(root)[..] else {
            return Err("only a model in one piece can be cut".into());
        };
        let world = self.app.world_mut();
        let place = world.get::<GlobalTransform>(part).copied();
        let back = place.unwrap_or_default().to_matrix().inverse();
        let Some(id) = world.get::<Mesh3d>(part).map(|m| m.0.id()) else {
            return Ok(());
        };
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut mesh = meshes.get_mut(id).ok_or("the model has no mesh")?;
        let corners: Vec<u32> = match mesh.indices() {
            Some(indices) => indices.iter().map(|i| i as u32).collect(),
            None => (0..points.len() as u32).collect(),
        };
        let triangles = corners.as_chunks::<3>().0;
        let kept = geometry::cut(&mut points, triangles, model);
        let points: Vec<[f32; 3]> = points
            .iter()
            .map(|&p| back.transform_point3(p).to_array())
            .collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
        mesh.insert_indices(Indices::U32(kept.into_flattened()));
        Ok(())
    }

    /// Every vertex as it stands before animation.
    fn points(&self, root: Entity) -> Result<Vec<Vec3>, String> {
        let world = self.app.world();
        let meshes = world.resource::<Assets<Mesh>>();
        let place = |e| {
            let at = world.get::<GlobalTransform>(e).copied();
            at.unwrap_or_default().to_matrix()
        };
        let mut points = Vec::new();
        for part in self.parts(root) {
            let mesh = world.get::<Mesh3d>(part).and_then(|m| meshes.get(&m.0));
            let Some(mesh) = mesh else { continue };
            let Some(VertexAttributeValues::Float32x3(at)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                continue;
            };
            let bones = world.get::<SkinnedMesh>(part).and_then(|skin| {
                let binds = world.resource::<Assets<SkinnedMeshInverseBindposes>>();
                let binds = binds.get(&skin.inverse_bindposes)?;
                let bones = skin.joints.iter().zip(binds.iter());
                Some(bones.map(|(&j, &b)| place(j) * b).collect::<Vec<Mat4>>())
            });
            let skin = (
                bones,
                mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
                mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
            );
            if let (
                Some(bones),
                Some(VertexAttributeValues::Uint16x4(joints)),
                Some(VertexAttributeValues::Float32x4(weights)),
            ) = skin
            {
                for ((&p, joints), weights) in at.iter().zip(joints).zip(weights) {
                    let pulls = joints.iter().zip(weights).filter(|(_, w)| **w > 0.0);
                    points.push(
                        pulls
                            .filter_map(|(&j, &w)| {
                                Some(bones.get(usize::from(j))?.transform_point3(p.into()) * w)
                            })
                            .sum(),
                    );
                }
            } else {
                let place = place(part);
                points.extend(at.iter().map(|&p| place.transform_point3(p.into())));
            }
        }
        if points.len() < 3 {
            return Err("the model has no triangles".into());
        }
        Ok(points)
    }

    fn paint(&mut self, root: Entity, look: &Look, surface: Surface) {
        let linear = |c| colour(c).to_linear().to_vec4();
        // Strokes are fixed in space, so they would crawl over a moving walker.
        let (strokes, shade) = match surface {
            Surface::Building => (look.strokes, 0.35),
            Surface::Walker => (0.0, 0.08),
        };
        for part in self.parts(root) {
            let world = self.app.world();
            let old = world.get::<MeshMaterial3d<StandardMaterial>>(part);
            let base = old.and_then(|m| world.resource::<Assets<StandardMaterial>>().get(&m.0));
            let mesh = world.get::<Mesh3d>(part).map(|m| &m.0);
            let tinted = mesh
                .and_then(|m| world.resource::<Assets<Mesh>>().get(m))
                .is_some_and(|m| m.contains_attribute(Mesh::ATTRIBUTE_COLOR));
            let base = base.cloned().unwrap_or_default();
            let plain = matches!(surface, Surface::Building)
                && !tinted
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
                        how: Vec4::new(strokes, f32::from(u8::from(plain)), shade, 9.0),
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
        if pixels.coverage() < 0.02 {
            return Err(format!("turn {turn} came out almost empty"));
        }
        Ok(pixels)
    }
}
