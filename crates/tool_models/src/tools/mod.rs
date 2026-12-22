//! One file for each group of tools.

pub(crate) mod bench;
mod boards;
mod cutting;
mod edge;
mod glue;
mod later;
mod marking;
mod pony;
mod stamps;
mod stitching;
mod striking;

pub use later::chisels::{
    CHISEL_3MM_PITCH_CM, CHISEL_3MM_TEETH, CHISEL_5MM_PITCH_CM, CHISEL_5MM_TEETH,
    PRICKING_PITCH_CM, PRICKING_TEETH, TWO_TOOTH_PITCH_CM, TWO_TOOTH_TEETH,
};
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
        ToolKind::SteelSquare => later::measure::steel_square(),
        ToolKind::ThicknessGauge => later::measure::thickness_gauge(),
        ToolKind::OverstitchWheel => later::measure::overstitch_wheel(),
        ToolKind::StitchGroover => later::measure::stitch_groover(),
        ToolKind::PatternWeights => later::measure::pattern_weights(),
        ToolKind::SilverPen => later::measure::silver_pen(),
        ToolKind::RoundKnife => later::cut::round_knife(),
        ToolKind::RotaryCutter => later::cut::rotary_cutter(),
        ToolKind::StrapCutter => later::cut::strap_cutter(),
        ToolKind::LeatherShears => later::cut::leather_shears(),
        ToolKind::FrenchSkiver => later::cut_small::french_skiver(),
        ToolKind::Splitter => later::cut_small::splitter(),
        ToolKind::VGouge => later::cut_small::v_gouge(),
        ToolKind::StrapEndPunch => later::punch::strap_end_punch(),
        ToolKind::OblongPunch => later::punch::oblong_punch(),
        ToolKind::RevolvingPunch => later::punch::revolving_punch(),
        ToolKind::StitchingChisel3mm => later::chisels::stitching_chisel_3mm(),
        ToolKind::StitchingChisel5mm => later::chisels::stitching_chisel_5mm(),
        ToolKind::TwoToothChisel => later::chisels::two_tooth_chisel(),
        ToolKind::PrickingIron => later::chisels::pricking_iron(),
        ToolKind::DiamondAwl => later::chisels::diamond_awl(),
        ToolKind::SwivelKnife => later::decorate::swivel_knife(),
        ToolKind::BevelStamp => later::decorate::bevel_stamp(),
        ToolKind::BasketweaveStamp => later::decorate::basketweave_stamp(),
        ToolKind::BackgroundStamp => later::decorate::background_stamp(),
        ToolKind::Veiner => later::decorate::veiner(),
        ToolKind::ModellingTool => later::decorate::modelling_tool(),
        ToolKind::HotFoilTool => later::decorate::hot_foil_tool(),
        ToolKind::StitchingHorse => later::stitch::stitching_horse(),
        ToolKind::CurvedNeedle => later::stitch::curved_needle(),
        ToolKind::GloversNeedle => later::stitch::glovers_needle(),
        ToolKind::LacingNeedle => later::stitch::lacing_needle(),
        ToolKind::ThreadWax => later::stitch::thread_wax(),
        ToolKind::StitchHammer => later::stitch::stitch_hammer(),
        ToolKind::EdgeCreaser => later::assembly::edge_creaser(),
        ToolKind::HeatedEdgeIron => later::assembly::heated_edge_iron(),
        ToolKind::SnapSetter => later::assembly::snap_setter(),
        ToolKind::BraidingFid => later::assembly::braiding_fid(),
        ToolKind::BootLast => later::assembly::boot_last(),
        ToolKind::LastingPliers => later::assembly::lasting_pliers(),
    }
}
