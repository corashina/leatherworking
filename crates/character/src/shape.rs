//! Changes the start shape into the shape that the sliders give.

use bevy::math::Vec3;

use crate::data::BodyData;
use crate::look::{Effect, SLIDERS, Values};

/// All points of `BodyData::points` after the sliders. The feet are on height 0.
pub fn shape(data: &BodyData, values: &Values) -> Vec<Vec3> {
    let mut points = data.points.clone();
    for (name, amount) in amounts(values) {
        // `amounts` uses only names that a test checks.
        if let Some(target) = data.targets.get(&name) {
            target.add_to(&mut points, amount);
        }
    }
    larger_head(data, &mut points);
    let body = &data.meshes["body"].corner;
    let ground = body.iter().map(|&i| points[i as usize].y).fold(f32::MAX, f32::min);
    for p in &mut points {
        p.y -= ground;
    }
    points
}

/// The character is slightly stylized: the head is a little larger than in real life.
fn larger_head(data: &BodyData, points: &mut [Vec3]) {
    const MORE: f32 = 0.07;
    let neck = data.bone_head(points, data.bone("neck03"));
    for (p, start) in points.iter_mut().zip(&data.points) {
        // The neck becomes wider slowly, so there is no line.
        let t = ((start.y - 56.0) / 8.0).clamp(0.0, 1.0);
        let share = t * t * (3.0 - 2.0 * t);
        *p += (*p - neck) * MORE * share;
    }
}

/// Each target with its amount. An amount of 0 is not in the list.
pub(crate) fn amounts(values: &Values) -> Vec<(String, f32)> {
    let mut list = Vec::new();
    let mut male = 0.0;
    let mut weight = 0.0;
    let mut muscle = 0.0;
    for slider in SLIDERS {
        let value = values.get(slider);
        let amount = value * slider.strength;
        let ends = [(-amount).max(0.0), amount.max(0.0)];
        match slider.effect {
            Effect::BodyType => male = value,
            Effect::Weight => weight = amount,
            Effect::Muscle => muscle = amount,
            Effect::Height => {
                for (end, amount) in ["min", "max"].into_iter().zip(ends) {
                    list.push((format!("female-{end}height"), amount * (1.0 - male)));
                    list.push((format!("male-{end}height"), amount * male));
                }
            }
            Effect::Bust => {
                list.push(("mincup".into(), ends[0] * (1.0 - male)));
                list.push(("maxcup".into(), ends[1] * (1.0 - male)));
            }
            Effect::Two(pairs) => {
                for (less, more) in pairs {
                    list.push(((*less).into(), ends[0]));
                    list.push(((*more).into(), ends[1]));
                }
            }
            Effect::One(name) => list.push((name.into(), ends[1])),
        }
    }
    // A large smile, for pictures of happy people.
    let smile = values.smile();
    list.push(("mouth-angles-up".into(), 1.1 * smile));
    list.push(("mouth-upperlip-height-decr".into(), 0.3 * smile));
    // The body type is first in `SLIDERS`, so `male` is already correct above.
    let parts = |v: f32| [("min", (-v).max(0.0)), ("average", 1.0 - v.abs()), ("max", v.max(0.0))];
    for (gender, share) in [("female", 1.0 - male), ("male", male)] {
        list.push((gender.into(), share));
        for (muscle, m) in parts(muscle) {
            for (weight, w) in parts(weight) {
                if (muscle, weight) != ("average", "average") {
                    list.push((format!("{gender}-{muscle}muscle-{weight}weight"), share * m * w));
                }
            }
        }
    }
    list.retain(|(_, amount)| *amount != 0.0);
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Values;

    fn height(points: &[Vec3], data: &BodyData) -> f32 {
        data.meshes["body"].corner.iter().map(|&i| points[i as usize].y).fold(0.0, f32::max)
    }

    #[test]
    fn each_slider_moves_the_body_at_both_ends() {
        let data = BodyData::load();
        let start = shape(&data, &Values::default());
        for slider in SLIDERS {
            for value in [slider.low, slider.high] {
                if value == slider.start {
                    continue;
                }
                let points = shape(&data, &Values::default().with(slider.id, value));
                let most =
                    points.iter().zip(&start).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
                assert!(most > 0.05, "{} at {value} moves {most} cm", slider.id);
                assert!(most < 40.0, "{} at {value} moves {most} cm", slider.id);
            }
        }
    }

    #[test]
    fn each_target_is_in_the_file() {
        let data = BodyData::load();
        for sign in [-1.0, 1.0] {
            for body_type in [0.0, 0.5, 1.0] {
                let mut values = Values::default();
                for slider in SLIDERS {
                    values.set(slider.id, sign * 0.5);
                }
                values.set("body_type", body_type);
                for (name, _) in amounts(&values) {
                    assert!(data.targets.contains_key(&name), "{name}");
                }
            }
        }
    }

    #[test]
    fn height_is_always_the_height_of_an_adult() {
        let data = BodyData::load();
        for body_type in [0.0, 0.5, 1.0] {
            for (value, low, high) in
                [(-1.0, 145.0, 165.0), (0.0, 155.0, 185.0), (1.0, 170.0, 215.0)]
            {
                let values = Values::default().with("body_type", body_type).with("height", value);
                let height = height(&shape(&data, &values), &data);
                assert!(
                    (low..high).contains(&height),
                    "type {body_type}, height {value}: {height} cm"
                );
            }
        }
    }
}
