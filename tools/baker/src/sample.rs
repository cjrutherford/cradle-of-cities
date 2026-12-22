//! Stand-in models, so that the baker can be tested without the model generator:
//! a workshop in one uncoloured mesh, and a coloured, skinned, walking figure.

use std::f32::consts::TAU;

use bevy::math::{Mat4, Quat, Vec3};
use serde_json::{Value, json};

#[derive(Default)]
struct Shape {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    colours: Vec<[f32; 3]>,
    bones: Vec<u8>,
}

impl Shape {
    fn face(&mut self, corners: &[Vec3]) {
        let normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize();
        for i in 1..corners.len() - 1 {
            self.points.extend([corners[0], corners[i], corners[i + 1]]);
            self.normals.extend([normal; 3]);
        }
    }

    fn block(&mut self, min: [f32; 3], max: [f32; 3]) {
        let at = |i: usize| {
            let pick = |axis: usize| {
                if i >> axis & 1 == 1 {
                    max[axis]
                } else {
                    min[axis]
                }
            };
            Vec3::new(pick(0), pick(1), pick(2))
        };
        for side in [
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 1, 5, 4],
            [2, 6, 7, 3],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ] {
            self.face(&side.map(at));
        }
    }

    /// A gable roof whose ridge runs along x.
    fn roof(&mut self, [x0, x1]: [f32; 2], [z0, z1]: [f32; 2], eaves: f32, ridge: f32) {
        let v = Vec3::new;
        let z = f32::midpoint(z0, z1);
        self.face(&[
            v(x0, eaves, z1),
            v(x1, eaves, z1),
            v(x1, ridge, z),
            v(x0, ridge, z),
        ]);
        self.face(&[
            v(x1, eaves, z0),
            v(x0, eaves, z0),
            v(x0, ridge, z),
            v(x1, ridge, z),
        ]);
        self.face(&[v(x1, eaves, z1), v(x1, eaves, z0), v(x1, ridge, z)]);
        self.face(&[v(x0, eaves, z0), v(x0, eaves, z1), v(x0, ridge, z)]);
        self.face(&[
            v(x0, eaves, z0),
            v(x1, eaves, z0),
            v(x1, eaves, z1),
            v(x0, eaves, z1),
        ]);
    }

    /// A closed shape with its outline given as (radius, height), bottom to top.
    fn lathe(&mut self, x: f32, z: f32, outline: &[(f32, f32)]) {
        const SIDES: usize = 14;
        let at = |i: usize, (r, y): (f32, f32)| {
            let (s, c) = (TAU * i as f32 / SIDES as f32).sin_cos();
            Vec3::new(x + s * r, y, z + c * r)
        };
        for pair in outline.windows(2) {
            for i in 0..SIDES {
                let ring = [at(i, pair[0]), at(i + 1, pair[0]), at(i + 1, pair[1])];
                if pair[0].0 > 0.0 {
                    self.face(&ring);
                }
                if pair[1].0 > 0.0 {
                    self.face(&[ring[0], ring[2], at(i, pair[1])]);
                }
            }
        }
    }

    /// Give everything added since the last call a colour and a bone.
    fn belongs_to(&mut self, bone: u8, colour: [f32; 3]) {
        self.colours.resize(self.points.len(), colour);
        self.bones.resize(self.points.len(), bone);
    }
}

pub fn workshop() -> Vec<u8> {
    let mut s = Shape::default();
    s.block([-1.0, 0.0, -1.0], [1.0, 0.06, 1.0]); // paving
    s.block([-0.85, 0.06, -0.85], [0.85, 0.85, 0.1]); // hall
    s.roof([-0.95, 0.95], [-0.95, 0.2], 0.85, 1.25);
    s.block([-0.85, 0.06, 0.1], [-0.25, 0.6, 0.8]); // side room
    s.block([-0.9, 0.6, 0.1], [-0.2, 0.68, 0.86]);
    for x in [0.05, 0.4, 0.75] {
        s.lathe(x, 0.5, &[(0.05, 0.06), (0.05, 0.62)]); // porch posts
    }
    s.block([-0.05, 0.62, 0.1], [0.85, 0.7, 0.6]);
    s.block([0.3, 0.06, 0.1], [0.55, 0.5, 0.13]); // door
    for (x, z) in [(0.2, 0.85), (0.42, 0.82), (0.8, 0.85)] {
        s.lathe(
            x,
            z,
            &[(0.05, 0.06), (0.09, 0.16), (0.06, 0.24), (0.0, 0.24)],
        ); // pots
    }
    let mut file = Glb::default();
    let points = file.vectors(&s.points);
    let normals = file.vectors(&s.normals);
    file.finish(json!({
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": points, "NORMAL": normals },
        }] }],
    }))
}

/// Bones, with the point each one swings about and how far, in radians.
const BONES: [([f32; 3], f32); 5] = [
    ([0.0, 0.0, 0.0], 0.0),
    ([0.11, 0.75, 0.0], 0.55),
    ([-0.11, 0.75, 0.0], -0.55),
    ([0.27, 1.32, 0.0], -0.5),
    ([-0.27, 1.32, 0.0], 0.5),
];

/// Faces +z and walks on the spot, one full stride a second.
pub fn walker() -> Vec<u8> {
    const SKIN: [f32; 3] = [0.58, 0.30, 0.17];
    const CLOTH: [f32; 3] = [0.85, 0.80, 0.68];
    const TRIM: [f32; 3] = [0.42, 0.09, 0.05];
    const DARK: [f32; 3] = [0.07, 0.04, 0.025];
    let mut s = Shape::default();
    s.lathe(0.0, 0.0, &[(0.0, 0.58), (0.27, 0.58), (0.26, 0.64)]);
    s.belongs_to(0, TRIM);
    s.lathe(0.0, 0.0, &[(0.26, 0.64), (0.18, 0.95)]);
    s.belongs_to(0, CLOTH);
    s.lathe(0.0, 0.0, &[(0.19, 0.95), (0.19, 1.01)]);
    s.belongs_to(0, TRIM);
    s.lathe(
        0.0,
        0.0,
        &[(0.18, 1.01), (0.23, 1.3), (0.08, 1.4), (0.0, 1.4)],
    );
    s.belongs_to(0, CLOTH);
    s.lathe(
        0.0,
        0.02,
        &[
            (0.07, 1.36),
            (0.14, 1.45),
            (0.17, 1.56),
            (0.15, 1.66),
            (0.0, 1.72),
        ],
    );
    s.belongs_to(0, SKIN);
    s.lathe(
        0.0,
        -0.03,
        &[
            (0.0, 1.5),
            (0.17, 1.5),
            (0.19, 1.62),
            (0.14, 1.74),
            (0.0, 1.78),
        ],
    );
    s.belongs_to(0, DARK);
    for (side, leg, arm) in [(1.0, 1, 3), (-1.0, 2, 4)] {
        let x = side * 0.11;
        s.lathe(
            x,
            0.0,
            &[
                (0.0, 0.05),
                (0.06, 0.05),
                (0.08, 0.4),
                (0.09, 0.75),
                (0.0, 0.75),
            ],
        );
        s.belongs_to(leg, SKIN);
        s.block([x - 0.07, 0.0, -0.08], [x + 0.07, 0.07, 0.16]);
        s.belongs_to(leg, DARK);
        let x = side * 0.27;
        s.lathe(x, 0.0, &[(0.0, 0.76), (0.055, 0.8), (0.06, 1.12)]);
        s.belongs_to(arm, SKIN);
        s.lathe(x, 0.0, &[(0.09, 1.1), (0.08, 1.32), (0.0, 1.36)]);
        s.belongs_to(arm, CLOTH);
    }

    let mut file = Glb::default();
    let points = file.vectors(&s.points);
    let normals = file.vectors(&s.normals);
    let colours = file.floats("VEC3", 3, s.colours.as_flattened());
    let joints: Vec<u8> = s.bones.iter().flat_map(|&b| [b, 0, 0, 0]).collect();
    let joints = file.add(5121, "VEC4", s.bones.len(), &joints);
    let weights: Vec<f32> = s.bones.iter().flat_map(|_| [1.0, 0.0, 0.0, 0.0]).collect();
    let weights = file.floats("VEC4", 4, &weights);
    let binds: Vec<f32> = BONES
        .iter()
        .flat_map(|&(at, _)| Mat4::from_translation(-Vec3::from(at)).to_cols_array())
        .collect();
    let binds = file.floats("MAT4", 16, &binds);

    const KEYS: usize = 17;
    let times: Vec<f32> = (0..KEYS).map(|i| i as f32 / (KEYS - 1) as f32).collect();
    let input = file.floats("SCALAR", 1, &times);
    let (mut samplers, mut channels) = (Vec::new(), Vec::new());
    for (bone, &(_, swing)) in BONES.iter().enumerate().skip(1) {
        let turns: Vec<f32> = times
            .iter()
            .flat_map(|t| Quat::from_rotation_x(swing * (t * TAU).sin()).to_array())
            .collect();
        let output = file.floats("VEC4", 4, &turns);
        channels.push(json!({
            "sampler": samplers.len(),
            "target": { "node": bone + 1, "path": "rotation" },
        }));
        samplers.push(json!({ "input": input, "output": output }));
    }
    // Node 0 is the mesh and the bones follow it.
    let mut nodes = vec![json!({ "mesh": 0, "skin": 0 })];
    nodes.extend(BONES.iter().map(|(at, _)| json!({ "translation": at })));
    nodes[1]["children"] = json!([2, 3, 4, 5]);
    file.finish(json!({
        "scenes": [{ "nodes": [0, 1] }],
        "nodes": nodes,
        "meshes": [{ "primitives": [{ "attributes": {
            "POSITION": points, "NORMAL": normals, "COLOR_0": colours,
            "JOINTS_0": joints, "WEIGHTS_0": weights,
        } }] }],
        "skins": [{ "joints": [1, 2, 3, 4, 5], "inverseBindMatrices": binds }],
        "animations": [{ "name": "walk", "samplers": samplers, "channels": channels }],
    }))
}

/// Collects binary data and writes it out with its description.
#[derive(Default)]
struct Glb {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Glb {
    /// Returns the accessor's number. Every entry must be a multiple of 4 bytes.
    fn add(&mut self, component: u32, kind: &str, count: usize, bytes: &[u8]) -> usize {
        self.views.push(json!({
            "buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len(),
        }));
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1, "componentType": component,
            "count": count, "type": kind,
        }));
        self.data.extend(bytes);
        self.accessors.len() - 1
    }

    fn floats(&mut self, kind: &str, width: usize, values: &[f32]) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        let id = self.add(5126, kind, values.len() / width, &bytes);
        if width == 1 {
            self.accessors[id]["min"] = json!([values[0]]);
            self.accessors[id]["max"] = json!([values[values.len() - 1]]);
        }
        id
    }

    fn vectors(&mut self, points: &[Vec3]) -> usize {
        let values: Vec<f32> = points.iter().flat_map(|p| p.to_array()).collect();
        let id = self.floats("VEC3", 3, &values);
        let min = points.iter().copied().reduce(Vec3::min).unwrap_or_default();
        let max = points.iter().copied().reduce(Vec3::max).unwrap_or_default();
        self.accessors[id]["min"] = json!(min.to_array());
        self.accessors[id]["max"] = json!(max.to_array());
        id
    }

    fn finish(self, mut root: Value) -> Vec<u8> {
        root["asset"] = json!({ "version": "2.0" });
        root["scene"] = json!(0);
        root["accessors"] = json!(self.accessors);
        root["bufferViews"] = json!(self.views);
        root["buffers"] = json!([{ "byteLength": self.data.len() }]);
        let mut text = root.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut out = Vec::new();
        let word = |out: &mut Vec<u8>, n: usize| out.extend((n as u32).to_le_bytes());
        out.extend(b"glTF");
        word(&mut out, 2);
        word(&mut out, 12 + 8 + text.len() + 8 + self.data.len());
        word(&mut out, text.len());
        out.extend(b"JSON");
        out.extend(text);
        word(&mut out, self.data.len());
        out.extend(b"BIN\0");
        out.extend(self.data);
        out
    }
}
