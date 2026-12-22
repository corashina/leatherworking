// The surfaces of the later leathers. All lengths are in mm.
// `leathers.rs` gives the numbers of each leather. `look.rs` has the same list of kinds.
import leather_render::shaders::noise::{hash2, value, fbm, visible};

const PEBBLE: u32 = 1u;
const FINE: u32 = 2u;
const NAP: u32 = 3u;
const CROCODILE: u32 = 4u;
const QUILL: u32 = 5u;
const SHELL: u32 = 6u;
const PATENT: u32 = 7u;
const RAWHIDE: u32 = 8u;
const HAIR: u32 = 9u;

struct Surface {
    height: f32,
    // The part of the colour that is the deep colour: creases, pores and pits. 0 to 1.
    deep: f32,
    // A factor for the colour.
    tone: f32,
    // More or less roughness.
    rough: f32,
}

// What the surface needs to know about its leather and its place.
struct Place {
    p: vec2<f32>,
    pixel: f32,
    kind: u32,
    // The size of the main detail.
    size: f32,
    // The height of the main detail.
    relief: f32,
    pores: f32,
    seed: u32,
    // How much the leather bends here, 0 to 1, and the size of its wrinkles.
    bend: f32,
    crease: f32,
    // The direction across the bend.
    across: vec2<f32>,
    // The view direction on the piece. Clear leather uses it to show its inside.
    view: vec2<f32>,
}

const TURN: mat2x2<f32> = mat2x2<f32>(0.906, 0.423, -0.423, 0.906);

fn wave2(p: vec2<f32>, seed: u32) -> vec2<f32> {
    return vec2<f32>(value(p, seed), value(p + 31.7, seed + 1u)) - 0.5;
}

// Cells with random centres. x: distance to the border, 0 at the border. y: distance to the centre.
// zw: two random numbers of the cell.
fn cells(q: vec2<f32>, jitter: f32, seed: u32) -> vec4<f32> {
    let c = vec2<i32>(floor(q));
    let f = fract(q);
    var first = 9.0;
    var second = 9.0;
    var id = vec2<f32>(0.0);
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            let step = vec2<i32>(x, y);
            let h = hash2(c + step, seed);
            let d = vec2<f32>(step) + 0.5 + (h - 0.5) * jitter - f;
            let far = dot(d, d);
            if far < first {
                second = first;
                first = far;
                id = h;
            } else if far < second {
                second = far;
            }
        }
    }
    let near = sqrt(first);
    return vec4<f32>(sqrt(second) - near, near, id);
}

// The smaller of two numbers, with a soft change between them.
fn soft_min(a: f32, b: f32, soft: f32) -> f32 {
    let h = max(soft - abs(a - b), 0.0) / soft;
    return min(a, b) - h * h * soft * 0.25;
}

// 0 at the border of a cell, 1 on its top. The corners are lower, so the cell is round.
fn round_cell(cell: vec4<f32>, wide: f32) -> f32 {
    let x = clamp(soft_min(cell.x, (0.86 - cell.y) * 1.25, 0.35) / wide, 0.0, 1.0);
    return x * (2.0 - x);
}

// Small round holes, 0 to 1. Each hole stays in its cell. `rows`: 1 puts them in lines.
fn holes(q: vec2<f32>, apart: f32, radius: f32, share: f32, rows: f32, seed: u32) -> f32 {
    let c = floor(q / apart);
    let cell = vec2<i32>(c);
    let h = hash2(cell, seed);
    let k = hash2(cell, seed + 1u);
    let loose = vec2<f32>(0.5, 0.5 * (1.0 - rows * 0.8));
    let to = (fract(q / apart) - 0.5 - (h - 0.5) * loose) * apart;
    let r = radius * (0.7 + 0.6 * k.y);
    return step(k.x, share) * (0.4 + 0.6 * h.x) * (1.0 - smoothstep(r * 0.35, r * 1.35, length(to * vec2<f32>(1.0, 0.75))));
}

// Groups of 3 or 4 holes on a small arc, as on goatskin.
fn half_moons(q: vec2<f32>, apart: f32, seed: u32) -> f32 {
    let cell = vec2<i32>(floor(q / apart));
    let h = hash2(cell, seed);
    let to = (fract(q / apart) - 0.5 - (h - 0.5) * 0.35) * apart;
    let r = apart * 0.24;
    let on_arc = 1.0 - smoothstep(0.02, 0.055, abs(length(to + vec2<f32>(0.0, r * 0.5)) - r));
    let angle = atan2(to.y + r * 0.5, to.x);
    let dots = smoothstep(0.1, 0.8, sin(angle * 7.0 + h.x * 6.0));
    return on_arc * dots * step(0.25, angle) * step(angle, 2.9) * step(0.2, h.y);
}

// Raised cells with soft creases between them.
fn pebble(at: Place) -> Surface {
    let s = at.seed;
    let size = at.size;
    // The cells are long in one direction, and this changes slowly.
    let q = TURN * (at.p + wave2(at.p * 0.22 / size, s + 60u) * size * 1.1 + wave2(at.p * 0.9 / size, s + 62u) * size * 0.34 + wave2(at.p * 2.6 / size, s + 72u) * size * 0.12);
    let long = vec2<f32>(0.92, 1.09);
    let big = cells(q * long / size, 0.80, s + 64u);
    let small = cells(TURN * q * long * 2.3 / size + 7.0, 0.95, s + 65u);
    // Some creases are deep. Some almost disappear, so that two cells become one.
    let strong = smoothstep(0.12, 0.62, value(q * 0.75 / size, s + 66u));
    let weak = smoothstep(0.45, 0.85, value(q * 0.9 / size + 9.0, s + 67u));
    let dome = round_cell(big, 0.62);
    let fold = round_cell(small, 0.55);
    let seen = visible(size * 0.45, at.pixel);
    var out: Surface;
    out.height = at.relief * (mix(1.0, dome, 0.35 + 0.65 * strong) + 0.34 * mix(1.0, fold, weak) + 0.22 * (big.z - 0.5)) * seen;
    // The skin on each pebble has a fine net.
    let net = cells(q * 5.4 / max(size, 0.8), 0.9, s + 68u);
    let fine = visible(0.16, at.pixel);
    out.height += at.relief * 0.085 * round_cell(net, 0.6) * fine;
    let line = 1.0 - smoothstep(0.0, 0.62, dome);
    out.deep = max(line * line * (0.25 + 0.55 * strong), pow(1.0 - smoothstep(0.0, 0.5, fold), 2.0) * weak * 0.30) * seen;
    let hole = holes(q, size * 0.55, 0.045, at.pores, 0.0, s + 69u) * visible(0.1, at.pixel);
    out.height -= hole * 0.02;
    out.deep = max(out.deep, hole * 0.7);
    out.tone = 1.0 + (big.w - 0.5) * 0.07 + (dome - 0.6) * 0.10;
    // Touch makes the tops smooth.
    out.rough = (1.0 - dome) * 0.14 + (1.0 - seen) * 0.10;
    return out;
}

// Smooth leather: a fine net of skin lines and small pores.
fn fine_grain(at: Place) -> Surface {
    let s = at.seed;
    let q = TURN * (at.p + wave2(at.p * 0.35, s + 60u) * 1.1 + wave2(at.p * 1.7, s + 62u) * 0.22);
    let net = cells(q * vec2<f32>(0.82, 1.2) / at.size, 0.95, s + 64u);
    let wide = cells(q * vec2<f32>(0.75, 1.25) / (at.size * 3.3), 0.95, s + 65u);
    let place = 0.15 + 1.15 * smoothstep(0.25, 0.85, value(at.p * 0.23, s + 66u));
    let seen = visible(at.size * 0.6, at.pixel);
    let wide_seen = visible(at.size * 1.8, at.pixel);
    var out: Surface;
    let cell = 1.0 - (1.0 - round_cell(net, 0.6)) * (0.35 + 0.65 * net.z);
    let slow = 1.0 - (1.0 - round_cell(wide, 0.6)) * (0.25 + 0.75 * wide.w);
    out.height = at.relief * place * (cell * seen + 0.9 * slow * wide_seen);
    out.height += (fbm(at.p * 0.33, s + 8u) - 0.5) * 0.05;
    out.height += (value(q * 8.5, s + 5u) + value(TURN * q * 15.0, s + 6u) * 0.6 - 0.8) * 0.0030 * visible(0.1, at.pixel);
    let hole = max(
        holes(q, at.size * 1.55, 0.034, at.pores, 0.2, s + 67u),
        holes(q + 3.1, at.size * 1.15, 0.022, at.pores * 0.8, 0.2, s + 69u) * 0.6,
    ) * visible(0.075, at.pixel);
    out.height -= hole * 0.012;
    // Long soft lines from the neck of the animal.
    let line = value(vec2<f32>(q.x * 0.06, q.y * 0.42), s + 70u);
    let there = smoothstep(0.50, 0.80, value(at.p * 0.06 + 5.0, s + 71u));
    let neck = there * (1.0 - smoothstep(0.0, 0.10, abs(line - 0.5)));
    out.height -= neck * 0.007;
    out.deep = clamp(hole * 0.75 + (1.0 - cell) * 0.10 * place * seen + (1.0 - slow) * 0.05 * place * wide_seen + neck * 0.05, 0.0, 1.0);
    out.tone = 1.0 + (wide.z - 0.5) * 0.03;
    out.rough = (1.0 - seen) * 0.05 + hole * 0.15;
    return out;
}

// One layer of fibres. x: height, 0 to 1. y: the tone of this fibre.
fn fibre(p: vec2<f32>, angle: f32, long: f32, wide: f32, seed: u32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    let bent = p + wave2(p / (long * 0.8), seed) * long * 0.65;
    let q = vec2<f32>(c * bent.x + s * bent.y, -s * bent.x + c * bent.y) / vec2<f32>(long, wide);
    let row = floor(q.y);
    let h = hash2(vec2<i32>(i32(row), 3), seed + 2u);
    let along = q.x + h.x * 13.0;
    let k = hash2(vec2<i32>(i32(floor(along)), i32(row)), seed + 3u);
    let round = 1.0 - pow(abs(fract(q.y) * 2.0 - 1.0), 2.0);
    let end = smoothstep(0.0, 0.25, fract(along)) * smoothstep(1.0, 0.6, fract(along));
    return vec2<f32>(round * end * (0.35 + 0.65 * k.x), k.y);
}

// Loose fibres that lie over each other. `size` is their length.
fn nap(at: Place) -> Surface {
    let s = at.seed;
    let wide = 0.030 + 0.022 * at.size;
    var best = vec2<f32>(0.0, 0.5);
    for (var i = 0u; i < 6u; i += 1u) {
        let angle = 0.35 + (f32(i) - 2.5) * 0.47 + (hash2(vec2<i32>(i32(i), 1), s).x - 0.5) * 0.3;
        let offset = hash2(vec2<i32>(i32(i), 2), s) * 20.0;
        var one = fibre(at.p + offset, angle, at.size * (0.7 + 0.12 * f32(i)), wide, s + 80u + i * 4u);
        one.x *= 0.72 + 0.056 * f32(i);
        if one.x > best.x { best = one; }
    }
    let seen = visible(wide * 2.2, at.pixel);
    // Small tufts, and wide areas where the nap lies in one direction.
    let tuft = fbm(at.p * vec2<f32>(1.3, 1.7) / at.size, s + 110u) - 0.5;
    let brushed = fbm(at.p * vec2<f32>(0.055, 0.10) + wave2(at.p * 0.05, s + 112u) * 1.6, s + 114u) - 0.5;
    let stroke = value(vec2<f32>(at.p.x * 0.05 + at.p.y * 0.02, at.p.y * 0.55 - at.p.x * 0.16), s + 118u) - 0.5;
    var out: Surface;
    out.height = at.relief * (best.x * seen + tuft * 1.5);
    let hole = holes(TURN * at.p + wave2(at.p * 0.5, s + 116u) * 0.6, 0.42, 0.045, at.pores, 0.3, s + 120u) * visible(0.09, at.pixel);
    out.height -= hole * 0.014;
    out.deep = (1.0 - smoothstep(0.02, 0.42, best.x)) * 0.62 * seen + (1.0 - seen) * 0.2;
    out.deep = max(out.deep, hole * 0.75);
    out.tone = 1.0 + (best.y - 0.5) * 0.34 * seen + tuft * 0.42 * min(at.size * 1.6, 1.0) + brushed * 0.36 + stroke * 0.16;
    out.rough = 0.0;
    return out;
}

// A pattern of scales in rows, pressed by a machine.
fn crocodile(at: Place) -> Surface {
    let s = at.seed;
    let bent = at.p + wave2(at.p * 0.09, s + 60u) * 3.2 + wave2(at.p * 0.42, s + 62u) * 0.6;
    // `size` is the length of a scale.
    let step = vec2<f32>(at.size, at.size * 0.74);
    let row = floor(bent.y / step.y);
    let shift = hash2(vec2<i32>(i32(row), 9), s + 64u);
    var x = bent.x / step.x + shift.x * 0.4 + row * 0.5;
    // Scales of one row do not have the same length.
    x += (value(vec2<f32>(x * 0.9, row * 3.7), s + 65u) - 0.5) * 0.55;
    let cell = vec2<i32>(i32(floor(x)), i32(row));
    let id = hash2(cell, s + 66u);
    let to = (vec2<f32>(fract(x), fract(bent.y / step.y)) - 0.5) * step;
    let half = step * 0.5 - 0.03;
    let corner = min(half.x, half.y) * (0.30 + 0.34 * id.x);
    let d = abs(to) - half + corner;
    let inside = -(length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - corner);
    let deep = clamp(inside, -0.6, 4.0);
    // Steep at the groove, then almost flat.
    let top = 1.0 - exp(-max(deep + 0.12, 0.0) / 0.42);
    let swell = 1.0 - dot(to / half, to / half) * 0.5;
    var out: Surface;
    out.height = at.relief * (top + 0.42 * swell + 0.10 * (to.x / half.x) * (id.y - 0.5));
    // Small folds go from the groove into the scale.
    let near = exp(-max(deep, 0.0) / 0.9) * smoothstep(0.2, 0.7, value(bent * 0.35, s + 69u));
    let folds = cells(TURN * bent * vec2<f32>(1.25, 1.35), 0.95, s + 67u);
    out.height += at.relief * 0.22 * smoothstep(0.0, 0.4, folds.x) * near * visible(0.5, at.pixel);
    // The leather below keeps its own fine grain.
    let net = cells(at.p * 3.6, 0.9, s + 68u);
    out.height += 0.007 * smoothstep(0.0, 0.4, net.x) * visible(0.2, at.pixel);
    let pit = length(to - vec2<f32>(half.x * 0.62, (id.x - 0.5) * 1.2));
    out.height -= 0.09 * exp(-pit * pit / 0.045);
    let groove = (1.0 - smoothstep(-0.10, 0.62, deep)) * 0.85;
    out.deep = clamp(groove + 0.25 * near * (1.0 - smoothstep(0.0, 0.25, folds.x)) + 0.4 * exp(-pit * pit / 0.05), 0.0, 1.0);
    out.tone = 1.0 + (id.y - 0.5) * 0.16 + (swell - 0.7) * 0.22;
    out.rough = groove * 0.30;
    return out;
}

// Soft skin with raised bumps. Each bump has the hole of a feather.
fn quills(at: Place) -> Surface {
    let s = at.seed;
    let q = at.p + wave2(at.p * 0.12, s + 60u) * 3.0;
    let row = floor(q.y / (at.size * 0.87));
    var bump = 0.0;
    var ring = 0.0;
    var hole = 0.0;
    var lip = 0.0;
    var near = 9.0;
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            let r = row + f32(y);
            let cx = floor(q.x / at.size + 0.5 * abs(r % 2.0)) + f32(x);
            let id = vec2<i32>(i32(cx), i32(r));
            let h = hash2(id, s + 64u);
            let k = hash2(id, s + 65u);
            let centre = vec2<f32>((cx + 0.5 - 0.5 * abs(r % 2.0)) * at.size, (r + 0.5) * at.size * 0.87) + (h - 0.5) * at.size * 0.38;
            if k.x > at.pores { continue; }
            let wide = 1.25 + 0.75 * k.y;
            // The bump is a little long, and its back is less steep.
            var d = q - centre;
            d.x *= select(1.12, 0.80, d.x > 0.0);
            let away = length(d) / wide;
            near = min(near, away);
            bump = max(bump, (1.0 - smoothstep(0.10, 1.25, away)) * (0.75 + 0.25 * h.x));
            ring = max(ring, exp(-pow((away - 1.28) / 0.22, 2.0)));
            let pit = length(d - vec2<f32>(-0.34 * wide, 0.05)) / (0.30 + 0.10 * h.y);
            hole = max(hole, 1.0 - smoothstep(0.45, 1.15, pit));
            lip = max(lip, exp(-pow((pit - 1.45) / 0.40, 2.0)));
        }
    }
    // The skin between the bumps: flat cells, soft folds and very small holes.
    let skin = TURN * (at.p + wave2(at.p * 0.5, s + 66u) * 1.2);
    let net = cells(skin * vec2<f32>(1.0, 1.5) / 0.62, 0.95, s + 67u);
    let fold = cells(skin * vec2<f32>(0.22, 0.52), 0.95, s + 68u);
    let small = holes(skin, 1.15, 0.055, 0.6, 0.0, s + 69u) * visible(0.1, at.pixel);
    let flat = 1.0 - bump * 0.7;
    var out: Surface;
    out.height = at.relief * (bump + 0.10 * lip - 0.62 * hole - 0.12 * ring);
    out.height += (0.022 * round_cell(net, 0.55) + 0.035 * round_cell(fold, 0.5)) * flat * visible(0.35, at.pixel);
    out.height -= small * 0.02;
    out.deep = clamp(hole + 0.35 * ring + 0.22 * (1.0 - smoothstep(0.0, 0.5, round_cell(net, 0.55))) * flat + small * 0.6, 0.0, 1.0);
    out.tone = 1.0 + bump * 0.10 + (net.z - 0.5) * 0.04;
    out.rough = hole * 0.3 - bump * 0.05;
    return out;
}

// Shell cordovan: no grain. Only soft waves and thin streaks below a hard shine.
fn shell(at: Place) -> Surface {
    let s = at.seed;
    var out: Surface;
    out.height = (fbm(at.p * 0.20, s + 60u) - 0.5) * 0.10;
    let q = TURN * at.p + wave2(at.p * 0.11, s + 62u) * 3.0;
    let streak = value(q * vec2<f32>(0.35, 4.5), s + 64u) + value(q * vec2<f32>(0.6, 11.0), s + 65u) * 0.6 - 0.8;
    out.height += streak * 0.0005 * visible(0.12, at.pixel);
    let dot = holes(at.p, 0.75, 0.024, 0.28, 0.0, s + 66u) * visible(0.07, at.pixel);
    out.height -= dot * 0.004;
    out.deep = dot * 0.35;
    out.tone = 1.0 + streak * 0.07 + (fbm(at.p * 0.12 + 9.0, s + 67u) - 0.5) * 0.35;
    out.rough = streak * 0.04;
    return out;
}

// A thick coating. The leather below makes very soft waves in it.
fn patent(at: Place) -> Surface {
    let s = at.seed;
    var out: Surface;
    out.height = (value(at.p * 0.10, s + 60u) - 0.5) * 0.12 + (value(at.p * 0.27, s + 61u) - 0.5) * 0.035 + (value(at.p * 0.8, s + 64u) - 0.5) * 0.0034;
    // A few grains of dust below the coating.
    let c = vec2<i32>(floor(at.p / 7.0));
    let h = hash2(c, s + 65u);
    let to = at.p - (vec2<f32>(c) + 0.2 + 0.6 * h) * 7.0;
    out.height += 0.007 * exp(-dot(to, to) / 0.02) * step(0.72, hash2(c, s + 66u).x);
    out.deep = 0.0;
    out.tone = 1.0;
    out.rough = 0.0;
    return out;
}

// Hard and a little clear. The eye sees fibres and veins below the surface.
fn rawhide(at: Place) -> Surface {
    let s = at.seed;
    let q = TURN * (at.p + wave2(at.p * 0.22, s + 60u) * 2.2);
    let ridge = value(q * vec2<f32>(0.16, 0.75), s + 62u);
    let net = cells(q * vec2<f32>(1.5, 2.3), 0.95, s + 63u);
    let root = holes(q, 0.62, 0.05, at.pores, 0.3, s + 64u) * visible(0.1, at.pixel);
    var out: Surface;
    out.height = at.relief * ((ridge - 0.5) * 1.3 + 0.10 * smoothstep(0.0, 0.6, net.x) * visible(0.4, at.pixel));
    out.height += (value(at.p * 6.0, s + 65u) - 0.5) * 0.004 * visible(0.17, at.pixel) - root * 0.012;
    // Two places below the surface move with the view.
    let one = at.p - at.view * 0.35;
    let two = at.p - at.view * 0.9;
    let cloud = fbm(two * 0.16, s + 66u) - 0.5;
    let thread = value(one * vec2<f32>(0.9, 5.0) + wave2(one * 0.4, s + 67u) * 2.0, s + 69u)
        + value(TURN * TURN * one * vec2<f32>(0.8, 4.4), s + 70u) - 1.0;
    let path = value(two * 0.085 + wave2(two * 0.14, s + 71u) * 0.55, s + 73u);
    let vein = (1.0 - smoothstep(0.0, 0.030, abs(path - 0.52))) * smoothstep(0.25, 0.55, value(two * 0.05, s + 74u));
    out.deep = clamp(root * 0.7 + vein * 0.36 + max(-cloud, 0.0) * 0.8, 0.0, 1.0);
    out.tone = 1.0 + cloud * 0.45 + thread * 0.12 * visible(0.25, at.pixel);
    out.rough = -cloud * 0.12;
    return out;
}

// The skin below hair or wool. Strands cover almost all of it.
fn hairy(at: Place) -> Surface {
    let s = at.seed;
    let q = at.p + wave2(at.p * 0.3, s + 60u) * 1.6;
    let one = fibre(q, 0.12, 5.0, 0.13, s + 62u);
    let two = fibre(q + 5.0, -0.10, 4.0, 0.11, s + 66u);
    let best = select(two, one, one.x > two.x);
    var out: Surface;
    out.height = best.x * 0.08 * visible(0.12, at.pixel);
    out.deep = 0.75 - 0.6 * best.x;
    out.tone = 0.8 + 0.4 * best.y;
    out.rough = 0.0;
    return out;
}

// Wrinkles along the line of a bend.
fn wrinkles(at: Place) -> Surface {
    let s = at.seed;
    let along = dot(at.p, vec2<f32>(-at.across.y, at.across.x));
    let q = vec2<f32>(along * 0.22, dot(at.p, at.across)) / at.crease;
    var out: Surface;
    out.tone = 1.0;
    if at.kind == SHELL {
        // Smooth rolls, no lines.
        let roll = value(q + wave2(q * 0.4, s + 90u) * 0.4, s + 91u);
        out.height = at.bend * 0.16 * roll;
        out.tone = 1.0 + at.bend * 0.55 * (roll - 0.2);
        return out;
    }
    let phase = q.y * 0.9 + value(q * vec2<f32>(0.9, 0.35), s + 92u) * 1.5;
    let fine = q.y * 2.3 + value(q * vec2<f32>(2.0, 0.8) + 7.0, s + 93u) * 1.6;
    let there = smoothstep(0.30, 0.75, value(q * vec2<f32>(0.8, 0.6) + 3.0, s + 94u));
    let line = max(pow(0.5 + 0.5 * cos(phase * 6.283), 5.0) * there, pow(0.5 + 0.5 * cos(fine * 6.283), 4.0) * 0.40);
    let seen = visible(at.crease * 0.3, at.pixel);
    out.height = -at.bend * line * at.crease * 0.028 * seen;
    out.deep = at.bend * line * 0.22 * seen;
    // The top layer becomes longer, so it is a little lighter.
    out.tone = 1.0 + at.bend * 0.10;
    return out;
}

fn surface(at: Place) -> Surface {
    var out: Surface;
    switch at.kind {
        case PEBBLE: { out = pebble(at); }
        case NAP: { out = nap(at); }
        case CROCODILE: { out = crocodile(at); }
        case QUILL: { out = quills(at); }
        case SHELL: { out = shell(at); }
        case PATENT: { out = patent(at); }
        case RAWHIDE: { out = rawhide(at); }
        case HAIR: { out = hairy(at); }
        default: { out = fine_grain(at); }
    }
    if at.bend > 0.01 && at.crease > 0.0 {
        let more = wrinkles(at);
        out.height = out.height * (1.0 - 0.35 * at.bend) + more.height;
        out.deep = max(out.deep, more.deep);
        out.tone *= more.tone;
    }
    return out;
}

// Water on a coating stays on top as drops. xy: the slope of the drop. z: 1 on a drop. w: near its rim.
fn drops(p: vec2<f32>, wet: f32, seed: u32) -> vec4<f32> {
    var out = vec4<f32>(0.0);
    for (var i = 0u; i < 2u; i += 1u) {
        let apart = select(2.7, 7.0, i == 0u);
        let c = floor(p / apart);
        let h = hash2(vec2<i32>(c), seed + 120u + i);
        let k = hash2(vec2<i32>(c), seed + 122u + i);
        let r = apart * (0.16 + 0.22 * k.x);
        let d = p - (c + 0.42 + 0.16 * h) * apart;
        let around = 1.0 + 0.10 * sin(atan2(d.y, d.x) * 2.0 + h.x * 6.0);
        let away = length(d) / (r * around);
        if away < 1.0 && k.y < wet * select(0.30, 0.75, i == 0u) {
            // A flat top and a steep rim.
            let tilt = pow(away, 2.2) * 1.5;
            out = vec4<f32>(-normalize(d + 1e-5) * tilt, 1.0, smoothstep(0.72, 1.0, away));
        }
    }
    return out;
}
