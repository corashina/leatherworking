//! wip
use crate::model::ToolModel;
use crate::shape::Shape;
use crate::surface::Surface;
use bevy::math::Vec3;
pub fn letter_stamps() -> ToolModel {
    ToolModel::default().part("wip", Surface::steel(), Shape::block(Vec3::new(4.0, 1.0, 1.0), 0.1))
}
pub fn stamp(_c: char) -> ToolModel {
    letter_stamps()
}
