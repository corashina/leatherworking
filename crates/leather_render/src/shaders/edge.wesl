// The cut side and the flesh side of the leather.
import leather_render::shaders::noise::{value, fbm, visible};

struct EdgeLook {
    color: vec3<f32>,
    bump: vec2<f32>,
    roughness: f32,
    occlusion: f32,
}

// `along` is the place on the edge in mm. `height` is mm above the bench.
fn cut_side(along: f32, height: f32, thickness: f32, base: vec3<f32>, pixel: f32) -> EdgeLook {
    let depth = thickness - height;
    let q = vec2<f32>(along, height);
    let show = visible(0.12, pixel);
    // Fibre bundles lie mostly flat and cross at small angles.
    let bend = (fbm(q * 0.9, 31u) - 0.5) * 1.6;
    let fine = value(vec2<f32>(along * 2.2 + bend * 2.0, (height + bend * 0.25) * 15.0), 32u);
    let bundles = fbm(vec2<f32>(along * 1.1 - bend, (height + bend * 0.2) * 5.0), 33u);
    let grain_layer = 1.0 - smoothstep(0.16, 0.36, depth + (bundles - 0.5) * 0.12);
    let flesh = smoothstep(thickness * 0.68, thickness, depth + (bundles - 0.5) * 0.5);
    var look: EdgeLook;
    let pale = base * vec3<f32>(1.08, 1.10, 1.14);
    look.color = pale * mix(0.92, mix(0.68, 1.14, fine * 0.55 + bundles * 0.45), show);
    look.color = mix(look.color, base * vec3<f32>(0.62, 0.52, 0.42), grain_layer * 0.75);
    look.color *= mix(1.0, 0.70 + 0.5 * bundles, flesh);
    look.bump = vec2<f32>(value(q * vec2<f32>(5.0, 13.0), 34u) - 0.5, fine - 0.5) * show * (0.5 + flesh * 0.7);
    look.roughness = mix(0.88, 0.62, grain_layer);
    look.occlusion = mix(1.0, 0.65, smoothstep(0.5, 0.0, height)) * mix(1.0, 0.75 + 0.25 * bundles, show);
    return look;
}
