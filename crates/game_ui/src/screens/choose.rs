//! The levels: each item is a round patch on a large piece of leather, and a sewn thread goes from
//! one to the next. A paper tag at the right shows the selected level.

use super::*;
use crate::UiAction;
use crate::guide::{LevelGroup, LevelView, Star, Thing, group_name};
use crate::lively::Calls;
use crate::widgets::{picture, star};

const TAG: f32 = 348.0;
/// The size of a patch, and the space around it.
const PATCH: f32 = 88.0;
const CELL: f32 = 126.0;
/// Each second patch is lower by this distance.
const WAVE: f32 = 22.0;
const STARS: f32 = 26.0;
/// The space below the top line.
const LINE_SPACE: f32 = 8.0;
/// The thread at the end of a row needs this space beside the patches.
const TURN: f32 = 30.0;
/// The space between the leather and its content.
const INSIDE: f32 = 30.0;
const INSIDE_TOP: f32 = 22.0;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let full = Node { width: percent(100), height: percent(100), ..default() };
    p.spawn((full, Pickable::IGNORE)).with_children(|p| {
        let left = Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            height: percent(100),
            ..column(12.0)
        };
        p.spawn((left, Pickable::IGNORE)).with_children(|p| {
            place_buttons(p, theme, &v.stages, Place::Choose);
            let mut node = Node {
                flex_grow: 1.0,
                min_height: px(0),
                margin: UiRect { left: px(EDGE), right: px(0), top: px(0), bottom: px(EDGE) },
                padding: UiRect::axes(px(INSIDE), px(INSIDE_TOP)),
                ..column(0.0)
            };
            if v.stages.room_scene {
                // The leather lies low, so the workshop shows above it.
                node.flex_grow = 0.0;
                let line = if v.stages.levels { Path::new(v).line + LINE_SPACE } else { 0.0 };
                node.height = px(Path::new(v).low_panel() + line);
                node.margin.top = auto();
            }
            let rise = Arrive::from_below(120.0, 0.0);
            p.spawn((dark_panel(node), rise)).with_children(|p| {
                if v.stages.levels {
                    top_line(p, v);
                }
                levels(p, v);
            });
        });
        p.spawn(Node {
            width: px(TAG + 2.0 * EDGE),
            height: percent(100),
            flex_shrink: 0.0,
            padding: UiRect { left: px(EDGE), right: px(EDGE), top: px(30), bottom: px(EDGE) },
            ..default()
        })
        .with_children(|p| tag(p, v));
    });
}

/// Without levels, all items are in one group.
fn groups(v: &Views) -> Vec<LevelGroup> {
    if !v.levels.groups.is_empty() {
        return v.levels.groups.clone();
    }
    let level = |(i, item): (usize, &ItemView)| LevelView {
        id: item.id.clone(),
        name: item.name.clone(),
        number: i + 1,
        ..default()
    };
    let levels = v.catalog.items.iter().enumerate().map(level).collect();
    vec![LevelGroup { number: 1, levels, ..default() }]
}

/// The sizes of the path. Text can be large, and the window can be wide.
struct Path {
    columns: usize,
    cell: f32,
    name: f32,
    heading: f32,
    /// The top line.
    line: f32,
}

impl Path {
    fn new(v: &Views) -> Self {
        let grow = (f32::from(v.settings.text_size) / 100.0).max(1.0);
        let cell = CELL * grow.sqrt();
        let space = v.canvas.0.x - TAG - 3.0 * EDGE - 2.0 * INSIDE - 2.0 * TURN;
        Self {
            columns: ((space / cell) as usize).clamp(2, 9),
            cell: cell.round(),
            // Large text needs two lines for a name.
            name: (if grow > 1.0 { 46.0 } else { 26.0 } * grow).round(),
            heading: (44.0 * grow).round(),
            line: (46.0 * grow).round(),
        }
    }

    fn row(&self) -> f32 {
        WAVE + PATCH + STARS + self.name + 10.0
    }

    /// The left top corner of the patch with this number in the group.
    fn patch(&self, index: usize) -> Vec2 {
        let (row, column) = (index / self.columns, index % self.columns);
        // The way goes to the right, then back to the left.
        let column = if row % 2 == 0 { column } else { self.columns - 1 - column };
        let low = if column % 2 == 0 { 0.0 } else { WAVE };
        Vec2::new(
            TURN + (column as f32 + 0.5) * self.cell - PATCH * 0.5,
            row as f32 * self.row() + low,
        )
    }

    /// One group, and the name of the next one with its goal.
    fn low_panel(&self) -> f32 {
        2.0 * (INSIDE_TOP + self.heading) + self.row() + 6.0
    }

    fn width(&self) -> f32 {
        self.columns as f32 * self.cell + 2.0 * TURN
    }

    fn height(&self, levels: usize) -> f32 {
        levels.div_ceil(self.columns) as f32 * self.row()
    }
}

fn levels(p: &mut ChildSpawnerCommands, v: &Views) {
    let path = Path::new(v);
    let theme = &v.theme;
    scroll_column(p, theme, "levels", 6.0, |p| {
        for group in &groups(v) {
            heading(p, theme, group, &path);
            p.spawn(Node {
                width: px(path.width()),
                height: px(path.height(group.levels.len())),
                margin: UiRect::horizontal(auto()),
                flex_shrink: 0.0,
                ..default()
            })
            .with_children(|p| {
                for index in 1..group.levels.len() {
                    thread(p, &path, index, is_done(&group.levels[index - 1]));
                }
                for (index, level) in group.levels.iter().enumerate() {
                    patch(p, v, level, group.locked.is_some(), &path, path.patch(index));
                }
            });
        }
    });
}

/// The mode at the right, and what the player gets for more stars at the left.
fn top_line(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let node = Node {
        min_height: px(Path::new(v).line),
        margin: UiRect::bottom(px(LINE_SPACE)),
        flex_shrink: 0.0,
        justify_content: JustifyContent::SpaceBetween,
        row_gap: px(8),
        flex_wrap: if v.grow() > 1.1 { FlexWrap::Wrap } else { FlexWrap::NoWrap },
        ..row(12.0)
    };
    p.spawn(node).with_children(|p| {
        if v.stages.free {
            let text = Node { flex_shrink: 1.0, ..wrapped_row(12.0) };
            p.spawn(text).with_children(|p| {
                p.spawn(theme.light_text(TextStyle::Name, "Free mode"));
                let line = "All levels, leathers and tools are open. You need no coins.";
                p.spawn(theme.light_text(TextStyle::Body, line));
            });
        } else {
            next_thing(p, v);
        }
        let label = if v.stages.free { "Back to my game" } else { "Free mode" };
        p.spawn(Node { flex_shrink: 0.0, margin: UiRect::left(auto()), ..row(10.0) })
            .with_children(|p| {
                super::goals::open_button(p, v);
                super::collection::open_button(p, v);
                button(p, theme, ButtonLook::Normal, label)
                    .insert(Do::Send(UiAction::SetFreeMode(!v.stages.free)));
            });
    });
}

/// How many stars are missing for the next thing of the workshop.
fn next_thing(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let Some(thing) = v.levels.next_thing() else { return };
    let earned = v.levels.earned();
    p.spawn(Node { flex_shrink: 1.0, ..wrapped_row(12.0) }).with_children(|p| {
        p.spawn(star(26.0, true, Ground::Dark));
        p.spawn(theme.light_text(TextStyle::Name, format!("{earned} of {} stars", thing.stars)));
        let bar = Node { width: px(110), height: px(18), ..default() };
        p.spawn((bar, Skin::row(earned, thing.stars, 9, Ground::Dark)));
        p.spawn(theme.light_text(TextStyle::Body, missing_stars(thing, earned)));
    });
}

/// For example `2 more stars bring a mug to your workshop.`
pub(super) fn missing_stars(thing: &Thing, earned: usize) -> String {
    let (more, bring) = match thing.stars - earned {
        1 => ("1 more star".into(), "brings"),
        more => (format!("{more} more stars"), "bring"),
    };
    format!("{more} {bring} {} to your workshop.", thing.name)
}

fn is_done(level: &LevelView) -> bool {
    level.best.is_some() || level.earned() > 0
}

fn heading(p: &mut ChildSpawnerCommands, theme: &Theme, group: &LevelGroup, path: &Path) {
    let node = Node {
        min_height: px(path.heading),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        flex_wrap: FlexWrap::Wrap,
        column_gap: px(16),
        ..default()
    };
    p.spawn(node).with_children(|p| {
        p.spawn(theme.light_text(
            TextStyle::Heading,
            format!("{}  {}", group.number, group_name(group.number)),
        ));
        let all: usize = group.levels.iter().map(|level| level.stars.len()).sum();
        let line = match &group.locked {
            Some(reason) => reason.clone(),
            None if all == 0 => return,
            None => {
                let earned: usize = group.levels.iter().map(LevelView::earned).sum();
                format!("{earned} of {all} stars")
            }
        };
        p.spawn(theme.soft_light_text(TextStyle::Body, line));
        if group.locked.is_some() && group.open_all > 0 {
            let row = Skin::row(group.open_done, group.open_all, 12, Ground::Dark);
            let width = px(26 * group.open_all.min(12) as i32);
            p.spawn((Node { width, height: px(18), ..default() }, row));
            let line = format!("{} of {}", group.open_done, group.open_all);
            p.spawn(theme.light_text(TextStyle::Body, line));
        }
    });
}

/// The way from the patch before to this one. It is sewn when the level before is finished.
fn thread(p: &mut ChildSpawnerCommands, path: &Path, index: usize, sewn: bool) {
    /// The thread draws its middle at this distance from the edge of its node.
    const MARGIN: f32 = 6.0;
    let middle = |index| path.patch(index) + PATCH * 0.5;
    let (from, to) = (middle(index - 1), middle(index));
    let (low, high) = (from.min(to), from.max(to));
    let (rect, skin) = if index.is_multiple_of(path.columns) {
        let right = (index / path.columns) % 2 == 1;
        let bend = PATCH * 0.5 + TURN - 4.0;
        let left = if right { low.x } else { low.x - bend };
        let rect = Rect::new(left, low.y - MARGIN, left + bend, high.y + MARGIN);
        (rect, Skin::Turn { right, sewn })
    } else {
        // A locked patch is a hole, so the thread must not go below it.
        let end = (to - from).normalize() * (PATCH * 0.5 - 2.0);
        let (from, to) = (from + end, to - end);
        let (low, high) = (from.min(to), from.max(to));
        let down = (to.y > from.y) == (to.x > from.x);
        let rect = Rect::new(low.x, low.y - MARGIN, high.x, high.y + MARGIN);
        (rect, Skin::Thread { down, sewn })
    };
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(rect.min.x),
        top: px(rect.min.y),
        width: px(rect.width()),
        height: px(rect.height()),
        ..default()
    };
    p.spawn((node, skin, Pickable::IGNORE));
}

fn patch(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    level: &LevelView,
    locked: bool,
    path: &Path,
    at: Vec2,
) {
    let theme = &v.theme;
    let selected = v.choice.item.as_ref() == Some(&level.id);
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(at.x),
        top: px(at.y),
        width: px(PATCH),
        height: px(PATCH),
        border_radius: BorderRadius::MAX,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let look = if locked { ButtonLook::Hole } else { ButtonLook::Patch };
    let mut button = own_button(p, look, &level.name, selected, node, |p| {
        if let Some(cutout) = v.cutouts.items.get(&level.id) {
            let mut entity = p.spawn(cutout_in(cutout, Vec2::splat(PATCH * 1.16)));
            if locked {
                entity.insert(ImageNode {
                    color: Color::srgba(0.05, 0.03, 0.02, 0.62),
                    ..ImageNode::new(cutout.image.clone())
                });
            }
        } else {
            let number = level.number.to_string();
            let color = if locked { theme.palette.soft_cream } else { theme.palette.ink };
            let text = theme.text_in(TextStyle::Title, Weight::Bold, color, number);
            p.spawn((text, Pickable::IGNORE));
        }
    });
    button.insert(Do::PickLevel(level.id.clone()));
    let is_next = v.levels.next.as_ref() == Some(&level.id);
    if selected || is_next && v.choice.item.is_none() {
        button.insert(crate::scroll::ShowFirst);
    }
    if is_next && !locked {
        button.insert(Calls);
    }
    // The patches of the first rows appear one after the other. The others are not visible yet.
    button.insert(Arrive::new(Way::Swell, 0.10 + 0.035 * (level.number.min(12) as f32)));
    let below = Node {
        position_type: PositionType::Absolute,
        left: px(at.x + (PATCH - path.cell) * 0.5),
        top: px(at.y + PATCH + 3.0),
        width: px(path.cell),
        align_items: AlignItems::Center,
        ..column(0.0)
    };
    p.spawn((below, Pickable::IGNORE)).with_children(|p| {
        if !locked && !level.stars.is_empty() {
            p.spawn((row(1.0), Pickable::IGNORE)).with_children(|p| {
                for (i, one) in level.stars.iter().enumerate() {
                    // The star in the middle is a little lower, like on a badge.
                    let low = if i % 2 == 1 { 3.0 } else { 0.0 };
                    let mut star = p.spawn(star(STARS - 2.0, one.earned, Ground::Dark));
                    star.entry::<Node>().and_modify(move |mut n| n.margin.top = px(low));
                }
            });
        }
        let color = if locked { theme.palette.soft_cream } else { theme.palette.cream };
        let name = level.name.clone();
        p.spawn((
            theme.light_text_in(TextStyle::Small, Weight::Strong, color, name),
            TextLayout { justify: Justify::Center, ..default() },
            Pickable::IGNORE,
        ));
    });
}

fn tag(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let node = Node {
        width: percent(100),
        height: percent(100),
        padding: UiRect { left: px(24), right: px(24), top: px(54), bottom: px(20) },
        ..column(10.0)
    };
    // The string above the eyelet.
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(EDGE + TAG * 0.5 - 2.0),
            top: px(0),
            width: px(4),
            height: px(50),
            ..default()
        },
        BackgroundColor(theme.palette.cream),
        ZIndex(1),
        Arrive::from_right(TAG + EDGE, 0.05),
    ));
    let swing = Arrive::from_right(TAG + EDGE, 0.05);
    let Some(item) = v.choice.item.as_deref().and_then(|id| v.catalog.item(id)) else {
        p.spawn((node, Skin::Tag, swing)).with_children(|p| {
            p.spawn(theme.text(TextStyle::Title, "Select a level"));
            p.spawn(theme.text(TextStyle::Body, "Each patch is one item to make."));
            p.spawn(Node { flex_grow: 1.0, ..default() });
            open(p, v);
        });
        return;
    };
    let groups = groups(v);
    let level = groups.iter().flat_map(|g| &g.levels).find(|level| level.id == item.id);
    p.spawn((node, Skin::Tag, swing)).with_children(|p| {
        // Large text needs more height than the tag has, so all but the button scrolls.
        scroll_column(p, theme, &format!("tag {}", item.id), 10.0, |p| {
            about(p, v, item, level);
        });
        open(p, v);
    });
}

fn about(p: &mut ChildSpawnerCommands, v: &Views, item: &ItemView, level: Option<&LevelView>) {
    let theme = &v.theme;
    let part = |gap| Node { flex_shrink: 0.0, ..column(gap) };
    p.spawn(part(0.0)).with_children(|p| {
        let line = Node {
            justify_content: JustifyContent::SpaceBetween,
            flex_wrap: if v.grow() > 1.3 { FlexWrap::Wrap } else { FlexWrap::NoWrap },
            ..row(10.0)
        };
        p.spawn(line).with_children(|p| {
            p.spawn(Node { flex_shrink: 1.0, ..default() })
                .with_child(theme.text(TextStyle::Title, item.name.clone()));
            if let Some(level) = level.filter(|_| v.stages.levels) {
                p.spawn(Node { flex_shrink: 0.0, ..default() }).with_child(
                    theme.soft_text(TextStyle::Name, format!("Level {}", level.number)),
                );
            }
        });
        if !v.stages.quick {
            let line =
                format!("{} minutes, {} steps, {} tools", item.minutes, item.steps, item.tools);
            p.spawn(theme.text(TextStyle::Body, line));
        }
    });
    if item.picture.is_some() {
        p.spawn(picture(theme, item.picture.as_ref(), percent(100), px(112)))
            .entry::<ImageNode>()
            .and_modify(|mut image| {
                // The middle of the picture, without its upper and lower part.
                image.rect = Some(Rect::new(0.0, 110.0, 508.0, 300.0));
            });
    }
    let Some(level) = level else { return };
    if let Some(started) = level.started {
        p.spawn(part(2.0)).with_children(|p| {
            let done = (started * 100.0).round() as usize;
            let line = format!("Unfinished work: {done}% done");
            p.spawn(theme.text(TextStyle::Name, line));
            let node = Node { width: percent(100), height: px(18), ..default() };
            p.spawn((node, Skin::row(done, 100, 20, Ground::Paper)));
        });
    }
    if level.stars.is_empty() {
        return;
    }
    p.spawn(part(3.0)).with_children(|p| {
        let title = match level.best {
            Some(best) => format!("Your best quality: {best}"),
            None => format!("{} stars to earn", number_word(level.stars.len())),
        };
        p.spawn(theme.text(TextStyle::Name, title));
        for one in &level.stars {
            goal(p, one, Ground::Paper, theme.text(TextStyle::Body, one.goal.clone()));
        }
    });
}

fn number_word(number: usize) -> String {
    match number {
        1 => "One".into(),
        2 => "Two".into(),
        3 => "Three".into(),
        other => other.to_string(),
    }
}

/// A star with its goal in words.
pub(super) fn goal(p: &mut ChildSpawnerCommands, one: &Star, on: Ground, text: impl Bundle) {
    p.spawn(Node { flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
        p.spawn(star(23.0, one.earned, on));
        p.spawn(Node { flex_shrink: 1.0, ..default() }).with_child(text);
    });
}

/// Starts this level, or opens its leathers when the player must select or buy one. Unfinished work
/// continues.
fn open(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let item = v.choice.item.as_deref().and_then(|id| v.catalog.item(id));
    let on_bench =
        v.catalog.on_bench.as_ref().filter(|work| Some(&work.0) == v.choice.item.as_ref());
    let order = v.catalog.order.as_ref().filter(|(id, _)| Some(id) == v.choice.item.as_ref());
    p.spawn(Node { flex_shrink: 0.0, ..column(6.0) }).with_children(|p| {
        if on_bench.is_some() {
            let line = "This item is on the bench. It is not finished.";
            p.spawn(theme.text_in(TextStyle::Body, Weight::Strong, theme.palette.ink, line));
        }
        if let Some((_, line)) = order {
            p.spawn(theme.text(TextStyle::Body, line.clone()));
        }
        let ready = v.choice.check(&v.catalog).ok().filter(|_| v.stages.quick);
        let leather = ready.as_ref().and_then(|(_, leather)| v.catalog.leather(leather));
        if let Some(leather) = leather.filter(|_| on_bench.is_none()) {
            let line = format!("In {}.", leather.name.to_lowercase());
            p.spawn(theme.soft_text(TextStyle::Body, line));
            let mut other = button(p, theme, ButtonLook::Normal, "Change the leather");
            if let Some(item) = item {
                other.insert(Do::ChooseLeather(item.id.clone()));
            }
        }
        let label = match (on_bench, leather) {
            (Some(_), _) => "Continue work",
            (None, Some(_)) => "Make it",
            (None, None) => "Choose the leather",
        };
        let mut open = button(p, theme, ButtonLook::Main, label);
        open.entry::<Node>().and_modify(|mut node| node.min_height = px(56));
        match item {
            Some(item) => open.insert((Do::PickLevel(item.id.clone()), Calls)),
            None => open.insert(bevy::ui::InteractionDisabled),
        };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: Path = Path { columns: 6, cell: 126.0, name: 26.0, heading: 44.0, line: 30.0 };

    #[test]
    fn the_path_goes_right_and_then_back() {
        let x = |index| PATH.patch(index).x;
        assert!(x(0) < x(1) && x(4) < x(5));
        assert_eq!(x(5), x(6), "the next row starts below the last patch");
        assert!(x(6) > x(7));
        assert_eq!(x(0), x(11));
    }

    #[test]
    fn patches_do_not_touch() {
        for a in 0..18 {
            for b in 0..a {
                let distance = PATH.patch(a).distance(PATH.patch(b));
                assert!(distance > PATCH + 20.0, "{a} and {b}: {distance}");
            }
        }
    }

    #[test]
    fn all_patches_are_in_the_group() {
        for count in 1..30 {
            let last = PATH.patch(count - 1);
            assert!(last.y + PATCH + STARS + PATH.name <= PATH.height(count), "{count}");
            assert!(last.x >= TURN && last.x + PATCH <= PATH.width() - TURN);
        }
    }
}
