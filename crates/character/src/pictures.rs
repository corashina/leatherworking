//! Pictures that the program paints: the face, the eyes, the lashes and the fabrics.

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    CompressedImageFormats, Image, ImageAddressMode, ImageFilterMode, ImageSampler,
    ImageSamplerDescriptor, ImageType,
};
use bevy::math::{Vec2, Vec3};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::beard::{self, LAYERS, REPEAT_CM, ROW_CM};
use crate::clothes::Fabric;
use crate::look::{Hair, Look, Rgb};

/// Four numbers from 0 to 1 for each pixel.
type Pixel = [f32; 4];

/// Makes an image with all smaller sizes, so it does not flicker from far away.
fn image(width: usize, height: usize, pixels: Vec<u8>, color: bool) -> Image {
    let (mut w, mut h) = (width, height);
    let mut levels = 1;
    let mut start = 0;
    let mut data = pixels;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let at = |x: usize, y: usize| {
                        u32::from(data[start + (y.min(h - 1) * w + x.min(w - 1)) * 4 + c])
                    };
                    let sum = at(2 * x, 2 * y)
                        + at(2 * x + 1, 2 * y)
                        + at(2 * x, 2 * y + 1)
                        + at(2 * x + 1, 2 * y + 1);
                    data.push(((sum + 2) / 4) as u8);
                }
            }
        }
        start += w * h * 4;
        (w, h) = (nw, nh);
        levels += 1;
    }
    let size = Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 };
    let format = if color { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let mut image =
        Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    });
    image
}

fn paint(width: usize, height: usize, color: bool, pixel: impl Fn(usize, usize) -> Pixel) -> Image {
    let mut data = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            data.extend(pixel(x, y).map(|v| (v * 255.0 + 0.5) as u8));
        }
    }
    image(width, height, data, color)
}

/// A number from 0 to 1 that looks random but is always the same for the same place.
fn random(x: i32, y: i32, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ salt.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// Soft random spots with a size of about 1.
fn noise(p: Vec2, salt: u32) -> f32 {
    let (cell, f) = (p.floor(), p - p.floor());
    let s = f * f * (Vec2::splat(3.0) - f * 2.0);
    let at = |x: i32, y: i32| random(cell.x as i32 + x, cell.y as i32 + y, salt);
    let (low, high) =
        (at(0, 0) + (at(1, 0) - at(0, 0)) * s.x, at(0, 1) + (at(1, 1) - at(0, 1)) * s.x);
    low + (high - low) * s.y
}

fn step(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn rgb(c: Rgb) -> Vec3 {
    Vec3::new(c[0].into(), c[1].into(), c[2].into()) / 255.0
}

// ---------------------------------------------------------------- the face

pub const HEAD_SIZE: (usize, usize) = (2048, 1024);

/// How much of each colour goes on each pixel of the head. These areas are the same for all colours.
pub struct HeadPaint {
    pixels: Vec<Areas>,
}

/// Each number is from 0 to 255.
#[derive(Clone, Copy, Default)]
struct Areas {
    lips: u8,
    blush: u8,
    brow: u8,
    scalp: u8,
    shadow: u8,
    liner: u8,
    freckle: u8,
    /// Moustache, chin, and jaw with cheeks.
    beard: [u8; 3],
    /// 128 is no change.
    tone: u8,
}

impl HeadPaint {
    /// `corners` has the place and the picture position of each corner of the head, in its start shape.
    pub fn new(triangles: impl Iterator<Item = [(Vec3, Vec2); 3]>) -> Self {
        let (w, h) = HEAD_SIZE;
        let mut places = vec![(f32::MIN, Vec3::ZERO); w * h];
        for t in triangles {
            fill(&t, &mut places);
        }
        let pixels = places.iter().enumerate().map(|(i, &(depth, p))| {
            if depth == f32::MIN {
                Areas { tone: 128, ..Default::default() }
            } else {
                areas(p, i % w, i / w)
            }
        });
        Self { pixels: pixels.collect() }
    }

    pub fn image(&self, look: &Look) -> Image {
        let c = &look.colors;
        // The scalp is darker below the strands, as a shadow.
        let (scalp, scalp_shade) = match look.hair {
            Hair::Bald => (0.0, 1.0),
            Hair::Shaved => (0.92, 1.0),
            _ => (0.92, 0.6),
        };
        let beard = look.facial_hair;
        let skin = rgb(c.skin);
        let natural_lips = skin * Vec3::new(0.88, 0.67, 0.66);
        let lips = natural_lips.lerp(rgb(c.lip_color), c.lipstick.clamp(0.0, 1.0));
        let red = skin * Vec3::new(1.02, 0.66, 0.62);
        let brown = skin * Vec3::new(0.70, 0.52, 0.42);
        let hair = rgb(c.hair);
        // Brows are darker than light hair, or they are not visible.
        let brow = hair * (0.95 - 0.45 * hair.element_sum() / 3.0);
        let shadow = rgb(c.eye_shadow_color);
        let part = |v: u8, amount: f32| f32::from(v) / 255.0 * amount.clamp(0.0, 1.0);
        let mut data = Vec::with_capacity(self.pixels.len() * 4);
        for a in &self.pixels {
            let mut color = skin * (1.0 + (f32::from(a.tone) - 128.0) / 1000.0);
            color = color.lerp(red, part(a.blush, 0.10 + c.blush * 0.75));
            color = color.lerp(brown, part(a.freckle, c.freckles));
            color = color.lerp(shadow, part(a.shadow, c.eye_shadow * 0.8));
            color = color.lerp(lips, part(a.lips, 1.0));
            color = color.lerp(Vec3::splat(0.05), part(a.liner, 0.30 + c.eye_liner * 0.65));
            color = color.lerp(hair * scalp_shade, part(a.scalp, scalp));
            let on_face = beard.cover(a.beard.map(|v| f32::from(v) / 255.0));
            color = color.lerp(hair * 0.8, on_face * beard.paint());
            color = color.lerp(brow, part(a.brow, 0.9));
            data.extend(color.to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
            data.push(255);
        }
        image(HEAD_SIZE.0, HEAD_SIZE.1, data, true)
    }
}

/// Writes the place of each pixel in the triangle. The outer surface wins, for example the lips over the mouth.
fn fill(triangle: &[(Vec3, Vec2); 3], places: &mut [(f32, Vec3)]) {
    let (w, h) = HEAD_SIZE;
    let size = Vec2::new(w as f32, h as f32);
    let [a, b, c] = triangle.map(|(_, uv)| uv * size);
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-6 {
        return;
    }
    let (low, high) = (a.min(b).min(c).floor(), a.max(b).max(c).ceil());
    for y in low.y.max(0.0) as usize..(high.y.max(0.0) as usize).min(h) {
        for x in low.x.max(0.0) as usize..high.x.max(0.0) as usize {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let (u, v) = ((b - p).perp_dot(c - p) / area, (c - p).perp_dot(a - p) / area);
            let s = 1.0 - u - v;
            // A small extra border closes the lines between triangles.
            if u.min(v).min(s) < -0.02 {
                continue;
            }
            let place = triangle[0].0 * u + triangle[1].0 * v + triangle[2].0 * s;
            let depth = place.x.hypot(place.z - 4.5);
            let pixel = &mut places[y * w + x % w];
            if depth > pixel.0 {
                *pixel = (depth, place);
            }
        }
    }
}

const EYE: Vec2 = Vec2::new(3.1, 73.3);

/// The colour areas for a place on the head in its start shape, in cm.
fn areas(p: Vec3, px: usize, py: usize) -> Areas {
    let x = p.x.abs();
    let at = Vec2::new(x, p.y);
    let front = step(8.0, 10.0, p.z);
    let spot = |cx: f32, cy: f32, rx: f32, ry: f32| {
        (-((x - cx) / rx).powi(2) - ((p.y - cy) / ry).powi(2)).exp()
    };

    // Lips: a line for the top and one for the bottom, which meet in the corners.
    let t = (x / 2.45).min(1.0);
    let bow = 0.16 * (-((x - 0.55) / 0.4).powi(2)).exp() - 0.10 * (-(x / 0.3).powi(2)).exp();
    let top = 66.85 + 0.95 * (1.0 - t.powf(1.7)) + bow;
    let bottom = 66.85 - 1.35 * (1.0 - t * t).powf(0.75);
    let lips =
        step(-0.09, 0.09, top - p.y) * step(-0.13, 0.13, p.y - bottom) * step(2.5, 2.3, x) * front;

    let blush = (spot(4.9, 70.3, 2.1, 1.5) * step(4.0, 7.0, p.z)
        + 0.45 * spot(0.0, 70.6, 1.2, 1.0)
        + 0.5 * step(7.4, 8.2, x) * step(66.0, 68.0, p.y))
    .min(1.0);

    // Brows: short hairs that go out and up from a curve.
    let along = (x - 1.35) / 3.6;
    let line = along.clamp(0.0, 1.0);
    let curve = 75.05 + 0.75 * (line * 2.3).sin() - 0.35 * line * line;
    let width = 0.46 * (1.0 - 0.6 * line) * step(-0.12, 0.12, along) * step(1.08, 0.8, along);
    let hair_line = {
        // Thin lines with random strength that cross each other a little.
        let lean = x * 1.0 - (p.y - curve) * (0.85 - 0.45 * line);
        let long = p.y - curve + x * 0.3;
        noise(Vec2::new(lean * 16.0, long * 1.6), 7) * 0.6
            + noise(Vec2::new(lean * 27.0 + long * 4.0, long * 2.2), 8) * 0.6
    };
    let inside = if width > 0.02 { step(1.15, 0.2, (p.y - curve).abs() / width) } else { 0.0 };
    let brow = inside * (0.15 + 1.0 * hair_line).min(1.0) * step(6.0, 8.0, p.z);

    // Eye makeup.
    let from_eye = (at - EYE) / Vec2::new(1.62, 0.80);
    let ring = from_eye.length();
    let upper = step(-0.1, 0.35, from_eye.y + 0.15 * from_eye.x);
    let shadow = step(2.3, 1.1, ring) * upper * front.max(step(5.0, 7.0, p.z));
    let liner = step(1.22, 1.06, ring) * (0.35 + 0.65 * upper) * step(5.0, 7.0, p.z);

    // Short hair on the scalp.
    let grain = random(px as i32 / 2, py as i32 / 2, 9);
    let edge = p.y - beard::hair_edge(p) + (grain - 0.5) * 0.5;
    let scalp = step(-0.5, 0.7, edge) * (0.80 + 0.2 * grain) * (1.0 - beard::ear(p));

    let mut freckle = 0.0f32;
    let zone =
        (spot(3.6, 70.8, 3.0, 1.7) + spot(0.0, 71.2, 1.6, 1.4) + 0.25 * spot(0.0, 78.0, 5.0, 2.0))
            .min(1.0)
            * step(4.0, 7.0, p.z);
    let grid = Vec2::new(p.x, p.y) * 3.1;
    for dx in -1..=1 {
        for dy in -1..=1 {
            let (cx, cy) = (grid.x.floor() as i32 + dx, grid.y.floor() as i32 + dy);
            if random(cx, cy, 1) < zone * 0.75 {
                let dot = Vec2::new(cx as f32 + random(cx, cy, 2), cy as f32 + random(cx, cy, 3));
                let size = 0.10 + 0.17 * random(cx, cy, 4);
                freckle = freckle.max(
                    step(size, size * 0.4, grid.distance(dot)) * (0.4 + 0.5 * random(cx, cy, 6)),
                );
            }
        }
    }
    let q = Vec2::new(p.x + p.z * 0.7, p.y);
    let tone = 128.0
        + 60.0 * (noise(q * 0.8, 11) - 0.5)
        + 30.0 * (noise(q * 5.0, 12) - 0.5)
        + 22.0 * (noise(q * 22.0, 13) - 0.5);

    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    Areas {
        lips: byte(lips),
        blush: byte(blush),
        brow: byte(brow),
        scalp: byte(scalp),
        shadow: byte(shadow),
        liner: byte(liner),
        freckle: byte(freckle),
        beard: beard::areas(p).map(|v| byte(v * (0.55 + 0.6 * grain))),
        tone: tone as u8,
    }
}

// ---------------------------------------------------------------- eyes and lashes

/// The front of the eye is in the middle of the picture, the back is at the border.
pub fn eye(iris: Rgb) -> Image {
    const SIZE: usize = 512;
    let iris = rgb(iris);
    paint(SIZE, SIZE, true, |x, y| {
        let p = (Vec2::new(x as f32, y as f32) + 0.5) / SIZE as f32 * 2.0 - Vec2::ONE;
        // 1 is the back of the eye.
        let r = p.length();
        let turn = p.to_angle();
        let edge = 0.182;
        let pupil = 0.068;
        let veins = noise(p * 14.0, 21) * step(0.25, 0.6, r) * 0.10;
        let white = Vec3::new(0.93, 0.91, 0.89) * (1.0 - 0.10 * step(0.2, 0.5, r))
            - Vec3::new(0.0, veins, veins);
        let fibre = noise(Vec2::new(turn * 22.0, r * 14.0), 22) * 0.6
            + noise(Vec2::new(turn * 48.0, r * 30.0), 23) * 0.4;
        let ring = step(0.12, 0.08, r);
        let mut color = iris * (0.60 + 0.75 * fibre) * (1.0 + 0.45 * ring);
        // The lower half is lighter, as if the light comes from above.
        color *= 1.0 + 0.45 * step(-0.05, 0.16, p.y);
        color *= 1.0 - 0.65 * step(edge * 0.78, edge, r);
        color = color.lerp(white, step(edge - 0.008, edge + 0.012, r));
        color = color.lerp(Vec3::splat(0.015), step(pupil + 0.006, pupil - 0.006, r));
        let [r, g, b] = color.clamp(Vec3::ZERO, Vec3::ONE).to_array();
        [r, g, b, 1.0]
    })
}

/// Light and cover of the hair. `file` is a PNG file from `assets/hair`.
pub fn hair(file: &[u8]) -> Image {
    let picture = Image::from_buffer(
        file,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .expect("the picture is a correct PNG file");
    let size = picture.size();
    let data = picture.data.expect("the picture has pixels");
    let mut made = image(size.x as usize, size.y as usize, data, true);
    // A strip can end at the border of the picture. Then the other side must not show there.
    if let ImageSampler::Descriptor(sampler) = &mut made.sampler {
        sampler.address_mode_u = ImageAddressMode::ClampToEdge;
        sampler.address_mode_v = ImageAddressMode::ClampToEdge;
    }
    if let Some(data) = &mut made.data {
        keep_cover(data, size.x as usize, size.y as usize);
    }
    made
}

/// Dots of hair for the layers of a beard: one row for each layer. High layers have fewer dots.
pub fn beard() -> Image {
    const WIDTH: usize = 256;
    const ROW: usize = 256;
    let cells = REPEAT_CM * 9.0;
    paint(WIDTH, ROW * LAYERS, true, |x, y| {
        let (layer, y) = (y / ROW, y % ROW);
        let share = (layer as f32 + 1.0) / LAYERS as f32;
        let v = y as f32 / ROW as f32 * (ROW_CM.1 - ROW_CM.0) * 3.2;
        let u = x as f32 / WIDTH as f32 * cells + 0.7 * (v * 0.9).sin() * share;
        // Each hair is a dot. Its height is random.
        let mut cover = 0.0f32;
        let mut light = 0.0f32;
        for dx in -1..=1 {
            for dy in -1..=1 {
                let (cx, cy) = (u.floor() as i32 + dx, v.floor() as i32 + dy);
                let id = cx.rem_euclid(cells as i32);
                let dot = Vec2::new(
                    cx as f32 + 0.2 + 0.6 * random(id, cy, 51),
                    cy as f32 + 0.2 + 0.6 * random(id, cy, 52),
                );
                let high = 0.45 + 0.65 * random(id, cy, 53);
                let size = 0.62 * (1.0 - share / high).max(0.0).sqrt();
                let c = step(size, size * 0.6, Vec2::new(u, v).distance(dot));
                if size > 0.05 && c > cover {
                    cover = c;
                    light = 0.75 + 0.25 * random(id, cy, 54);
                }
            }
        }
        let light = (light * (0.45 + 0.4 * share)).max(0.3);
        [light, light, light, cover]
    })
}

/// Curls for an afro. The cover is the height of a curl, from 0.5 to 1.
pub fn curls() -> Image {
    const SIZE: usize = 512;
    paint(SIZE, SIZE, true, |x, y| {
        let at = Vec2::new(x as f32, y as f32) / SIZE as f32;
        let mut height = 0.0f32;
        for (cells, tall, salt) in [(11, 0.75, 61u32), (23, 1.0, 62), (47, 0.95, 63)] {
            let q = at * cells as f32;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let (cx, cy) = (q.x.floor() as i32 + dx, q.y.floor() as i32 + dy);
                    let id = (cx.rem_euclid(cells), cy.rem_euclid(cells));
                    let r = |k: u32| random(id.0, id.1, salt + k * 10);
                    let dot = Vec2::new(cx as f32 + r(1), cy as f32 + r(2));
                    let round = 1.0 - q.distance_squared(dot) / (0.35 + 0.5 * r(3));
                    height = height.max(round.max(0.0).sqrt() * tall * (0.35 + 0.65 * r(4)));
                }
            }
        }
        let light = 0.4 + 0.6 * height;
        [light, light, light, 0.5 + 0.5 * height]
    })
}

/// The smaller sizes of a picture with fine holes become clear, so hair would become thin from far
/// away. This makes them as full as the first size.
fn keep_cover(data: &mut [u8], mut w: usize, mut h: usize) {
    let full = |pixels: &[u8], more: f32| {
        let solid = |p: &&[u8; 4]| f32::from(p[3]) * more > 127.0;
        let pixels = pixels.as_chunks::<4>().0;
        pixels.iter().filter(solid).count() as f32 / pixels.len() as f32
    };
    let wanted = full(&data[..w * h * 4], 1.0);
    let mut start = w * h * 4;
    while w > 4 && h > 4 {
        (w, h) = (w / 2, h / 2);
        let level = &mut data[start..start + w * h * 4];
        let more = (0..12).map(|i| 1.0 + i as f32 * 0.15).find(|&m| full(level, m) >= wanted);
        for pixel in level.as_chunks_mut::<4>().0 {
            pixel[3] = (f32::from(pixel[3]) * more.unwrap_or(2.8)).min(255.0) as u8;
        }
        start += w * h * 4;
    }
}

/// Lashes on a clear background. y goes from the eyelid to the ends.
pub fn lashes() -> Image {
    const SIZE: usize = 512;
    const COUNT: f32 = 40.0;
    paint(SIZE, SIZE, true, |x, y| {
        let (u, v) = ((x as f32 + 0.5) / SIZE as f32 * COUNT, (y as f32 + 0.5) / SIZE as f32);
        let mut cover = 0.0f32;
        for k in -2..=2 {
            let i = (u.floor() as i32 + k).rem_euclid(COUNT as i32);
            let root = u.floor() + k as f32 + 0.5 + 0.6 * (random(i, 0, 31) - 0.5);
            let lean = (random(i, 1, 31) - 0.5) * 1.6;
            let long = 0.45 + 0.5 * random(i, 2, 31);
            let width = 0.34 * (1.0 - v / long).max(0.0);
            cover = cover.max(
                step(width, width * 0.4, (u - root - lean * v * v).abs()) * f32::from(v < long),
            );
        }
        [0.03, 0.02, 0.02, cover.max(step(0.12, 0.02, v))]
    })
}

// ---------------------------------------------------------------- fabric

pub struct FabricPicture {
    /// Multiplies the colour of the fabric.
    pub color: Image,
    pub normal: Image,
    /// The width of the picture on the cloth.
    pub size_cm: f32,
    pub roughness: f32,
}

pub fn fabric(fabric: Fabric) -> FabricPicture {
    const SIZE: usize = 256;
    // Threads in one picture, size in cm, height of the threads, roughness.
    let (threads, size_cm, depth, roughness) = match fabric {
        Fabric::Jersey => (16.0, 2.4, 0.7, 0.92),
        Fabric::Denim => (16.0, 1.8, 0.8, 0.85),
        Fabric::Wool => (8.0, 3.6, 1.4, 1.0),
        Fabric::Canvas => (16.0, 1.6, 0.8, 0.9),
    };
    use std::f32::consts::TAU;
    let at = |x: usize, y: usize| {
        Vec2::new((x % SIZE) as f32, (y % SIZE) as f32) / SIZE as f32 * threads
    };
    let fine = |x: usize, y: usize| random((x % SIZE) as i32, (y % SIZE) as i32, 41);
    // The height of the threads, and how light each thread is.
    let thread = |x: usize, y: usize| -> (f32, f32) {
        let p = at(x, y);
        let (height, light) = match fabric {
            Fabric::Jersey | Fabric::Wool => {
                // Columns of small V forms.
                let column = p.x.rem_euclid(1.0) - 0.5;
                let row = (p.y + column.abs() * 1.3).rem_euclid(1.0) - 0.5;
                let h = (1.0 - (column.abs() * 2.0 - 0.5).abs() * 1.7).max(0.0)
                    * (1.0 - (row * 2.0).powi(2)).max(0.0);
                (h, 0.90 + 0.10 * h)
            }
            Fabric::Denim => {
                let diagonal = (p.x + p.y).rem_euclid(4.0) / 4.0;
                let h = 0.5 + 0.5 * (diagonal * TAU).sin();
                let light = random(p.x as i32, (p.y / 4.0) as i32, 42) * 0.14
                    + 0.86
                    + 0.28 * f32::from(diagonal > 0.72);
                (h * (0.7 + 0.3 * (p.x * TAU).cos().abs()), light)
            }
            Fabric::Canvas => {
                let over = (p.x as i32 + p.y as i32) % 2 == 0;
                let across = if over { p.x } else { p.y }.rem_euclid(1.0) - 0.5;
                let h = 1.0 - (across * 1.9).powi(2);
                (h, 0.90 + 0.10 * random(p.x as i32, if over { 0 } else { p.y as i32 }, 43))
            }
        };
        (height, light * (0.96 + 0.04 * fine(x, y)))
    };
    let color = paint(SIZE, SIZE, true, |x, y| {
        let (h, light) = thread(x, y);
        let v = (light * (0.80 + 0.20 * h)).min(1.0);
        [v, v, v, 1.0]
    });
    let normal = paint(SIZE, SIZE, false, |x, y| {
        let h = |x: usize, y: usize| thread(x, y).0 * depth;
        let slope = Vec2::new(h(x + SIZE - 1, y) - h(x + 1, y), h(x, y + SIZE - 1) - h(x, y + 1));
        let n = Vec3::new(slope.x, slope.y, 1.0).normalize() * 0.5 + 0.5;
        [n.x, n.y, n.z, 1.0]
    });
    FabricPicture { color, normal, size_cm, roughness }
}
