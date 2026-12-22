//! A stand-in model: a small workshop in one uncoloured mesh, like the ones the
//! model generator makes. It lets the baker be tested without that generator.

use std::f32::consts::TAU;

use bevy::math::Vec3;

#[derive(Default)]
struct Shape {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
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

    fn drum(&mut self, x: f32, z: f32, radius: f32, bottom: f32, top: f32) {
        const SIDES: usize = 14;
        let rim = |i: usize, y: f32| {
            let (s, c) = (TAU * i as f32 / SIDES as f32).sin_cos();
            Vec3::new(x + s * radius, y, z + c * radius)
        };
        for i in 0..SIDES {
            self.face(&[
                rim(i, bottom),
                rim(i + 1, bottom),
                rim(i + 1, top),
                rim(i, top),
            ]);
            self.face(&[Vec3::new(x, top, z), rim(i, top), rim(i + 1, top)]);
        }
    }
}

pub fn glb() -> Vec<u8> {
    let mut s = Shape::default();
    s.block([-1.0, 0.0, -1.0], [1.0, 0.06, 1.0]); // paving
    s.block([-0.85, 0.06, -0.85], [0.85, 0.85, 0.1]); // hall
    s.roof([-0.95, 0.95], [-0.95, 0.2], 0.85, 1.25);
    s.block([-0.85, 0.06, 0.1], [-0.25, 0.6, 0.8]); // side room
    s.block([-0.9, 0.6, 0.1], [-0.2, 0.68, 0.86]);
    for x in [0.05, 0.4, 0.75] {
        s.drum(x, 0.5, 0.05, 0.06, 0.62); // porch posts
    }
    s.block([-0.05, 0.62, 0.1], [0.85, 0.7, 0.6]);
    s.block([0.3, 0.06, 0.1], [0.55, 0.5, 0.13]); // door
    for (x, z) in [(0.2, 0.85), (0.42, 0.82), (0.8, 0.85)] {
        s.drum(x, z, 0.08, 0.06, 0.24); // pots
    }
    write_glb(&s)
}

fn write_glb(shape: &Shape) -> Vec<u8> {
    let count = shape.points.len();
    let mut data = Vec::with_capacity(count * 24);
    for v in shape.points.iter().chain(&shape.normals) {
        for c in v.to_array() {
            data.extend(c.to_le_bytes());
        }
    }
    let (min, max) = shape
        .points
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), &p| {
            (a.min(p), b.max(p))
        });
    let mut json = serde_json::json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "NORMAL": 1 } }] }],
        "accessors": [
            { "bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3",
              "min": min.to_array(), "max": max.to_array() },
            { "bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3" },
        ],
        "bufferViews": [
            { "buffer": 0, "byteOffset": 0, "byteLength": count * 12 },
            { "buffer": 0, "byteOffset": count * 12, "byteLength": count * 12 },
        ],
        "buffers": [{ "byteLength": data.len() }],
    })
    .to_string()
    .into_bytes();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    let mut out = Vec::new();
    let word = |out: &mut Vec<u8>, n: usize| out.extend((n as u32).to_le_bytes());
    out.extend(b"glTF");
    word(&mut out, 2);
    word(&mut out, 12 + 8 + json.len() + 8 + data.len());
    word(&mut out, json.len());
    out.extend(b"JSON");
    out.extend(json);
    word(&mut out, data.len());
    out.extend(b"BIN\0");
    out.extend(data);
    out
}
