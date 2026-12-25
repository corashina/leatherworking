//! The choice of a design to carve or stamp: its pictures, its size and its turn.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use craft::{Gesture, ItemWork, Target};
use game_ui::action::DesignChange;
use game_ui::view::{DesignChoice, DesignView};
use leather_core::{Point, distance_to_path};
use leather_data::shape::bounds;
use leather_data::{DESIGNS, Design, DesignKind, Drawn, Laid, Space, design, find_design};

/// The size of a picture in pixels. The screen shows it at half of this size.
const SIZE: [u32; 2] = [160, 120];
const TURN_DEG: f32 = 15.0;

const LEATHER: Vec3 = Vec3::new(214.0, 172.0, 128.0);
const PRESSED: Vec3 = Vec3::new(166.0, 118.0, 78.0);
const CUT: Vec3 = Vec3::new(56.0, 34.0, 20.0);

/// The pictures by the id of the design.
#[derive(Resource)]
pub struct DesignPictures(HashMap<&'static str, Handle<Image>>);

impl FromWorld for DesignPictures {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(DESIGNS.iter().map(|d| (d.id, images.add(picture(&d.sample())))).collect())
    }
}

/// Empty in all other steps.
pub fn choice(work: &ItemWork, pictures: Option<&DesignPictures>) -> DesignChoice {
    let Target::Design { space, laid, .. } = work.target() else { return default() };
    let view = |d: &Design| DesignView {
        id: d.id.into(),
        name: d.name.into(),
        picture: pictures.and_then(|p| p.0.get(d.id).cloned()),
    };
    let can = |change| changed(&space, laid.as_ref(), change).is_some();
    DesignChoice {
        designs: DESIGNS.iter().filter(|d| d.fits(&space)).map(view).collect(),
        can_be_smaller: can(DesignChange::Smaller),
        can_be_larger: can(DesignChange::Larger),
        can_turn: can(DesignChange::TurnLeft),
        selected: laid.map(|(id, _)| id),
    }
}

/// Puts a design on the leather. It keeps the place and the size of the design before it.
pub fn select(work: &ItemWork, id: &str) -> Option<Gesture> {
    let Target::Design { space, laid, .. } = work.target() else { return None };
    let design = find_design(id).filter(|d| d.fits(&space))?;
    let laid = laid.map_or_else(|| design.first_place(&space), |(_, laid)| laid);
    Some(Gesture::Design { id: id.into(), laid })
}

pub fn change(work: &ItemWork, change: DesignChange) -> Option<Gesture> {
    let Target::Design { space, laid, .. } = work.target() else { return None };
    changed(&space, laid.as_ref(), change)
}

/// `None` when this change is not possible.
fn changed(space: &Space, laid: Option<&(String, Laid)>, change: DesignChange) -> Option<Gesture> {
    let (id, old) = laid?;
    let design = find_design(id)?;
    let new = match change {
        DesignChange::Smaller => design.resized(space, old, false)?,
        DesignChange::Larger => design.resized(space, old, true)?,
        // A pattern does not turn.
        _ if design.kind == DesignKind::Pattern => return None,
        DesignChange::TurnLeft => Laid { turn_deg: old.turn_deg + TURN_DEG, ..*old },
        DesignChange::TurnRight => Laid { turn_deg: old.turn_deg - TURN_DEG, ..*old },
    };
    Some(Gesture::Design { id: id.clone(), laid: new })
}

/// Draws the lines and marks as they will be on the leather.
fn picture(drawn: &Drawn) -> Image {
    let stamps: Vec<Vec<Point>> = drawn.stamps.iter().flat_map(|s| outlines(drawn, s)).collect();
    let cuts = drawn.cuts.iter().map(|cut| &cut.path);
    let points: Vec<Point> = cuts.clone().chain(&stamps).flatten().copied().collect();
    let (low, high) = bounds(&points);
    let [wide, tall] = SIZE.map(|n| n as f32);
    let mm = ((high.x - low.x) / (wide - 16.0)).max((high.y - low.y) / (tall - 16.0));
    let centre = low.lerp(high, 0.5);
    let at = |x: u32, y: u32| Point {
        x: centre.x + (x as f32 + 0.5 - wide / 2.0) * mm,
        y: centre.y - (y as f32 + 0.5 - tall / 2.0) * mm,
    };
    // How much of each pixel the lines cover. A line is about two pixels wide, so each part of it
    // changes only the pixels near it.
    let cover = |paths: &mut dyn Iterator<Item = &Vec<Point>>, half: f32| {
        let mut cover = vec![0.0_f32; (SIZE[0] * SIZE[1]) as usize];
        for part in paths.flat_map(|path| path.windows(2.min(path.len().max(1)))) {
            let (low, high) = bounds(part);
            let pixels = |low: f32, high: f32, size: u32| {
                let near = |v: f32| (v + size as f32 / 2.0).clamp(0.0, size as f32) as u32;
                near(low / mm - half - 1.0)..near(high / mm + half + 2.0)
            };
            for y in pixels(centre.y - high.y, centre.y - low.y, SIZE[1]) {
                for x in pixels(low.x - centre.x, high.x - centre.x, SIZE[0]) {
                    let away = distance_to_path(at(x, y), part) / mm;
                    let pixel = &mut cover[(y * SIZE[0] + x) as usize];
                    *pixel = pixel.max((half + 0.5 - away).clamp(0.0, 1.0));
                }
            }
        }
        cover
    };
    let (pressed, cut) = (cover(&mut stamps.iter(), 1.2), cover(&mut cuts.clone(), 1.0));
    let mut data = Vec::with_capacity((SIZE[0] * SIZE[1] * 4) as usize);
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let i = (y * SIZE[0] + x) as usize;
            let is_ground = drawn.ground.as_ref().is_some_and(|ground| ground.contains(at(x, y)));
            let mut color = if is_ground { PRESSED } else { LEATHER };
            color = color.lerp(PRESSED * 0.8, pressed[i]);
            color = color.lerp(CUT, cut[i]);
            data.extend([color.x as u8, color.y as u8, color.z as u8, 255]);
        }
    }
    let size = Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 };
    let (flat, format) = (TextureDimension::D2, TextureFormat::Rgba8UnormSrgb);
    Image::new(size, flat, data, format, RenderAssetUsages::RENDER_WORLD)
}

/// The lines of one mark. `leather.wesl` draws the same marks with more detail.
fn outlines(drawn: &Drawn, stamp: &leather_data::StampPlace) -> Vec<Vec<Point>> {
    let lines: Vec<Vec<[f32; 2]>> = match drawn.stamp {
        Some(design::BASKETWEAVE) => {
            let bar = |x: f32| vec![[x, -3.1], [x, 3.1]];
            let side = |y: f32| vec![[-4.2, y * 0.88], [0.0, y], [4.2, y * 0.88]];
            vec![bar(-5.5), bar(5.5), side(-3.2), side(3.2), side(-1.0), side(1.0)]
        }
        Some(design::VEINER) => {
            let at = |i: i32| {
                let (sin, cos) = (i as f32 / 12.0 * std::f32::consts::PI).sin_cos();
                [-6.0 * cos, 3.0 - 5.7 * sin]
            };
            vec![(0..=12).map(at).collect()]
        }
        _ => vec![vec![[-1.2, 0.0], [1.2, 0.0]]],
    };
    let (sin, cos) = stamp.angle_rad.sin_cos();
    let place = |[x, y]: [f32; 2]| Point {
        x: stamp.at.x + x * cos - y * sin,
        y: stamp.at.y + x * sin + y * cos,
    };
    lines.into_iter().map(|line| line.into_iter().map(place).collect()).collect()
}
