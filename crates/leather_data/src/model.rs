//! The types of the data files. See `docs/leather-data.md`.

use std::collections::BTreeMap;

use leather_core::Point;
use serde::{Deserialize, Serialize};

use crate::shape::{Outline, Path};

// ---------------------------------------------------------------- leathers

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tan {
    Vegetable,
    Chrome,
    Combination,
    /// Rawhide.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stamp {
    Yes,
    Weak,
    No,
}

/// How a cut edge is finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    /// Rub until the fibres are smooth.
    Burnish,
    Paint,
    /// Turn the thin edge over and glue it.
    Fold,
    /// No finish.
    Raw,
    /// Cover the edge with a thin strip.
    Bind,
}

/// A fact about a leather that can have or need a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fact {
    Tan,
    Thickness,
    Stamp,
    Edge,
    Look,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub fact: Fact,
    pub url: String,
}

/// How the leather looks and reacts. The graphics use these switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reaction {
    /// Water makes it darker.
    DarkensWet,
    /// It becomes lighter where it bends. The light colour fades back. Heat from a rub helps.
    PullUp,
    /// It has a soft nap. A finger leaves a mark.
    Nap,
    /// It has hair or wool.
    Hair,
    /// A bend stays smooth and makes no crease.
    Rolls,
    /// It keeps a shape that it gets when wet.
    WetForm,
    /// It has a coating with a high gloss.
    Gloss,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leather {
    pub id: String,
    pub name: String,
    /// The first item tier that uses it.
    pub tier: u8,
    /// The build stage: 1, 2 or 3.
    pub stage: u8,
    pub tan: Tan,
    /// Lowest and highest work thickness.
    pub thickness_mm: [f32; 2],
    pub stamp: Stamp,
    /// The usual finish is first.
    pub edges: Vec<Edge>,
    /// 0.0 is very soft, 1.0 is stiff. A game value, not a measured fact.
    pub firmness: f32,
    pub reactions: Vec<Reaction>,
    pub look: String,
    pub used_for: String,
    pub tip: String,
    pub sources: Vec<Source>,
    /// Facts without a source of their own. Do not show them as facts in the tool book.
    pub open_facts: Vec<Fact>,
}

// ------------------------------------------------------------------- tools

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolGroup {
    Measure,
    Cut,
    Surface,
    Punch,
    Stitch,
    Decorate,
    Edge,
    Assembly,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub id: String,
    pub name: String,
    pub group: ToolGroup,
    /// The first item tier that uses it.
    pub tier: u8,
    pub stage: u8,
    /// One short sentence: what the tool does.
    pub purpose: String,
    /// How a person uses it at a real bench.
    pub real_use: String,
    /// One common mistake.
    pub mistake: String,
}

/// A part that the player does not make: ring, rivet, zip, buckle.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hardware {
    pub id: String,
    pub name: String,
    /// Width, height and depth.
    pub size_mm: [f32; 3],
    /// The round hole it needs. 0.0 means no hole.
    pub hole_mm: f32,
    /// The lengths that you can buy, shortest first. Empty: one length holds all leather.
    #[serde(default)]
    pub lengths: Vec<HardwareLength>,
    pub purpose: String,
    /// False: it is of horn or cloth, or nobody sees it, so the player selects no metal.
    #[serde(default = "yes")]
    pub metal: bool,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HardwareLength {
    pub post_mm: f32,
    /// Lowest and highest total leather thickness.
    pub grip_mm: [f32; 2],
}

impl Hardware {
    /// The shortest length that holds this total leather thickness.
    pub fn length_for(&self, leather_mm: f32) -> Option<HardwareLength> {
        let holds = |l: &&HardwareLength| {
            l.grip_mm[0] - 0.01 <= leather_mm && leather_mm <= l.grip_mm[1] + 0.01
        };
        self.lengths.iter().find(holds).copied()
    }
}

// ------------------------------------------------------------ help by step

/// The movement in the short help example.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    /// Move the pattern on the hide.
    Place,
    /// One steady pull along a line.
    Pull,
    /// Short, even pushes away from the body.
    Push,
    /// Even strokes side by side.
    Strokes,
    /// Quick rubs in two directions along an edge.
    Rub,
    /// Hold the tool straight, lift the mallet, let it fall.
    Hit,
    /// Two needles through one hole, then pull outward.
    TwoNeedles,
    /// Bend, then press along the bend.
    BendAndPress,
    /// Press and shape with the fingers or a tool.
    Shape,
    /// Pass one strand over and under.
    OverUnder,
}

/// Help text for one kind of step.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepHelp {
    pub name: String,
    pub what: String,
    pub why: String,
    pub motion: Motion,
    /// What a mistake looks like.
    pub mistake: String,
    /// The game says this when the player takes the tool of this step too early.
    pub too_early: String,
}

// ------------------------------------------------------------------- items

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WornAt {
    Head,
    Neck,
    Hands,
    Wrist,
    Waist,
    Shoulder,
    Back,
    UpperBody,
    Legs,
    Feet,
    /// A small item in the hand.
    InHand,
    /// A small item on the belt.
    OnBelt,
    /// The character does not wear it.
    NotWorn,
}

/// A leather that suits the item.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suits {
    pub leather: String,
    /// The finish of the visible edges in this leather.
    pub edge: Edge,
    /// Thickness of the pieces with `layer: outer`.
    pub outer_mm: f32,
    /// Thickness of the pieces with `layer: inner`.
    pub inner_mm: f32,
    /// True if a thin veg-tan layer goes inside for strength.
    #[serde(default)]
    pub core: bool,
}

/// Leathers that do not suit the item, and the reason in one line.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unsuitable {
    pub leathers: Vec<String>,
    pub why: String,
}

/// A piece or a step with a condition is used only for the leathers that fit. An empty
/// condition fits all leathers.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct When {
    /// One of these edge finishes.
    #[serde(default)]
    pub edge: Vec<Edge>,
    /// One of these tannages.
    #[serde(default)]
    pub tan: Vec<Tan>,
    #[serde(default)]
    pub core: Option<bool>,
    /// True: the leather can be stamped (`yes` or `weak`). False: it cannot.
    #[serde(default)]
    pub stamp: Option<bool>,
    /// True: the leather keeps a carved design (`stamp` of the leather is `yes`).
    #[serde(default)]
    pub carve: Option<bool>,
    /// One of these leathers.
    #[serde(default)]
    pub leather: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Outer,
    Inner,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Material {
    /// The leather that the player selects.
    Main(Layer),
    /// A fixed leather.
    Leather { id: String, mm: f32 },
    /// Lining fabric.
    Fabric { mm: f32 },
}

/// The place of a flat piece on the base piece, before a fold.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// The centre of the piece on the base piece.
    pub at: [f32; 2],
    /// Counter-clockwise.
    #[serde(default)]
    pub turn_deg: f32,
    /// 0 is the base piece. A higher number is nearer to the viewer.
    pub layer: i8,
    /// The piece lies with its grain side down.
    #[serde(default)]
    pub flipped: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundHole {
    pub id: String,
    pub at: [f32; 2],
    pub mm: f32,
}

/// One flat leather piece. The centre of its box is 0,0. +y is up. The grain side is up.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub id: String,
    pub name: String,
    pub material: Material,
    /// The finished shape. If the leather gets a folded edge, cut `turned_outline` instead.
    pub outline: Outline,
    /// The larger shape for a folded edge. The part outside `outline` is turned over.
    #[serde(default)]
    pub turned_outline: Option<Outline>,
    /// Closed cuts inside the piece: windows and long slots.
    #[serde(default)]
    pub cutouts: Vec<Cutout>,
    #[serde(default)]
    pub holes: Vec<RoundHole>,
    #[serde(default)]
    pub place: Option<Place>,
    /// `place` is on this piece, not on the base piece.
    #[serde(default)]
    pub on: Option<String>,
    /// The direction that must not stretch, counter-clockwise from +x.
    #[serde(default)]
    pub firm_deg: Option<f32>,
    /// The other hand or side: cut a second piece with the mirrored shape.
    #[serde(default)]
    pub mirrored_copy: bool,
    /// A small part that is ready. The player does not mark or cut it.
    #[serde(default)]
    pub ready_cut: bool,
    #[serde(default)]
    pub when: When,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cutout {
    pub id: String,
    /// Around its own centre.
    pub outline: Outline,
    pub at: [f32; 2],
}

/// A part of the edge of a piece, counter-clockwise from `from` to `to`.
/// Without `from` and `to`, it is the full edge.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EdgeSpan {
    pub piece: String,
    /// The edge of this cutout, not the outer edge. It is always the full edge.
    #[serde(default)]
    pub cutout: Option<String>,
    #[serde(default)]
    pub from: Option<[f32; 2]>,
    #[serde(default)]
    pub to: Option<[f32; 2]>,
}

/// A line on a piece.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Line {
    /// The line stays `inset` mm inside the edge.
    AlongEdge(AlongEdge),
    Free(FreeLine),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlongEdge {
    pub piece: String,
    pub inset: f32,
    #[serde(default)]
    pub from: Option<[f32; 2]>,
    #[serde(default)]
    pub to: Option<[f32; 2]>,
    /// Go from the end to the start.
    #[serde(default)]
    pub reversed: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreeLine {
    pub piece: String,
    pub path: Path,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StitchKind {
    /// Two needles, one thread. The normal hand stitch.
    Saddle,
    /// The thread goes around the edge.
    Whip,
    /// The thread crosses between two edges that touch.
    Cross,
    /// A lace goes through larger holes.
    Lace,
    /// One glover's needle goes in and out of soft leather. It needs no holes before the stitch.
    Running,
}

/// A row of stitches.
///
/// With one line, the layers lie flat on each other and the line goes through all `layers`.
/// With more lines, the seam joins edges that do not lie flat before the seam: hole `i` of each
/// line meets hole `i` of the other lines.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seam {
    pub id: String,
    pub name: String,
    pub kind: StitchKind,
    pub lines: Vec<Line>,
    /// The other pieces that the line goes through.
    #[serde(default)]
    pub layers: Vec<String>,
    pub spacing_mm: f32,
    pub thread_mm: f32,
    #[serde(default)]
    pub when: When,
}

/// A bend of the finished item.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fold {
    pub id: String,
    pub piece: String,
    /// Two points on the piece.
    pub line: [[f32; 2]; 2],
    /// 180 closes the item flat. The sides turn toward the viewer. Negative: away.
    pub angle_deg: f32,
    pub radius_mm: f32,
    /// Extra length that the outer piece needs for the bend. In the closed item, each side of the
    /// inner layers moves half of this away from the fold line.
    #[serde(default)]
    pub ease_mm: f32,
    #[serde(default)]
    pub when: When,
}

/// A bought part on the item.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fitting {
    pub id: String,
    pub hardware: String,
    /// `piece.hole` for each hole that the part goes through. Empty for a part without holes.
    #[serde(default)]
    pub holes: Vec<String>,
    /// The piece that holds it, if it has no holes.
    #[serde(default)]
    pub on: Option<String>,
    /// The place on `on`.
    #[serde(default)]
    pub at: Option<[f32; 2]>,
    #[serde(default)]
    pub when: When,
}

/// How a flat piece gets the form of the finished item. All lengths are in mm.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Closed {
    /// The piece rolls along its x, with the grain outside. It starts at its lowest x.
    Rolled {
        piece: String,
        /// This piece stays flat in the centre of the roll.
        #[serde(default)]
        around: Option<String>,
        /// The free space in the centre.
        inside_mm: f32,
        /// The space between two layers.
        gap_mm: f32,
        /// The piece is a fringe below this y.
        #[serde(default)]
        fringe_from: Option<f32>,
    },
    /// The sides of the piece stand up around its base. The corners go out, pinched together.
    Tray { piece: String, base_mm: [f32; 2] },
    /// A lace pulls a round piece together. `lace` is a fitting that goes through all its holes.
    Gathered { piece: String, lace: String },
    /// A strap closes to a ring. The second hole comes over the first.
    Ring { piece: String, holes: [String; 2] },
    /// Long straps go over the top edge of the base piece, and lie on the item.
    Straps { pieces: Vec<String> },
}

/// A space that a real object must fit into.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pocket {
    pub name: String,
    /// Free width and depth inside the stitches.
    pub inside_mm: [f32; 2],
    pub holds: Object,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Object {
    /// Bank card: 85.6 x 54 mm (ISO 7810 ID-1). The short side goes in depth.
    Card,
    /// 77 x 156 mm: large enough for the 50 euro note and the US dollar note.
    Banknote,
    /// Passport book: 88 x 125 mm (ISO 7810 ID-3).
    Passport,
    /// A5 notebook: 148 x 210 mm.
    NotebookA5,
    /// Folded glasses: about 150 x 45 mm.
    Glasses,
    Coins,
    Phone,
    /// A 13 inch laptop: about 305 x 215 mm.
    Laptop,
    Other,
}

impl Object {
    /// Width and depth. `None` when the size is free.
    pub fn size_mm(self) -> Option<[f32; 2]> {
        match self {
            Object::Card => Some([85.6, 54.0]),
            Object::Banknote => Some([156.0, 77.0]),
            Object::Passport => Some([88.0, 125.0]),
            Object::NotebookA5 => Some([148.0, 210.0]),
            Object::Glasses => Some([150.0, 45.0]),
            Object::Phone => Some([80.0, 165.0]),
            Object::Laptop => Some([305.0, 215.0]),
            Object::Coins | Object::Other => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub tier: u8,
    pub stage: u8,
    pub about: String,
    /// What the player learns with this item.
    pub new_skill: String,
    /// Time for one careful item.
    pub minutes: u16,
    /// Width, height and depth of the finished item.
    pub size_mm: [f32; 3],
    /// For belts, gloves, boots and clothes: the body size of the pattern.
    #[serde(default)]
    pub fits: Option<String>,
    pub worn_at: WornAt,
    pub leathers: Vec<Suits>,
    /// With `leathers`, this names each leather in the game one time.
    pub unsuitable: Vec<Unsuitable>,
    /// The piece that `place` uses. The first piece is on the bench first.
    pub base: String,
    pub pieces: Vec<Piece>,
    #[serde(default)]
    pub seams: Vec<Seam>,
    #[serde(default)]
    pub folds: Vec<Fold>,
    #[serde(default)]
    pub fittings: Vec<Fitting>,
    #[serde(default)]
    pub pockets: Vec<Pocket>,
    /// The form of the finished item, if folds and side panels do not make it.
    #[serde(default)]
    pub closed: Option<Closed>,
    pub steps: Vec<Step>,
}

/// A short piece of work on a scrap, to practise one technique.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    /// The ids of the last steps of `item`. The player does only these. The game does the steps
    /// before them.
    pub practise: Vec<String>,
    /// What good work looks like.
    pub goal: String,
    /// Rush mode: a large piece that comes only at the end of a round.
    #[serde(default)]
    pub is_final: bool,
    /// It has the same format as a usual item, but it is not in `Catalog::items`.
    pub item: Item,
}

// ------------------------------------------------------------------- steps

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub action: Action,
    /// The first tool is the one in use. The others must be on the bench.
    #[serde(default)]
    pub tools: Vec<String>,
    /// The player can skip it.
    #[serde(default)]
    pub optional: bool,
    /// The id of an optional step. If the player skipped that step, skip this step also.
    #[serde(default)]
    pub needs: Option<String>,
    /// Help for this item. It comes before the general help text.
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub when: When,
}

/// What the player does in a step, with the exact target.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Put the patterns on the hide.
    ChooseLeather {
        pieces: Vec<String>,
    },
    /// Trace the patterns.
    Mark {
        pieces: Vec<String>,
    },
    /// Cut the outlines and cutouts.
    Cut {
        pieces: Vec<String>,
    },
    /// Make an edge thin.
    Skive {
        edges: Vec<EdgeSpan>,
        width_mm: f32,
        to_mm: f32,
    },
    /// Wet the leather and press letters into it.
    Stamp {
        piece: String,
        at: [f32; 2],
        area_mm: [f32; 2],
        what: StampWhat,
        /// Turns the letters counter-clockwise, for example on a flap that folds over.
        #[serde(default)]
        turn_deg: f32,
    },
    /// Dye or finish the surface.
    Dye {
        pieces: Vec<String>,
        coats: u8,
    },
    /// Join pieces with glue. `edges` are on the piece that is on top.
    Glue {
        join: Vec<String>,
        edges: Vec<EdgeSpan>,
        width_mm: f32,
        wait_min: u16,
    },
    /// Join lining to a piece with glue on the full surface.
    AddLining {
        piece: String,
        lining: String,
        wait_min: u16,
    },
    /// Bend at a line of `folds`.
    Fold {
        fold: String,
    },
    /// Draw the stitch line of a seam.
    MarkStitchLine {
        seams: Vec<String>,
    },
    /// Make the holes of a seam.
    PunchSeam {
        seams: Vec<String>,
    },
    /// Make round holes: `piece.hole`.
    PunchRound {
        holes: Vec<String>,
    },
    Stitch {
        seams: Vec<String>,
    },
    /// Stitch back and cut the thread.
    SecureThread {
        seams: Vec<String>,
        back_stitches: u8,
    },
    Sand {
        edges: Vec<EdgeSpan>,
    },
    Bevel {
        edges: Vec<EdgeSpan>,
    },
    /// Finish edges in one way.
    FinishEdge {
        edges: Vec<EdgeSpan>,
        method: Edge,
        coats: u8,
    },
    SetHardware {
        fittings: Vec<String>,
    },
    /// Glue a zip tape behind an opening or an edge.
    SetZip {
        fitting: String,
        pieces: Vec<String>,
    },
    /// Join a side panel to a body: bend it to the shape and hold it with glue or clips.
    JoinPanel {
        panel: String,
        to: String,
    },
    /// Shape wet leather on a form.
    WetForm {
        pieces: Vec<String>,
        over: String,
        dry_hours: u16,
    },
    Braid {
        pieces: Vec<String>,
        strands: u8,
        pattern: String,
    },
    /// Turn the item so that the seams go inside.
    TurnOut {
        pieces: Vec<String>,
    },
    /// Pull the leather over a boot last.
    LastShape {
        pieces: Vec<String>,
    },
    /// Carve or stamp a design. The player selects it, and its place in this area. The tools of the
    /// step are only the sponge, the mallet and the stone. `Design::tools` gives the others.
    Decorate {
        piece: String,
        at: [f32; 2],
        area_mm: [f32; 2],
        /// Which way is up, counter-clockwise in quarter turns.
        #[serde(default)]
        turn_deg: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StampWhat {
    /// One to three letters. The player selects them.
    Initials,
}

/// The kind of an action. It is the key of the help text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    ChooseLeather,
    Mark,
    Cut,
    Skive,
    Stamp,
    Dye,
    Glue,
    AddLining,
    Fold,
    MarkStitchLine,
    PunchSeam,
    PunchRound,
    Stitch,
    SecureThread,
    Sand,
    Bevel,
    FinishEdge,
    SetHardware,
    SetZip,
    JoinPanel,
    WetForm,
    Braid,
    TurnOut,
    LastShape,
    Decorate,
}

impl StepKind {
    pub const ALL: [StepKind; 25] = {
        use StepKind::*;
        [
            ChooseLeather,
            Mark,
            Cut,
            Skive,
            Stamp,
            Dye,
            Glue,
            AddLining,
            Fold,
            MarkStitchLine,
            PunchSeam,
            PunchRound,
            Stitch,
            SecureThread,
            Sand,
            Bevel,
            FinishEdge,
            SetHardware,
            SetZip,
            JoinPanel,
            WetForm,
            Braid,
            TurnOut,
            LastShape,
            Decorate,
        ]
    };
}

impl Action {
    /// True when the player puts letters on the leather.
    pub fn stamps_letters(&self) -> bool {
        matches!(self, Self::Stamp { what: StampWhat::Initials, .. })
    }

    pub fn kind(&self) -> StepKind {
        match self {
            Action::ChooseLeather { .. } => StepKind::ChooseLeather,
            Action::Mark { .. } => StepKind::Mark,
            Action::Cut { .. } => StepKind::Cut,
            Action::Skive { .. } => StepKind::Skive,
            Action::Stamp { .. } => StepKind::Stamp,
            Action::Dye { .. } => StepKind::Dye,
            Action::Glue { .. } => StepKind::Glue,
            Action::AddLining { .. } => StepKind::AddLining,
            Action::Fold { .. } => StepKind::Fold,
            Action::MarkStitchLine { .. } => StepKind::MarkStitchLine,
            Action::PunchSeam { .. } => StepKind::PunchSeam,
            Action::PunchRound { .. } => StepKind::PunchRound,
            Action::Stitch { .. } => StepKind::Stitch,
            Action::SecureThread { .. } => StepKind::SecureThread,
            Action::Sand { .. } => StepKind::Sand,
            Action::Bevel { .. } => StepKind::Bevel,
            Action::FinishEdge { .. } => StepKind::FinishEdge,
            Action::SetHardware { .. } => StepKind::SetHardware,
            Action::SetZip { .. } => StepKind::SetZip,
            Action::JoinPanel { .. } => StepKind::JoinPanel,
            Action::WetForm { .. } => StepKind::WetForm,
            Action::Braid { .. } => StepKind::Braid,
            Action::TurnOut { .. } => StepKind::TurnOut,
            Action::LastShape { .. } => StepKind::LastShape,
            Action::Decorate { .. } => StepKind::Decorate,
        }
    }
}

// ------------------------------------------------------------------ colours

/// What has the colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorUse {
    Dye,
    Thread,
    /// The paint on a cut edge.
    Edge,
    Metal,
}

impl ColorUse {
    pub const ALL: [ColorUse; 4] =
        [ColorUse::Dye, ColorUse::Thread, ColorUse::Edge, ColorUse::Metal];
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Color {
    pub id: String,
    pub name: String,
    /// sRGB. A metal without a colour keeps the colour of each part.
    #[serde(default)]
    pub rgb: Option<[u8; 3]>,
    /// Only for metal: 0.0 is a mirror.
    #[serde(default)]
    pub roughness: Option<f32>,
}

/// All data of the game.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub leathers: Vec<Leather>,
    pub tools: Vec<Tool>,
    pub hardware: Vec<Hardware>,
    pub help: BTreeMap<StepKind, StepHelp>,
    pub items: Vec<Item>,
    /// In the order of the practice screen.
    pub exercises: Vec<Exercise>,
    /// The small pieces of rush mode. Each has one fast action. `goal` tells it to the player.
    pub rush: Vec<Exercise>,
    /// For each use, the usual colour is first.
    pub colors: BTreeMap<ColorUse, Vec<Color>>,
}

pub(crate) fn point([x, y]: [f32; 2]) -> Point {
    Point { x, y }
}
