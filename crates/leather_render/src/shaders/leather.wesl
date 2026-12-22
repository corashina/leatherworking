// Undyed vegetable-tanned leather. The grain is calculated in piece space, in mm.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import leather_render::shaders::noise::{hash2, value, fbm, cells, visible};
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

struct Grain { height: f32, crease: f32, pore: f32 }

// Height in mm. `pixel` removes details that are too small to see.
fn grain(p: vec2<f32>, pixel: f32) -> Grain {
    let s = params.seed;
    let g = params.grain_mm;
    // The warp breaks up the cells. 
    let slow = vec2<f32>(value(p * 0.11, s + 1u), value(p * 0.11 + 40.0, s + 2u)) - 0.5;
    let mid = vec2<f32>(value(p * 1.1 / g, s + 3u), value(p * 1.1 / g + 9.0, s + 4u)) - 0.5;
    // A changing turn or stretch would bend the grain into rings, so both are fixed.
    let r = mat2x2<f32>(0.848, 0.530, -0.530, 0.848);
    let q = r * (p + slow * 6.0 + mid * g * 0.8) * vec2<f32>(1.0, 1.22) / g;

    let big = cells(q * 0.62, s + 5u);
    let small = cells(q * 1.55 + mid * 0.5, s + 6u);
    let strength = 0.45 + 0.9 * value(p * 0.23, s + 7u);
    let show_big = visible(g * 0.7, pixel);
    let show_small = visible(g * 0.3, pixel);
    let show_fine = visible(0.09, pixel);

    let crease_big = (1.0 - smoothstep(0.0, 0.36, big.y - big.x)) * (0.35 + 0.65 * big.z);
    let crease_small = (1.0 - smoothstep(0.0, 0.48, small.y - small.x)) * (0.25 + 0.75 * small.z);

    var out: Grain;
    out.height = (fbm(p * 0.35, s + 8u) - 0.5) * 0.10;
    out.height -= crease_big * 0.019 * strength * show_big;
    out.height -= crease_small * 0.012 * strength * show_small;
    out.height += (value(p * 7.0, s + 9u) - 0.5) * 0.006 * show_fine;
    out.height += (value(p * 17.0, s + 10u) - 0.5) * 0.0022 * visible(0.045, pixel);

    // Hair pores: in loose groups, not in each cell.
    let pc = p * 1.05 + mid * 0.4;
    let cell = vec2<i32>(floor(pc));
    let h = hash2(cell, s + 11u);
    let k = hash2(cell, s + 12u);
    let to = (fract(pc) - (0.2 + 0.6 * h)) / 1.05;
    let group = value(p * 0.16, s + 13u);
    let present = step(k.x, params.pores * smoothstep(0.25, 0.75, group));
    let wide = 0.045 + 0.03 * k.y;
    let lean = vec2<f32>(to.x * 0.8 + to.y * 0.25, to.y * 1.15);
    out.pore = present * (1.0 - smoothstep(wide * 0.35, wide * 1.5, length(lean))) * visible(0.11, pixel);
    out.height -= out.pore * 0.022;
    out.crease = (crease_big * show_big * 0.6 + crease_small * show_small * 0.4) * strength;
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
    base *= 1.0 + slow * 0.34 + mottle * 0.13;
    base *= mix(vec3<f32>(1.0), vec3<f32>(1.05, 0.98, 0.88), clamp(slow2 * 3.0 + 0.4, 0.0, 1.0));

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
        var color = base * (1.0 - g0.crease * 0.13);
        color *= 1.0 + (value(p * 3.1, params.seed + 24u) - 0.5) * 0.06 * visible(0.3, pixel);
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.52, 0.44), g0.pore * 0.8);
        // Pressed leather is darker and smoother.
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.76, 0.68, 0.60), max(m0.press * 0.75, dark));
        color = mix(color, vec3<f32>(0.022, 0.012, 0.007), inside);

        // Lost detail becomes roughness, so the surface does not sparkle.
        let lost = 1.0 - visible(params.grain_mm * 0.3, pixel);
        let rough = params.roughness + (worn - 0.5) * 0.12 + g0.crease * 0.10 - m0.press * 0.07;
        pbr.material.perceptual_roughness = clamp(sqrt(rough * rough + lost * 0.05), 0.42, 0.95);
        pbr.material.base_color = vec4<f32>(color, 1.0);
        pbr.material.reflectance = vec3<f32>(0.42 * (1.0 - inside));
        // Piece +y is world -z.
        pbr.N = normalize(n - vec3<f32>(slope.x, 0.0, -slope.y) * 1.25);
        let open = (1.0 - g0.crease * 0.22) * (1.0 - g0.pore * 0.5) * (1.0 - inside * 0.9);
        pbr.diffuse_occlusion = vec3<f32>(open);
        pbr.specular_occlusion = open;
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
