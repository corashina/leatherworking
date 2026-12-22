// Materials of the tools. All detail comes from the position in the space of the tool, in cm.
// Detail that is smaller than one pixel fades out, and the surface gets rougher by that amount.

import bevy_pbr::{
    render::{
        forward_io::{VertexOutput, FragmentOutput},
        mesh_functions::{get_local_from_world, get_world_from_local},
        pbr_fragment::pbr_input_from_standard_material,
        pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    },
};

struct SurfaceParams {
    color: vec4<f32>,
    second: vec4<f32>,
    grain: vec4<f32>,
    size_seed: vec4<f32>,
    centre: vec4<f32>,
    roughness: f32,
    relief: f32,
    scale: f32,
    age: f32,
    gloss: f32,
    kind: u32,
    pad_a: u32,
    pad_b: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> surface: SurfaceParams;

const METAL: u32 = 0u;
const WOOD: u32 = 1u;
const PLASTIC: u32 = 2u;
const PAINT: u32 = 3u;
const FIBRE: u32 = 4u;
const SPONGE: u32 = 5u;
const BONE: u32 = 6u;
const ABRASIVE: u32 = 7u;
const STONE: u32 = 8u;
const MAT: u32 = 9u;
const LEATHER: u32 = 10u;

// The direction of the surface in the space of the tool.
var<private> facing: vec3<f32>;

// ---------------------------------------------------------------- noise

fn hash3(cell: vec3<i32>) -> vec3<f32> {
    var v = vec3<u32>(cell) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3<f32>(v >> vec3<u32>(8u)) / 16777216.0;
}

fn hash1(cell: vec3<i32>) -> f32 {
    var h = (u32(cell.x) * 0x8da6b343u) ^ (u32(cell.y) * 0xd8163841u) ^ (u32(cell.z) * 0xcb1ab31fu);
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    return f32((h ^ (h >> 15u)) >> 8u) / 16777216.0;
}

// Smooth noise from -1 to 1.
fn noise(p: vec3<f32>) -> f32 {
    let c = floor(p);
    let f = p - c;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let i = vec3<i32>(c);
    let a = mix(hash1(i), hash1(i + vec3(1, 0, 0)), w.x);
    let b = mix(hash1(i + vec3(0, 1, 0)), hash1(i + vec3(1, 1, 0)), w.x);
    let d = mix(hash1(i + vec3(0, 0, 1)), hash1(i + vec3(1, 0, 1)), w.x);
    let e = mix(hash1(i + vec3(0, 1, 1)), hash1(i + vec3(1, 1, 1)), w.x);
    return mix(mix(a, b, w.y), mix(d, e, w.y), w.z) * 2.0 - 1.0;
}

fn fbm(p: vec3<f32>) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.03 + 7.7) * 0.28 + noise(p * 4.1 + 3.1) * 0.17;
}

struct Cell {
    // Distance to the nearest centre and to the second one.
    near: f32,
    next: f32,
    id: vec3<f32>,
}

fn cells(p: vec3<f32>) -> Cell {
    let c = vec3<i32>(floor(p));
    let f = p - floor(p);
    var out = Cell(9.0, 9.0, vec3(0.0));
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let o = vec3(x, y, z);
                let h = hash3(c + o);
                let d = length(vec3<f32>(o) + 0.15 + h * 0.7 - f);
                if d < out.near {
                    out.next = out.near;
                    out.near = d;
                    out.id = h.zxy;
                } else if d < out.next {
                    out.next = d;
                }
            }
        }
    }
    return out;
}

// 1 when detail with `per_cm` waves is large enough to see, 0 when it is too small.
fn seen(per_cm: f32, pixel: f32) -> f32 {
    return 1.0 - smoothstep(0.3, 0.9, per_cm * pixel);
}

// ---------------------------------------------------------------- shared patterns

// Stretches space along the grain: many lines across it, few changes along it.
fn grain_space(place: vec3<f32>, across: f32, along: f32) -> vec3<f32> {
    let a = surface.grain.xyz;
    let p = place - surface.centre.xyz;
    let d = dot(p, a);
    let side = p - a * d;
    if surface.grain.w > 0.5 {
        let r = length(side);
        let way = side / max(r, 1e-4);
        return vec3(d * across, r * across, 0.0) + way * along * 1.5 + surface.size_seed.w * 13.1;
    }
    return side * across + a * d * along + surface.size_seed.w * 13.1;
}

// The direction of the grinding lines on the surface.
fn grain_direction(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let a = surface.grain.xyz;
    var d = a;
    if surface.grain.w > 0.5 {
        d = cross(a, p - surface.centre.xyz);
    }
    d -= n * dot(d, n);
    if dot(d, d) < 1e-8 {
        d = cross(n, select(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), abs(n.x) > 0.7));
    }
    return normalize(d);
}

// The two directions of the world of the tool that are best along the surface.
fn flat_place(p: vec3<f32>) -> vec2<f32> {
    let n = abs(facing);
    if n.y >= n.x && n.y >= n.z { return p.xz; }
    if n.x >= n.z { return p.yz; }
    return p.xy;
}

// A few thin, almost straight scratches in different directions. From 0 to 1.
fn scratches(p: vec3<f32>, pixel: f32) -> f32 {
    let q = flat_place(p);
    let seed = i32(surface.size_seed.w * 37.0);
    var total = 0.0;
    for (var i = 0; i < 5; i++) {
        let turn = 0.4 + f32(i) * 1.37;
        let way = vec2(cos(turn), sin(turn));
        let size = vec2(1.1 + 0.5 * f32(i), 0.42);
        let s = vec2(dot(q, way), dot(q, vec2(-way.y, way.x))) / size + f32(i) * 7.3;
        let cell = floor(s);
        let h = hash3(vec3<i32>(vec2<i32>(cell), seed + i * 13));
        let k = hash3(vec3<i32>(vec2<i32>(cell), seed + i * 13 + 5));
        if h.x > 0.45 { continue; }
        // One line in each cell. It stays inside the cell.
        let f = (s - cell - 0.5) * size;
        let half = size.x * (0.08 + 0.36 * k.x * k.x);
        let x = clamp(f.x - (h.y - 0.5) * (size.x - 2.0 * half) * 0.9, -half, half);
        let middle = (h.y - 0.5) * (size.x - 2.0 * half) * 0.9;
        let y = (h.z - 0.5) * 0.24 + x * (k.y - 0.5) * 0.18 + x * x * (k.z - 0.5) * 0.05;
        let d = length(vec2(f.x - middle - x, f.y - y));
        let real = 0.0016 + 0.0026 * k.z;
        let width = max(real, pixel * 0.7);
        let ends = 1.0 - smoothstep(0.5, 1.0, abs(x) / half);
        total += (1.0 - smoothstep(width * 0.4, width, d)) * (real / width) * (0.35 + 0.65 * ends) * (0.4 + 0.6 * k.y);
    }
    return min(total, 1.0);
}

// A direction across the grain. The second one is `cross(grain, across_grain())`.
fn across_grain() -> vec3<f32> {
    let a = surface.grain.xyz;
    return normalize(cross(a, select(vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), abs(a.x) > 0.7)));
}

fn year_ring(p: vec3<f32>) -> vec2<f32> {
    let a = surface.grain.xyz;
    let u = across_grain();
    let v = cross(a, u);
    let h = hash3(vec3<i32>(i32(surface.size_seed.w * 101.0), 7, 3));
    let turn = h.x * 6.283;
    let heart = (4.0 + 6.0 * h.y) * vec2(cos(turn), sin(turn));
    let d = dot(p, a);
    let warp = vec2(noise(vec3(p.x, p.y, p.z) * 0.22 + 5.0), noise(p * 0.2 + 31.0)) * 0.55;
    let q = vec2(dot(p, u), dot(p, v)) + warp + vec2(d * 0.03, 0.0) - heart;
    let r = length(q) / (0.24 * surface.scale) + 0.35 * noise(p * 0.7 + 2.0);
    let ring = floor(r);
    return vec2(r - ring, hash1(vec3<i32>(i32(ring), 11, 5)));
}

// Short dark lines in wood: the cut open pores. From 0 to 1.
fn pores(p: vec3<f32>, pixel: f32) -> f32 {
    let a = surface.grain.xyz;
    let u = across_grain();
    let bend = 0.5 * noise(p * 1.7 + 3.0);
    let side = vec2(dot(p, u), dot(p, cross(a, u))) * 52.0 / surface.scale + bend;
    let column = vec2<i32>(floor(side));
    let seed = i32(surface.size_seed.w * 53.0);
    // Each column starts at another place, so the pores do not make rows.
    let d = dot(p, a) * 3.0 / surface.scale + hash1(vec3<i32>(column, seed)) * 17.0;
    let h = hash3(vec3<i32>(column.x, column.y + seed * 7, i32(floor(d))));
    let f = vec3(fract(side) - 0.5, fract(d) - 0.5) - vec3((h.yz - 0.5) * 0.35, 0.0);
    let far = length(f * vec3(2.6, 2.6, 2.1 + 1.6 * h.y));
    return smoothstep(0.66, 0.86, h.x) * (1.0 - smoothstep(0.35, 0.95, far)) * seen(38.0 / surface.scale, pixel);
}

fn chips(p: vec3<f32>, wear: f32) -> f32 {
    let rough = noise(p * 9.0 + surface.size_seed.w) * 0.5 + noise(p * 31.0) * 0.32 + noise(p * 90.0) * 0.12;
    return smoothstep(0.0, 0.05, wear * (0.55 + surface.age) - 0.72 + rough * 0.55);
}

// A printed line at each `step` cm. The edge is one pixel soft.
fn printed(x: f32, step: f32, width: f32, pixel: f32) -> f32 {
    let d = abs(fract(x / step - 0.5) - 0.5) * step;
    let soft = max(pixel, 0.0005);
    return clamp((width * 0.5 - d) / soft + 0.5, 0.0, 1.0) * min(1.0, width / soft);
}

// ---------------------------------------------------------------- height, in cm

fn height(p: vec3<f32>, pixel: f32, mark: vec4<f32>) -> f32 {
    var h = 0.0;
    let seed = surface.size_seed.w * 7.3;
    switch surface.kind {
        case METAL: {
            h += 0.00055 * noise(grain_space(p, 45.0, 0.5)) * seen(45.0, pixel);
            h += 0.00022 * noise(grain_space(p, 140.0, 1.1)) * seen(140.0, pixel);
            h += 0.00008 * noise(grain_space(p, 420.0, 2.5)) * seen(420.0, pixel);
            h -= 0.0008 * scratches(p, pixel) * surface.age;
        }
        case WOOD: {
            let s = surface.scale;
            h -= 0.0035 * pores(p, pixel);
            h += 0.0009 * noise(grain_space(p, 55.0 / s, 0.9)) * seen(55.0, pixel);
            h += 0.0003 * noise(grain_space(p, 170.0 / s, 2.0)) * seen(170.0, pixel);
            h += 0.004 * noise(p * 2.0 + seed);
            h *= 1.0 - 0.55 * surface.gloss;
            h -= 0.0012 * scratches(p, pixel) * surface.age;
        }
        case PLASTIC, MAT: {
            h += 0.0007 * noise(p * 70.0 / surface.scale + seed) * seen(70.0 / surface.scale, pixel);
            h += 0.00025 * noise(p * 210.0 / surface.scale) * seen(210.0 / surface.scale, pixel);
            h -= 0.0009 * scratches(p, pixel) * surface.age;
        }
        case PAINT: {
            h += 0.0006 * noise(p * 14.0 + seed) + 0.0001 * noise(p * 160.0) * seen(160.0, pixel);
            h -= 0.0005 * scratches(p, pixel) * surface.age;
            h -= 0.004 * chips(p, mark.x);
        }
        case FIBRE: {
            h += 0.0004 * noise(p * 260.0) * seen(260.0, pixel);
        }
        case SPONGE: {
            let a = cells((p + 0.03 * noise(p * 14.0)) * vec3(11.0, 9.0, 11.0) / surface.scale + seed);
            let b = cells(p * 27.0 / surface.scale + 3.0);
            h -= 0.034 * a.id.y * (1.0 - smoothstep(0.1, 0.14 + 0.42 * a.id.y, a.near));
            h -= 0.011 * b.id.x * (1.0 - smoothstep(0.1, 0.14 + 0.4 * b.id.x, b.near)) * seen(27.0, pixel);
        }
        case BONE: {
            h += 0.0005 * noise(grain_space(p, 30.0, 1.2)) * seen(30.0, pixel);
            h += 0.0015 * noise(p * 3.0 + seed);
            h -= 0.0006 * scratches(p, pixel) * surface.age;
        }
        case ABRASIVE: {
            let s = surface.scale;
            let c = cells(p * 75.0 / s + seed);
            h += 0.007 * s * (0.6 + c.id.x) * (1.0 - smoothstep(0.1, 0.75, c.near)) * seen(75.0 / s, pixel) * (1.0 - 0.7 * mark.z);
        }
        case STONE: {
            h += mark.z * (0.05 * fbm(p * 5.0 + seed) + 0.012 * noise(p * 26.0) * seen(26.0, pixel));
            h += 0.00006 * noise(p * 150.0) * seen(150.0, pixel);
            h -= 0.0005 * scratches(p, pixel) * surface.age;
        }
        case LEATHER: {
            let s = surface.scale;
            let c = cells(p * 13.0 / s + seed + 0.15 * noise(p * 20.0));
            h += 0.006 * s * smoothstep(0.0, 0.35, c.next - c.near) * seen(13.0 / s, pixel);
            h += 0.0008 * noise(p * 60.0) * seen(60.0, pixel);
        }
        default: {}
    }
    return h * surface.relief;
}

// ---------------------------------------------------------------- colour

struct Look {
    color: vec3<f32>,
    rough: f32,
    metal: f32,
    coat: f32,
    dark: f32,
}

fn look(p: vec3<f32>, n: vec3<f32>, pixel: f32, mark: vec4<f32>) -> Look {
    let seed = surface.size_seed.w * 7.3;
    let wear = mark.x;
    let dirt = mark.y;
    let first = surface.color.rgb;
    let second = surface.second.rgb;
    var o = Look(first, surface.roughness, 0.0, surface.gloss, 1.0 - 0.55 * dirt);
    let broad = fbm(p * 0.9 + seed);
    let mid = fbm(p * 5.0 + seed + 9.0);
    switch surface.kind {
        case METAL: {
            let line = noise(grain_space(p, 45.0, 0.5)) * seen(45.0, pixel);
            let stain = smoothstep(0.15, 0.75, broad * 0.6 + mid * 0.5 + dirt * 0.9 - 0.12) * surface.age;
            o.metal = 1.0;
            o.color = first * (1.0 + 0.05 * line * surface.relief);
            o.color = mix(o.color, second, stain * 0.55 + dirt * 0.3);
            o.color = mix(o.color, min(first * 1.12, vec3(0.97)), wear * 0.7);
            // Finger marks and oil change the shine more than the colour.
            o.rough += 0.10 * surface.age * (broad + mid) + 0.22 * stain + 0.10 * dirt - 0.35 * o.rough * wear;
            o.rough += 0.05 * surface.relief * (1.0 - seen(140.0, pixel));
            let pit = cells(p * 6.0 + seed);
            let spot = (1.0 - smoothstep(0.03, 0.10 + 0.08 * pit.id.y, pit.near)) * step(0.72, pit.id.x) * smoothstep(0.35, 0.9, surface.age);
            o.color = mix(o.color, vec3(0.16, 0.075, 0.035), spot * 0.8);
            o.metal = 1.0 - spot * 0.8;
            o.rough = mix(o.rough, 0.8, spot);
        }
        case WOOD: {
            let ring = year_ring(p);
            let s = surface.scale;
            var late = smoothstep(0.35, 0.93, ring.x) * (1.0 - smoothstep(0.95, 1.0, ring.x));
            // Some places show strong rings, some almost none. From far away, only the average is left.
            late *= 0.35 + 0.65 * smoothstep(-0.5, 0.5, noise(p * 0.23 + seed + 3.0));
            late = mix(0.24, late, seen(3.2 / s, pixel));
            let fibre = noise(grain_space(p, 26.0 / s, 0.35)) * 0.6 * seen(26.0, pixel)
                + noise(grain_space(p, 90.0 / s, 1.2)) * 0.4 * seen(90.0, pixel);
            let pore = pores(p, pixel);
            var t = 0.10 + late * (0.18 + 0.34 * ring.y) + 0.20 * fibre + 0.16 * broad + 0.1 * (ring.y - 0.5);
            // Cut across the fibres, wood looks darker.
            t += 0.35 * pow(abs(dot(n, surface.grain.xyz)), 6.0) * (1.0 - surface.grain.w);
            o.color = mix(first, second, clamp(t, 0.0, 1.0));
            o.color *= 1.0 - 0.45 * pore;
            // Hands make wood darker and smoother with time.
            let grease = surface.age * smoothstep(-0.3, 0.7, broad + 0.5 * mid);
            o.color *= mix(vec3(1.0), vec3(0.74, 0.66, 0.56), grease * 0.55 + dirt * 0.7);
            // The mask is an old stain of oil or dye. Its border is uneven, and it follows the fibres.
            let stain = smoothstep(0.35, 0.62, mark.z + 0.16 * mid + 0.10 * fibre);
            o.color *= mix(vec3(1.0), vec3(0.50, 0.42, 0.37), stain);
            o.color = mix(o.color, o.color * 1.25 + 0.02, wear * 0.35);
            o.rough += 0.07 * fibre + 0.08 * broad - 0.10 * grease + 0.2 * pore;
            o.coat = surface.gloss * (1.0 - 0.8 * wear * surface.age) * (1.0 - 0.6 * pore);
            o.dark *= 1.0 - 0.25 * pore;
        }
        case PLASTIC, MAT: {
            let scuff = scratches(p, pixel) * surface.age;
            o.color = first * (1.0 + 0.05 * broad);
            o.color = mix(o.color, second, clamp(scuff * 0.35 + wear * surface.age * 0.30, 0.0, 0.6));
            o.color = mix(o.color, vec3(0.30, 0.25, 0.20), dirt * 0.25 * surface.age);
            o.rough += 0.10 * mid * surface.age - 0.12 * wear;
            if surface.kind == MAT && n.y > 0.6 {
                let half = surface.size_seed.xyz;
                let q = p.xz + half.xz;
                let inside = step(max(abs(p.x) - half.x, abs(p.z) - half.z), 0.012);
                let thin = max(printed(q.x, 1.0, 0.016, pixel), printed(q.y, 1.0, 0.016, pixel)) * 0.55;
                let thick = max(printed(q.x, 5.0, 0.034, pixel), printed(q.y, 5.0, 0.034, pixel));
                let edge = min(min(q.x, 2.0 * half.x - q.x), min(q.y, 2.0 * half.z - q.y));
                let tick = max(printed(q.x, 0.1, 0.012, pixel), printed(q.y, 0.1, 0.012, pixel)) * step(edge, 0.28) * 0.8 * seen(16.0, pixel);
                let rubbed = 0.72 + 0.28 * smoothstep(-0.5, 0.3, mid + broad) - scuff * 0.6;
                let ink = max(max(thin, thick), tick) * inside * rubbed;
                o.color = mix(o.color, second, clamp(ink, 0.0, 1.0));
            }
        }
        case PAINT: {
            let chip = chips(p, wear);
            o.color = mix(first * (1.0 + 0.06 * broad), vec3(0.25, 0.2, 0.16), dirt * 0.3 * surface.age);
            let scuff = scratches(p, pixel) * surface.age;
            o.color = mix(o.color, second, max(chip, scuff * 0.35));
            o.metal = chip * 0.95;
            o.rough = mix(o.rough + 0.08 * mid * surface.age, 0.36, chip);
            o.coat = surface.gloss * (1.0 - chip) * (1.0 - 0.6 * scuff);
        }
        case FIBRE: {
            let tint = mark.w - 0.5;
            o.color = first * (1.0 + 0.36 * tint);
            o.color = mix(o.color, o.color * vec3(1.08, 0.97, 0.82), clamp(tint * 1.6, 0.0, 1.0));
            o.color *= 1.0 + 0.10 * noise(p * 120.0) * seen(120.0, pixel);
            o.color = mix(o.color, second, mark.z);
            o.rough = mix(o.rough, 0.35, mark.z * 0.7 * surface.centre.w);
            o.dark = 1.0 - 0.85 * dirt;
        }
        case SPONGE: {
            let a = cells((p + 0.03 * noise(p * 14.0)) * vec3(11.0, 9.0, 11.0) / surface.scale + seed);
            let b = cells(p * 27.0 / surface.scale + 3.0);
            let hole = max(a.id.y * (1.0 - smoothstep(0.1, 0.14 + 0.42 * a.id.y, a.near)), 0.7 * b.id.x * (1.0 - smoothstep(0.1, 0.14 + 0.4 * b.id.x, b.near)) * seen(27.0, pixel));
            o.color = mix(first * (1.0 + 0.10 * broad + 0.06 * (a.id.x - 0.5)), second, hole * 0.85);
            o.color = mix(o.color, second * 0.8, clamp(dirt, 0.0, 1.0) * 0.6);
            // The mask is water: darker and with more shine.
            o.color *= 1.0 - 0.4 * mark.z;
            o.rough = mix(o.rough, 0.35, mark.z);
            o.dark *= 1.0 - 0.6 * hole;
        }
        case BONE: {
            let line = noise(grain_space(p, 22.0, 0.7)) * 0.6 * seen(22.0, pixel) + noise(grain_space(p, 70.0, 2.0)) * 0.4 * seen(70.0, pixel);
            let q = grain_space(p, 48.0, 1.9) + 1.1 * noise(p * 2.6);
            let h = hash3(vec3<i32>(floor(q)));
            let dot_ = step(0.90, h.x) * h.y * (1.0 - smoothstep(0.15, 0.45, length(fract(q) - 0.5))) * seen(42.0, pixel);
            o.color = mix(first, second, clamp(0.10 + 0.22 * line + 0.28 * broad + 0.55 * dot_ + 0.5 * dirt, 0.0, 1.0));
            o.color = mix(o.color, first * 1.04, wear * 0.4);
            o.rough += 0.06 * line + 0.08 * mid * surface.age;
        }
        case ABRASIVE: {
            let s = surface.scale;
            let c = cells(p * 75.0 / s + seed);
            let far = seen(75.0 / s, pixel);
            let grain = (1.0 - smoothstep(0.3, 0.7, c.near)) * far;
            o.color = mix(mix(first, second, 0.35), mix(second, first * (0.75 + 0.7 * c.id.y), grain), far);
            // Leather dust fills the paper where the mask is 1.
            let dust = mark.z * smoothstep(-0.6, 0.5, mid + broad);
            o.color = mix(o.color, vec3(0.60, 0.44, 0.29), dust * 0.75);
            o.rough = mix(o.rough, 0.25, grain * step(0.8, c.id.z) * (1.0 - dust));
        }
        case STONE: {
            // Uneven borders: real grains have no straight sides.
            let q = p + 0.07 * vec3(noise(p * 5.0), noise(p * 5.0 + 9.0), noise(p * 5.0 + 17.0))
                + 0.022 * vec3(noise(p * 21.0), noise(p * 21.0 + 9.0), noise(p * 21.0 + 17.0));
            let a = cells(q * 4.4 / surface.scale + seed);
            let b = cells(q * 11.0 / surface.scale + seed + 5.0);
            let cloud = noise(q * 9.0) * 0.6 + noise(q * 27.0) * 0.4;
            let fine = noise(p * 70.0) * seen(70.0, pixel);
            // Pale feldspar is milky, grey quartz is clear, so it is darker and has soft cracks.
            var c = first * (0.80 + 0.34 * a.id.x);
            c = mix(c, vec3(0.80, 0.79, 0.76), smoothstep(0.58, 0.80, a.id.y + 0.2 * cloud) * 0.75);
            let quartz = smoothstep(0.62, 0.72, a.id.z + 0.12 * cloud);
            c = mix(c, vec3(0.42, 0.41, 0.40) * (0.85 + 0.5 * a.id.y), quartz * 0.7);
            c = mix(c, vec3(0.56, 0.42, 0.35), smoothstep(0.80, 0.95, a.id.x + 0.1 * cloud) * 0.4);
            c *= 1.0 + 0.16 * cloud + 0.07 * fine;
            // Grains touch in a thin, soft line.
            c *= 1.0 - 0.22 * (1.0 - smoothstep(0.0, 0.14, a.next - a.near)) * seen(9.0 / surface.scale, pixel);
            // Black mica sits in loose groups of small flakes.
            let group = 0.24 * noise(p * 2.3 / surface.scale + seed);
            let black = smoothstep(0.80, 0.84, b.id.x + group + 0.05 * cloud);
            c = mix(c, second * (0.6 + 1.9 * b.id.z * b.id.z) * (1.0 + 0.35 * fine), black * 0.93);
            let mica = step(0.94, b.id.y) * (1.0 - black) * (1.0 - smoothstep(0.1, 0.35, b.near));
            c = mix(c, vec3(0.62, 0.56, 0.44), mica * 0.6);
            o.color = c * mix(1.0, 1.12, mark.z);
            o.rough = mix(o.rough + 0.05 * mid * surface.age - 0.05 * black, 0.78, mark.z);
        }
        case LEATHER: {
            let s = surface.scale;
            let c = cells(p * 13.0 / s + seed + 0.15 * noise(p * 20.0));
            let valley = (1.0 - smoothstep(0.0, 0.22, c.next - c.near)) * seen(13.0 / s, pixel);
            o.color = mix(first * (1.0 + 0.14 * broad), second, valley * 0.55 + dirt * 0.4);
            o.color = mix(o.color, first * 1.2, wear * surface.age * 0.5);
            o.rough += 0.15 * valley - 0.1 * surface.age * smoothstep(0.0, 0.6, broad);
        }
        default: {}
    }
    return o;
}

// ---------------------------------------------------------------- main

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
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
    let step = max(pixel * 0.6, 0.0004);
    let h = height(p, pixel, mark);
    let slope = vec2(height(p + t * step, pixel, mark) - h, height(p + b * step, pixel, mark) - h) / step;
    let bent = normalize(n - t * slope.x - b * slope.y);
    let o = look(p, n, pixel, mark);

    pbr.N = normalize(turn * bent);
    pbr.material.base_color = vec4(clamp(o.color, vec3(0.0), vec3(1.0)), 1.0);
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
    return out;
}
