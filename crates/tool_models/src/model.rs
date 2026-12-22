//! What a tool consists of: parts, moving parts and good views.

use bevy::math::{Quat, Vec3};
use bevy::prelude::Component;
use bevy::reflect::Reflect;
use bevy::transform::components::Transform;

use crate::shape::Shape;
use crate::surface::Surface;

/// The 24 tools of stage 1, then tools of later stages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect)]
pub enum ToolKind {
    SteelRuler,
    ScratchAwl,
    WingDivider,
    CraftKnife,
    CuttingMat,
    SkivingKnife,
    GlueBrush,
    WoolDauber,
    LetterStamps,
    WaterSponge,
    StitchingChisel4mm,
    Mallet,
    RoundHolePunch,
    RivetSetter,
    PunchingBoard,
    StoneSlab,
    StitchingPony,
    HarnessNeedles,
    ThreadScissors,
    SandingStick,
    EdgeBeveler,
    WoodBurnisher,
    EdgePaintTool,
    BoneFolder,
    OneToothChisel,
    SteelSquare,
    ThicknessGauge,
    OverstitchWheel,
    StitchGroover,
    PatternWeights,
    SilverPen,
    RoundKnife,
    RotaryCutter,
    StrapCutter,
    LeatherShears,
    FrenchSkiver,
    Splitter,
    VGouge,
    StrapEndPunch,
    OblongPunch,
    RevolvingPunch,
    StitchingChisel3mm,
    StitchingChisel5mm,
    TwoToothChisel,
    PrickingIron,
    DiamondAwl,
    SwivelKnife,
    BevelStamp,
    BasketweaveStamp,
    BackgroundStamp,
    Veiner,
    ModellingTool,
    HotFoilTool,
    StitchingHorse,
    CurvedNeedle,
    GloversNeedle,
    LacingNeedle,
    ThreadWax,
    StitchHammer,
    EdgeCreaser,
    HeatedEdgeIron,
    SnapSetter,
    BraidingFid,
    BootLast,
    LastingPliers,
}

impl ToolKind {
    pub const ALL: [Self; 65] = [
        Self::SteelRuler,
        Self::ScratchAwl,
        Self::WingDivider,
        Self::CraftKnife,
        Self::CuttingMat,
        Self::SkivingKnife,
        Self::GlueBrush,
        Self::WoolDauber,
        Self::LetterStamps,
        Self::WaterSponge,
        Self::StitchingChisel4mm,
        Self::Mallet,
        Self::RoundHolePunch,
        Self::RivetSetter,
        Self::PunchingBoard,
        Self::StoneSlab,
        Self::StitchingPony,
        Self::HarnessNeedles,
        Self::ThreadScissors,
        Self::SandingStick,
        Self::EdgeBeveler,
        Self::WoodBurnisher,
        Self::EdgePaintTool,
        Self::BoneFolder,
        Self::OneToothChisel,
        Self::SteelSquare,
        Self::ThicknessGauge,
        Self::OverstitchWheel,
        Self::StitchGroover,
        Self::PatternWeights,
        Self::SilverPen,
        Self::RoundKnife,
        Self::RotaryCutter,
        Self::StrapCutter,
        Self::LeatherShears,
        Self::FrenchSkiver,
        Self::Splitter,
        Self::VGouge,
        Self::StrapEndPunch,
        Self::OblongPunch,
        Self::RevolvingPunch,
        Self::StitchingChisel3mm,
        Self::StitchingChisel5mm,
        Self::TwoToothChisel,
        Self::PrickingIron,
        Self::DiamondAwl,
        Self::SwivelKnife,
        Self::BevelStamp,
        Self::BasketweaveStamp,
        Self::BackgroundStamp,
        Self::Veiner,
        Self::ModellingTool,
        Self::HotFoilTool,
        Self::StitchingHorse,
        Self::CurvedNeedle,
        Self::GloversNeedle,
        Self::LacingNeedle,
        Self::ThreadWax,
        Self::StitchHammer,
        Self::EdgeCreaser,
        Self::HeatedEdgeIron,
        Self::SnapSetter,
        Self::BraidingFid,
        Self::BootLast,
        Self::LastingPliers,
    ];

    /// The id in the game data.
    pub const fn id(self) -> &'static str {
        match self {
            Self::SteelRuler => "steel_ruler",
            Self::ScratchAwl => "scratch_awl",
            Self::WingDivider => "wing_divider",
            Self::CraftKnife => "craft_knife",
            Self::CuttingMat => "cutting_mat",
            Self::SkivingKnife => "skiving_knife",
            Self::GlueBrush => "glue_brush",
            Self::WoolDauber => "wool_dauber",
            Self::LetterStamps => "letter_stamps",
            Self::WaterSponge => "water_sponge",
            Self::StitchingChisel4mm => "stitching_chisel_4mm",
            Self::Mallet => "mallet",
            Self::RoundHolePunch => "round_hole_punch",
            Self::RivetSetter => "rivet_setter",
            Self::PunchingBoard => "punching_board",
            Self::StoneSlab => "stone_slab",
            Self::StitchingPony => "stitching_pony",
            Self::HarnessNeedles => "harness_needles",
            Self::ThreadScissors => "thread_scissors",
            Self::SandingStick => "sanding_stick",
            Self::EdgeBeveler => "edge_beveler",
            Self::WoodBurnisher => "wood_burnisher",
            Self::EdgePaintTool => "edge_paint_tool",
            Self::BoneFolder => "bone_folder",
            Self::OneToothChisel => "one_tooth_chisel",
            Self::SteelSquare => "steel_square",
            Self::ThicknessGauge => "thickness_gauge",
            Self::OverstitchWheel => "overstitch_wheel",
            Self::StitchGroover => "stitch_groover",
            Self::PatternWeights => "pattern_weights",
            Self::SilverPen => "silver_pen",
            Self::RoundKnife => "round_knife",
            Self::RotaryCutter => "rotary_cutter",
            Self::StrapCutter => "strap_cutter",
            Self::LeatherShears => "leather_shears",
            Self::FrenchSkiver => "french_skiver",
            Self::Splitter => "splitter",
            Self::VGouge => "v_gouge",
            Self::StrapEndPunch => "strap_end_punch",
            Self::OblongPunch => "oblong_punch",
            Self::RevolvingPunch => "revolving_punch",
            Self::StitchingChisel3mm => "stitching_chisel_3mm",
            Self::StitchingChisel5mm => "stitching_chisel_5mm",
            Self::TwoToothChisel => "two_tooth_chisel",
            Self::PrickingIron => "pricking_iron",
            Self::DiamondAwl => "diamond_awl",
            Self::SwivelKnife => "swivel_knife",
            Self::BevelStamp => "bevel_stamp",
            Self::BasketweaveStamp => "basketweave_stamp",
            Self::BackgroundStamp => "background_stamp",
            Self::Veiner => "veiner",
            Self::ModellingTool => "modelling_tool",
            Self::HotFoilTool => "hot_foil_tool",
            Self::StitchingHorse => "stitching_horse",
            Self::CurvedNeedle => "curved_needle",
            Self::GloversNeedle => "glovers_needle",
            Self::LacingNeedle => "lacing_needle",
            Self::ThreadWax => "thread_wax",
            Self::StitchHammer => "stitch_hammer",
            Self::EdgeCreaser => "edge_creaser",
            Self::HeatedEdgeIron => "heated_edge_iron",
            Self::SnapSetter => "snap_setter",
            Self::BraidingFid => "braiding_fid",
            Self::BootLast => "boot_last",
            Self::LastingPliers => "lasting_pliers",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// Spawn this with a `Transform` to see the model. `ToolModelsPlugin` adds the parts as children.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect)]
#[require(Transform, bevy::prelude::Visibility)]
pub enum Model {
    Tool(ToolKind),
    /// One letter stamp from the set: `A` to `Z`.
    Stamp(char),
    /// One harness needle without thread.
    Needle,
    /// The small steel disc below a rivet. Its dish keeps the cap round.
    RivetAnvil,
    /// The wooden bench. Its top is at y = 0.
    Bench,
}

impl Model {
    pub fn id(self) -> String {
        match self {
            Self::Tool(kind) => kind.id().into(),
            Self::Stamp(c) => format!("stamp_{}", c.to_ascii_lowercase()),
            Self::Needle => "needle".into(),
            Self::RivetAnvil => "rivet_anvil".into(),
            Self::Bench => "bench".into(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "needle" => Some(Self::Needle),
            "rivet_anvil" => Some(Self::RivetAnvil),
            "bench" => Some(Self::Bench),
            _ => match id.strip_prefix("stamp_").map(|s| s.chars().collect::<Vec<_>>()) {
                Some(c) if c.len() == 1 => Some(Self::Stamp(c[0].to_ascii_uppercase())),
                _ => ToolKind::from_id(id).map(Self::Tool),
            },
        }
    }
}

/// A piece of one material.
#[derive(Clone, Debug)]
pub struct Part {
    pub name: &'static str,
    pub shape: Shape,
    pub surface: Surface,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Reflect)]
pub enum Motion {
    /// The value is an angle in degrees.
    Turn,
    /// The value is a distance in cm.
    Slide,
}

/// Parts that move together. Make them in the space of the tool, at value 0.
#[derive(Clone, Debug)]
pub struct Joint {
    pub name: &'static str,
    /// A point on the hinge.
    pub origin: Vec3,
    pub axis: Vec3,
    pub motion: Motion,
    pub range: (f32, f32),
    /// The value at the start.
    pub start: f32,
    pub parts: Vec<Part>,
}

/// A good camera place for one detail, for tests and for the tool book.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub name: &'static str,
    /// The centre of the picture, in the space of the tool.
    pub at: Vec3,
    /// From where the camera looks. Only the direction is used.
    pub from: Vec3,
    /// How many cm of the tool are visible from left to right.
    pub width: f32,
}

/// The full description of a tool.
///
/// The space of the tool, in cm:
/// - The origin is the working point: the tip, or the middle of the working edge.
/// - The tool stands as it does in work. +Y is up, away from the leather.
/// - +X is the long side of a blade or of a row of teeth.
///   For a tool that moves along a line, it moves to +X.
/// - A thing that stays on the bench (mat, board, ruler, slab, pony) has its origin in the middle
///   of its lower face. Its long side is X.
#[derive(Clone, Debug, Default)]
pub struct ToolModel {
    pub parts: Vec<Part>,
    pub joints: Vec<Joint>,
    /// The turn that makes the tool lie on the bench, with its long side along X.
    pub lies: Quat,
    pub views: Vec<View>,
}

impl ToolModel {
    pub fn part(mut self, name: &'static str, surface: Surface, shape: Shape) -> Self {
        self.parts.push(Part { name, shape, surface });
        self
    }

    pub fn joint(mut self, joint: Joint) -> Self {
        self.joints.push(joint);
        self
    }

    pub fn lies(mut self, turn: Quat) -> Self {
        self.lies = turn;
        self
    }

    pub fn view(mut self, name: &'static str, at: Vec3, from: Vec3, width: f32) -> Self {
        self.views.push(View { name, at, from, width });
        self
    }

    /// All parts at their start place, in the space of the tool.
    pub fn placed_parts(&self) -> impl Iterator<Item = (&Part, Transform)> {
        let moving = self.joints.iter().flat_map(|j| {
            let place =
                j.motion.place(j.origin, j.axis, j.start) * Transform::from_translation(-j.origin);
            j.parts.iter().map(move |p| (p, place))
        });
        self.parts.iter().map(|p| (p, Transform::IDENTITY)).chain(moving)
    }

    /// The lowest and highest corner after a turn.
    pub fn bounds(&self, turn: Quat) -> (Vec3, Vec3) {
        self.placed_parts()
            .map(|(p, t)| p.shape.clone().placed(Transform::from_rotation(turn) * t).bounds())
            .fold((Vec3::MAX, Vec3::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Puts the tool on the bench: lowest point at y = 0, centre at x = z = 0.
    pub fn rest(&self) -> Transform {
        let (low, high) = self.bounds(self.lies);
        let middle = (low + high) / 2.0;
        Transform::from_xyz(-middle.x, -low.y, -middle.z).with_rotation(self.lies)
    }

    pub fn triangle_count(&self) -> usize {
        self.placed_parts().map(|(p, _)| p.shape.triangle_count()).sum()
    }
}

impl Motion {
    pub fn place(self, origin: Vec3, axis: Vec3, value: f32) -> Transform {
        let axis = axis.normalize_or(Vec3::Y);
        match self {
            Self::Turn => Transform::from_translation(origin)
                .with_rotation(Quat::from_axis_angle(axis, value.to_radians())),
            Self::Slide => Transform::from_translation(origin + axis * value),
        }
    }
}
