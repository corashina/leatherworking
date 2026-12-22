//! The clothes must cover the body at both ends of each slider.

use bevy::math::{IVec3, Vec3};
use character::figure::{Figure, Maker, Material};
use character::look::*;
use std::collections::HashMap;

const OUTFITS: [(Top, Bottom); 6] = [
    (Top::Tee, Bottom::Trousers),
    (Top::Vest, Bottom::Shorts),
    (Top::Sweater, Bottom::SlimTrousers),
    (Top::LongSleeve, Bottom::KneeSkirt),
    (Top::Scoop, Bottom::LongSkirt),
    (Top::Vest, Bottom::ShortSkirt),
];

/// The deepest place where the skin comes through the cloth, in cm.
/// For each cloth point, it looks at the nearest skin point.
fn worst(figure: &Figure) -> (f32, Vec3, &'static str) {
    const CELL: f32 = 2.0;
    let cell = |p: Vec3| (p / CELL).floor().as_ivec3();
    let mut skin: HashMap<IVec3, Vec<(Vec3, Vec3)>> = HashMap::new();
    for part in figure.parts.iter().filter(|p| p.material == Material::Skin) {
        for (p, n) in part.positions.iter().zip(&part.normals) {
            skin.entry(cell(*p)).or_default().push((*p, *n));
        }
    }
    let mut worst = (0.0, Vec3::ZERO, "");
    for part in &figure.parts {
        // The base layer goes below the skin at its edges. Soles are not cloth.
        let Material::Cloth(piece) = part.material else { continue };
        if piece.mesh.starts_with("base") {
            continue;
        }
        // Points of the hem at the inside of the cloth look inward.
        for (p, n) in part.positions.iter().zip(&part.normals) {
            let c = cell(*p);
            let around = (-1..=1).flat_map(|x| {
                (-1..=1).flat_map(move |y| (-1..=1).map(move |z| IVec3::new(x, y, z)))
            });
            let near = around.filter_map(|d| skin.get(&(c + d))).flatten();
            // The skin must be directly above or below the cloth point. At an edge, the nearest skin can be beside it.
            let depths = near.filter(|(_, m)| m.dot(*n) > 0.5).filter_map(|(q, m)| {
                let depth = (*q - *p).dot(*m);
                // More than 2 cm is the other side of an arm.
                (depth < 2.0 && ((*q - *p) - *m * depth).length() < 0.7).then_some(depth)
            });
            let depth = depths.fold(0.0, f32::max);
            if depth > worst.0 {
                worst = (depth, *p, piece.mesh);
            }
        }
    }
    worst
}

/// Returns a line for each piece that does not fit.
fn check(maker: &mut Maker, values: &Values, limit: f32, name: &str) -> Vec<String> {
    let mut bad = Vec::new();
    for (top, bottom) in OUTFITS {
        let outfit = Outfit { wear: Wear::Parts { top, bottom }, ..Default::default() };
        let figure = maker.figure(&Look { values: values.clone(), outfit, ..Default::default() });
        for part in &figure.parts {
            assert!(part.positions.iter().chain(&part.normals).all(|p| p.is_finite()), "{name}");
        }
        let (depth, at, mesh) = worst(&figure);
        if depth > limit {
            bad.push(format!(
                "{name}, {top:?} and {bottom:?}: the skin is {depth:.2} cm above {mesh} at {at:.0}"
            ));
        }
    }
    bad
}

#[test]
fn clothes_cover_the_body_at_the_end_of_each_body_slider() {
    let sliders: Vec<_> = SLIDERS.iter().filter(|s| s.group == Group::Body).collect();
    let bad: Vec<String> = std::thread::scope(|scope| {
        let work = |sliders: Vec<&'static Slider>| {
            let mut maker = Maker::new();
            let mut bad = Vec::new();
            for slider in sliders {
                for (body_type, value) in
                    [(0.0, slider.low), (0.0, slider.high), (1.0, slider.low), (1.0, slider.high)]
                {
                    let values =
                        Values::default().with("body_type", body_type).with(slider.id, value);
                    bad.extend(check(
                        &mut maker,
                        &values,
                        0.25,
                        &format!("{} at {value}, type {body_type}", slider.id),
                    ));
                }
            }
            bad
        };
        let threads: Vec<_> =
            sliders.chunks(4).map(|s| scope.spawn(move || work(s.to_vec()))).collect();
        threads.into_iter().flat_map(|t| t.join().expect("the check does not stop early")).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn clothes_cover_the_body_when_all_body_sliders_are_at_one_end() {
    let mut maker = Maker::new();
    let mut bad = Vec::new();
    for body_type in [0.0, 0.5, 1.0] {
        for end in [-1.0, 1.0] {
            let mut values = Values::default();
            for slider in SLIDERS.iter().filter(|s| s.group == Group::Body) {
                values.set(slider.id, end);
            }
            values.set("body_type", body_type);
            // With all muscle, the arm is a little above the edge of the vest beside it.
            bad.extend(check(&mut maker, &values, 0.3, &format!("all at {end}, type {body_type}")));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The skin has open edges below the clothes. No open edge can be visible.
#[test]
fn each_open_edge_of_the_skin_is_below_cloth() {
    let mut maker = Maker::new();
    let mut bad = Vec::new();
    for (top, bottom) in OUTFITS {
        for shoes in [Shoes::Sneakers, Shoes::Flats, Shoes::Boots, Shoes::None] {
            let outfit = Outfit { wear: Wear::Parts { top, bottom }, shoes, ..Default::default() };
            let figure = maker.figure(&Look { outfit, ..Default::default() });
            let key = |p: Vec3| (p * 500.0).round().as_ivec3().to_array();
            let mut edges: HashMap<[[i32; 3]; 2], (u32, Vec3)> = HashMap::new();
            for part in figure
                .parts
                .iter()
                .filter(|p| matches!(p.material, Material::Skin | Material::Head))
            {
                for t in part.triangles.as_chunks::<3>().0 {
                    for k in 0..3 {
                        let [a, b] = [t[k], t[(k + 1) % 3]].map(|i| part.positions[i as usize]);
                        let (i, j) = (key(a), key(b));
                        edges.entry([i.min(j), i.max(j)]).or_insert((0, a)).0 += 1;
                    }
                }
            }
            let cloth: Vec<Vec3> = figure
                .parts
                .iter()
                .filter(|p| matches!(p.material, Material::Cloth(_)))
                .flat_map(|p| p.positions.iter().copied())
                .collect();
            // Wide trousers are 3.3 cm from the skin. The MakeHuman eyes and mouth have open edges too.
            let open = edges.values().filter(|(count, at)| *count == 1 && at.y < 148.0);
            let far = open
                .map(|(_, at)| {
                    (cloth.iter().map(|c| c.distance(*at)).fold(f32::MAX, f32::min), *at)
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((distance, at)) = far.filter(|(distance, _)| *distance > 4.0) {
                bad.push(format!(
                    "{top:?}, {bottom:?}, {shoes:?}: {distance:.1} cm from cloth at {at:.0}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "A hole in the skin:\n{}", bad.join("\n"));
}

#[test]
fn the_base_layer_is_in_each_outfit() {
    let mut maker = Maker::new();
    let mut wears: Vec<Wear> = Dress::ALL.iter().map(|&d| Wear::Dress(d)).collect();
    for &top in Top::ALL {
        wears.extend(Bottom::ALL.iter().map(|&bottom| Wear::Parts { top, bottom }));
    }
    for wear in wears {
        for &shoes in Shoes::ALL {
            let outfit = Outfit { wear, shoes, ..Default::default() };
            let figure = maker.figure(&Look { outfit, ..Default::default() });
            let has = |name| {
                figure
                    .parts
                    .iter()
                    .any(|p| matches!(p.material, Material::Cloth(c) if c.mesh == name))
            };
            assert!(has("base_top") && has("base_shorts"), "{outfit:?}");
        }
    }
}

#[test]
fn the_beard_and_the_afro_start_on_the_skin_at_each_slider_value() {
    let mut maker = Maker::new();
    for low in [true, false] {
        let mut look =
            Look { hair: Hair::Afro, facial_hair: FacialHair::FullBeard, ..Default::default() };
        for slider in SLIDERS {
            look.values.set(slider.id, if low { slider.low } else { slider.high });
        }
        let figure = maker.figure(&look);
        let head = figure.parts.iter().find(|p| p.material == Material::Head).unwrap();
        for (material, longest) in [(Material::Beard, 2.2), (Material::Afro, 5.0)] {
            let part = figure.parts.iter().find(|p| p.material == material).unwrap();
            assert_eq!(part.colors.len(), part.positions.len());
            for p in part.positions.iter().step_by(37) {
                let far = head.positions.iter().map(|q| q.distance(*p)).fold(f32::MAX, f32::min);
                assert!(far < longest, "{material:?} is {far} cm from the head");
            }
        }
    }
}
