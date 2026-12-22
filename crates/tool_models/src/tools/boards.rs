//! wip
use crate::model::ToolModel;
use crate::shape::Shape;
use crate::surface::Surface;
use bevy::math::Vec3;
pub fn cutting_mat() -> ToolModel {
    ToolModel::default().part("wip", Surface::steel(), Shape::block(Vec3::new(4.0, 1.0, 1.0), 0.1))
}
pub fn punching_board() -> ToolModel {
    ToolModel::default().part("wip", Surface::steel(), Shape::block(Vec3::new(4.0, 1.0, 1.0), 0.1))
}
pub fn stone_slab() -> ToolModel {
    ToolModel::default().part("wip", Surface::steel(), Shape::block(Vec3::new(4.0, 1.0, 1.0), 0.1))
}
