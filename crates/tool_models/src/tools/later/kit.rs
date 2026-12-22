//! Shared parts of the later tools: turned handles, ferrules, and the way a tool lies.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::math::{Quat, Vec2, Vec3};

use crate::model::ToolModel;
use crate::noise::noise;
use crate::outline::{arc, smooth};
use crate::shape::{Mark, Shape};
use crate::tools::marking::with_grooves;

/// A tool that has no model yet.
pub(super) fn to_do() -> ToolModel {
    let cube = Shape::block(Vec3::ONE, 0.05);
    ToolModel::default().part("to_do", crate::Surface::ink(), cube).view(
        "to_do",
        Vec3::ZERO,
        Vec3::ONE,
        2.0,
    )
}

/// A turned handle around Y. `form` has (radius, height) points of the soft outline, from the
/// lower end to the upper end. Each groove is (height, half width, depth), and it is burnt dark.
/// A person made it, so it is not perfectly round.
pub(super) fn turned_handle(
    form: &[(f32, f32)],
    grooves: &[(f32, f32, f32)],
    sides: usize,
    seed: f32,
) -> Shape {
    let form: Vec<Vec2> = form.iter().map(|&p| p.into()).collect();
    let (low, high) = (form[0], form[form.len() - 1]);
    let mut outline = vec![Vec2::new(0.0, low.y)];
    outline.extend(smooth(&form, 5, false));
    outline.push(Vec2::new(0.0, high.y));
    let grooves = grooves.to_vec();
    let outline = with_grooves(&outline, &grooves);
    Shape::lathe(&outline, sides)
        .bent(move |p| {
            let k = ((p.y - low.y) / 1.5).clamp(0.0, 1.0) * ((high.y - p.y) / 1.0).clamp(0.0, 1.0);
            let more = 1.0 + 0.006 * k * noise(p * 0.8 + seed);
            Vec3::new(p.x * more, p.y, p.z * more)
        })
        .marked(move |p, m| {
            let deep = grooves
                .iter()
                .map(|g| 1.0 - ((p.y - g.0).abs() / g.1 - 0.25).clamp(0.0, 0.75) / 0.75)
                .fold(0.0, f32::max);
            Mark { dirt: m.dirt.max(deep), ..m }
        })
}

/// A metal tube between a blade and a handle, around Y. `low` and `high` are (radius, height).
/// The lower edge is rolled. The tube is solid inside.
pub(super) fn ferrule(low: (f32, f32), high: (f32, f32), sides: usize) -> Shape {
    let (low, high) = (Vec2::from(low), Vec2::from(high));
    let roll = (0.12 * low.x).clamp(0.02, 0.07);
    let edge = 0.018;
    let mut outline = vec![Vec2::new(0.0, low.y + 0.3 * roll), low + Vec2::new(-roll, 0.3 * roll)];
    outline.extend(arc(low + Vec2::new(0.0, roll), roll, -FRAC_PI_2, 0.4 * PI, 7));
    outline.push(low + Vec2::new(0.0, 2.3 * roll));
    outline.extend(arc(high - Vec2::splat(edge), edge, 0.0, FRAC_PI_2, 3));
    outline.push(Vec2::new(0.0, high.y));
    let long = high.y - low.y - 2.3 * roll;
    let line = low.y + 2.3 * roll + 0.16 * long;
    let cut = 0.05 * long.min(0.45);
    let grooves = [(line, cut, 0.6 * cut), (line + 3.2 * cut, cut, 0.6 * cut)];
    Shape::lathe(&with_grooves(&outline, &grooves), sides)
}

/// Turns the tool a little around Z, so that it touches the bench at two points and does not fall.
/// `turn` must already put the long side along X.
pub(super) fn settled(model: ToolModel, turn: Quat) -> ToolModel {
    let mut points: Vec<Vec2> = model
        .placed_parts()
        .flat_map(|(part, place)| {
            part.shape
                .finish()
                .positions
                .into_iter()
                .map(move |p| (turn * place.transform_point(p)).truncate())
        })
        .collect();
    let (low, high) = points.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x)));
    let middle = (low + high) / 2.0;
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    // The lower side of the outline that goes around all points.
    let mut hull: Vec<Vec2> = Vec::new();
    for p in points {
        while let [.., a, b] = hull.as_slice()
            && (*b - *a).perp_dot(p - *a) <= 0.0
        {
            hull.pop();
        }
        hull.push(p);
    }
    let slope = hull
        .windows(2)
        .find(|w| w[0].x <= middle && middle <= w[1].x)
        .map_or(0.0, |w| (w[1] - w[0]).to_angle());
    model.lies(Quat::from_rotation_z(-slope) * turn)
}
