// Draws the wood of the bench into textures, one time. `surface.wesl` reads them.

import tool_models::pattern::{
    SurfaceParams, surface, facing, PORE_DEEP, WAVE, grain_space, hash1, hash3, noise, wood_base,
};
import tool_models::wood_maps::{TOP_SIZE, FINE_SIZE, FINE_STEEP};

struct Board {
    params: SurfaceParams,
    // The lowest x and z, then the highest x and z.
    area: vec4<f32>,
}

@group(0) @binding(0) var<uniform> boards: array<Board, 8>;
// x, z, radius, depth. Above 0 it is a dent, 0 is a stain, below 0 is a stain with the form of a ring.
@group(0) @binding(1) var<storage, read> spots: array<vec4<f32>>;
@group(0) @binding(2) var top_color: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(3) var top_shape: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var fine_wood: texture_storage_2d<rgba8unorm, write>;

// Makes the board at this place the current surface. Outside, it is the nearest board.
fn take_board(at: vec2<f32>) {
    var nearest = 1e9;
    var found = 0;
    for (var i = 0; i < 8; i++) {
        let area = boards[i].area;
        let away = max(max(area.xy - at, at - area.zw), vec2(0.0));
        let d = max(away.x, away.y);
        if d < nearest {
            nearest = d;
            found = i;
        }
    }
    surface = boards[found].params;
    facing = vec3(0.0, 1.0, 0.0);
}

fn place(id: vec3<u32>, size: vec2<u32>) -> vec2<f32> {
    return ((vec2<f32>(id.xy) + 0.5) / vec2<f32>(size) - 0.5) * TOP_SIZE;
}

fn stain(at: vec2<f32>) -> f32 {
    // The boards at the two ends have no stains.
    if surface.grain.z > 0.5 { return 0.0; }
    var most = 0.0;
    for (var i = 0u; i < arrayLength(&spots); i++) {
        let s = spots[i];
        if s.w == 0.0 {
            most = max(most, clamp(1.6 - length((at - s.xy) * vec2(1.0, 1.25)) / s.z, 0.0, 1.0));
        } else if s.w < 0.0 {
            most = max(most, clamp(1.0 - abs(length(at - s.xy) - s.z) / 0.95, 0.0, 0.66));
        }
    }
    return most;
}

@compute @workgroup_size(8, 8)
fn bake_color(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = place(id, textureDimensions(top_color));
    take_board(at);
    let p = vec3(at.x, 0.0, at.y);
    // `surface.wesl` adds the fibres. Only the border of a stain needs them here.
    let fibre = noise(grain_space(p, 26.0 / surface.scale, 0.35)) * 0.6;
    let mask = stain(at) + 0.10 * fibre;
    let wood = wood_base(p, facing, 0.0, mask, 0.0);
    // The square root keeps the dark colours exact.
    textureStore(top_color, id.xy, vec4(sqrt(clamp(wood.color, vec3(0.0), vec3(1.0))), 1.0));
}

@compute @workgroup_size(8, 8)
fn bake_shape(@builtin(global_invocation_id) id: vec3<u32>) {
    let at = place(id, textureDimensions(top_shape));
    take_board(at);
    let p = vec3(at.x, 0.0, at.y);
    let q = p * 2.0 + surface.size_seed.w * 7.3;
    const STEP: f32 = 0.05;
    let h = noise(q);
    let wave = vec2(noise(q + vec3(STEP * 2.0, 0.0, 0.0)) - h, noise(q + vec3(0.0, 0.0, STEP * 2.0)) - h);
    var slope = wave / STEP * WAVE * (1.0 - 0.55 * surface.gloss) * surface.relief;
    // Small dents from many years of work.
    for (var i = 0u; i < arrayLength(&spots); i++) {
        let s = spots[i];
        let away = at - s.xy;
        let t = 1.0 - dot(away, away) / (s.z * s.z);
        if s.w > 0.0 && t > 0.0 {
            slope += 4.0 * s.w * t * away / (s.z * s.z);
        }
    }
    let wood = wood_base(p, facing, 0.0, 0.0, 0.0);
    textureStore(top_shape, id.xy, vec4(slope, wood.rough, 1.0));
}

// ---------------------------------------------------------------- pores and fibres

fn wrap(i: vec2<i32>, size: vec2<i32>) -> vec2<i32> {
    return ((i % size) + size) % size;
}

// Smooth noise from -1 to 1. It repeats after `size` cells.
fn round_noise(uv: vec2<f32>, size: vec2<i32>, seed: i32) -> f32 {
    let q = uv * vec2<f32>(size);
    let c = floor(q);
    let f = q - c;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let i = vec2<i32>(c);
    let a = hash1(vec3(wrap(i, size), seed));
    let b = hash1(vec3(wrap(i + vec2(1, 0), size), seed));
    let d = hash1(vec3(wrap(i + vec2(0, 1), size), seed));
    let e = hash1(vec3(wrap(i + vec2(1, 1), size), seed));
    return mix(mix(a, b, w.x), mix(d, e, w.x), w.y) * 2.0 - 1.0;
}

// The same pores as `pores` in `pattern.wesl`, but the pattern repeats.
fn round_pores(uv: vec2<f32>) -> f32 {
    const COUNT: vec2<i32> = vec2(60, 260);
    let bend = 0.5 * round_noise(uv, vec2(58, 14), 3);
    let side = uv.y * f32(COUNT.y) + bend;
    let column = wrap(vec2(0, i32(floor(side))), COUNT).y;
    let d = uv.x * f32(COUNT.x) + hash1(vec3(column, i32(floor(bend)), 9)) * 17.0;
    let cell = wrap(vec2(i32(floor(d)), 0), COUNT).x;
    let h = hash3(vec3(column, i32(floor(bend)) + 7, cell));
    let f = vec3(fract(side) - 0.5, fract(bend) - 0.5, fract(d) - 0.5) - vec3((h.yz - 0.5) * 0.35, 0.0);
    let far = length(f * vec3(2.6, 2.6, 2.1 + 1.6 * h.y));
    return smoothstep(0.66, 0.86, h.x) * (1.0 - smoothstep(0.35, 0.95, far));
}

fn fine_height(uv: vec2<f32>) -> f32 {
    return 0.0009 * round_noise(uv, vec2(31, 275), 21) + 0.0003 * round_noise(uv, vec2(68, 850), 22)
        - PORE_DEEP * round_pores(uv);
}

@compute @workgroup_size(8, 8)
fn bake_fine(@builtin(global_invocation_id) id: vec3<u32>) {
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(textureDimensions(fine_wood));
    const STEP: vec2<f32> = vec2(0.012, 0.002);
    let h = fine_height(uv);
    let next = vec2(fine_height(uv + vec2(STEP.x / FINE_SIZE.x, 0.0)), fine_height(uv + vec2(0.0, STEP.y / FINE_SIZE.y)));
    let slope = (next - h) / STEP;
    let fibre = 0.6 * round_noise(uv, vec2(12, 130), 23) + 0.4 * round_noise(uv, vec2(41, 450), 24);
    textureStore(fine_wood, id.xy, vec4(slope / FINE_STEEP * 0.5 + 0.5, round_pores(uv), fibre * 0.5 + 0.5));
}
