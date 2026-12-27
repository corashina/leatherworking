// The materials of the screens: leather, paper, brass, thread and stars.
// All sizes are in logical pixels, so a skin looks the same in each window.
import bevy_render::globals::Globals;
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

struct Skin {
    color: vec4<f32>,
    // The second colour: the thread, or the part that is not complete.
    other: vec4<f32>,
    // Physical pixels for each logical pixel, distance of the seam from the edge, length of a
    // stitch, strength of the grain.
    size: vec4<f32>,
    // The kind, and three numbers for it.
    kind: vec4<u32>,
    // x is 1 when nothing must move.
    more: vec4<f32>,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> skin: Skin;
@group(1) @binding(1) var grain_texture: texture_2d<f32>;
@group(1) @binding(2) var grain_sampler: sampler;

const LEATHER: u32 = 0u;
const PAPER: u32 = 1u;
const TAG: u32 = 2u;
const DOME: u32 = 3u;
const STAR: u32 = 4u;
const ROW: u32 = 5u;
const SEAM: u32 = 6u;
const THREAD: u32 = 7u;
const TURN: u32 = 8u;
const RING: u32 = 9u;
const ARROW: u32 = 10u;
const SOCKET: u32 = 11u;
const WOOD: u32 = 12u;
const BARE: u32 = 13u;

// The width of a patch on the path of the levels, the same as in `choose.rs`.
const PATCH: f32 = 88.0;

const PI: f32 = 3.14159265;
const TAG_CORNER: f32 = 40.0;
const EYELET: f32 = 28.0;

// 1 inside, 0 outside, with a soft edge of one physical pixel.
fn cover(distance: f32) -> f32 {
    return clamp(0.5 - distance * skin.size.x, 0.0, 1.0);
}

fn over(below: vec4<f32>, color: vec3<f32>, alpha: f32) -> vec4<f32> {
    let a = alpha + below.a * (1.0 - alpha);
    return vec4<f32>((color * alpha + below.rgb * below.a * (1.0 - alpha)) / max(a, 1e-4), a);
}

fn corner_radius(p: vec2<f32>, radii: vec4<f32>) -> f32 {
    return select(select(radii.x, radii.w, p.y > 0.0), select(radii.y, radii.z, p.y > 0.0), p.x > 0.0);
}

// `p` is from the middle.
fn rounded_box(p: vec2<f32>, half: vec2<f32>, radii: vec4<f32>) -> f32 {
    let r = corner_radius(p, radii);
    let q = abs(p) - half + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - r;
}

// The distance along the line of a rounded box, from the top left, and the full length.
fn along_box(place: vec2<f32>, half: vec2<f32>, radii: vec4<f32>) -> vec2<f32> {
    let p = place + half;
    let w = half.x * 2.0;
    let h = half.y * 2.0;
    let arcs = radii * PI * 0.5;
    let top = w - radii.x - radii.y;
    let right = h - radii.y - radii.z;
    let bottom = w - radii.z - radii.w;
    let left = h - radii.w - radii.x;
    let at_right = arcs.x + top + arcs.y;
    let at_bottom = at_right + right + arcs.z;
    let at_left = at_bottom + bottom + arcs.w;
    let all = at_left + left;
    var s: f32;
    if p.x < radii.x && p.y < radii.x {
        s = atan2(radii.x - p.y, radii.x - p.x) * radii.x;
    } else if p.x > w - radii.y && p.y < radii.y {
        s = arcs.x + top + atan2(p.x - w + radii.y, radii.y - p.y) * radii.y;
    } else if p.x > w - radii.z && p.y > h - radii.z {
        s = at_right + right + atan2(p.y - h + radii.z, p.x - w + radii.z) * radii.z;
    } else if p.x < radii.w && p.y > h - radii.w {
        s = at_bottom + bottom + atan2(radii.w - p.x, p.y - h + radii.w) * radii.w;
    } else {
        let sides = vec4<f32>(p.y, w - p.x, h - p.y, p.x);
        let nearest = min(min(sides.x, sides.y), min(sides.z, sides.w));
        if nearest == sides.x {
            s = arcs.x + p.x - radii.x;
        } else if nearest == sides.y {
            s = at_right + p.y - radii.y;
        } else if nearest == sides.z {
            s = at_bottom + w - p.x - radii.z;
        } else {
            s = at_left + h - p.y - radii.w;
        }
    }
    return vec2<f32>(s, all);
}

fn capsule(p: vec2<f32>, half_length: f32, radius: f32) -> f32 {
    return length(vec2<f32>(max(abs(p.x) - half_length, 0.0), p.y)) - radius;
}

// One row of stitches. `s` is the place along the row, `d` the distance to its middle.
fn stitches(s: f32, d: f32, all: f32, size: f32, width: f32) -> f32 {
    let count = max(round(all / (size * 1.55)), 1.0);
    let pitch = all / count;
    let u = fract(s / pitch) * pitch - pitch * 0.5;
    return capsule(vec2<f32>(u, d), size * 0.5 - width * 0.5, width * 0.5);
}

fn seam(below: vec4<f32>, p: vec2<f32>, half: vec2<f32>, radii: vec4<f32>) -> vec4<f32> {
    let inset = skin.size.y;
    let length = skin.size.z;
    let width = clamp(length * 0.26, 1.7, 3.0);
    let inner = half - inset;
    let r = min(max(radii - inset, vec4<f32>(3.0)), vec4<f32>(min(inner.x, inner.y)));
    var out = below;
    // The thread pulls the leather down.
    let groove = abs(rounded_box(p, inner, r));
    out = over(out, below.rgb * 0.55, 0.5 * (1.0 - smoothstep(0.0, width * 1.5, groove)));
    let shifted = p - vec2<f32>(0.4, 1.3);
    let low = along_box(shifted, inner, r);
    let shadow = stitches(low.x, rounded_box(shifted, inner, r), low.y, length, width);
    out = over(out, vec3<f32>(0.0), 0.55 * (1.0 - smoothstep(-0.8, 0.8, shadow)));
    let place = along_box(p, inner, r);
    let d = rounded_box(p, inner, r);
    let thread = stitches(place.x, d, place.y, length, width);
    let round = 1.0 - 0.35 * clamp((thread + width * 0.5) / (width * 0.5), 0.0, 1.0);
    return over(out, skin.other.rgb * round, skin.other.a * cover(thread));
}

fn material_color(p: vec2<f32>, color: vec3<f32>, strength: f32) -> vec3<f32> {
    let fine = textureSampleLevel(grain_texture, grain_sampler, p / 330.0, 0.0).r - 0.5;
    let spots = textureSampleLevel(grain_texture, grain_sampler, p / 900.0, 0.0).g - 0.5;
    return color * clamp(1.0 + fine * strength * 1.1 + spots * strength * 0.9, 0.2, 2.0);
}

const LAMP: vec3<f32> = vec3<f32>(1.0, 0.72, 0.42);

// The relief of the grain at `p`: a slope to the right and down.
fn relief(p: vec2<f32>) -> vec2<f32> {
    let step = 1.1;
    let here = textureSampleLevel(grain_texture, grain_sampler, p / 330.0, 0.0).r;
    let right = textureSampleLevel(grain_texture, grain_sampler, (p + vec2<f32>(step, 0.0)) / 330.0, 0.0).r;
    let down = textureSampleLevel(grain_texture, grain_sampler, (p + vec2<f32>(0.0, step)) / 330.0, 0.0).r;
    return vec2<f32>(right - here, down - here);
}

// A band of light that goes across a thing from the left to the right, then waits. `along` is in
// logical pixels, `wide` is the width of the band. 0 to 1.
fn sweep(along: f32, length: f32, wide: f32, wait: f32, start: f32) -> f32 {
    if skin.more.x > 0.5 {
        return 0.0;
    }
    let t = fract(globals.time / wait + start) * wait / 0.85;
    let at = mix(-wide * 2.0, length + wide * 2.0, t);
    let d = (along - at) / wide;
    return exp(-d * d) * step(t, 1.0);
}

// The lamp at the top left shines on waxed leather. The grain breaks the light.
fn wax(place: vec2<f32>, size: vec2<f32>, color: vec3<f32>) -> vec3<f32> {
    let slope = relief(place) * skin.size.w;
    // Light from the top left: a side that looks there is bright.
    var out = color * clamp(1.0 + (slope.x + slope.y) * 0.75, 0.75, 1.35);
    let wide = max(size, vec2<f32>(260.0, 120.0));
    let to = (place - vec2<f32>(size.x * 0.24, -0.04 * size.y)) / wide;
    let near = exp(-dot(to, to) * 3.2);
    let grain = clamp(0.75 + (slope.x + slope.y) * 2.4, 0.2, 1.7);
    out += LAMP * (color * 0.55 + 0.018) * near * grain;
    return out;
}

fn leather(p: vec2<f32>, half: vec2<f32>, radii: vec4<f32>) -> vec4<f32> {
    let d = rounded_box(p, half, radii);
    // The edge is round: light comes from above.
    let up = rounded_box(p - vec2<f32>(0.0, 1.0), half, radii) - d;
    var color = wax(p + half, half * 2.0, material_color(p + half, skin.color.rgb, skin.size.w));
    // A hot iron made the border darker. It has more colour than the middle.
    let burnt = exp(min(d, 0.0) / 9.0);
    color *= mix(vec3<f32>(1.0), vec3<f32>(0.80, 0.68, 0.60), burnt * 0.75);
    let edge = exp(min(d, 0.0) / 2.2);
    color *= 1.0 + edge * select(up * 0.85, up * 0.45, up > 0.0);
    color += vec3<f32>(0.16, 0.115, 0.06) * exp(min(d, 0.0) * 1.1) * max(up, 0.0);
    if skin.kind.z > 0u {
        let place = p + half;
        let band = sweep(place.x + place.y * 0.6, half.x * 2.0 + half.y, 26.0, 5.5, 0.0);
        color += LAMP * (color * 1.1 + 0.05) * band;
    }
    // A little more light at the top of a large piece.
    color *= mix(1.08, 0.90, clamp(p.y / (half.y * 2.0) + 0.5, 0.0, 1.0));
    var out = vec4<f32>(color, 1.0);
    if skin.size.y > 0.0 {
        out = seam(out, p, half, radii);
    }
    if skin.kind.y > 0u {
        // Marks the selected one.
        let line = abs(d + 2.5) - 2.0;
        out = over(out, vec3<f32>(1.0, 0.76, 0.36), cover(line));
    }
    out.a *= cover(d);
    return out;
}

fn paper(p: vec2<f32>, half: vec2<f32>, d: f32) -> vec4<f32> {
    let place = p + half;
    var color = material_color(place * 1.7, skin.color.rgb, skin.size.w);
    let across = clamp((place.x / (half.x * 2.0) + place.y / (half.y * 2.0)) * 0.5, 0.0, 1.0);
    color *= mix(1.04, 0.90, across);
    color *= 1.0 - 0.16 * exp(min(d, 0.0) / 5.0);
    var out = vec4<f32>(color, 1.0);
    if skin.kind.y > 0u {
        out = over(out, skin.other.rgb, cover(abs(d + 2.5) - 1.5));
    }
    out.a = cover(d);
    return out;
}

fn tag(p: vec2<f32>, half: vec2<f32>) -> vec4<f32> {
    let cut = (abs(p.x) - half.x - p.y - half.y + TAG_CORNER) * 0.7071;
    let d = max(rounded_box(p, half, vec4<f32>(4.0)), cut);
    var out = paper(p, half, d);
    let eye = length(p + vec2<f32>(0.0, half.y - EYELET));
    let ring = abs(eye - 11.0) - 4.0;
    let turn = (p.y + half.y - EYELET) / 15.0;
    out = over(out, vec3<f32>(0.0), 0.30 * (1.0 - smoothstep(0.0, 4.0, ring)) * cover(d));
    out = over(out, vec3<f32>(0.62, 0.36, 0.09) * (1.0 - 0.45 * turn), cover(ring));
    out = over(out, vec3<f32>(0.02, 0.01, 0.006), cover(eye - 7.0));
    return out;
}

fn dome(p: vec2<f32>, half: vec2<f32>) -> vec4<f32> {
    let r = min(half.x, half.y);
    let q = p / r;
    let d = length(p) - r;
    let light = clamp(1.0 - length(q - vec2<f32>(-0.32, -0.38)) * 0.72, 0.0, 1.0);
    var color = mix(vec3<f32>(0.16, 0.075, 0.012), vec3<f32>(0.74, 0.42, 0.10), smoothstep(0.0, 0.65, light));
    color = mix(color, vec3<f32>(1.0, 0.88, 0.56), smoothstep(0.70, 1.0, light));
    if skin.kind.y > 0u {
        // A coin has a raised edge.
        let rim = smoothstep(0.10, 0.0, abs(length(q) - 0.74));
        color = mix(color, vec3<f32>(0.30, 0.15, 0.03), rim * 0.7);
    }
    // The light of the lamp moves over the brass. A coin and a rivet have different times.
    let band = sweep(q.x + q.y + 1.6, 3.2, 0.32, 4.7, half.x * 0.137);
    color += vec3<f32>(1.0, 0.80, 0.42) * band * 0.55;
    return vec4<f32>(color, cover(d));
}

fn star_distance(place: vec2<f32>, r: f32, inner: f32) -> f32 {
    let k1 = vec2<f32>(0.809016994, -0.587785252);
    let k2 = vec2<f32>(-k1.x, k1.y);
    var p = vec2<f32>(abs(place.x), -place.y);
    p -= 2.0 * max(dot(k1, p), 0.0) * k1;
    p -= 2.0 * max(dot(k2, p), 0.0) * k2;
    p.x = abs(p.x);
    p.y -= r;
    let ba = inner * vec2<f32>(-k1.y, k1.x) - vec2<f32>(0.0, 1.0);
    let h = clamp(dot(p, ba) / dot(ba, ba), 0.0, r);
    return length(p - ba * h) * sign(p.y * ba.x - p.x * ba.y);
}

fn star(p: vec2<f32>, half: vec2<f32>) -> vec4<f32> {
    let size = min(half.x, half.y);
    let round = size * 0.07;
    let r = size * 0.86;
    // The middle of a star is lower than the middle of its box.
    let q = p - vec2<f32>(0.0, size * 0.06);
    let d = star_distance(q, r, 0.46) - round;
    let line = clamp(size * 0.045, 0.7, 2.0);
    if skin.kind.y == 0u {
        var out = vec4<f32>(skin.color.rgb, skin.color.a * cover(d));
        return over(out, skin.other.rgb, skin.other.a * cover(abs(d + line * 0.5) - line * 0.5));
    }
    var out = vec4<f32>(vec3<f32>(0.0), 0.55 * (1.0 - smoothstep(-1.0, size * 0.16, star_distance(q - vec2<f32>(0.0, size * 0.07), r, 0.46) - round)));
    // Ten flat sides, like a brass star that a hand filed.
    let sector = floor(atan2(q.x, -q.y) / (PI / 5.0));
    let side = abs(sector) % 2.0;
    let middle = (sector + 0.5) * PI / 5.0;
    let facing = dot(vec2<f32>(sin(middle), -cos(middle)), normalize(vec2<f32>(-0.5, -0.85)));
    let edge = clamp(-d / (size * 0.5), 0.0, 1.0);
    let light = 0.50 + 0.26 * facing + select(-0.10, 0.12, side < 0.5) + 0.10 * edge;
    var color = mix(vec3<f32>(0.26, 0.12, 0.016), vec3<f32>(0.80, 0.47, 0.10), smoothstep(0.1, 0.6, light));
    color = mix(color, vec3<f32>(1.0, 0.83, 0.44), smoothstep(0.55, 1.0, light));
    color = mix(vec3<f32>(0.10, 0.045, 0.008), color, 1.0 - cover(-(d + line)));
    let band = sweep(q.x + q.y * 0.5 + r * 1.3, r * 2.6, r * 0.22, 6.1, 0.35);
    color += vec3<f32>(1.0, 0.84, 0.50) * band * 0.8;
    return over(out, color, cover(d));
}

fn slanted(p: vec2<f32>, half_length: f32, radius: f32, slope: f32) -> f32 {
    let along = normalize(vec2<f32>(1.0, -slope));
    let q = vec2<f32>(dot(p, along), dot(p, vec2<f32>(-along.y, along.x)));
    return capsule(q, half_length, radius);
}

// `kind.y` stitches, `kind.z` of them complete. `kind.w` is 1 when the others are open holes.
fn stitch_row(place: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let all = f32(max(skin.kind.y, 1u));
    // A short row starts at the left.
    let pitch = min(size.x / all, size.y * 3.2);
    let index = clamp(floor(place.x / pitch), 0.0, all - 1.0);
    let p = place - vec2<f32>((index + 0.5) * pitch, size.y * 0.5);
    let radius = min(size.y * 0.17, pitch * 0.23);
    let half_length = max(min(pitch * 0.38, size.y * 0.85) - radius, 0.0);
    let slope = select(0.55, 0.28, pitch > 24.0);
    if index < f32(skin.kind.z) {
        let shadow = slanted(p - vec2<f32>(0.3, 1.5), half_length, radius, slope);
        var out = vec4<f32>(vec3<f32>(0.0), 0.42 * (1.0 - smoothstep(-1.0, 1.0, shadow)));
        let d = slanted(p, half_length, radius, slope);
        let light = 1.05 - 0.35 * clamp((p.y + p.x * slope) / radius * 0.5 + 0.5, 0.0, 1.0);
        return over(out, skin.color.rgb * light, skin.color.a * cover(d));
    }
    if skin.kind.w > 0u {
        let d = slanted(p, radius * 0.45, radius * 0.62, 0.5);
        var out = vec4<f32>(1.0, 0.86, 0.62, 0.5 * cover(d - 0.9) * step(0.0, p.y));
        return over(out, skin.other.rgb, skin.other.a * cover(d));
    }
    return vec4<f32>(skin.other.rgb, skin.other.a * cover(slanted(p, half_length, radius * 0.9, slope)));
}

// A straight seam along the longer side.
fn straight_seam(place: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let tall = size.y > size.x;
    let p = select(place, place.yx, tall);
    let s = select(size, size.yx, tall);
    let width = clamp(skin.size.z * 0.26, 1.7, 3.0);
    let d = p.y - s.y * 0.5;
    var out = vec4<f32>(vec3<f32>(0.0), 0.34 * (1.0 - smoothstep(0.0, width * 1.6, abs(d))));
    let shadow = stitches(p.x - 0.4, d - select(1.3, 0.8, tall), s.x, skin.size.z, width);
    out = over(out, vec3<f32>(0.0), 0.5 * (1.0 - smoothstep(-0.8, 0.8, shadow)));
    return over(out, skin.other.rgb, cover(stitches(p.x, d, s.x, skin.size.z, width)));
}

// `kind.z` is 1 for a sewn thread, and 0 for a row of open holes.
fn long_thread(s: f32, d: f32, all: f32) -> vec4<f32> {
    if skin.kind.z == 0u {
        let pitch = all / max(round(all / 15.0), 1.0);
        let u = fract(s / pitch) * pitch - pitch * 0.5;
        let hole = length(vec2<f32>(u, d)) - 2.4;
        let light = length(vec2<f32>(u, d - 1.0)) - 2.6;
        var out = vec4<f32>(0.42, 0.27, 0.18, 0.55 * cover(light));
        return over(out, vec3<f32>(0.008, 0.004, 0.002), 0.9 * cover(hole));
    }
    let shadow = stitches(s, d - 2.0, all, 15.0, 5.6);
    var out = vec4<f32>(vec3<f32>(0.0), 0.55 * (1.0 - smoothstep(-1.5, 1.5, shadow)));
    let thread = stitches(s, d, all, 15.0, 5.0);
    let light = 1.04 - 0.30 * clamp(d / 5.0 + 0.5, 0.0, 1.0);
    return over(out, skin.other.rgb * light, cover(thread));
}

// From one side of the box to the other. `kind.y` is 1 when it goes down.
fn wave(place: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let edge = 6.0;
    let high = size.y - 2.0 * edge;
    let t = clamp(place.x / size.x, 0.0, 1.0);
    var y = t * t * (3.0 - 2.0 * t);
    var slope = 6.0 * t * (1.0 - t) * high / size.x;
    if skin.kind.y == 0u {
        y = 1.0 - y;
        slope = -slope;
    }
    let steep = sqrt(1.0 + slope * slope);
    return long_thread(place.x, (place.y - edge - y * high) / steep, size.x);
}

// The end of a row: half an ellipse from the top to the bottom. `kind.y` is 1 on the right side.
fn turn(place: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let edge = 6.0;
    let x = select(size.x - place.x, place.x, skin.kind.y == 1u);
    let p = vec2<f32>(x, place.y - size.y * 0.5);
    // The two patches cover the ends.
    if length(vec2<f32>(x, size.y * 0.5 - edge - abs(p.y))) < PATCH * 0.5 {
        return vec4<f32>(0.0);
    }
    let r = vec2<f32>(size.x - edge, size.y * 0.5 - edge);
    let g = length(p / r);
    let d = (g - 1.0) * g / max(length(p / (r * r)), 1e-4);
    let angle = atan2(p.y / r.y, p.x / r.x) + PI * 0.5;
    let mean = PI * sqrt((r.x * r.x + r.y * r.y) * 0.5);
    return long_thread(angle / PI * mean, d, mean);
}

// A ring that shows the next place. `kind.y` is 1 when it moves.
fn ring(p: vec2<f32>, half: vec2<f32>) -> vec4<f32> {
    let phase = select(0.35, 0.5 + 0.5 * sin(globals.time * 4.2), skin.kind.y == 1u);
    let r = min(half.x, half.y) * mix(0.56, 0.66, phase);
    let d = abs(length(p) - r);
    var out = vec4<f32>(skin.color.rgb, 0.45 * exp(-d / 5.0) * cover(length(p) - min(half.x, half.y)));
    out = over(out, vec3<f32>(0.0), 0.55 * cover(d - 3.6));
    return over(out, skin.color.rgb, cover(d - 2.1));
}

// It points to the right.
fn arrow(p: vec2<f32>, half: vec2<f32>) -> vec4<f32> {
    let tip = half.x - 7.0;
    let shaft = capsule(p - vec2<f32>(-4.0, 0.0), half.x - 11.0, 0.0);
    let q = vec2<f32>(p.x - tip, abs(p.y));
    let wing = normalize(vec2<f32>(-1.0, 0.95));
    let along = clamp(dot(q, wing), 0.0, half.y * 0.95);
    let d = min(shaft, length(q - wing * along));
    var out = vec4<f32>(vec3<f32>(0.0), 0.6 * cover(d - 4.4));
    return over(out, skin.color.rgb, cover(d - 2.4));
}

// A place that is cut into the leather.
fn socket(p: vec2<f32>, half: vec2<f32>, radii: vec4<f32>) -> vec4<f32> {
    let d = rounded_box(p, half, radii);
    let low = rounded_box(p - vec2<f32>(0.0, 3.0), half, radii);
    let shade = 1.0 - smoothstep(-6.0, 0.0, low);
    var out = vec4<f32>(skin.color.rgb, skin.color.a + (1.0 - skin.color.a) * 0.5 * (1.0 - shade));
    let light = cover(abs(d + 0.6) - 0.6) * clamp(p.y / half.y, 0.0, 1.0);
    out = over(out, skin.other.rgb, skin.other.a * light);
    out.a *= cover(d);
    return out;
}

// The bench below the full screens: long planks in the light of a lamp at the top left.
fn wood(place: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let wide = 118.0;
    let plank = floor(place.y / wide);
    let v = fract(place.y / wide) * wide;
    let shift = vec2<f32>(fract(plank * 0.379) * 700.0, plank * 37.0);
    let p = place + shift;
    let bend = textureSampleLevel(grain_texture, grain_sampler, p / vec2<f32>(2600.0, 900.0), 0.0).g - 0.5;
    let line = textureSampleLevel(grain_texture, grain_sampler, vec2<f32>(p.x / 5200.0, p.y / 210.0 + bend * 0.42), 0.0).g - 0.5;
    let rings = sin((p.y + bend * 150.0 + line * 60.0) * 0.42) * 0.5;
    let fine = textureSampleLevel(grain_texture, grain_sampler, vec2<f32>(p.x / 3000.0, p.y / 330.0), 0.0).r - 0.5;
    var color = skin.color.rgb * (1.0 + line * 0.75 + rings * 0.10 + fine * 0.30 + (fract(plank * 0.618) - 0.5) * 0.18);
    let gap = min(v, wide - v);
    color *= 1.0 - 0.75 * (1.0 - smoothstep(0.4, 2.2, gap));
    let lamp = length((place - vec2<f32>(size.x * 0.30, size.y * 0.12)) / vec2<f32>(size.x * 0.85, size.y * 1.05));
    color *= mix(vec3<f32>(1.75, 1.45, 1.12), vec3<f32>(0.34, 0.30, 0.30), smoothstep(0.0, 1.0, lamp));
    return vec4<f32>(color, 1.0);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = in.size / skin.size.x;
    let place = in.uv * size;
    let half = size * 0.5;
    let p = place - half;
    let radii = min(in.border_radius_x / skin.size.x, vec4<f32>(min(half.x, half.y)));
    switch skin.kind.x {
        case LEATHER: { return leather(p, half, radii); }
        case PAPER: { return paper(p, half, rounded_box(p, half, radii)); }
        case TAG: { return tag(p, half); }
        case DOME: { return dome(p, half); }
        case STAR: { return star(p, half); }
        case ROW: { return stitch_row(place, size); }
        case SEAM: { return straight_seam(place, size); }
        case THREAD: { return wave(place, size); }
        case TURN: { return turn(place, size); }
        case RING: { return ring(p, half); }
        case ARROW: { return arrow(p, half); }
        case BARE: { return vec4<f32>(0.0); }
        case WOOD: { return wood(place, size); }
        default: { return socket(p, half, radii); }
    }
}
