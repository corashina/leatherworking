//! wip
use crate::model::ToolModel;
use crate::shape::Shape;
use crate::surface::Surface;
use bevy::math::Vec3;
pub fn stitching_chisel_4mm() -> ToolModel {
    ToolModel::default().part("wip", Surface::steel(), Shape::block(Vec3::new(4.0, 1.0, 1.0), 0.1))
}
pub fn round_hole_punch() -> ToolModel {
    ToolModel::default().part("wip", Surface::steel(), Shape::block(Vec3::new(4.0, 1.0, 1.0), 0.1))
}
pub fn rivet_setter() -> ToolModel {
    ToolModel::default().part("wip", Surface::steel(), Shape::block(Vec3::new(4.0, 1.0, 1.0), 0.1))
}
use bevy::math::{Quat, Vec2};
/// Poly mallet with a turned maple handle.
pub fn mallet() -> ToolModel {
    let head = [
        (0., -2.9),
        (2.1, -2.9),
        (2.28, -2.84),
        (2.36, -2.7),
        (2.4, 0.),
        (2.36, 2.7),
        (2.28, 2.84),
        (2.1, 2.9),
        (0., 2.9),
    ]
    .map(Vec2::from);
    ToolModel::default()
        .part(
            "head",
            Surface::plastic(bevy::color::Color::srgb(0.9, 0.88, 0.82)),
            Shape::lathe(&head, 96).turned_z(90.0),
        )
        .part(
            "handle",
            Surface::maple(),
            Shape::lathe(
                &[(0., -20.), (1.3, -20.), (1.5, -19.), (1.2, -10.), (1.1, 2.), (0., 2.)]
                    .map(Vec2::from),
                64,
            )
            .turned_x(90.0),
        )
        .part(
            "collar",
            Surface::brass().around(Vec3::Z),
            Shape::lathe(&[(1.0, 0.), (1.5, 0.), (1.5, 0.5), (1.0, 0.5)].map(Vec2::from), 64)
                .turned_x(90.0)
                .moved(0., 0., -3.0),
        )
        .lies(Quat::from_rotation_y(1.57))
        .view("head", Vec3::ZERO, Vec3::new(1.0, 0.8, 1.0), 7.0)
        .view("wood", Vec3::new(0., 1., -12.), Vec3::new(0.3, 1.0, 0.3), 5.0)
}
