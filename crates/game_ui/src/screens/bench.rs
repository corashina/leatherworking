//! The bench screen: the steps and the job at the top, the tools at the bottom, and the buttons at
//! the right. Also the help panel at the left. The middle stays free for the work.

use super::*;
use crate::action::{DesignChange, UiAction};
use crate::enter::Enter;
use crate::follow::{BubblePlace, Covers, HelpPlace, MouseGoesThrough, ToolPictures};
use crate::guide::{Cutout, ToolSlot, ToolState};
use crate::lively::Calls;
use crate::view::{ColorChoice, DesignChoice};
use crate::widgets::{OnMouse, card, color_choice, list_choice, picture, rivet};

const BOARD: f32 = 540.0;
/// The same with `Stages::quick`: the paper has only the name and the amount.
const SMALL_BOARD: f32 = 380.0;
/// The width of the colours and the letters.
const CHOICES: f32 = 272.0;
/// The names in the tool roll do not grow more than this, or they do not fit in their pockets.
const POCKET_TEXT: f32 = 1.3;
/// The strap shows this many steps at most.
const STRAP_STEPS: usize = 16;
const BUTTONS: f32 = 164.0;
/// The help fits beside the job in a window of 1280 pixels.
const HELP: f32 = 326.0;
/// The dark leather at the bottom, and the tan pockets on it.
const ROLL: f32 = 120.0;
const POCKETS: f32 = 80.0;
const POCKET: f32 = 118.0;
/// The border of the leather above the label.
const POCKET_TOP: f32 = 14.0;
/// The width of the help that opens by itself, and of its arrow.
const BUBBLE: f32 = 300.0;
const SMALL_BUBBLE: f32 = 236.0;
const TOOL_ARROW: f32 = 46.0;
/// The part of a tool above the pocket, and the part in it.
const TOOL_ABOVE: f32 = 118.0;
const TOOL_IN: f32 = 52.0;
/// The tool in the hand comes out of its pocket by this distance.
const TOOL_UP: f32 = 24.0;

/// The number of the step that the job on the paper tells. The paper moves when it changes.
#[derive(Component)]
pub(crate) struct JobPaper;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(10),
            align_items: AlignItems::Center,
            ..column(0.0)
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        strap(p, v);
        job(p, v);
    });
    choices(p, v);
    buttons(p, v);
    tools(p, v);
    bubble(p, v);
}

/// The steps on the strap: the number of the first one, and how many. A long item shows a part.
fn shown_steps(step: &StepView) -> (usize, usize) {
    let (first, count) = match step.group() {
        Some((group, number)) => (step.number - number + 1, group.count),
        None => (1, step.count.max(1)),
    };
    if count <= STRAP_STEPS {
        return (first, count);
    }
    let before = (step.number - first).saturating_sub(STRAP_STEPS / 2).min(count - STRAP_STEPS);
    (first + before, STRAP_STEPS)
}

/// One stitch for each complete step, and a hole for each step that comes.
fn strap(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let step = &v.step;
    let (first, count) = shown_steps(step);
    let done = step.number.saturating_sub(first).min(count);
    let width = (count as f32 * 38.0).clamp(150.0, 600.0);
    p.spawn((
        Node {
            height: px(46),
            padding: UiRect::horizontal(px(22)),
            border_radius: BorderRadius::MAX,
            align_items: AlignItems::Center,
            ..default()
        },
        Skin::leather(Hide::Tan),
        shadow(5.0),
        Arrive::from_above(80.0, 0.0),
    ))
    .with_children(|p| {
        let row = Skin::Row { all: count as u32, done: done as u32, on: Ground::Tan, weak: false };
        p.spawn((Node { width: px(width), height: px(28), ..default() }, row)).with_children(|p| {
            let (text, mut font, color) = theme.text_in(
                TextStyle::Name,
                Weight::Bold,
                theme.palette.cream,
                step.number.to_string(),
            );
            // The disc does not grow with the text size.
            font.font_size = FontSize::Px(17.0);
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(width * (done as f32 + 0.5) / count as f32 - 19.0),
                    top: px(-5),
                    width: px(38),
                    height: px(38),
                    border: UiRect::all(px(2.5)),
                    border_radius: BorderRadius::MAX,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(theme.palette.mark),
                BorderColor::all(theme.palette.gold),
                shadow(2.0),
            ))
            .with_child((text, font, color));
        });
    });
}

/// The paper below the strap: the name of the step, the job, and how much of it is done.
fn job(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let (step, guide) = (&v.step, &v.guide);
    // Large text gets a wider paper, up to the parts at the two sides.
    let side = if v.screens.is_open(Panel::Help) { HELP } else { CHOICES };
    let free = v.canvas.0.x - 2.0 * (EDGE + side + 12.0);
    let quick = v.stages.quick;
    let board = if quick { SMALL_BOARD } else { BOARD };
    let paper = Node {
        width: px((board * v.grow()).min(free).max(board)),
        margin: UiRect::top(px(-8)),
        padding: UiRect { left: px(28), right: px(28), top: px(18), bottom: px(14) },
        border_radius: BorderRadius::bottom(px(20)),
        ..column(6.0)
    };
    let mut paper = p.spawn((paper_sheet(paper), Covers::Top, JobPaper, ZIndex(-1)));
    // The paper comes down once for each step.
    if v.step_is_new() {
        paper.insert(Enter::new(Way::Drop, 0.0));
    }
    paper.with_children(|p| {
        p.spawn(rivet(px(10), auto(), auto(), px(10)));
        p.spawn(rivet(auto(), px(10), auto(), px(10)));
        p.spawn(Node {
            min_height: px(44),
            justify_content: JustifyContent::SpaceBetween,
            ..row(theme.gap)
        })
        .with_children(|p| {
            p.spawn(Node { flex_shrink: 1.0, ..default() })
                .with_child(theme.text(TextStyle::Title, step.name.clone()));
            if step.can_go_next {
                button(p, theme, ButtonLook::Main, "Next step")
                    .insert((Do::Send(UiAction::NextStep), Calls));
            } else if guide.all > 0 {
                amount(p, v);
            }
        });
        // Signs beside the work tell the movement, so the quick paper has no sentence for it.
        let job = if guide.job.is_empty() && !quick { &step.task } else { &guide.job };
        match &guide.wrong {
            Some(wrong) => {
                let mark = theme.palette.mark;
                p.spawn(theme.text_in(TextStyle::Body, Weight::Strong, mark, wrong.clone()));
            }
            None => {
                if !job.is_empty() {
                    p.spawn(theme.text(TextStyle::Body, job.clone()));
                }
            }
        }
        // In the first play, the paper also tells how to use the mouse.
        let help = guide.bubble.as_ref().filter(|help| help.tool.is_none() && help.text != *job);
        if let Some(help) = help {
            let ink = theme.palette.ink;
            p.spawn(theme.text_in(TextStyle::Body, Weight::Strong, ink, help.text.clone()));
        }
        // Without a choice of tools, the paper tells the tool.
        if guide.tools.is_empty() && !step.tool.is_empty() {
            p.spawn(theme.soft_text(TextStyle::Body, step.tool.clone()));
        }
        if let Some(note) = step
            .note
            .as_ref()
            .filter(|note| *note != job && help.is_none_or(|help| help.text != **note))
        {
            p.spawn(theme.text_in(
                TextStyle::Body,
                Weight::Strong,
                theme.palette.ink,
                note.clone(),
            ));
        }
        let row = match guide.all {
            0 => Skin::row(step.tenths.into(), 10, 10, Ground::Paper),
            all => Skin::row(guide.done, all, 40, Ground::Paper),
        };
        p.spawn((Node { width: percent(100), height: px(18), ..default() }, row));
        // The strap shows all steps of a small item, so only a large one needs words.
        let Some((group, number)) = step.group() else { return };
        let place = format!(
            "{}: {number} of {}. All steps: {} of {}.",
            group.name, group.count, step.number, step.count
        );
        p.spawn(Node { justify_content: JustifyContent::Center, ..default() }).with_child((
            theme.soft_text(TextStyle::Small, place),
            TextLayout { justify: Justify::Center, ..default() },
        ));
    });
}

/// `1 stitch`, not `1 stitches`.
fn one(unit: &str) -> &str {
    unit.strip_suffix("ches")
        .map_or(unit.strip_suffix('s').unwrap_or(unit), |_| &unit[..unit.len() - 2])
}

/// For example `15 of 36 stitches`. The number is large.
fn amount(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let guide = &v.guide;
    let rest = match guide.unit.as_str() {
        "%" => "% done".to_string(),
        unit if guide.all == 1 => format!("of 1 {}", one(unit)),
        unit => format!("of {} {unit}", guide.all),
    };
    let node = Node {
        flex_shrink: 0.0,
        align_items: AlignItems::Baseline,
        column_gap: px(7),
        ..default()
    };
    p.spawn(node).with_children(|p| {
        let mark = theme.palette.mark;
        p.spawn(theme.text_in(TextStyle::Title, Weight::Bold, mark, guide.done.to_string()));
        p.spawn(theme.text(TextStyle::Body, rest));
    });
}

/// The letters, the colours and the designs of this step, on a small paper at the left.
fn choices(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let step = &v.step;
    // The help has the same place.
    let help = v.screens.is_open(Panel::Help);
    let nothing =
        step.letters.is_none() && step.colors.colors.is_empty() && step.designs.designs.is_empty();
    if help || nothing {
        return;
    }
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(EDGE),
        top: px(16),
        width: px(CHOICES),
        padding: UiRect::axes(px(20), px(16)),
        ..column(10.0)
    };
    p.spawn((paper_sheet(node), Covers::Left)).with_children(|p| {
        if let Some(letters) = &step.letters {
            p.spawn(theme.text(TextStyle::Name, "Your letters"));
            p.spawn(wrapped_row(14.0)).with_children(|p| {
                p.spawn(theme.text(TextStyle::Title, letters.clone()));
                button(p, theme, ButtonLook::Normal, "Change").insert(Do::Open(Panel::Settings));
            });
        }
        if !step.colors.colors.is_empty() {
            colors(p, theme, &step.colors);
        }
        if !step.designs.designs.is_empty() {
            designs(p, theme, &step.designs);
        }
    });
}

/// The colours, with the name of the current one.
fn colors(p: &mut ChildSpawnerCommands, theme: &Theme, choice: &ColorChoice) {
    let current = choice.colors.iter().find(|c| c.id == choice.selected);
    let name = current.map_or("", |c| c.name.as_str()).to_lowercase();
    p.spawn(theme.text(TextStyle::Name, format!("{}: {name}", choice.title)));
    p.spawn(wrapped_row(8.0)).with_children(|p| {
        for swatch in &choice.colors {
            let current = swatch.id == choice.selected;
            let key = &choice.title;
            match swatch.color {
                Some([r, g, b]) => {
                    let color = Color::srgb_u8(r, g, b);
                    color_choice(p, theme, key, &swatch.name, color, current)
                }
                None => list_choice(p, theme, key, &swatch.name, current),
            }
            .insert(Do::Send(UiAction::SelectColor(swatch.id.clone())));
        }
    });
}

/// The pictures of the designs, with the name of the current one and its buttons.
fn designs(p: &mut ChildSpawnerCommands, theme: &Theme, choice: &DesignChoice) {
    let current = choice.designs.iter().find(|d| Some(&d.id) == choice.selected.as_ref());
    let name = current.map_or("select one".into(), |d| d.name.to_lowercase());
    p.spawn(theme.text(TextStyle::Name, format!("Design: {name}")));
    p.spawn(wrapped_row(8.0)).with_children(|p| {
        for design in &choice.designs {
            let node = Node { padding: UiRect::all(px(5)), flex_shrink: 0.0, ..default() };
            let is_current = Some(&design.id) == choice.selected.as_ref();
            card(p, theme, &design.name, is_current, node, |p| {
                p.spawn(picture(theme, design.picture.as_ref(), px(60), px(45)));
            })
            .insert((
                FocusKey(format!("Design {}", design.name)),
                Do::Send(UiAction::SelectDesign(design.id.clone())),
            ));
        }
    });
    p.spawn(wrapped_row(8.0)).with_children(|p| {
        use DesignChange::*;
        for (can, label, change) in [
            (choice.can_be_smaller, "Smaller", Smaller),
            (choice.can_be_larger, "Larger", Larger),
            (choice.can_turn, "Turn left", TurnLeft),
            (choice.can_turn, "Turn right", TurnRight),
        ] {
            if can {
                button(p, theme, ButtonLook::Normal, label)
                    .insert(Do::Send(UiAction::ChangeDesign(change)));
            }
        }
    });
}

fn buttons(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let step = &v.step;
    let node = Node {
        position_type: PositionType::Absolute,
        right: px(EDGE),
        top: px(16),
        width: px(BUTTONS),
        ..column(10.0)
    };
    p.spawn((node, Covers::Right, Pickable::IGNORE)).with_children(|p| {
        let normal = ButtonLook::Normal;
        if v.stages.levels {
            if v.guide.can_finish {
                button(p, theme, ButtonLook::Main, "Finish (F)")
                    .insert((Do::Send(UiAction::QuickFinish), FocusKey("Finish".into())));
            }
            // Only one button is red: the step is complete, or the player can need help.
            let is_quiet = step.can_go_next || v.stages.quick;
            let look = if is_quiet { normal } else { ButtonLook::Main };
            let name = if v.guide.example { "Stop" } else { "Show me" };
            button(p, theme, look, name)
                .insert((Do::Send(UiAction::ShowMe), FocusKey("Show me".into())));
        }
        if step.can_finish_row && !v.guide.can_finish {
            button(p, theme, normal, "Finish row").insert(Do::Send(UiAction::FinishRow));
        }
        if step.can_skip {
            button(p, theme, normal, "Skip").insert(Do::Send(UiAction::SkipStep));
        }
        if step.can_go_back {
            button(p, theme, normal, "Go back").insert(Do::Send(UiAction::StepBack));
        }
        let help = if v.screens.is_open(Panel::Help) { "Close help" } else { "Help" };
        button(p, theme, normal, help).insert((Do::Toggle(Panel::Help), FocusKey("Help".into())));
        // The menu also has it.
        if !v.stages.quick {
            button(p, theme, normal, "Tool book").insert(Do::Open(Panel::ToolBook));
        }
        button(p, theme, normal, "Menu").insert(Do::Open(Panel::Menu));
    });
}

/// The tool roll: each tool stands in a pocket, with its name and its key.
fn tools(p: &mut ChildSpawnerCommands, v: &Views) {
    let tools: Vec<&ToolSlot> = v.guide.tools.iter().chain(&v.guide.ruler).collect();
    if tools.is_empty() {
        return;
    }
    let wide = pocket_width(v);
    // Large names need more height.
    let pockets = POCKETS * v.grow().min(POCKET_TEXT);
    let roll = ROLL - POCKETS + pockets;
    let bottom = |height: f32| Node {
        position_type: PositionType::Absolute,
        left: px(0),
        right: px(0),
        bottom: px(0),
        height: px(height),
        ..default()
    };
    p.spawn((bottom(roll), Skin::leather(Hide::Dark), shadow(8.0))).with_child((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(5),
            height: px(9),
            ..default()
        },
        Skin::Seam,
    ));
    // A click on a tool takes it, so the work stays above the tools and not only above the roll.
    // This part stays in its place when the tools move.
    p.spawn((bottom(pockets + TOOL_ABOVE), Covers::Bottom, Pickable::IGNORE));
    let row = Node { justify_content: JustifyContent::Center, ..bottom(pockets + TOOL_ABOVE) };
    p.spawn((row, ToolPictures, Pickable::IGNORE)).with_children(|p| {
        for (i, tool) in tools.iter().enumerate() {
            stand(p, v, tool, wide, pockets, 0.05 + 0.03 * i as f32);
        }
    });
    let row = Node { justify_content: JustifyContent::Center, ..bottom(pockets) };
    p.spawn((row, Pickable::IGNORE)).with_children(|p| {
        let strip = Node {
            height: percent(100),
            padding: UiRect::horizontal(px(12)),
            border_radius: BorderRadius::top(px(12)),
            ..default()
        };
        p.spawn((strip, Skin::leather(Hide::Tan), shadow(5.0))).with_children(|p| {
            for (i, tool) in tools.iter().enumerate() {
                pocket(p, v, tool, wide, i > 0);
            }
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(8),
                    right: px(8),
                    top: px(4),
                    height: px(9),
                    ..default()
                },
                Skin::Seam,
                Pickable::IGNORE,
            ));
        });
    });
}

fn pocket_width(v: &Views) -> f32 {
    let count = (v.guide.tools.len() + v.guide.ruler.iter().len()).max(1);
    ((v.canvas.0.x - 2.0 * EDGE - 24.0) / count as f32).min(POCKET)
}

/// The size of the picture of a tool, and how much of it is in the pocket.
fn tool_size(cutout: &Cutout, wide: f32) -> (Vec2, f32) {
    let is_long = cutout.size.y > cutout.size.x * 1.25;
    let space = if is_long {
        Vec2::new(wide - 18.0, TOOL_ABOVE + TOOL_IN)
    } else {
        Vec2::new(wide - 14.0, TOOL_ABOVE - 26.0)
    };
    let size = fit(cutout.size, space);
    (size, if is_long { TOOL_IN.min(size.y * 0.35) } else { 8.0 })
}

/// How far the tool comes out of its pocket.
fn tool_up(tool: &ToolSlot) -> f32 {
    match tool.state {
        ToolState::InHand | ToolState::Shown => TOOL_UP,
        _ => 0.0,
    }
}

/// The picture of the tool. The pocket gets the mouse for it.
/// `delay`: the tools come out of the roll one after the other.
fn stand(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    tool: &ToolSlot,
    wide: f32,
    pockets: f32,
    delay: f32,
) {
    let place = Node { width: px(wide), height: percent(100), ..default() };
    let rise = Arrive::from_below(TOOL_ABOVE, delay);
    p.spawn((place, Pickable::IGNORE, rise)).with_children(|p| {
        let Some(cutout) = v.cutouts.tools.get(&tool.id) else { return };
        let (size, below) = tool_size(cutout, wide);
        let up = tool_up(tool);
        let node = Node {
            position_type: PositionType::Absolute,
            left: px(((wide - size.x) * 0.5).round()),
            bottom: px((pockets - below + up).round()),
            width: px(size.x),
            height: px(size.y),
            ..default()
        };
        if up > 0.0 {
            // A warm light behind the tool in the hand.
            let glow = Node {
                position_type: PositionType::Absolute,
                left: px(wide * 0.5 - 4.0),
                bottom: px(pockets + 50.0),
                width: px(8),
                height: px(44),
                border_radius: BorderRadius::MAX,
                ..default()
            };
            let light =
                BoxShadow::new(v.theme.palette.gold.with_alpha(0.55), px(0), px(0), px(12), px(24));
            p.spawn((glow, light, Pickable::IGNORE));
        }
        let mut image = ImageNode::new(cutout.image.clone());
        if tool.state == ToolState::Wrong {
            image.color = Color::srgba(0.5, 0.46, 0.44, 0.9);
        }
        p.spawn((node, image, Pickable::IGNORE));
    });
}

fn pocket(p: &mut ChildSpawnerCommands, v: &Views, tool: &ToolSlot, wide: f32, seam: bool) {
    let theme = &v.theme;
    let size = v.grow().min(POCKET_TEXT) / v.grow();
    let chosen = matches!(tool.state, ToolState::InHand | ToolState::Shown);
    let is_ruler = v.guide.ruler.as_ref() == Some(tool);
    let space = Node {
        width: px(wide),
        height: percent(100),
        padding: UiRect { left: px(6), right: px(6), top: px(POCKET_TOP), bottom: px(5) },
        ..default()
    };
    p.spawn(space).with_children(|p| {
        if seam {
            let node = Node {
                position_type: PositionType::Absolute,
                left: px(-4.5),
                top: px(12),
                bottom: px(-6),
                width: px(9),
                ..default()
            };
            p.spawn((node, Skin::Seam, Pickable::IGNORE));
        }
        let node = Node {
            width: percent(100),
            height: percent(100),
            padding: UiRect::axes(px(4), px(2)),
            border_radius: BorderRadius::all(px(8)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..column(1.0)
        };
        let look = if chosen { ButtonLook::InHand } else { ButtonLook::Pocket };
        let color = if chosen { theme.palette.cream } else { theme.palette.ink };
        own_button(p, look, &tool.name, false, node, |p| {
            let (text, mut font, color) =
                theme.text_in(TextStyle::Small, Weight::Bold, color, tool.name.clone());
            // A long name must not make the pocket wider.
            let name = match tool.name.len() {
                0..14 => 1.0,
                14..20 => 0.9,
                _ => 0.82,
            };
            font.font_size = FontSize::Rem(name * size);
            let layout = TextLayout { justify: Justify::Center, ..default() };
            let mut name = p.spawn((text, font, color, layout, Pickable::IGNORE));
            // "Take this" needs the name of the tool.
            let is_alone = v.guide.names_on_mouse && !chosen;
            if is_alone {
                name.insert((OnMouse, Node { display: Display::None, ..default() }));
            }
            let key = if is_ruler { "L".into() } else { tool.key.to_string() };
            let line = match tool.state {
                ToolState::InHand if is_ruler => format!("{key}, in use"),
                ToolState::InHand => format!("{key}, in hand"),
                ToolState::Wrong => format!("{key}, not now"),
                ToolState::Shown => format!("{key}, take this"),
                ToolState::Free => key,
            };
            let (text, mut font, color) =
                theme.text_in(TextStyle::Small, Weight::Strong, color.0, line);
            font.font_size = FontSize::Rem(if is_alone { 1.1 } else { 0.87 } * size);
            p.spawn((text, font, color, Pickable::IGNORE));
            // A click on the picture takes the tool too. During the work, the mouse goes through the
            // pictures to the leather behind.
            let is_working = v.guide.has_tool();
            if let Some(cutout) = v.cutouts.tools.get(&tool.id).filter(|_| !is_working) {
                let (size, below) = tool_size(cutout, wide);
                p.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    bottom: percent(100),
                    height: px(POCKET_TOP + size.y - below + tool_up(tool)),
                    ..default()
                });
            }
        })
        .insert((
            Do::Send(if is_ruler {
                UiAction::UseRuler
            } else {
                UiAction::TakeTool(tool.id.clone())
            }),
            FocusKey(format!("tool {}", tool.id)),
        ));
    });
}

/// The help that opens by itself in the first play. `follow` puts it in its place.
fn bubble(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let Some(bubble) = v.guide.bubble.as_ref().filter(|b| b.tool.is_some()) else { return };
    // It stands above the tool to take. Without a tool, the paper of the job has the text.
    let tools = &v.guide.tools;
    let index = tools.iter().position(|tool| Some(&tool.id) == bubble.tool.as_ref());
    let Some(index) = index else { return };
    let count = tools.len() + v.guide.ruler.iter().len();
    let from_middle = index as f32 - (count - 1) as f32 * 0.5;
    let tool = v.canvas.0.x * 0.5 + from_middle * pocket_width(v);
    let width = if bubble.text.is_empty() { SMALL_BUBBLE * v.grow().min(1.5) } else { BUBBLE };
    let left = (tool - width * 0.5).clamp(EDGE, (v.canvas.0.x - width - EDGE).max(EDGE));
    let node = Node {
        position_type: PositionType::Absolute,
        // Not visible before `follow` knows the size.
        left: percent(200),
        width: px(width),
        align_items: if bubble.text.is_empty() { AlignItems::Center } else { AlignItems::Start },
        padding: UiRect::axes(px(20), px(16)),
        ..column(6.0)
    };
    p.spawn((paper_sheet(node), BubblePlace { left }, (MouseGoesThrough, Pickable::IGNORE)))
        .with_children(|p| {
            p.spawn(theme.text(TextStyle::Heading, bubble.title.clone()));
            if !bubble.text.is_empty() {
                p.spawn(theme.text(TextStyle::Body, bubble.text.clone()));
            }
            let node = Node {
                position_type: PositionType::Absolute,
                left: px(tool - left - TOOL_ARROW * 0.5),
                bottom: px(-52),
                width: px(TOOL_ARROW),
                height: px(36),
                ..default()
            };
            let down = UiTransform::from_rotation(Rot2::degrees(90.0));
            p.spawn((node, Skin::Arrow, down, Pickable::IGNORE));
        });
}

pub(super) fn build_help(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    p.spawn((
        HelpPlace,
        Node {
            position_type: PositionType::Absolute,
            left: px(EDGE),
            top: px(16),
            bottom: px(ROLL + 16.0),
            width: px(HELP),
            ..column(0.0)
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        let node =
            Node { max_height: percent(100), padding: UiRect::axes(px(26), px(22)), ..column(0.0) };
        p.spawn(paper_sheet(node)).with_children(|p| {
            let key = format!("help {}", v.step.number);
            scroll_column(p, theme, &key, theme.gap, |p| {
                if v.help.movement.is_some() {
                    p.spawn(picture(theme, v.help.movement.as_ref(), percent(100), px(130)));
                }
                for (title, text) in [
                    ("What to do", &v.help.what),
                    ("Why it matters", &v.help.why),
                    ("A usual mistake", &v.help.mistake),
                ] {
                    if !text.is_empty() {
                        lines(p, theme, title, |p| {
                            p.spawn(theme.text(TextStyle::Body, text.clone()));
                        });
                    }
                }
                lines(p, theme, "Keys", |p| {
                    for (keys, what) in KEYS {
                        p.spawn(Node { column_gap: px(10), ..default() }).with_children(|p| {
                            let node = Node { width: percent(40), flex_shrink: 0.0, ..default() };
                            let ink = theme.palette.ink;
                            p.spawn(node).with_child(theme.text_in(
                                TextStyle::Small,
                                Weight::Strong,
                                ink,
                                keys,
                            ));
                            p.spawn(Node { flex_shrink: 1.0, ..default() })
                                .with_child(theme.text(TextStyle::Small, what));
                        });
                    }
                });
            });
        });
    });
}

/// The keys that work on the bench.
const KEYS: [(&str, &str); 15] = [
    ("Left button", "Use the tool"),
    ("Middle button", "Move the view"),
    ("Right button", "Turn the view"),
    ("Wheel, + and -", "Go nearer or farther"),
    ("W, A, S, D", "Move the view. The arrow keys do the same"),
    ("Shift and W, A, S, D", "Turn the view"),
    ("Space", "Go to the next place"),
    ("C", "Show the full piece, or go near"),
    ("1 to 9", "Take a tool"),
    ("L", "Lay the ruler on a straight line, or put it away"),
    ("Q and E", "Turn the tool"),
    ("R", "Turn a pattern"),
    ("F", "Finish the row, or a step that you know"),
    ("Enter", "Next step"),
    ("H", "Show me"),
];

fn lines(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    title: &str,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    p.spawn(Node { flex_shrink: 0.0, ..column(4.0) }).with_children(|p| {
        p.spawn(theme.text(TextStyle::Name, title));
        content(p);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strap_of(number: usize, groups: &[usize], count: usize) -> (usize, usize) {
        let groups =
            groups.iter().map(|count| StepGroup { name: String::new(), count: *count }).collect();
        shown_steps(&StepView { number, count, groups, ..default() })
    }

    #[test]
    fn one_thing_has_no_plural() {
        let names = ["stitches", "holes", "patterns", "places", "cm"].map(one);
        assert_eq!(names, ["stitch", "hole", "pattern", "place", "cm"]);
    }

    #[test]
    fn a_small_item_shows_all_steps() {
        assert_eq!(strap_of(3, &[], 10), (1, 10));
        assert_eq!(strap_of(1, &[], 0), (1, 1));
    }

    #[test]
    fn a_large_item_shows_the_group_with_the_step() {
        assert_eq!(strap_of(5, &[4, 6], 10), (5, 6));
        assert_eq!(strap_of(4, &[4, 6], 10), (1, 4));
    }

    #[test]
    fn the_step_is_always_on_the_strap() {
        for number in 1..=90 {
            let (first, count) = strap_of(number, &[30, 60], 90);
            assert!(count <= STRAP_STEPS && (first..first + count).contains(&number), "{number}");
        }
    }
}
