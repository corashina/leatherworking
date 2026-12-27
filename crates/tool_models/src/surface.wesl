// Materials of the tools. `pattern.wesl` makes the detail.

import bevy_pbr::{
    render::{
        forward_io::{VertexOutput, FragmentOutput},
        mesh_view_bindings::view,
        mesh_functions::{get_local_from_world, get_world_from_local},
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    },
};
import tool_models::pattern::{
    SurfaceParams, Look, Wood, surface, facing, METAL, WOOD, FIBRE_TINT, FIBRE_ROUGH, SCRATCH_DEEP,
    grain_direction, height, look, scratch_slope, seen, wood_finish,
};
import tool_models::wood_maps::{TOP_SIZE, FINE_SIZE, FINE_STEEP};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: SurfaceParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var top_color: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var top_shape: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var fine_wood: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var wood_sampler: sampler;

struct BakedWood {
    look: Look,
    normal: vec3<f32>,
}

// The top of the bench. It fills the picture, so it only reads what `bake.wesl` made at the start.
@if(BAKED_WOOD)
fn baked_wood(p: vec3<f32>, n: vec3<f32>, t: vec3<f32>, b: vec3<f32>, pixel: f32, mark: vec4<f32>) -> BakedWood {
    let place = p.xz / TOP_SIZE + 0.5;
    let color = textureSampleLevel(top_color, wood_sampler, place, 0.0).rgb;
    let shape = textureSampleLevel(top_shape, wood_sampler, place, 0.0);
    // Each board reads another part of the fine texture.
    let start = fract(surface.size_seed.w * vec2(0.618, 0.367));
    let fine = textureSampleLevel(fine_wood, wood_sampler, vec2(dot(p, t), dot(p, b)) / FINE_SIZE + start, 0.0);
    let pore = fine.z * seen(38.0 / surface.scale, pixel);
    let fibre = (fine.w * 2.0 - 1.0) * seen(26.0, pixel);
    let bumps = (fine.xy * 2.0 - 1.0) * FINE_STEEP * seen(45.0, pixel) * surface.relief;

    var wood = Wood(color * color, shape.z + FIBRE_ROUGH * fibre);
    // The texture has no single fibres. A dark place has less light to change.
    let first = surface.color.rgb;
    let second = surface.second.rgb;
    let light = wood.color.g / mix(first.g, second.g, 0.25);
    wood.color += (second - first) * FIBRE_TINT * fibre * light;

    var slope = shape.xy;
    // From farther away, no scratch is visible.
    if pixel < 0.02 {
        slope -= SCRATCH_DEEP * surface.age * surface.relief * scratch_slope(p.xz, pixel);
    }
    let normal = normalize(n - vec3(slope.x, 0.0, slope.y) - t * bumps.x - b * bumps.y);
    return BakedWood(wood_finish(wood, pore, mark), normal);
}

// The green cutting mat that lies on the bench. Leather is brown like the wood, and the mat makes it
// easy to see. It is only a colour, so all heights on the bench stay the same.
const MAT_HALF = vec2<f32>(36.0, 23.0);
const MAT_ROUND = 1.6;
const MAT_GREEN = vec3<f32>(0.0105, 0.040, 0.0265);
const MAT_LINE = vec3<f32>(0.36, 0.31, 0.16);

// 1 on the lines of a grid with this distance.
@if(BAKED_WOOD)
fn grid(p: vec2<f32>, space: f32, wide: f32, pixel: f32) -> f32 {
    let away = abs(fract(p / space + 0.5) - 0.5) * space;
    let half = max(wide, pixel) * 0.5;
    let line = 1.0 - smoothstep(half, half + pixel, min(away.x, away.y));
    return line * min(wide / max(pixel, 0.0001), 1.0);
}

@if(BAKED_WOOD)
fn on_mat(wood: BakedWood, p: vec3<f32>, pixel: f32) -> BakedWood {
    let q = abs(p.xz) - MAT_HALF + MAT_ROUND;
    let edge = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - MAT_ROUND;
    if edge > 1.2 {
        return wood;
    }
    var out = wood;
    if edge > pixel {
        // The mat makes a small shadow on the wood.
        out.look.dark *= 1.0 - 0.55 * exp(-edge * 4.0);
        out.look.color *= 1.0 - 0.35 * exp(-edge * 4.0);
        return out;
    }
    // Small spots.
    let spots = textureSampleLevel(fine_wood, wood_sampler, p.zx / vec2(9.0, 7.0), 0.0).w - 0.5;
    var color = MAT_GREEN * (1.0 + 0.16 * spots);
    let inner = edge + 1.5;
    let lines = max(0.085 * grid(p.xz, 1.0, 0.028, pixel), 0.19 * grid(p.xz, 5.0, 0.05, pixel)) * step(inner, 0.0);
    let frame = 0.6 * (1.0 - smoothstep(0.045, 0.045 + pixel, abs(inner)));
    color = mix(color, MAT_LINE, max(lines, frame) * (1.0 + spots * 0.6));
    out.look = Look(color, 0.56 + 0.12 * spots, 0.0, 0.0, 1.0);
    // The border is round.
    let side = sign(p.xz) * select(vec2(0.0, 1.0), vec2(1.0, 0.0), q.x > q.y);
    let lean = smoothstep(-0.16, 0.0, edge);
    // The mat also covers the narrow gaps between the boards.
    out.normal = normalize(vec3(side.x * lean * 0.7, 1.0, side.y * lean * 0.7));
    return out;
}

@if(!BAKED_WOOD)
fn bumpy_normal(p: vec3<f32>, n: vec3<f32>, t: vec3<f32>, b: vec3<f32>, pixel: f32, mark: vec4<f32>) -> vec3<f32> {
    let step = max(pixel * 0.6, 0.0004);
    let h = height(p, pixel, mark);
    let slope = vec2(height(p + t * step, pixel, mark) - h, height(p + b * step, pixel, mark) - h) / step;
    return normalize(n - t * slope.x - b * slope.y);
}

// How solid a tool in the hand is at `p`, a place in the world. The part between the camera and the
// work is almost clear. The point of the tool, and all that is far from the work, stays solid.
fn solid(p: vec3<f32>, to_world: mat4x4<f32>) -> f32 {
    let point = (to_world * vec4(surface.point.xyz, 1.0)).xyz;
    let at = view.clip_from_world * vec4(p, 1.0);
    let work = view.clip_from_world * vec4(point, 1.0);
    // Half of the height of the picture at the work, in cm.
    let half = work.w / view.clip_from_view[1][1];
    // On the screen. 1 is half of the height of the picture.
    let aspect = view.clip_from_view[1][1] / view.clip_from_view[0][0];
    let away = length((at.xy / at.w - work.xy / work.w) * vec2(aspect, 1.0));
    let window = 1.0 - smoothstep(0.55, 0.95, away);
    let body = smoothstep(0.10, 0.26, distance(p, point) / half);
    // From far away, a tool is small and hides nothing.
    let near = 1.0 - smoothstep(9.0, 16.0, half);
    // A tool that is smaller than its real size already fits the work, so it hides less.
    let clear = select(0.72, 0.5, length(to_world[0].xyz) < 0.99);
    return 1.0 - clear * window * body * near;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    surface = params;
    var pbr = pbr_input_from_standard_material(in, is_front);

    let p = (get_local_from_world(in.instance_index) * in.world_position).xyz;
    let to_world = get_world_from_local(in.instance_index);
    let turn = mat3x3(normalize(to_world[0].xyz), normalize(to_world[1].xyz), normalize(to_world[2].xyz));
    let n = normalize(transpose(turn) * pbr.world_normal);
    facing = n;
    let pixel = max(length(dpdx(p)), length(dpdy(p)));
    var mark = vec4(0.0, 0.0, 0.0, 0.5);
@if(VERTEX_COLORS)
    mark = saturate(in.color);

    let t = grain_direction(p, n);
    let b = cross(n, t);
@if(BAKED_WOOD)
    let wood = on_mat(baked_wood(p, n, t, b, pixel, mark), p, pixel);
@if(BAKED_WOOD)
    let bent = wood.normal;
@if(BAKED_WOOD)
    let o = wood.look;

@if(!BAKED_WOOD)
    let bent = bumpy_normal(p, n, t, b, pixel, mark);
@if(!BAKED_WOOD)
    let o = look(p, n, pixel, mark);

    pbr.N = normalize(turn * bent);
    pbr.material.base_color = vec4(clamp(o.color, vec3(0.0), vec3(1.0)), 1.0);
    // Old wood is dry. It shines less, so the bench keeps its brown in the light of the window.
    if surface.kind == WOOD {
        pbr.material.reflectance = vec3(max(0.5 - 0.6 * surface.age, 0.1));
    }
    var alpha_out = 1.0;
    if surface.point.w > 0.0 { alpha_out = solid(in.world_position.xyz, to_world); }
    // A bent surface inside one pixel shines like a rougher one. This stops flicker on thin edges.
    let bend_x = dpdx(pbr.N);
    let bend_y = dpdy(pbr.N);
    let alpha = o.rough * o.rough;
    let bend = min(0.5 * (dot(bend_x, bend_x) + dot(bend_y, bend_y)), 0.18);
    let rough = sqrt(sqrt(clamp(alpha * alpha + bend, 0.0, 1.0)));
    pbr.material.perceptual_roughness = clamp(rough, 0.05, 1.0);
    pbr.material.metallic = o.metal;
    pbr.material.clearcoat = clamp(o.coat, 0.0, 1.0);
    pbr.material.clearcoat_perceptual_roughness = 0.12 + 0.25 * surface.age;
    pbr.clearcoat_N = normalize(mix(pbr.world_normal, pbr.N, 0.35));
    pbr.diffuse_occlusion *= o.dark;
    pbr.specular_occlusion *= mix(1.0, o.dark, 0.8);
    // Light spreads across the grinding lines.
    pbr.anisotropy_strength = select(0.0, clamp(0.55 * surface.relief, 0.0, 0.75) * o.metal, surface.kind == METAL);
    pbr.anisotropy_T = turn * normalize(cross(bent, t));
    pbr.anisotropy_B = normalize(cross(pbr.N, pbr.anisotropy_T));

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    out.color.a = alpha_out;
    return out;
}
