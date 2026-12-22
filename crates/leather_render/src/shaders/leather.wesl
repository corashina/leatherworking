// Undyed vegetable-tanned leather. The grain is calculated in piece space, in mm.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import leather_render::shaders::noise::{hash2, value, fbm, visible};
import leather_render::shaders::edge::cut_side;

struct LeatherParams {
    color: vec4<f32>,
    grain_mm: f32,
    pores: f32,
    roughness: f32,
    seed: u32,
    thickness_mm: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: LeatherParams;
// Item 0: count of holes, count of stitches. Then the holes (x, y, angle, open), then the stitches (from, to).
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage, read> marks: array<vec4<f32>>;

struct Grain { height: f32, wrinkle: f32, pore: f32, scar: f32 }

// Hair pores of one size, 0 to 1. `q` has the rows along x. `size` is the distance between pores in mm.
// Each pore stays in its cell, so one cell is enough.
fn pores(q: vec2<f32>, size: vec2<f32>, wide: f32, share: f32, seed: u32) -> f32 {
    var c = q / size;
    let row = i32(floor(c.y));
    c.x += hash2(vec2<i32>(row, 0), seed).x;
    let cell = vec2<i32>(i32(floor(c.x)), row);
    let h = hash2(cell, seed + 1u);
    let k = hash2(cell, seed + 2u);
    let to = (fract(c) - vec2<f32>(0.28 + 0.44 * h.x, 0.36 + 0.28 * h.y)) * size;
    // The hairs lean, so each pore is a little long across the row.
    let r = wide * (0.7 + 0.6 * k.y);
    let away = length(vec2<f32>(to.x + to.y * 0.22, to.y * 0.68));
    return step(k.x, share) * (0.25 + 0.75 * h.x) * (1.0 - smoothstep(r * 0.25, r * 1.45, away));
}

// Distance to a line with a small wave, and the place on it from 0 to 1.
fn mark_line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, wave: f32) -> vec2<f32> {
    let along = b - a;
    let t = dot(p - a, along) / dot(along, along);
    let side = dot(p - a, normalize(vec2<f32>(-along.y, along.x)));
    return vec2<f32>(abs(side + wave), t);
}

// Height in mm. `pixel` removes details that are too small to see.
fn grain(p: vec2<f32>, pixel: f32) -> Grain {
    let s = params.seed;
    let g = params.grain_mm;
    let slow = vec2<f32>(value(p * 0.11, s + 1u), value(p * 0.11 + 40.0, s + 2u)) - 0.5;
    let mid = vec2<f32>(value(p * 0.45, s + 3u), value(p * 0.45 + 9.0, s + 4u)) - 0.5;
    // The rows have one direction on all of the piece. The warp makes them short curves.
    // A stronger warp would pull the pores into dashes.
    let turn = mat2x2<f32>(0.906, 0.423, -0.423, 0.906);
    let q = turn * (p + slow * 1.5 + mid * 0.42);
    let strength = 0.6 + 0.8 * value(p * 0.23, s + 7u);

    var out: Grain;
    out.height = (fbm(p * 0.35, s + 8u) - 0.5) * 0.07;
    // Soft pebbles between the pores.
    let pebble = value(q * vec2<f32>(0.9, 1.15) / g, s + 9u)
        + value(turn * q * 1.7 / g, s + 10u) * 0.7 - 0.85;
    out.height += pebble * 0.015 * strength * visible(g * 0.7, pixel);
    // Very small pebbles. They stop the surface from looking like plastic.
    let tiny = value(q * vec2<f32>(5.2, 6.4), s + 5u) + value(turn * q * 9.0, s + 6u) * 0.6 - 0.8;
    out.height += tiny * 0.0048 * strength * visible(0.15, pixel);

    let share = params.pores * (0.45 + 0.7 * value(p * 0.21, s + 13u));
    let large = pores(q, vec2<f32>(0.36, 0.44), 0.043, share, s + 11u) * visible(0.11, pixel);
    let small = pores(q + 3.7, vec2<f32>(0.27, 0.31), 0.030, share, s + 14u) * visible(0.08, pixel);
    out.pore = max(large, small * 0.6);
    out.height -= large * 0.017 + small * 0.008;

    // A few long wrinkles, almost parallel, in some places only.
    let place = smoothstep(0.52, 0.80, value(p * 0.075 + 5.0, s + 17u));
    let w = value(vec2<f32>(q.x * 0.07, q.y * 0.55 + mid.x * 0.12), s + 18u);
    out.wrinkle = place * (1.0 - smoothstep(0.0, 0.085, abs(w - 0.5))) * visible(0.25, pixel);
    out.height -= out.wrinkle * 0.009;

    // One vein and one healed scratch, both far from the stitch line of the sample.
    let wave = value(vec2<f32>(p.x * 0.16, 3.0), s + 19u) - 0.5;
    let vein = mark_line(p, vec2<f32>(-37.0, 2.0), vec2<f32>(-6.0, 21.0), wave * 5.0);
    let vein_in = smoothstep(0.0, 0.25, vein.y) * smoothstep(1.0, 0.6, vein.y);
    out.height -= 0.035 * vein_in * exp(-vein.x * vein.x / 0.9);
    let scar = mark_line(p, vec2<f32>(13.0, 9.0), vec2<f32>(27.0, 17.0), wave * 0.9);
    let scar_in = smoothstep(0.0, 0.2, scar.y) * smoothstep(1.0, 0.75, scar.y);
    out.scar = scar_in * exp(-scar.x * scar.x / 0.045);
    out.height += 0.016 * out.scar;
    return out;
}

struct Marks { height: f32, inside: f32, press: f32 }

fn work_marks(p: vec2<f32>) -> Marks {
    var out: Marks;
    let holes = u32(marks[0].x);
    let stitches = u32(marks[0].y);
    for (var i = 1u; i <= holes; i++) {
        let hole = marks[i];
        let d = p - hole.xy;
        if dot(d, d) > 9.0 { continue; }
        let c = cos(hole.z);
        let s = sin(hole.z);
        let q = vec2<f32>(c * d.x + s * d.y, -s * d.x + c * d.y);
        let half_long = 0.25 + 1.05 * hole.w;
        let half_wide = 0.09 + 0.20 * hole.w;
        let t = q.x / half_long;
        // The slit is a thin leaf shape with sharp ends.
        let side = abs(q.y) - half_wide * max(1.0 - t * t, 0.0);
        let away = length(vec2<f32>(max(abs(q.x) - half_long, 0.0), max(side, 0.0)));
        let inside = select(0.0, smoothstep(0.03, -0.05, side), abs(t) < 1.0);
        out.inside = max(out.inside, inside);
        out.height -= 0.13 * exp(-away * away / 0.075) + 0.05 * exp(-away * away / 0.5);
        // A small lip outside the pressed rim.
        out.height += 0.022 * exp(-(away - 0.62) * (away - 0.62) / 0.04);
        out.press = max(out.press, exp(-away * away / 0.10));
    }
    for (var i = 1u + holes; i <= holes + stitches; i++) {
        let a = marks[i].xy;
        let b = marks[i].zw;
        let along = clamp(dot(p - a, b - a) / max(dot(b - a, b - a), 0.01), 0.0, 1.0);
        let d = distance(p, mix(a, b, along));
        out.height -= 0.12 * exp(-d * d / 0.16);
        out.press = max(out.press, 0.8 * exp(-d * d / 0.13));
    }
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.uv;
    let zone = in.uv_b.y;
    let pixel = max(length(dpdx(p)), length(dpdy(p)));
    let side_pixel = max(length(dpdx(in.world_position.xyz)), length(dpdy(in.world_position.xyz))) * 10.0;
    let n = normalize(in.world_normal);

    // Soft colour changes over 10 to 40 mm, and a weaker change over 2 to 5 mm.
    let slow = fbm(p * 0.045 + 3.0, params.seed + 20u) - 0.5;
    let slow2 = fbm(p * 0.09 + 31.0, params.seed + 21u) - 0.5;
    let mottle = fbm(p * 0.42, params.seed + 22u) - 0.5;
    var base = params.color.rgb;
    base *= 1.0 + slow * 0.36 + mottle * 0.10;
    base *= mix(vec3<f32>(0.99, 1.0, 1.03), vec3<f32>(1.03, 0.97, 0.88), clamp(slow2 * 1.7 + 0.5, 0.0, 1.0));

    if zone > 0.5 && zone < 1.5 && n.y < 0.5 {
        let along = select(p.y, p.x, abs(n.z) > abs(n.x));
        let look = cut_side(along, in.uv_b.x, params.thickness_mm, base, side_pixel);
        let t = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), n) + vec3<f32>(1e-5, 0.0, 0.0));
        pbr.material.base_color = vec4<f32>(look.color, 1.0);
        pbr.N = normalize(n + (t * look.bump.x + vec3<f32>(0.0, look.bump.y, 0.0)) * 0.8);
        pbr.material.perceptual_roughness = look.roughness;
        pbr.material.reflectance = vec3<f32>(0.3);
        pbr.diffuse_occlusion = vec3<f32>(look.occlusion);
        pbr.specular_occlusion = look.occlusion;
    } else {
        let e = max(0.012, pixel * 0.5);
        let g0 = grain(p, pixel);
        let gx = grain(p + vec2<f32>(e, 0.0), pixel);
        let gy = grain(p + vec2<f32>(0.0, e), pixel);
        let m0 = work_marks(p);
        let mx = work_marks(p + vec2<f32>(e, 0.0));
        let my = work_marks(p + vec2<f32>(0.0, e));
        var slope = vec2<f32>(gx.height - g0.height, gy.height - g0.height) / e * (1.0 - 0.6 * m0.press);
        slope += vec2<f32>(mx.height - m0.height, my.height - m0.height) / e;

        var inside = m0.inside;
        var dark = 0.0;
        if zone > 2.5 {
            // The band along the cut. `uv_b.x` is the distance to the centre of the cut.
            let d = abs(in.uv_b.x);
            inside = max(inside, 1.0 - smoothstep(0.07, 0.07 + max(0.05, pixel), d));
            dark = 0.30 * exp(-d * d / 0.03);
        }

        let worn = value(p * 0.31, params.seed + 23u);
        var color = base * (1.0 - g0.wrinkle * 0.05) * (1.0 + g0.scar * 0.09);
        color *= 1.0 + (value(p * 3.1, params.seed + 24u) - 0.5) * 0.06 * visible(0.3, pixel);
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.72, 0.62, 0.53), g0.pore * 0.55);
        // Pressed leather is darker and smoother.
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.76, 0.68, 0.60), max(m0.press * 0.75, dark));
        color = mix(color, vec3<f32>(0.022, 0.012, 0.007), inside);

        // Lost detail becomes roughness, so the surface does not sparkle.
        let lost = 1.0 - visible(params.grain_mm * 0.3, pixel);
        let rough = params.roughness + (worn - 0.5) * 0.12 + g0.pore * 0.12 - g0.scar * 0.08 - m0.press * 0.07;
        pbr.material.perceptual_roughness = clamp(sqrt(rough * rough + lost * 0.05), 0.42, 0.95);
        pbr.material.base_color = vec4<f32>(color, 1.0);
        pbr.material.reflectance = vec3<f32>(0.42 * (1.0 - inside));
        // Piece +y is world -z.
        pbr.N = normalize(n - vec3<f32>(slope.x, 0.0, -slope.y) * 1.25);
        let open = (1.0 - g0.wrinkle * 0.08) * (1.0 - g0.pore * 0.5) * (1.0 - inside * 0.9);
        pbr.diffuse_occlusion = vec3<f32>(open);
        pbr.specular_occlusion = open;
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
