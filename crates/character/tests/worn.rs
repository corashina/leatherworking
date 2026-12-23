//! The leather items must lie outside the body and the clothes at both ends of each slider.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_4;

use bevy::math::{IVec3, Quat, Vec3};
use character::figure::{Figure, Maker, Material};
use character::look::*;
use character::worn::{MadeItem, Worn};
use craft::ItemWork;
use craft::robot::{Player, finish};

/// An item for each type of shape, with its leather.
const ITEMS: [(&str, &str); 9] = [
    ("belt", "veg_tan"),
    ("watch_strap", "veg_tan"),
    ("vest", "garment_cowhide"),
    ("jacket", "garment_cowhide"),
    ("gloves", "deerskin"),
    ("ankle_boots", "pull_up"),
    ("satchel", "veg_tan"),
    ("backpack", "veg_tan"),
    ("apron", "pull_up"),
];

fn made(item: &str, leather: &str) -> MadeItem {
    let mut work = ItemWork::start(item, leather, "AB").expect("the item is in the data");
    finish(&mut work, &Player::PERFECT);
    MadeItem::new(&work)
}

const CELL: f32 = 1.5;

/// Triangles by the cells that they touch.
#[derive(Default)]
struct Surface {
    triangles: Vec<[Vec3; 3]>,
    cells: HashMap<IVec3, Vec<usize>>,
}

fn cell(p: Vec3) -> IVec3 {
    (p / CELL).floor().as_ivec3()
}

impl Surface {
    fn leather(worn: &[Worn]) -> Self {
        let mut leather = Self::default();
        for piece in worn.iter().flat_map(|w| &w.leather) {
            let shell = &piece.shell;
            assert!(shell.positions.iter().chain(&shell.normals).all(|p| p.is_finite()));
            leather.add(&shell.positions, &shell.triangles);
        }
        leather
    }

    fn add(&mut self, positions: &[Vec3], triangles: &[u32]) {
        for t in triangles.as_chunks::<3>().0 {
            let t = t.map(|i| positions[i as usize]);
            let (low, high) = (cell(t[0].min(t[1]).min(t[2])), cell(t[0].max(t[1]).max(t[2])));
            for x in low.x..=high.x {
                for y in low.y..=high.y {
                    for z in low.z..=high.z {
                        let list = self.cells.entry(IVec3::new(x, y, z)).or_default();
                        list.push(self.triangles.len());
                    }
                }
            }
            self.triangles.push(t);
        }
    }

    /// The distance to the first triangle in a direction, up to `most`, and its normal.
    fn first(&self, from: Vec3, way: Vec3, most: f32) -> Option<(f32, Vec3)> {
        let steps = (most / CELL * 3.0).ceil() as i32;
        let mut cells: Vec<IVec3> =
            (0..=steps).map(|i| cell(from + way * most * i as f32 / steps as f32)).collect();
        cells.dedup();
        let near = cells.iter().filter_map(|c| self.cells.get(c)).flatten();
        near.filter_map(|&i| {
            let [a, b, c] = self.triangles[i];
            let (e, f) = (b - a, c - a);
            let h = way.cross(f);
            let area = e.dot(h);
            if area.abs() < 1e-9 {
                return None;
            }
            let s = from - a;
            let (u, q) = (s.dot(h) / area, s.cross(e));
            let (v, t) = (way.dot(q) / area, f.dot(q) / area);
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t <= most)
                .then(|| (t, e.cross(f).normalize_or_zero()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// The deepest place where the body or the clothes come through the leather, in cm. There, the
/// leather is a little below the body, and no leather is above it.
fn worst(figure: &Figure, worn: &[Worn], item: &str) -> (f32, Vec3) {
    let leather = Surface::leather(worn);
    let is_below = |m: Material| match m {
        Material::Skin => true,
        // The legs of the trousers are over the boots.
        Material::Cloth(c) => item != "ankle_boots" || !c.is_below_waist(),
        _ => false,
    };
    let mut body = Surface::default();
    for part in figure.parts.iter().filter(|p| is_below(p.material)) {
        body.add(&part.positions, &part.triangles);
    }
    let mut worst = (0.0, Vec3::ZERO);
    for part in figure.parts.iter().filter(|p| is_below(p.material)) {
        for t in part.triangles.as_chunks::<3>().0 {
            let mean = |list: &[Vec3]| t.iter().map(|&i| list[i as usize]).sum::<Vec3>() / 3.0;
            let (p, out) = (mean(&part.positions), mean(&part.normals).normalize_or(Vec3::Y));
            let Some((depth, normal)) = leather.first(p, -out, 1.5) else { continue };
            // The body at the neck hole looks up. It is not above this leather.
            if depth <= worst.0
                || normal.dot(out).abs() < 0.6
                || leather.first(p, out, 10.0).is_some()
            {
                continue;
            }
            // The zip is between the two front pieces, and the neck hole is above it.
            if item == "jacket" && p.x.abs() < 2.5 && p.z > 0.0 {
                continue;
            }
            // The inner side of a hem or of a fold looks at the body.
            let is_inside = matches!(item, "belt" | "apron") && p.with_y(0.0).dot(out) < 0.0;
            if is_inside || body.first(p + out * 0.05, out, 4.0).is_some() {
                continue;
            }
            // At an edge of the leather, the body beside it can be higher.
            let side = out.any_orthonormal_vector();
            let mut around =
                (0..8).map(|k| Quat::from_axis_angle(out, k as f32 * FRAC_PI_4) * side);
            if around.all(|s| leather.first(p + s + out * 1.5, -out, 3.0).is_some()) {
                worst = (depth, p);
            }
        }
    }
    worst
}

/// Returns a line for each item that does not fit.
fn check(
    maker: &mut Maker,
    items: &[MadeItem],
    values: &Values,
    limit: f32,
    name: &str,
) -> Vec<String> {
    let look = Look { values: values.clone(), ..Default::default() };
    let mut bad = Vec::new();
    for item in items {
        let (figure, worn) = maker.dressed(&look, &[item]);
        assert!(!worn.is_empty(), "{name}: the character does not wear the {}", item.item);
        let (depth, at) = worst(&figure, &worn, &item.item);
        if depth > limit {
            let item = &item.item;
            bad.push(format!("{name}: {depth:.2} cm through the {item} at {at:.0}"));
        }
    }
    bad
}

#[test]
fn each_item_fits_at_the_end_of_each_body_slider() {
    let sliders = || SLIDERS.iter().filter(|s| s.group == Group::Body);
    let mut values = vec![("the start values".to_string(), Values::default(), 0.1)];
    for body_type in [0.0, 1.0] {
        for end in [-1.0, 1.0] {
            let mut all = Values::default();
            sliders().for_each(|s| all.set(s.id, end));
            all.set("body_type", body_type);
            // With all muscle, the arm is in the side of the body.
            values.push((format!("all at {end}, type {body_type}"), all, 0.33));
        }
        for slider in sliders().filter(|s| s.id != "body_type") {
            for end in [slider.low, slider.high] {
                let one = Values::default().with("body_type", body_type).with(slider.id, end);
                values.push((format!("{} at {end}, type {body_type}", slider.id), one, 0.1));
            }
        }
    }
    let items: Vec<MadeItem> = ITEMS.map(|(item, leather)| made(item, leather)).into();
    let bad: Vec<String> = std::thread::scope(|scope| {
        let work = |values: &[(String, Values, f32)]| {
            let mut maker = Maker::new();
            let each = values.iter();
            each.flat_map(|(n, v, limit)| check(&mut maker, &items, v, *limit, n))
                .collect::<Vec<_>>()
        };
        let size = values.len().div_ceil(4);
        let threads: Vec<_> = values.chunks(size).map(|v| scope.spawn(move || work(v))).collect();
        threads.into_iter().flat_map(|t| t.join().expect("the check does not stop early")).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_hat_goes_around_each_head_and_covers_the_hair() {
    let hat = made("hat", "veg_tan");
    let mut maker = Maker::new();
    for end in [-1.0, 0.0, 1.0] {
        let mut values = Values::default();
        SLIDERS.iter().filter(|s| s.group == Group::Head).for_each(|s| values.set(s.id, end));
        for &hair in Hair::ALL {
            let look = Look { values: values.clone(), hair, ..Default::default() };
            let (figure, worn) = maker.dressed(&look, &[&hat]);
            let [hat] = &worn[0].firm[..] else { panic!("a hat is one part") };
            let to_hat = |p: &Vec3| (hat.place.inverse() * *p) / hat.scale;
            for part in &figure.parts {
                let is_hair = matches!(part.material, Material::Hair(_) | Material::Afro);
                if part.material != Material::Head && !is_hair {
                    continue;
                }
                for p in part.triangles.iter().map(|&i| to_hat(&part.positions[i as usize])) {
                    // The wall is an oval of 8.1 x 9.7 cm. The hat is 10 cm high.
                    let round = (p.x / 8.1).hypot(p.z / 9.7);
                    let is_inside = p.y < 0.35 || (round < 1.0 && p.y < 10.0 && !is_hair);
                    assert!(is_inside, "all at {end}, {hair:?}: {:?} at {p}", part.material);
                }
            }
        }
    }
}
