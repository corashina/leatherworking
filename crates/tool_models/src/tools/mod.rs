//! One file for each group of tools.

pub(crate) mod bench;
mod boards;
mod cutting;
mod edge;
mod glue;
mod marking;
mod pony;
mod stamps;
mod stitching;
mod striking;

pub use striking::{TOOTH_COUNT, TOOTH_PITCH_CM, TOOTH_SLANT_DEG};

use crate::model::{Model, ToolKind, ToolModel};

/// Makes the shapes of a model. This does not need a graphics card.
pub fn build(model: Model) -> ToolModel {
    let kind = match model {
        Model::Tool(kind) => kind,
        Model::Stamp(c) => return stamps::stamp(c),
        Model::Needle => return stitching::needle(),
        Model::RivetAnvil => return striking::rivet_anvil(),
        Model::Bench => return bench::bench(),
    };
    match kind {
        ToolKind::SteelRuler => marking::steel_ruler(),
        ToolKind::ScratchAwl => marking::scratch_awl(),
        ToolKind::WingDivider => marking::wing_divider(),
        ToolKind::CraftKnife => cutting::craft_knife(),
        ToolKind::SkivingKnife => cutting::skiving_knife(),
        ToolKind::ThreadScissors => cutting::thread_scissors(),
        ToolKind::CuttingMat => boards::cutting_mat(),
        ToolKind::PunchingBoard => boards::punching_board(),
        ToolKind::StoneSlab => boards::stone_slab(),
        ToolKind::GlueBrush => glue::glue_brush(),
        ToolKind::WoolDauber => glue::wool_dauber(),
        ToolKind::WaterSponge => glue::water_sponge(),
        ToolKind::LetterStamps => stamps::letter_stamps(),
        ToolKind::StitchingChisel4mm => striking::stitching_chisel_4mm(),
        ToolKind::OneToothChisel => striking::one_tooth_chisel(),
        ToolKind::Mallet => striking::mallet(),
        ToolKind::RoundHolePunch => striking::round_hole_punch(),
        ToolKind::RivetSetter => striking::rivet_setter(),
        ToolKind::StitchingPony => pony::stitching_pony(),
        ToolKind::HarnessNeedles => stitching::harness_needles(),
        ToolKind::SandingStick => edge::sanding_stick(),
        ToolKind::EdgeBeveler => edge::edge_beveler(),
        ToolKind::WoodBurnisher => edge::wood_burnisher(),
        ToolKind::EdgePaintTool => edge::edge_paint_tool(),
        ToolKind::BoneFolder => edge::bone_folder(),
    }
}
