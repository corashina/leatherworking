//! Some steps have more than one part, for example "put glue" and then "press". Each part has its
//! own tool, its own target and its own record. All other steps have one part.

use leather_data::{Step, StepKind, design};

/// What the player does in one part of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// The full step.
    Full,
    Wet,
    Glue,
    /// Press a lining on the glue.
    Press,
    /// Put the zip tape along the edge.
    Tape,
    /// Hold a side panel with clips.
    Clip,
    /// Press wet leather on its form.
    Form,
    /// Pull the edge over the boot last.
    Last,
    /// Hit the edge flat below the boot last.
    Flatten,
    /// Bend the edge out along the boot last.
    BendOut,
    /// Select a design and its place.
    Design,
    /// Cut the lines of the design.
    CutLines,
    /// Press down the leather beside the cut lines.
    PressLines,
    /// Press down the ground around the picture.
    Ground,
    /// Hit the stamp of a pattern many times.
    Pattern,
}

/// The current part of a step, for the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub work: Work,
    /// From 0.
    pub index: usize,
    /// The number of parts of the step.
    pub count: usize,
    /// The tool in use. `None`: the fingers.
    pub tool: Option<&'static str>,
}

impl Part {
    /// What the player does now, in one line. `None` when the help of the step tells it.
    pub fn text(&self) -> Option<&'static str> {
        Some(match self.work {
            Work::Full => return None,
            Work::Wet => "Make the leather damp everywhere.",
            Work::Glue => "Put on a thin, even layer of glue.",
            Work::Press => "Press from the centre to the edges. Then no air stays inside.",
            Work::Tape => "Put the zip tape along the edge. Keep the distance constant.",
            Work::Clip => "Clip the centre first, then the ends. The holes must meet.",
            Work::Form => {
                "Press the damp leather to the shape. Press all parts with the same force."
            }
            Work::Last => "Pull the edge over the last. Start at the centre.",
            Work::Flatten => "Hit the glued edge flat below the last.",
            Work::BendOut => "Bend the lower edge out. Press it flat.",
            Work::Design => "Select a design. Drag it to its place.",
            Work::CutLines => "Cut each line of the design with one steady pull.",
            Work::PressLines => "Press down the outer side of each cut.",
            Work::Ground => "Press down the ground. Stay beside the picture.",
            Work::Pattern => "Hit the stamp on each mark. Keep the rows straight.",
        })
    }
}

/// All parts of a step, in order.
pub fn parts(step: &'static Step) -> Vec<Part> {
    let tool = |id: &str| step.tools.iter().map(String::as_str).find(|t| *t == id);
    let shaper = || tool("modelling_tool").or_else(|| tool("bone_folder"));
    let list = match step.action.kind() {
        StepKind::AddLining => vec![(Work::Glue, tool("glue_brush")), (Work::Press, shaper())],
        StepKind::SetZip => vec![
            (Work::Glue, tool("glue_brush")),
            (Work::Tape, shaper().or_else(|| tool("steel_ruler"))),
        ],
        StepKind::JoinPanel => vec![(Work::Glue, tool("glue_brush")), (Work::Clip, None)],
        StepKind::WetForm => vec![(Work::Wet, tool("water_sponge")), (Work::Form, shaper())],
        // The item data tells by its tools how the maker shapes this layer.
        StepKind::LastShape => [
            (Work::Wet, tool("water_sponge")),
            (Work::Last, tool("lasting_pliers")),
            (Work::Glue, tool("glue_brush")),
            (Work::Flatten, tool("mallet")),
            (Work::BendOut, tool("bone_folder")),
        ]
        .into_iter()
        .filter(|(_, tool)| tool.is_some())
        .collect(),
        StepKind::Decorate => vec![
            (Work::Design, None),
            (Work::Wet, tool("water_sponge")),
            (Work::CutLines, Some(design::SWIVEL_KNIFE)),
            (Work::PressLines, Some(design::BEVELER)),
            (Work::Ground, Some(design::BACKGROUND)),
            // The design gives the stamp. See `ItemWork::part`.
            (Work::Pattern, None),
        ],
        _ => vec![(Work::Full, step.tools.first().map(String::as_str))],
    };
    let count = list.len();
    let part = |(index, (work, tool))| Part { work, index, count, tool };
    list.into_iter().enumerate().map(part).collect()
}
