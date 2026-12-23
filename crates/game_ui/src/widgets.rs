//! Buttons, sliders and other parts that all screens share.
//!
//! Build a screen with `commands.spawn(..).with_children(|p| ..)` and these functions.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::EntityCommands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{
    Button, Slider, SliderPrecision, SliderRange, SliderStep, SliderThumb, SliderValue, TrackClick,
};

use crate::theme::{TextStyle, Theme, Weight};

/// How a button looks.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonLook {
    /// The one main action on a screen.
    Main,
    Normal,
    /// A large area with a picture and text. See `Selected`.
    Card,
}

/// The selected card in a group. It has a thicker line.
#[derive(Component)]
pub struct Selected;

/// A name for a control that stays the same when a screen is built again.
/// The focus goes back to the control with the same key.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct FocusKey(pub String);

/// The text of a button changes colour with the button.
#[derive(Component)]
pub(crate) struct ButtonText;

pub fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}

pub fn row(gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: px(gap), row_gap: px(gap), ..default() }
}

/// A row that continues on the next line when the text is large.
pub fn wrapped_row(gap: f32) -> Node {
    Node { flex_wrap: FlexWrap::Wrap, ..row(gap) }
}

/// A button with one line of text. Add an observer for `Activate` to the result.
pub fn button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    look: ButtonLook,
    label: &str,
) -> EntityCommands<'a> {
    let mut entity = parent.spawn((
        button_base(theme, look, label),
        Node {
            min_height: px(theme.button_height),
            padding: UiRect::axes(px(18), px(8)),
            border: UiRect::all(px(theme.stroke)),
            border_radius: BorderRadius::all(px(theme.radius)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        },
    ));
    entity.with_child((
        theme.text_in(TextStyle::Body, Weight::Strong, theme.palette.ink, label),
        // In a column, a long name continues on the next line.
        TextLayout { justify: Justify::Center, ..default() },
        ButtonText,
        Pickable::IGNORE,
    ));
    entity
}

/// One button for each value of a list. The current one is filled, so colour is not the only sign.
/// `key` makes the focus key different from equal labels in other lists.
pub fn list_choice<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    key: &str,
    label: &str,
    current: bool,
) -> EntityCommands<'a> {
    let look = if current { ButtonLook::Main } else { ButtonLook::Normal };
    let mut entity = button(parent, theme, look, label);
    entity.insert(FocusKey(format!("{key} {label}")));
    if current {
        entity.insert(Selected);
    }
    entity
}

/// A square of one colour. The current one has a thicker line. `label` is the name of the colour,
/// for a screen reader. Show the name of the current colour near the squares.
pub fn color_choice<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    key: &str,
    label: &str,
    color: Color,
    current: bool,
) -> EntityCommands<'a> {
    let node = Node {
        width: px(theme.button_height),
        height: px(theme.button_height),
        flex_shrink: 0.0,
        padding: UiRect::all(px(5)),
        ..default()
    };
    let mut entity = card(parent, theme, label, current, node, |p| {
        p.spawn((
            Node { width: percent(100), height: percent(100), ..default() },
            BackgroundColor(color),
            Pickable::IGNORE,
        ));
    });
    entity.insert(FocusKey(format!("{key} {label}")));
    entity
}

/// A button with your own content. `node` gives its layout. `label` is for a screen reader.
pub fn card<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    label: &str,
    selected: bool,
    node: Node,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) -> EntityCommands<'a> {
    let mut entity = parent.spawn((
        button_base(theme, ButtonLook::Card, label),
        Node {
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(theme.radius)),
            ..node
        },
    ));
    if selected {
        entity.insert(Selected);
    }
    entity.with_children(content);
    entity
}

fn button_base(theme: &Theme, look: ButtonLook, label: &str) -> impl Bundle + use<> {
    (
        Button,
        look,
        Hovered::default(),
        TabIndex(0),
        FocusKey(label.into()),
        AccessibleLabel::new(label),
        BackgroundColor(theme.palette.sheet),
        BorderColor::all(theme.palette.ink),
        Outline { width: px(3), offset: px(2), color: Color::NONE },
    )
}

/// A picture, or an empty frame when there is no picture.
pub fn picture(
    theme: &Theme,
    image: Option<&Handle<Image>>,
    width: Val,
    height: Val,
) -> impl Bundle {
    (
        Node { width, height, flex_shrink: 0.0, ..default() },
        ImageNode {
            image: image.cloned().unwrap_or_default(),
            color: if image.is_some() { Color::WHITE } else { theme.palette.hover },
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// A bar that shows a value from 0 to 100. Put the number beside it.
pub fn bar(parent: &mut ChildSpawnerCommands, theme: &Theme, value: u8, marked: bool) {
    let color = if marked { theme.palette.mark } else { theme.palette.ink };
    parent
        .spawn((
            Node { width: percent(100), height: px(9), border: UiRect::all(px(1.5)), ..default() },
            BorderColor::all(theme.palette.ink),
        ))
        .with_child((
            Node { width: percent(value.min(100)), height: percent(100), ..default() },
            BackgroundColor(color),
        ));
}

/// A red disc with a number. The same number is on the leather and in the text.
/// 0 is the good part: a white disc with a dark dot.
pub fn number<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    value: usize,
) -> EntityCommands<'a> {
    let palette = &theme.palette;
    let (line, fill) =
        if value == 0 { (palette.ink, palette.sheet) } else { (palette.sheet, palette.mark) };
    let mut entity = parent.spawn((
        Node {
            width: px(NUMBER_PX),
            height: px(NUMBER_PX),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(1.5)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BorderColor::all(line),
        BackgroundColor(fill),
        Pickable::IGNORE,
    ));
    if value == 0 {
        let dot = px(NUMBER_PX * 0.38);
        entity.with_child((
            Node { width: dot, height: dot, border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(line),
            Pickable::IGNORE,
        ));
        return entity;
    }
    let (text, mut font, color) =
        theme.text_in(TextStyle::Small, Weight::Bold, theme.palette.sheet, value.to_string());
    // The disc does not grow with the text size.
    font.font_size = FontSize::Px(14.0);
    entity.with_child((text, font, color, Pickable::IGNORE));
    entity
}

pub const NUMBER_PX: f32 = 26.0;

/// The filled part of a slider.
#[derive(Component)]
pub(crate) struct SliderFill;

pub(crate) const THUMB_PX: f32 = 22.0;

/// A slider. Observe `ValueChange<f32>` on the result, and insert a new `SliderValue` there.
/// `label` is for a screen reader and for the focus.
pub fn slider<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    label: &str,
    value: f32,
    range: (f32, f32),
    step: f32,
) -> EntityCommands<'a> {
    let range = SliderRange::new(range.0, range.1);
    let decimals = if step >= 1.0 { 0 } else { (-step.log10()).ceil() as i32 };
    let mut entity = parent.spawn((
        Slider { track_click: TrackClick::Snap, ..default() },
        SliderValue(range.clamp(value)),
        range,
        SliderStep(step),
        SliderPrecision(decimals),
        Hovered::default(),
        TabIndex(0),
        FocusKey(label.into()),
        AccessibleLabel::new(label),
        Node {
            width: percent(100),
            height: px(theme.button_height),
            align_items: AlignItems::Center,
            ..default()
        },
        Outline { width: px(3), offset: px(2), color: Color::NONE },
    ));
    entity.with_children(|p| {
        p.spawn((
            Node { width: percent(100), height: px(6), border: UiRect::all(px(1.5)), ..default() },
            BorderColor::all(theme.palette.ink),
            Pickable::IGNORE,
        ))
        .with_child((
            SliderFill,
            Node { height: percent(100), ..default() },
            BackgroundColor(theme.palette.ink),
        ));
        // The thumb moves inside a lane that is shorter than the track by one thumb.
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(THUMB_PX),
                height: px(THUMB_PX),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_child((
            SliderThumb,
            Node {
                position_type: PositionType::Absolute,
                width: px(THUMB_PX),
                height: px(THUMB_PX),
                border: UiRect::all(px(theme.stroke)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BackgroundColor(theme.palette.sheet),
            BorderColor::all(theme.palette.ink),
        ));
    });
    entity
}

type SliderPart = Or<(With<SliderThumb>, With<SliderFill>)>;

pub(crate) fn move_slider_parts(
    sliders: Query<(Entity, &SliderValue, &SliderRange), Changed<SliderValue>>,
    children: Query<&Children>,
    mut parts: Query<(&mut Node, Has<SliderThumb>), SliderPart>,
) {
    for (entity, value, range) in &sliders {
        let place = percent(range.thumb_position(value.0) * 100.0);
        for child in children.iter_descendants(entity) {
            if let Ok((mut node, thumb)) = parts.get_mut(child) {
                if thumb { node.left = place } else { node.width = place }
            }
        }
    }
}

type ButtonState<'a> = (
    &'a ButtonLook,
    &'a Hovered,
    Has<Pressed>,
    Has<Selected>,
    Has<InteractionDisabled>,
    &'a mut BackgroundColor,
    &'a mut BorderColor,
    &'a mut Node,
    &'a Children,
);

pub(crate) fn paint_buttons(
    theme: Res<Theme>,
    mut buttons: Query<ButtonState, With<Button>>,
    mut texts: Query<&mut TextColor, With<ButtonText>>,
) {
    let p = &theme.palette;
    for (look, hovered, pressed, selected, disabled, mut back, mut line, mut node, children) in
        &mut buttons
    {
        let active = !disabled && (hovered.get() || pressed);
        let (back_color, text) = match look {
            _ if disabled => (p.sheet, p.soft_ink),
            ButtonLook::Main if active => (p.soft_ink, p.sheet),
            ButtonLook::Main => (p.ink, p.sheet),
            _ if active => (p.hover, p.ink),
            _ => (p.sheet, p.ink),
        };
        back.set_if_neq(BackgroundColor(back_color));
        line.set_if_neq(BorderColor::all(if disabled { p.line } else { p.ink }));
        if *look == ButtonLook::Card {
            // The padding becomes smaller by the same amount, so the content does not move.
            let border = if selected { 3.0 } else { 1.0 };
            if let Val::Px(old) = node.border.left
                && old != border
            {
                node.border = UiRect::all(px(border));
                let padding = &mut node.padding;
                for side in
                    [&mut padding.left, &mut padding.right, &mut padding.top, &mut padding.bottom]
                {
                    if let Val::Px(side) = side {
                        *side += old - border;
                    }
                }
            }
        }
        for child in children {
            if let Ok(mut color) = texts.get_mut(*child) {
                color.set_if_neq(TextColor(text));
            }
        }
    }
}

/// Shows a line around the control with the focus, but only for a player who uses the keyboard.
pub(crate) fn paint_focus(
    theme: Res<Theme>,
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    mut outlines: Query<(Entity, &mut Outline), With<FocusKey>>,
) {
    for (entity, mut outline) in &mut outlines {
        let on = visible.0 && focus.get() == Some(entity);
        let color = if on { theme.palette.mark } else { Color::NONE };
        if outline.color != color {
            outline.color = color;
        }
    }
}
