// The cut side of the leather.
import leather_render::shaders::noise::{value, fbm, visible};

struct EdgeLook {
    color: vec3<f32>,
    bump: vec2<f32>,
    roughness: f32,
    occlusion: f32,
}

// Short fibres in one direction, 0 to 1. `turn` is the sine of their angle.
fn fibres(q: vec2<f32>, turn: f32, per_mm: vec2<f32>, seed: u32) -> f32 {
    return value(vec2<f32>(q.x + q.y * turn, q.y - q.x * turn) * per_mm, seed);
}

// `along` is the place on the edge in mm. `height` is mm above the bench.
fn cut_side(along: f32, height: f32, thickness: f32, base: vec3<f32>, pixel: f32) -> EdgeLook {
    let depth = (thickness - height) / thickness;
    let bend = vec2<f32>(value(vec2<f32>(along * 1.3, height * 1.3), 30u), value(vec2<f32>(along * 1.3, height * 2.1), 31u)) - 0.5;
    let q = vec2<f32>(along, height) + bend * vec2<f32>(0.5, 0.28);
    let show = visible(0.13, pixel);
    let clumps = fbm(q * vec2<f32>(0.9, 2.2), 32u);
    let flesh = smoothstep(0.62, 0.95, depth + (clumps - 0.5) * 0.35);

    // Three sets of fibres cross at small angles. The top one at each place is the lightest.
    let a = fibres(q, 0.06, vec2<f32>(1.7, 9.5), 33u);
    let b = fibres(q, -0.34, vec2<f32>(1.9, 8.0), 34u);
    let c = fibres(q, 0.42, vec2<f32>(2.1, 8.5), 35u);
    let compact = max(a, max(b, c) * 0.92);
    // The flesh side has thicker and looser bundles, with dark gaps.
    let loose = max(fibres(q, 0.75, vec2<f32>(1.6, 5.0), 36u), fibres(q, -0.55, vec2<f32>(1.5, 5.5), 37u));
    let weave = mix(compact, loose, flesh);

    let limit = 0.125 + (value(vec2<f32>(along * 1.7, 2.0), 38u) - 0.5) * 0.04;
    let soft = max(0.035, pixel / thickness);
    let top = 1.0 - smoothstep(limit - soft, limit + soft, depth);

    var look: EdgeLook;
    let light = mix(1.0, smoothstep(0.15, 0.9, weave) * mix(0.42, 0.62, flesh) + mix(0.72, 0.58, flesh), show);
    look.color = base * vec3<f32>(1.50, 1.42, 1.26) * light * (0.90 + 0.2 * clumps);
    look.color = mix(look.color, base * vec3<f32>(0.80, 0.69, 0.56), top * 0.85);
    look.bump = vec2<f32>(fbm(q * vec2<f32>(3.0, 6.0), 39u) - 0.5, weave - 0.5) * show
        * mix(0.55, 1.1, flesh) * (1.0 - top * 0.8);
    look.roughness = mix(0.92, 0.60, top);
    look.occlusion = mix(1.0, 0.70, smoothstep(0.35, 0.0, height)) * mix(1.0, 0.8 + 0.2 * weave, show);
    return look;
}
