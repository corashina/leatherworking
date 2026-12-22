// An oiled, used wood bench. The fibres go along world x. Positions are in mm.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import leather_render::shaders::noise::{value, fbm, visible};

fn wood(p: vec2<f32>, pixel: f32) -> vec3<f32> {
    let bend = fbm(p * vec2<f32>(0.006, 0.02), 41u) * 60.0;
    let rings = 0.5 + 0.5 * sin((p.y + bend) * 0.75 + fbm(p * vec2<f32>(0.02, 0.2), 42u) * 3.0);
    let fibre = value(p * vec2<f32>(0.12, 5.0), 43u) * visible(0.2, pixel)
        + 0.5 * (1.0 - visible(0.2, pixel));
    // Open pores: short, very thin, and more of them in the dark part of a ring.
    let line = vec2<f32>(p.x, p.y + bend * 0.12);
    let limit = 0.72 - 0.10 * rings;
    let vessel = 0.65 * smoothstep(limit, limit + 0.2, value(line * vec2<f32>(0.45, 17.0) + 7.0, 44u)) * visible(0.08, pixel)
        + 0.7 * smoothstep(limit, limit + 0.2, value(line * vec2<f32>(0.8, 25.0) + 3.0, 46u)) * visible(0.055, pixel);
    return vec3<f32>(rings, fibre, min(vessel, 1.0));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = vec2<f32>(in.world_position.x, -in.world_position.z) * 10.0;
    let pixel = max(length(dpdx(p)), length(dpdy(p)));
    let w = wood(p, pixel);
    let e = max(0.05, pixel * 0.5);
    let wy = wood(p + vec2<f32>(0.0, e), pixel);
    let slope = ((wy.y - w.y) * 0.012 - (wy.z - w.z) * 0.012) / e;
    let patchy = fbm(p * 0.012, 45u);
    var color = mix(vec3<f32>(0.070, 0.031, 0.014), vec3<f32>(0.120, 0.060, 0.028), w.x * 0.6 + w.y * 0.4);
    color *= 0.70 + 0.6 * patchy;
    color *= 1.0 - w.z * 0.24;
    pbr.material.base_color = vec4<f32>(color, 1.0);
    pbr.material.perceptual_roughness = clamp(0.58 + (patchy - 0.5) * 0.25 + w.z * 0.2, 0.4, 0.95);
    pbr.material.reflectance = vec3<f32>(0.40);
    pbr.N = normalize(vec3<f32>(0.0, 1.0, slope));
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
