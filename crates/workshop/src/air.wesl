// The air of the room: sun rays, dust, the glow of the lamps, and small things that live. Leaves and
// butterflies cover what is behind them. All other things only add light.
// `air.rs` gives the data.
import bevy_pbr::render::{
    mesh_view_bindings::{view, globals},
    view_transformations::position_world_to_clip,
    pbr_types::pbr_input_new,
    pbr_functions::main_pass_post_lighting_processing,
};

// The sun shines through this part of a wall.
struct Window {
    // A corner of the opening on the outer side of the wall. w is the thickness of the wall.
    corner: vec4<f32>,
    // The direction along the wall. w is the width.
    along: vec4<f32>,
    // The direction into the room. w is the height.
    inward: vec4<f32>,
};

struct AirParams {
    // The direction to the sun. w is the brightness.
    sun: vec4<f32>,
    windows: array<Window, 2>,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: AirParams;

const LOW = vec3<f32>(-250.0, -86.0, -230.0);
const HIGH = vec3<f32>(260.0, 195.0, 310.0);
const SUNLIGHT = vec3<f32>(1.0, 0.63, 0.3);
const STEPS = 14;
const PANES = 4.0;

// The kinds of `Alive` in `air.rs`.
const STEAM = 0.0;
const LEAF = 1.0;
const BUTTERFLY = 2.0;
const GOLD = 3.0;

struct Point {
    @location(0) position: vec3<f32>,
    // The corner of the square, -1 to 1. For dust, the size comes from the seed.
    @location(1) corner: vec2<f32>,
    // Dust: three random numbers. Glow: the colour. w: the size in cm, or the number of the window.
    @location(2) data: vec4<f32>,
};

struct Pixel {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) @interpolate(flat) data: vec4<f32>,
};

fn soft_step4(low: f32, high: f32, x: vec4<f32>) -> vec4<f32> {
    let t = saturate((x - low) / (high - low));
    return t * t * (3.0 - 2.0 * t);
}

// The place on the outer side of the wall where the light to `p` came in, 0 to 1. And the same for
// the inner side.
fn came_in(w: Window, p: vec3<f32>) -> vec4<f32> {
    let start = p - w.corner.xyz;
    let deep = dot(start, w.inward.xyz);
    let slope = dot(air.sun.xyz, w.inward.xyz);
    let size = vec2<f32>(w.along.w, w.inward.w);
    let outer = start - air.sun.xyz * (deep / slope);
    let inner = start - air.sun.xyz * ((deep - w.corner.w) / slope);
    return vec4<f32>(vec2<f32>(dot(outer, w.along.xyz), outer.y) / size, vec2<f32>(dot(inner, w.along.xyz), inner.y) / size);
}

// The bars of the window make shadows in the air. The light is softer far from the window.
fn sunlight(w: Window, p: vec3<f32>) -> f32 {
    let q = came_in(w, p);
    let far = max(dot(p - w.corner.xyz, w.inward.xyz), 0.0);
    let blur = 0.012 + far * 0.00016;
    let sides = soft_step4(-blur, blur, min(q, 1.0 - q));
    let bar = abs(fract(q.xy * PANES + 0.5) - 0.5) / PANES;
    let bars = soft_step2(vec2<f32>(0.004 - blur), vec2<f32>(0.03 + blur), bar);
    // The trees in the garden let only parts of the light through. These parts are the rays.
    let t = globals.time * 0.07;
    let leaves = sin(q.x * 19.0 + 2.1 * sin(q.y * 5.0 + t)) * sin(q.y * 13.0 - 1.6 * sin(q.x * 6.0 - t * 1.3));
    let open = 0.12 + 1.5 * soft_step2(vec2<f32>(-0.1), vec2<f32>(0.85), vec2<f32>(leaves)).x;
    return sides.x * sides.y * sides.z * sides.w * bars.x * bars.y * open;
}

fn soft_step2(low: vec2<f32>, high: vec2<f32>, x: vec2<f32>) -> vec2<f32> {
    let t = saturate((x - low) / (high - low));
    return t * t * (3.0 - 2.0 * t);
}

// Thin smoke that moves slowly.
fn smoke(p: vec3<f32>) -> f32 {
    let t = globals.time * 0.05;
    let q = p * 0.021;
    let a = sin(q.x + 1.7 * sin(q.y * 0.9 + t) + t) + sin(q.y * 1.3 - q.z + 1.3 * sin(q.x * 1.1 - t * 1.4));
    let b = sin(q.z * 2.3 + q.x * 1.6 + 1.5 * sin(q.y * 2.1 + t * 1.8));
    return 1.0 + 0.2 * a + 0.13 * b;
}

@vertex
fn vertex(in: Point) -> Pixel {
    var out: Pixel;
    out.world = in.position;
    out.corner = in.corner;
    out.data = in.data;
    @if(DUST) {
        // Each piece of dust moves on its own path, and it is bright only in the sun.
        let t = globals.time;
        let seed = in.data.xyz * 6.28318;
        let way = vec3<f32>(sin(t * 0.11 + seed.x) + 0.4 * sin(t * 0.31 + seed.y), sin(t * 0.09 + seed.y) + 0.3 * sin(t * 0.37 + seed.z), sin(t * 0.13 + seed.z) + 0.4 * sin(t * 0.29 + seed.x));
        let at = in.position + way * 14.0;
        let light = max(sunlight(air.windows[0], at), sunlight(air.windows[1], at));
        out.data = vec4<f32>(SUNLIGHT * light * (0.6 + 0.4 * sin(t * (0.5 + in.data.x) + seed.z) * sin(t * 0.7 + seed.y)), 0.0);
        let size = 0.09 + 0.16 * in.data.y * in.data.y;
        out.world = facing(at, in.corner, size, 1.1);
    }
    @if(GLOW) {
        let eye = view.world_position - in.position;
        // Nearer to the camera, so that the glow does not cut the lamp.
        // Flames move. The windows, which are large, do not.
        let beat = sin(globals.time * 7.3 + in.position.x) * sin(globals.time * 4.1 + in.position.y);
        out.data = vec4<f32>(in.data.rgb * (1.0 + 0.1 * beat * step(in.data.w, 60.0)), in.data.w);
        out.world = facing(in.position + normalize(eye) * min(in.data.w * 0.5, 0.4 * length(eye)), in.corner, in.data.w, 0.0);
    }
    @if(LIFE) {
        let at = living(in);
        out.data = vec4<f32>(in.data.xyz, at.w);
        out.world = at.xyz;
    }
    out.position = position_world_to_clip(out.world);
    return out;
}

// The place of a corner of a living thing. w is its light.
fn living(in: Point) -> vec4<f32> {
    let t = globals.time;
    let kind = in.data.x;
    let size = in.data.w;
    let a = in.data.y * 6.28318;
    let b = in.data.z * 6.28318;
    let right = view.world_from_view[0].xyz;
    let up = view.world_from_view[1].xyz;
    if kind < STEAM + 0.5 {
        // It stands, and it turns only to the side.
        let side = normalize(vec3<f32>(right.x, 0.0, right.z));
        return vec4<f32>(in.position + side * in.corner.x * size + vec3<f32>(0.0, (in.corner.y + 1.0) * size * 1.9, 0.0), 1.0);
    }
    if kind < LEAF + 0.5 {
        let part = fract(in.data.y + t * (0.035 + 0.03 * in.data.z));
        var at = in.position;
        at.y = mix(205.0, -20.0, part);
        at.x += 16.0 * sin(t * 0.7 + a) + 34.0 * part;
        at.z += 9.0 * sin(t * 0.53 + b);
        // It turns, and it shows its thin side from time to time.
        let turn = t * (0.5 + in.data.z) + a;
        let flat = in.corner * vec2<f32>(0.25 + 0.75 * abs(sin(t * 1.3 + b)), 1.0);
        let q = vec2<f32>(flat.x * cos(turn) - flat.y * sin(turn), flat.x * sin(turn) + flat.y * cos(turn));
        return vec4<f32>(at + (right * q.x + up * q.y) * size, 0.65 + 0.35 * sin(turn * 2.0));
    }
    if kind < BUTTERFLY + 0.5 {
        let s = t * 0.42 + a;
        let way = vec3<f32>(sin(s) + 0.5 * sin(s * 2.3 + 1.0), 0.55 * sin(s * 1.7) + 0.16 * sin(t * 5.3), 0.4 * cos(s * 1.3));
        // The wings beat fast, then the butterfly glides.
        let glide = smoothstep(0.35, 0.8, sin(t * 0.9 + a));
        let wing = mix(0.25 + 0.75 * abs(sin(t * 8.5 + a)), 0.92, glide);
        let lean = 0.5 * cos(s);
        let flat = in.corner * vec2<f32>(wing, 1.0);
        let q = vec2<f32>(flat.x * cos(lean) - flat.y * sin(lean), flat.x * sin(lean) + flat.y * cos(lean));
        return vec4<f32>(in.position + way * vec3<f32>(34.0, 22.0, 12.0) + (right * q.x + up * q.y) * size, 0.7 + 0.5 * wing);
    }
    // Gold dust. It becomes bright and goes out again, each piece at its own time.
    let way = vec3<f32>(sin(t * 0.17 + a) + 0.3 * sin(t * 0.61 + b), sin(t * 0.13 + b), sin(t * 0.19 + a * 2.0));
    let at = in.position + way * 3.5;
    let glint = pow(0.5 + 0.5 * sin(t * (0.6 + in.data.z) + a * 3.0), 3.0);
    // A piece in front of the lens would be a large disc.
    let near = smoothstep(7.0, 14.0, distance(at, view.world_position));
    return vec4<f32>(facing(at, in.corner, size, 1.3), (0.10 + 0.90 * glint) * near);
}

@if(LIFE)
fn living_color(in: Pixel) -> vec4<f32> {
    let kind = in.data.x;
    let q = in.corner;
    // The size of a pixel. A browser permits `fwidth` only outside of `if`.
    let pixel = 0.7 * length(fwidth(q)) + 1e-4;
    if kind < STEAM + 0.5 {
        let t = globals.time;
        let h = q.y * 0.5 + 0.5;
        // It leaves the spout as a thin line, then it opens and curls.
        let x = q.x - 0.34 * h * sin(h * 6.0 - t * 1.5) - 0.12 * h * sin(h * 13.0 - t * 2.3 + 1.0);
        let wide = 0.07 + 0.42 * h;
        let body = exp(-x * x / (wide * wide));
        let puffs = 0.62 + 0.38 * sin(h * 10.0 - t * 2.6 + 1.7 * sin(x * 4.0 + t * 0.8));
        let ends = smoothstep(0.0, 0.10, h) * pow(1.0 - h, 1.4);
        return vec4<f32>(vec3<f32>(0.95, 0.80, 0.62) * body * puffs * ends * 0.34, 0.0);
    }
    if kind < LEAF + 0.5 {
        // Two arcs make a leaf with sharp ends.
        let side = abs(q.x) - 0.52 * (1.0 - q.y * q.y);
        let inside = saturate(0.5 - side / (1.4 * pixel));
        let line = 1.0 - 0.3 * exp(-q.x * q.x * 160.0);
        let gold = mix(vec3<f32>(2.6, 0.95, 0.16), vec3<f32>(3.2, 1.9, 0.35), in.data.z);
        return vec4<f32>(gold * in.data.w * line, 1.0) * inside;
    }
    if kind < BUTTERFLY + 0.5 {
        let p = vec2<f32>(abs(q.x), q.y);
        let upper = length((p - vec2<f32>(0.50, 0.34)) / vec2<f32>(0.46, 0.50)) - 1.0;
        let lower = length((p - vec2<f32>(0.36, -0.42)) / vec2<f32>(0.33, 0.40)) - 1.0;
        let body = length(p / vec2<f32>(0.07, 0.55)) - 1.0;
        let wings = min(upper, lower);
        let d = min(wings, body);
        let inside = saturate(0.5 - d / (2.4 * pixel));
        let dark = max(smoothstep(-0.28, -0.12, wings), 1.0 - smoothstep(-0.2, 0.0, body));
        let paint = mix(vec3<f32>(3.0, 1.15, 0.12), vec3<f32>(0.75, 1.25, 2.3), in.data.z);
        return vec4<f32>(mix(paint, vec3<f32>(0.05, 0.03, 0.02), dark) * in.data.w, 1.0) * inside;
    }
    let far = saturate(1.0 - length(q));
    return vec4<f32>(vec3<f32>(1.0, 0.62, 0.22) * far * far * in.data.w * 1.5, 0.0);
}

// A square that looks at the camera, with a least size in pixels.
fn facing(at: vec3<f32>, corner: vec2<f32>, size: f32, least: f32) -> vec3<f32> {
    let pixel = distance(at, view.world_position) / (view.clip_from_view[1][1] * view.viewport.w) * 2.0;
    let half = max(size, pixel * least);
    return at + (view.world_from_view[0].xyz * corner.x + view.world_from_view[1].xyz * corner.y) * half;
}

// The sun rays between the camera and the end of the room.
fn rays(world: vec3<f32>, frag_coord: vec2<f32>, number: u32) -> vec3<f32> {
    let w = air.windows[number];
    let eye = view.world_position;
    let way = normalize(world - eye);
    // The room.
    let a = (LOW - eye) / way;
    let b = (HIGH - eye) / way;
    let near = min(a, b);
    let far = max(a, b);
    var first = max(max(near.x, max(near.y, near.z)), 0.0);
    var last = min(far.x, min(far.y, far.z));
    // The bench stops the view.
    let top = -eye.y / way.y;
    let on_top = eye + way * top;
    if top > 0.0 && abs(on_top.x) < 70.0 && abs(on_top.z) < 33.0 {
        last = min(last, top);
    }
    // The place where the light came in moves on a straight line with the view.
    let start = came_in(w, eye);
    let change = came_in(w, eye + way) - start;
    let c = (vec4<f32>(-0.04) - start) / change;
    let d = (vec4<f32>(1.04) - start) / change;
    let enter = min(c, d);
    let leave = max(c, d);
    first = max(first, max(max(enter.x, enter.y), max(enter.z, enter.w)));
    last = min(last, min(min(leave.x, leave.y), min(leave.z, leave.w)));
    if last <= first {
        return vec3<f32>(0.0);
    }
    let noise = fract(52.9829189 * fract(dot(frag_coord, vec2<f32>(0.06711056, 0.00583715))));
    let part = (last - first) / f32(STEPS);
    var sum = 0.0;
    for (var i = 0; i < STEPS; i += 1) {
        let p = eye + way * (first + (f32(i) + noise) * part);
        sum += sunlight(w, p) * smoke(p);
    }
    // Dust sends most of the light forward, so the rays are brightest near the sun.
    let toward = max(dot(way, air.sun.xyz), 0.0);
    let bright = 0.22 + 1.7 * pow(toward, 4.0);
    return SUNLIGHT * (1.0 - exp(-sum * part * 0.0021)) * bright;
}

@fragment
fn fragment(in: Pixel) -> @location(0) vec4<f32> {
    @if(LIFE) {
        var light = pbr_input_new();
        light.frag_coord = in.position;
        let living = living_color(in);
        return main_pass_post_lighting_processing(light, vec4<f32>(living.rgb * air.sun.w, living.a));
    }
    var color = in.data.rgb;
    @if(RAYS) {
        color = rays(in.world, in.position.xy, u32(in.data.w));
    }
    @if(!RAYS) {
        let far = saturate(1.0 - length(in.corner));
        @if(DUST) {
            color *= far * 1.6;
        }
        @if(GLOW) {
            color *= far * far * (0.35 + 0.65 * far * far);
        }
    }
    var input = pbr_input_new();
    input.frag_coord = in.position;
    // The alpha is 0, so the light behind it stays.
    return main_pass_post_lighting_processing(input, vec4<f32>(color * air.sun.w, 0.0));
}
