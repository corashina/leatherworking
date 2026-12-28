// Leather and the work on it. The grain is calculated in piece space, in mm.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};
import leather_render::shaders::noise::{hash2, value, soft, fbm, visible};
import leather_render::shaders::edge::cut_side;
import leather_render::shaders::surfaces::{Place, surface, drops, NAP, HAIR, SHELL, PATENT, RAWHIDE};

struct LeatherParams {
    color: vec4<f32>,
    grain_mm: f32,
    pores: f32,
    roughness: f32,
    seed: u32,
    thickness_mm: f32,
    // Waxy leather that is light at a bend. 0 or 1.
    wax: f32,
    // Sanded leather with groups of pores. 0 or 1.
    nap: f32,
    // The world directions of piece +x and piece +y.
    x_axis: vec4<f32>,
    y_axis: vec4<f32>,
    // 0 is the grain in this file. Other numbers are in `surfaces.wesl`.
    surface: u32,
    relief: f32,
    // The size of the wrinkles at a bend.
    crease: f32,
    // How uneven the colour is. 1 is undyed leather.
    uneven: f32,
    // How much water and dye change the colour. 1 is undyed leather.
    wet: f32,
    dye: f32,
    // The lowest roughness.
    smoothest: f32,
    // Loose fibres on the cut edge. 0 is dense.
    loose: f32,
    // The colour in creases and pores.
    deep: vec4<f32>,
    // The colour of the cut edge and of the back.
    core: vec4<f32>,
    // The part of the light that stays after dye.
    dye_tint: vec4<f32>,
    edge_paint: vec4<f32>,
    // How much gold foil covers the surface.
    foil: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: LeatherParams;
// `marks.rs` gives the layout: a grid, then a list of near marks for each cell.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage, read> marks: array<vec4<f32>>;

struct Grain { height: f32, wrinkle: f32, pore: f32, scar: f32, tone: f32, rough: f32 }

// The bend at this place, the direction across it, and the view direction on the piece.
var<private> bent: f32 = 0.0;
var<private> across: vec2<f32> = vec2<f32>(1.0, 0.0);
var<private> view: vec2<f32> = vec2<f32>(0.0);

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

// Groups of 5 or 6 pores in two rows, 0 to 1. Each group stays in its cell.
fn pore_groups(q: vec2<f32>, seed: u32) -> f32 {
    let size = vec2<f32>(2.3, 1.75);
    var c = q / size;
    let row = i32(floor(c.y));
    c.x += hash2(vec2<i32>(row, 5), seed).x;
    let cell = vec2<i32>(i32(floor(c.x)), row);
    let h = hash2(cell, seed + 1u);
    let k = hash2(cell, seed + 2u);
    let to = (fract(c) - vec2<f32>(0.34 + 0.32 * h.x, 0.34 + 0.32 * h.y)) * size;
    // Each group has its own small turn.
    let turn = (k.x - 0.5) * 0.9;
    let d = vec2<f32>(to.x + to.y * turn, to.y - to.x * turn);
    let count = select(5, 6, k.y > 0.5);
    var most = 0.0;
    for (var i = 0; i < count; i += 1) {
        let j = hash2(cell * 7 + vec2<i32>(i, 3), seed + 3u);
        let second = i > 2;
        let at = vec2<f32>(f32(i % 3) - 1.0 + select(0.0, 0.45, second), select(-0.5, 0.5, second));
        let away = length((d - at * vec2<f32>(0.36, 0.34) - (j - 0.5) * 0.09) * vec2<f32>(1.0, 0.75));
        most = max(most, (0.65 + 0.35 * j.x) * (1.0 - smoothstep(0.035, 0.115, away)));
    }
    return most;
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
    if params.surface != 0u {
        let s = surface(Place(p, pixel, params.surface, params.grain_mm, params.relief, params.pores,
            params.seed, bent, params.crease, across, view));
        return Grain(s.height, 0.0, s.deep, 0.0, s.tone, s.rough);
    }
    let s = params.seed;
    let g = params.grain_mm;
    let slow = vec2<f32>(value(p * 0.11, s + 1u), value(p * 0.11 + 40.0, s + 2u)) - 0.5;
    let mid = vec2<f32>(value(p * 0.45, s + 3u), value(p * 0.45 + 9.0, s + 4u)) - 0.5;
    // The rows have one direction on all of the piece. The warp makes them short curves.
    // A stronger warp would pull the pores into dashes.
    let turn = mat2x2<f32>(0.906, 0.423, -0.423, 0.906);
    let q = turn * (p + slow * 1.5 + mid * 0.42);
    let strength = 0.6 + 0.8 * soft(p * 0.23, s + 7u);

    var out: Grain;
    out.tone = 1.0;
    out.height = (fbm(p * 0.35, s + 8u) - 0.5) * 0.07;
    // Soft pebbles between the pores.
    let pebble = value(q * vec2<f32>(0.9, 1.15) / g, s + 9u)
        + value(turn * q * 1.7 / g, s + 10u) * 0.7 - 0.85;
    out.height += pebble * 0.015 * strength * visible(g * 0.7, pixel);
    // Very small pebbles. They stop the surface from looking like plastic.
    let tiny = value(q * vec2<f32>(5.2, 6.4), s + 5u) + value(turn * q * 9.0, s + 6u) * 0.6 - 0.8;
    out.height += tiny * 0.0048 * strength * visible(0.15, pixel);

    let share = params.pores * (0.45 + 0.7 * soft(p * 0.21, s + 13u));
    let large = pores(q, vec2<f32>(0.36, 0.44), 0.043, share, s + 11u) * visible(0.11, pixel);
    let small = pores(q + 3.7, vec2<f32>(0.27, 0.31), 0.030, share, s + 14u) * visible(0.08, pixel);
    out.pore = max(large, small * 0.6);
    out.height -= large * 0.017 + small * 0.008;

    if params.nap > 0.0 {
        // Sand paper made the surface flat. Only the groups of pores are deep.
        out.pore = pore_groups(q, s + 25u) * visible(0.16, pixel);
        out.height = out.height * 0.45 - out.pore * 0.035;
    }

    // A few long wrinkles, almost parallel, in some places only.
    let place = smoothstep(0.52, 0.80, soft(p * 0.075 + 5.0, s + 17u));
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

struct Marks {
    height: f32,
    inside: f32,
    press: f32,
    line: f32,
    // Pressed by the tools of a design.
    carved: f32,
    // Gold foil in a letter.
    foil: f32,
    // Near the line of a fold.
    fold: f32,
    // Distance to the nearest edge with work on it, then its state: finish, sanded, bevelled, finished.
    edge_away: f32,
    edge: vec4<f32>,
}

// The mark of one hit with a pattern stamp, 0 to 1. `q` is in the space of the stamp, in mm.
fn stamp_print(q: vec2<f32>, tool: u32) -> f32 {
    let a = abs(q);
    if tool == 0u {
        // A basketweave stamp: two bars at the ends, and lines along the strap between them.
        let bars = (1.0 - smoothstep(0.35, 0.65, abs(a.x - 5.55))) * (1.0 - smoothstep(3.2, 3.5, a.y));
        let between = 1.0 - smoothstep(4.0, 4.5, a.x);
        let curve = 0.35 * (q.x * q.x) / 16.0;
        let rim = 1.0 - smoothstep(0.30, 0.60, abs(a.y - 3.15 + curve));
        let lines = 1.0 - smoothstep(0.12, 0.36, abs(a.y - 1.05 + curve * 0.4));
        return max(bars, between * max(rim, lines * 0.6));
    }
    if tool == 1u {
        // A veiner: a curved line with short rays on its inner side.
        let c = vec2<f32>(q.x / 6.3, (q.y - 3.0) / 6.0);
        let round = length(c);
        let lower = 1.0 - smoothstep(2.7, 3.0, q.y);
        let arc = 1.0 - smoothstep(0.045, 0.095, abs(round - 0.95));
        let turn = atan2(c.y, c.x) * 5.4;
        let ray = 1.0 - smoothstep(0.10, 0.26, abs(fract(turn) - 0.5));
        let inner = smoothstep(0.60, 0.72, round) * (1.0 - smoothstep(0.92, 0.95, round));
        return lower * max(arc, ray * inner * 0.7);
    }
    // A background stamp: a small oval with points.
    let away = length(q / vec2<f32>(2.1, 1.35));
    let pits = 0.72 + 0.28 * sin(q.x * 7.0) * sin(q.y * 7.0);
    return (1.0 - smoothstep(0.82, 1.0, away)) * pits;
}

fn line_distance(p: vec2<f32>, ends: vec4<f32>) -> f32 {
    let a = ends.xy;
    let b = ends.zw;
    let along = clamp(dot(p - a, b - a) / max(dot(b - a, b - a), 0.01), 0.0, 1.0);
    return distance(p, mix(a, b, along));
}

fn work_marks(p: vec2<f32>) -> Marks {
    var out: Marks;
    out.edge_away = 100.0;
    let c = floor((p - marks[1].xy) / marks[0].z);
    if any(c < vec2<f32>(0.0)) || any(c >= marks[0].xy) { return out; }
    let cell = marks[2u + 2u * u32(c.y * marks[0].x + c.x)];
    let first = u32(cell.x);
    let end = first + 2u * u32(cell.y);
    // The nearest pressed line of a design: the distance, and the place on its right side.
    var bevel_away = 100.0;
    var bevel_right = 0.0;
    var ground = 0.0;
    var print = 0.0;
    for (var i = first; i < end; i += 2u) {
        let mark = marks[i];
        let more = marks[i + 1u];
        let kind = u32(more.x);
        if kind == 0u {
            // A slit.
            let d = p - mark.xy;
            if dot(d, d) > 9.0 { continue; }
            let c = cos(mark.z);
            let s = sin(mark.z);
            let q = vec2<f32>(c * d.x + s * d.y, -s * d.x + c * d.y);
            let half_long = 0.25 + 1.05 * mark.w;
            let half_wide = 0.09 + 0.20 * mark.w;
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
        } else if kind == 1u {
            // Below a stitch.
            let d = line_distance(p, mark);
            out.height -= 0.12 * exp(-d * d / 0.16);
            out.press = max(out.press, 0.8 * exp(-d * d / 0.13));
        } else if kind == 2u {
            // A round hole.
            let away = distance(p, mark.xy) - mark.z;
            out.inside = max(out.inside, smoothstep(0.04, -0.06, away));
            let outside = max(away, 0.0);
            out.height -= 0.12 * exp(-outside * outside / 0.08);
            out.press = max(out.press, 0.8 * exp(-outside * outside / 0.08));
        } else if kind == 3u {
            // A scratched line.
            let d = line_distance(p, mark);
            out.line = max(out.line, exp(-d * d / 0.018));
        } else if kind == 4u {
            // A line of a letter: flat at the bottom, with steep sides.
            let deep = 1.0 - smoothstep(0.28, 0.55, line_distance(p, mark));
            out.press = max(out.press, deep * (0.5 + 0.5 * more.y));
            out.height = min(out.height, -0.22 * deep * (0.4 + 0.6 * more.y));
            out.foil = max(out.foil, deep * more.z);
        } else if kind == 5u {
            // The line of a fold.
            let d = line_distance(p, mark);
            out.height = min(out.height, -0.25 * exp(-d * d / 0.8));
            out.press = max(out.press, 0.6 * exp(-d * d / 0.5));
            out.fold = max(out.fold, exp(-d * d / 2.0));
        } else if kind == 6u {
            // A cut of the swivel knife: narrow and dark.
            let d = line_distance(p, mark);
            out.height = min(out.height, -0.34 * exp(-d * d / 0.03));
            out.inside = max(out.inside, 0.62 * (1.0 - smoothstep(0.04, 0.17, d)));
        } else if kind == 7u {
            let d = line_distance(p, mark);
            let along = mark.zw - mark.xy;
            let to = p - mark.xy;
            let right = (to.x * along.y - to.y * along.x) / max(length(along), 0.001);
            // At a corner, two lines are equally near. The line with the longer side is correct.
            let equal = abs(d - bevel_away) < 0.0005;
            if (equal && abs(right) > abs(bevel_right)) || (!equal && d < bevel_away) {
                bevel_away = d;
                bevel_right = right;
            }
        } else if kind == 8u {
            ground = max(ground, 1.0 - smoothstep(mark.z - 0.7, mark.z, distance(p, mark.xy)));
        } else if kind == 9u {
            let d = p - mark.xy;
            let c = cos(mark.z);
            let s = sin(mark.z);
            let q = vec2<f32>(c * d.x + s * d.y, -s * d.x + c * d.y);
            print = max(print, stamp_print(q, u32(more.y)) * mark.w);
        } else {
            let d = line_distance(p, mark);
            if d < out.edge_away {
                out.edge_away = d;
                out.edge = vec4<f32>(more.x - 10.0, more.yzw);
            }
        }
    }
    // The ground stays beside the picture, also when the stamp touched a line.
    if bevel_right < 0.0 { ground *= smoothstep(1.3, 1.5, bevel_away); }
    let bevel = select(0.0, 1.0 - smoothstep(0.0, 2.8, bevel_away), bevel_right >= 0.0);
    let pits = 0.5 + 0.5 * sin(p.x * 6.3 + sin(p.y * 2.1)) * sin(p.y * 6.3 + sin(p.x * 1.7));
    out.height = min(out.height, -0.36 * bevel);
    out.height = min(out.height, -ground * (0.24 + 0.10 * pits));
    out.height = min(out.height, -0.30 * print);
    out.carved = max(max(bevel * bevel, ground * (0.70 + 0.30 * pits)), print);
    out.press = max(out.press, out.carved);
    out.height -= out.line * 0.05;
    // The beveler removes the corner.
    out.height -= 0.30 * out.edge.z * (1.0 - smoothstep(0.0, 0.75, out.edge_away));
    return out;
}

// Colour and roughness of a finished edge. `top` is the colour of the grain side.
fn edge_finish(color: vec3<f32>, top: vec3<f32>, edge: vec4<f32>) -> vec4<f32> {
    if edge.x < 0.5 { return vec4<f32>(color, 0.9); }
    if edge.x < 1.5 {
        // Burnished: dark, dense and shiny.
        return vec4<f32>(mix(color, top * vec3<f32>(0.50, 0.40, 0.32), edge.w), 0.30);
    }
    if edge.x < 2.5 {
        // Painted: one even colour.
        return vec4<f32>(mix(color, params.edge_paint.rgb, sqrt(edge.w)), 0.26);
    }
    return vec4<f32>(mix(color, top, edge.w), 0.6);
}

struct Amounts { dye: f32, glue: f32, wet: f32, skived: f32 }

fn amounts_at(cell: vec2<f32>) -> vec4<f32> {
    let i = 2u + 2u * u32(cell.y * marks[0].x + cell.x);
    return vec4<f32>(marks[i + 1u].xyz, marks[i].z);
}

// The amounts between the centres of four cells.
fn amounts(p: vec2<f32>) -> Amounts {
    let q = clamp((p - marks[1].xy) / marks[0].z - 0.5, vec2<f32>(0.0), marks[0].xy - 1.001);
    let c = floor(q);
    let f = q - c;
    let low = mix(amounts_at(c), amounts_at(c + vec2<f32>(1.0, 0.0)), f.x);
    let high = mix(amounts_at(c + vec2<f32>(0.0, 1.0)), amounts_at(c + vec2<f32>(1.0, 1.0)), f.x);
    let all = mix(low, high, f.y);
    return Amounts(all.x, all.y, all.z, all.w);
}

// The colour of the wear layer after dye and water.
fn stained(color: vec3<f32>, on: Amounts) -> vec3<f32> {
    // Each layer of dye takes its part of the light. Two even coats give the full colour.
    let layers = min(-log(max(1.0 - on.dye, 0.2)) * params.dye, 1.2);
    return color * pow(params.dye_tint.rgb, vec3<f32>(layers)) * mix(vec3<f32>(1.0), vec3<f32>(0.56, 0.49, 0.43), on.wet * params.wet);
}

fn turned(v: vec3<f32>, turn: vec4<f32>) -> vec3<f32> {
    return v + 2.0 * cross(turn.xyz, cross(turn.xyz, v) + turn.w * v);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let p = in.uv;
    let zone = in.uv_b.y;
    let pixel = max(length(dpdx(p)), length(dpdy(p)));
    let side_pixel = max(length(dpdx(in.world_position.xyz)), length(dpdy(in.world_position.xyz))) * 10.0;
    // The later leathers keep more detail at a low view.
    let least = min(length(dpdx(p)), length(dpdy(p)));
    let detail = select(pixel, min(pixel, least * 2.0), params.surface != 0u);
    let n = normalize(in.world_normal);

    // Soft colour changes over 10 to 40 mm, and a weaker change over 2 to 5 mm.
    let slow = fbm(p * 0.045 + 3.0, params.seed + 20u) - 0.5;
    let slow2 = fbm(p * 0.09 + 31.0, params.seed + 21u) - 0.5;
    let mottle = fbm(p * 0.42, params.seed + 22u) - 0.5;
    var base = params.color.rgb;
    base *= 1.0 + (slow * 0.36 + mottle * 0.10) * params.uneven;
    base *= mix(vec3<f32>(1.0), mix(vec3<f32>(0.99, 1.0, 1.03), vec3<f32>(1.03, 0.97, 0.88), clamp(slow2 * 1.7 + 0.5, 0.0, 1.0)), params.uneven);
    // The colour of the cut edge before the light and dark of its fibres.
    var core = base * vec3<f32>(1.66, 1.51, 1.33);
    if params.surface != 0u { core = params.core.rgb * (1.0 + slow * 0.2 + mottle * 0.1); }

    // The directions of the piece at this place. On a bent piece, each vertex has its own turn.
    var x_axis = params.x_axis.xyz;
    var y_axis = params.y_axis.xyz;
    var up = normalize(cross(x_axis, y_axis));
    var vertical = vec3<f32>(0.0, 1.0, 0.0);
    @if(VERTEX_COLORS) {
        let turn = normalize(in.color);
        let to_world = mat3x3<f32>(x_axis, up, -y_axis);
        x_axis = to_world * turned(vec3<f32>(1.0, 0.0, 0.0), turn);
        y_axis = to_world * turned(vec3<f32>(0.0, 0.0, -1.0), turn);
        up = to_world * turned(vec3<f32>(0.0, 1.0, 0.0), turn);
        vertical = up;
    }
    @if(VERTEX_COLORS) {
        // The leather turns around the line of the bend.
        let line = vec2<f32>(in.color.x, -in.color.z);
        if dot(line, line) > 1e-6 { across = normalize(vec2<f32>(-line.y, line.x)); }
        bent = select(0.0, in.uv_b.x, zone < 0.5);
    }
    view = vec2<f32>(dot(pbr.V, x_axis), dot(pbr.V, y_axis)) / max(dot(pbr.V, up), 0.35);
    let on = amounts(p);
    let m0 = work_marks(p);

    if zone > 0.5 && zone < 1.5 && dot(n, up) < 0.5 {
        let along = select(p.y, p.x, abs(n.z) > abs(n.x));
        let look = cut_side(along, in.uv_b.x, params.thickness_mm, base, core, params.loose, side_pixel);
        let t = normalize(cross(vertical, n) + vec3<f32>(1e-5, 0.0, 0.0));
        pbr.N = normalize(n + (t * look.bump.x + up * look.bump.y) * 0.8);
        pbr.material.perceptual_roughness = look.roughness;
        pbr.material.reflectance = vec3<f32>(0.3);
        // The work on the edge, from the first to the last.
        var color = mix(look.color, look.color * mix(vec3<f32>(1.0), params.dye_tint.rgb, 0.7), on.dye * 0.45 * params.dye);
        let mean = base * vec3<f32>(1.32, 1.18, 1.02);
        let smooth_side = max(m0.edge.y * 0.65, m0.edge.w);
        color = mix(color, mix(mean, stained(mean, on), 0.45), m0.edge.y * 0.55);
        pbr.N = normalize(mix(pbr.N, n, smooth_side));
        let corner = m0.edge.z * smoothstep(0.5, 0.15, params.thickness_mm - in.uv_b.x);
        pbr.N = normalize(pbr.N + up * corner * 0.9);
        let finish = edge_finish(color, stained(base, on), m0.edge);
        color = finish.rgb;
        pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, finish.a, m0.edge.w);
        pbr.material.base_color = vec4<f32>(color, 1.0);
        pbr.diffuse_occlusion = vec3<f32>(look.occlusion);
        pbr.specular_occlusion = look.occlusion;
    } else if zone > 1.5 && zone < 2.5 {
        // The flesh side: loose short fibres.
        let q = p + (vec2<f32>(value(p * 0.9, 41u), value(p * 0.9 + 7.0, 42u)) - 0.5) * 0.8;
        let nap = fbm(q * vec2<f32>(3.2, 4.6), 43u);
        var color = base * vec3<f32>(1.22, 1.14, 1.04) * (0.80 + 0.4 * nap);
        if params.surface != 0u { color = core * vec3<f32>(0.82, 0.80, 0.77) * (0.80 + 0.4 * nap); }
        pbr.material.base_color = vec4<f32>(mix(color, vec3<f32>(0.022, 0.012, 0.007), m0.inside), 1.0);
        pbr.material.perceptual_roughness = 0.95;
        pbr.material.reflectance = vec3<f32>(0.25);
    } else {
        let e = max(0.012, detail * 0.5);
        let g0 = grain(p, detail);
        let gx = grain(p + vec2<f32>(e, 0.0), detail);
        let gy = grain(p + vec2<f32>(0.0, e), detail);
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

        let worn = soft(p * 0.31, params.seed + 23u);
        var color = base * (1.0 - g0.wrinkle * 0.05) * (1.0 + g0.scar * 0.09);
        color *= 1.0 + (value(p * 3.1, params.seed + 24u) - 0.5) * 0.06 * visible(0.3, pixel);
        if params.surface == 0u {
            color *= mix(vec3<f32>(1.0), vec3<f32>(0.72, 0.62, 0.53), g0.pore * 0.55);
        } else {
            color = mix(color, params.deep.rgb, g0.pore) * g0.tone;
            if params.surface == NAP {
                // Short fibres catch the light at a low view.
                let low = 1.0 - clamp(dot(n, pbr.V), 0.0, 1.0);
                color *= 1.0 + 1.1 * low * low * low;
            }
        }
        // Pressed leather is darker and smoother.
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.76, 0.68, 0.60), max(m0.press * 0.75, dark));
        color = mix(color, vec3<f32>(0.80, 0.69, 0.58) * color, m0.line);
        // Wax and oil move away from a bend, so the leather becomes light there.
        // Hands and use move it too: large clouds with soft sides.
        let cloud = p + (vec2<f32>(soft(p * 0.05, params.seed + 30u), soft(p * 0.05 + 21.0, params.seed + 31u)) - 0.5) * 11.0;
        let hand = fbm(cloud * vec2<f32>(0.026, 0.036) + 17.0, params.seed + 26u);
        let handled = pow(smoothstep(0.36, 0.86, hand), 1.6) * 0.34;
        let uneven = 0.75 + 0.5 * (fbm(p * 0.6, params.seed + 27u) - 0.5);
        let bend = select(0.0, in.uv_b.x, zone < 0.5);
        let light = params.wax * clamp(max(max(bend, m0.fold), handled + m0.line * 0.5) * uneven, 0.0, 1.0);
        color = mix(color, color * vec3<f32>(3.6, 3.0, 2.4), light);
        if params.nap > 0.0 {
            // The short fibres lie in different directions, as after a hand moved over them.
            let stroke = p + (vec2<f32>(soft(p * 0.03, params.seed + 32u), soft(p * 0.03 + 21.0, params.seed + 33u)) - 0.5) * 8.0;
            let brushed = fbm(mat2x2<f32>(0.93, 0.37, -0.37, 0.93) * stroke * vec2<f32>(0.055, 0.12) + 5.0, params.seed + 28u) - 0.5;
            let fuzz = value(p * vec2<f32>(5.0, 8.0), params.seed + 29u) - 0.5;
            color *= 1.0 + brushed * 0.42 + fuzz * 0.14 * visible(0.15, pixel);
            color *= mix(vec3<f32>(1.0), vec3<f32>(0.42, 0.33, 0.27), g0.pore);
        }
        color = stained(color, on);
        // More dye stays in the low places, so the design is easy to see.
        color *= mix(vec3<f32>(1.0), vec3<f32>(0.66, 0.60, 0.56), m0.carved * min(on.dye * 1.6, 1.0) * params.dye);
        // The skived part is thin, with open fibres.
        let skived = smoothstep(0.02, 0.25, on.skived);
        color = mix(color, base * vec3<f32>(1.28, 1.20, 1.10) * (0.88 + 0.24 * worn), skived * 0.75);
        // The finish goes a little over the corner.
        let rim = 1.0 - smoothstep(0.15, 0.15 + max(0.25, pixel), m0.edge_away);
        let finish = edge_finish(color, color, m0.edge);
        color = mix(color, finish.rgb, rim);
        color = mix(color, color * vec3<f32>(0.90, 0.86, 0.76), on.glue * 0.8);
        color = mix(color, vec3<f32>(0.022, 0.012, 0.007), inside);

        // Lost detail becomes roughness, so the surface does not sparkle.
        let lost = 1.0 - visible(params.grain_mm * 0.3, pixel);
        let rough = params.roughness + (worn - 0.5) * 0.12 + g0.pore * 0.12 - g0.scar * 0.08 - m0.press * 0.07 + g0.rough;
        pbr.material.perceptual_roughness = clamp(sqrt(rough * rough + lost * 0.05 * min(params.uneven, 1.0)), params.smoothest, 0.95);
        var shine = pbr.material.perceptual_roughness;
        shine = mix(shine, 0.34 + 0.16 * worn + 0.12 * light, select(params.wax, 0.0, params.surface != 0u));
        shine = max(shine, params.nap * 0.95);
        shine = mix(shine, 0.92, skived * 0.8);
        shine = mix(shine, finish.a, rim * m0.edge.w);
        shine = mix(shine, min(shine, 0.40), on.wet * 0.7 * params.wet);
        shine = mix(shine, 0.17, smoothstep(0.15, 0.7, on.glue));
        pbr.material.perceptual_roughness = shine;
        // Glue fills the grain. Then its surface has soft waves.
        let waves = vec2<f32>(value(p * 0.8, 51u), value(p * 0.8 + 11.0, 52u)) - 0.5;
        slope = mix(slope, slope * 0.25 + waves * 0.12, on.glue);
        var shows = 0.42;
        if params.surface == NAP || params.surface == HAIR { shows = 0.20; }
        if params.surface == PATENT || params.surface == SHELL { shows = 0.55; }
        if params.wet < 0.35 && on.wet > 0.0 && params.surface != HAIR {
            let drop = drops(p, on.wet, params.seed);
            slope = mix(slope, drop.xy, drop.z);
            shine = mix(shine, 0.06, drop.z);
            color *= 1.0 - drop.z * (0.12 + 0.30 * drop.w);
        }
        let foil = max(m0.foil, params.foil * (1.0 - inside) * (1.0 - skived));
        color = mix(color, vec3<f32>(0.86, 0.60, 0.20), foil);
        pbr.material.metallic = foil;
        shine = mix(shine, 0.36, foil);
        pbr.material.perceptual_roughness = shine;
        pbr.material.base_color = vec4<f32>(color, 1.0);
        pbr.material.reflectance = vec3<f32>(mix(shows, 0.55, on.glue) * (1.0 - inside) * (1.0 - 0.55 * params.nap));
        // A little shorter than 1. If not, a place that faces the camera can become a black dot.
        pbr.N = 0.9999 * normalize(n - (x_axis * slope.x + y_axis * slope.y) * 1.25);
        let open = (1.0 - g0.wrinkle * 0.08) * (1.0 - g0.pore * 0.5) * (1.0 - inside * 0.9);
        pbr.diffuse_occlusion = vec3<f32>(open);
        pbr.specular_occlusion = open;
    }

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return out;
}
