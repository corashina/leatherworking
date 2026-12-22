// Shared noise. All positions are in mm.

fn hash2(cell: vec2<i32>, seed: u32) -> vec2<f32> {
    var v = vec2<u32>(bitcast<u32>(cell.x) + seed * 747796405u, bitcast<u32>(cell.y) + seed * 1403630843u);
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2<u32>(16u));
    return vec2<f32>(v & vec2<u32>(0xffffffu)) / 16777216.0;
}

// Smooth noise, 0 to 1.
fn value(p: vec2<f32>, seed: u32) -> f32 {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash2(c, seed).x;
    let b = hash2(c + vec2<i32>(1, 0), seed).x;
    let d = hash2(c + vec2<i32>(0, 1), seed).x;
    let e = hash2(c + vec2<i32>(1, 1), seed).x;
    return mix(mix(a, b, u.x), mix(d, e, u.x), u.y);
}

fn fbm(p_in: vec2<f32>, seed: u32) -> f32 {
    var p = p_in;
    var sum = 0.0;
    var size = 0.5;
    for (var i = 0u; i < 4u; i++) {
        sum += size * value(p, seed + i);
        p = mat2x2<f32>(1.6, 1.2, -1.2, 1.6) * p + 17.3;
        size *= 0.5;
    }
    return sum / 0.9375;
}

// Distance to the nearest point and to the second nearest, and one random number for the cell.
fn cells(p: vec2<f32>, seed: u32) -> vec3<f32> {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    var near = 8.0;
    var next = 8.0;
    var id = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<i32>(x, y);
            let h = hash2(c + o, seed);
            let r = vec2<f32>(o) + h - f;
            let d = dot(r, r);
            if d < near {
                next = near;
                near = d;
                id = fract(h.x * 57.0 + h.y * 113.0);
            } else if d < next {
                next = d;
            }
        }
    }
    return vec3<f32>(sqrt(near), sqrt(next), id);
}

// 1 when a detail of this size is visible, 0 when it is smaller than a pixel.
fn visible(size_mm: f32, pixel_mm: f32) -> f32 {
    return 1.0 - smoothstep(0.22, 0.65, pixel_mm / size_mm);
}
