// Colours models by hand-painting rules: sloped faces are roof, upright ones are
// wall, low flat ones are stone. Models with their own colours keep them and
// only get the brush strokes and the darkening near the ground.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Paint {
    roof: vec4<f32>,
    wall: vec4<f32>,
    stone: vec4<f32>,
    // Stroke strength, 1 to colour by rule, height of the shade near the ground, strokes per tile.
    how: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> paint: Paint;

fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (3.0 - 2.0 * f);
    let low = mix(
        mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), u.x),
        mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), u.x), u.y);
    let high = mix(
        mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), u.x),
        mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(low, high, u.z);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let at = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let up = n.y;

    if paint.how.y > 0.5 {
        let low = 1.0 - smoothstep(0.08, 0.16, at.y);
        let flat = smoothstep(0.93, 0.98, up);
        let slope = smoothstep(0.35, 0.55, up);
        var colour = mix(paint.wall.rgb, paint.roof.rgb, slope);
        colour = mix(colour, paint.stone.rgb, max(flat * low, 0.6 * low * (1.0 - slope)));
        pbr.material.base_color = vec4(colour, 1.0);
    }

    // Long strokes down slopes and walls, with a finer layer over them.
    let s = at * paint.how.w + vec3(17.0);
    let broad = noise(s * vec3(1.0, 0.35, 1.0));
    let fine = noise(s * vec3(3.1, 1.1, 3.1) + 40.0);
    let warm = noise(s * 0.4 + 90.0) - 0.5;
    let light = 1.0 + paint.how.x * ((broad - 0.5) * 0.7 + (fine - 0.5) * 0.4);
    let grounded = mix(0.72, 1.0, smoothstep(0.0, paint.how.z, at.y + max(up, 0.0) * paint.how.z));
    let tint = vec3(1.0 + warm * 0.25 * paint.how.x, 1.0, 1.0 - warm * 0.25 * paint.how.x);
    pbr.material.base_color = vec4(pbr.material.base_color.rgb * light * grounded * tint, 1.0);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
