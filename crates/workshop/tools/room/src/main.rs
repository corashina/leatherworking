//! Makes `assets/room.png`: the room around the bench, already out of focus.
//!
//! `cargo run --release --manifest-path crates/workshop/tools/room/Cargo.toml -- [folder]`
//!
//! It follows light through a simple room of boxes, cylinders and balls. Then it blurs the result
//! as a lens does. The game only shows the picture, so the room costs almost no time.
//! With a folder, it also writes the sharp and the blurred views as PNG files.

mod room;
mod trace;
#[path = "../../../src/walls.rs"]
mod walls;

use std::sync::atomic::{AtomicUsize, Ordering};

use trace::{Rng, V, v};
use walls::{BORDER, EYE, PICTURE, WALLS, to_value};

/// The sharp picture is a cube around `EYE`. One side has this many pixels.
const CUBE: usize = 640;
/// Light paths for each pixel. `PATHS=10` makes a fast test picture.
const PATHS: usize = 64;
/// The radius of the blur, in radians. A lens of 25 mm that is focused at 20 cm gives about this.
const BLUR: f32 = 0.027;
const BLUR_SAMPLES: usize = 420;

fn main() {
    let started = std::time::Instant::now();
    let scene = room::scene();
    let paths = std::env::var("PATHS").ok().and_then(|n| n.parse().ok()).unwrap_or(PATHS);
    let cube = in_parallel(6 * CUBE, CUBE, |row, x, rng| {
        let mut sum = V::ZERO;
        for _ in 0..paths {
            let (a, b) = (x as f32 + rng.unit(), (row % CUBE) as f32 + rng.unit());
            sum = sum + scene.light(V::from(EYE), cube_direction(row / CUBE, a, b), rng);
        }
        sum * (1.0 / paths as f32)
    });
    println!("light: {:.0} s", started.elapsed().as_secs_f32());

    let look = |d: V| cube[cube_pixel(d)];
    let blurred = |d: V, rng: &mut Rng| {
        let d = d.unit();
        let (a, b) = d.across();
        let mut sum = V::ZERO;
        for i in 0..BLUR_SAMPLES {
            // An even spiral covers the disc. A random turn hides its shape.
            let r = ((i as f32 + rng.unit()) / BLUR_SAMPLES as f32).sqrt() * BLUR;
            let turn = i as f32 * 2.399_963 + rng.unit() * 0.4;
            sum = sum + look(d + a * (r * turn.cos()) + b * (r * turn.sin()));
        }
        sum * (1.0 / BLUR_SAMPLES as f32)
    };
    let mut picture = vec![0u8; PICTURE[0] * PICTURE[1] * 3];
    for wall in WALLS {
        let [wide, high] = wall.size.map(|n| n + 2 * BORDER);
        let pixels = in_parallel(high, wide, |y, x, rng| {
            let at = |n: usize| n as f32 + 0.5 - BORDER as f32;
            blurred(V::from(wall.place(at(x), at(y))) - V::from(EYE), rng)
        });
        let mut rng = Rng::new(77);
        for (i, light) in pixels.iter().enumerate() {
            let (x, y) = (wall.at[0] - BORDER + i % wide, wall.at[1] - BORDER + i / wide);
            for (k, light) in [light.x, light.y, light.z].into_iter().enumerate() {
                // A little noise hides the steps between the values. The game smooths it.
                let value = to_value(light) * 255.0 + rng.unit() - 0.5;
                picture[(y * PICTURE[0] + x) * 3 + k] = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/room.png");
    save(assets, PICTURE, &picture);

    if let Some(folder) = std::env::args().nth(1) {
        std::fs::create_dir_all(&folder).expect("the folder");
        for (name, yaw, pitch) in
            [("back", 0.0, 0.05), ("left", 1.5, 0.05), ("right", -1.5, 0.05), ("front", 3.1, 0.05)]
        {
            for sharp in [true, false] {
                let size = [800, 450];
                let pixels = in_parallel(size[1], size[0], |y, x, rng| {
                    let a = (x as f32 / size[0] as f32 - 0.5) * 2.1;
                    let b = (0.5 - y as f32 / size[1] as f32) * 2.1 * 9.0 / 16.0 + pitch;
                    let (s, c) = f32::sin_cos(yaw);
                    let d = v(a * c - s, b, -a * s - c);
                    if sharp { look(d) } else { blurred(d, rng) }
                });
                let screen = |l: f32| ((l / (1.0 + 0.6 * l)).powf(1.0 / 2.2) * 255.0).min(255.0);
                let bytes: Vec<u8> =
                    pixels.iter().flat_map(|p| [p.x, p.y, p.z].map(|l| screen(l) as u8)).collect();
                let kind = if sharp { "sharp" } else { "blurred" };
                save(&format!("{folder}/{name}-{kind}.png"), size, &bytes);
            }
        }
    }
    println!("all: {:.0} s", started.elapsed().as_secs_f32());
}

/// Calculates each pixel. All processor cores take rows until there are no more.
fn in_parallel(rows: usize, wide: usize, f: impl Fn(usize, usize, &mut Rng) -> V + Sync) -> Vec<V> {
    let next = AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut result = vec![V::ZERO; rows * wide];
    let done: Vec<Vec<(usize, Vec<V>)>> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let row = next.fetch_add(1, Ordering::Relaxed);
                if row >= rows {
                    return mine;
                }
                let mut rng = Rng::new(row as u64 + 1);
                mine.push((row, (0..wide).map(|x| f(row, x, &mut rng)).collect()));
            }
        };
        let threads: Vec<_> = (0..cores).map(|_| scope.spawn(work)).collect();
        threads.into_iter().map(|t| t.join().expect("a thread stopped")).collect()
    });
    for (row, pixels) in done.into_iter().flatten() {
        result[row * wide..][..wide].copy_from_slice(&pixels);
    }
    result
}

fn cube_direction(side: usize, x: f32, y: f32) -> V {
    let (a, b) = (x / CUBE as f32 * 2.0 - 1.0, y / CUBE as f32 * 2.0 - 1.0);
    match side {
        0 => v(1.0, a, b),
        1 => v(-1.0, a, b),
        2 => v(a, 1.0, b),
        3 => v(a, -1.0, b),
        4 => v(a, b, 1.0),
        _ => v(a, b, -1.0),
    }
}

fn cube_pixel(d: V) -> usize {
    let (x, y, z) = (d.x.abs(), d.y.abs(), d.z.abs());
    let (side, a, b) = if x >= y && x >= z {
        (if d.x > 0.0 { 0 } else { 1 }, d.y / x, d.z / x)
    } else if y >= z {
        (if d.y > 0.0 { 2 } else { 3 }, d.x / y, d.z / y)
    } else {
        (if d.z > 0.0 { 4 } else { 5 }, d.x / z, d.y / z)
    };
    let at = |t: f32| (((t + 1.0) / 2.0 * CUBE as f32) as usize).min(CUBE - 1);
    (side * CUBE + at(b)) * CUBE + at(a)
}

fn save(path: &str, [wide, high]: [usize; 2], rgb: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).expect("the picture file"));
    let mut encoder = png::Encoder::new(file, wide as u32, high as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header().expect("the picture");
    writer.write_image_data(rgb).expect("the picture");
    println!("{path}: {} KB", std::fs::metadata(path).map_or(0, |m| m.len() / 1024));
}
