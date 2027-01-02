//! Buttons, sliders and other parts that all screens share.
//!
//! Build a screen with `commands.spawn(..).with_children(|p| ..)` and these functions.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::EntityCommands;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed, UiTransform, Val2};
use bevy::ui_widgets::{
    Button, Slider, SliderPrecision, SliderRange, SliderStep, SliderThumb, SliderValue, TrackClick,
};
use bevy::window::{CursorIcon, PrimaryWindow, SystemCursorIcon};

use crate::lively::halo_style;
use crate::reveal::{Purse, PurseCoin, PurseText, coins_text};
use crate::skin::{Ground, Hide, Light, Skin};
use crate::theme::{BLACK, TextStyle, Theme, Weight};
use crate::view::Face;

/// How a button looks.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonLook {
    /// The one main action on a screen: red leather with stitches.
    Main,
    /// Tan leather.
    Normal,
    /// The current value in a list: dark leather with stitches.
    Chosen,
    /// A paper card with a picture and text. See `Selected`.
    Card,
    /// A piece of tan leather with your own content, for example a level.
    Patch,
    /// The place of a patch that is not there yet, for example a locked level.
    Hole,
    /// A place on tan leather. Only the mouse makes it visible.
    Pocket,
    /// The pocket of the tool in the hand.
    InHand,
}

/// The selected card in a group. It has a coloured line.
#[derive(Component)]
pub struct Selected;

/// A name for a control that stays the same when a screen is built again.
/// The focus goes back to the control with the same key.
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct FocusKey(pub String);

/// The text of a button changes colour with the button.
#[derive(Component)]
pub(crate) struct ButtonText;

/// A soft shadow. `height` is the distance from the thing below, in px.
pub fn shadow(height: f32) -> BoxShadow {
    let style = |alpha: f32, y: f32, blur: f32| ShadowStyle {
        color: BLACK.with_alpha(alpha),
        x_offset: px(0),
        y_offset: px(y),
        spread_radius: px(0),
        blur_radius: px(blur),
    };
    BoxShadow(vec![style(0.50, height, height * 2.2), style(0.55, 1.5, 3.0)])
}

/// A large piece of dark leather with a seam. Use `Theme::light_text` on it.
pub fn dark_panel(node: Node) -> impl Bundle {
    let border_radius = if node.border_radius == BorderRadius::DEFAULT {
        BorderRadius::all(px(24))
    } else {
        node.border_radius
    };
    (Node { border_radius, ..node }, Skin::sewn(Hide::Dark, 11), shadow(10.0))
}

/// A sheet of paper. Use `Theme::text` on it.
pub fn paper_sheet(node: Node) -> impl Bundle {
    let border_radius = if node.border_radius == BorderRadius::DEFAULT {
        BorderRadius::all(px(6))
    } else {
        node.border_radius
    };
    (Node { border_radius, ..node }, Skin::PAPER, shadow(6.0))
}

/// A brass rivet in a corner of its parent. `left` and `top` are the free distances.
pub fn rivet(left: Val, right: Val, top: Val, bottom: Val) -> impl Bundle {
    let node = Node {
        position_type: PositionType::Absolute,
        left,
        right,
        top,
        bottom,
        width: px(12),
        height: px(12),
        border_radius: BorderRadius::MAX,
        ..default()
    };
    (node, Skin::Rivet, shadow(1.0), Pickable::IGNORE)
}

/// One star. Put the goal in words beside it.
pub fn star(size: f32, earned: bool, on: Ground) -> impl Bundle {
    let node = Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() };
    (node, Skin::Star { earned, on }, Pickable::IGNORE)
}

/// The purse on dark leather: a coin and the number of coins. The number follows the coins of the
/// player by itself, and coins fly to it. See `reveal::Purse`.
pub fn coins(parent: &mut ChildSpawnerCommands, theme: &Theme, purse: &Purse) {
    let node = Node { flex_shrink: 0.0, margin: UiRect::left(px(14)), ..row(9.0) };
    parent.spawn(node).with_children(|p| {
        p.spawn((coin(26.0), PurseCoin));
        let text = theme.light_text(TextStyle::Heading, coins_text(purse.shown()));
        p.spawn((text, PurseText));
    });
}

pub fn coin(size: f32) -> impl Bundle {
    let node = Node {
        width: px(size),
        height: px(size),
        border_radius: BorderRadius::MAX,
        flex_shrink: 0.0,
        ..default()
    };
    (node, Skin::Coin, shadow(2.0), Pickable::IGNORE)
}

/// The face of a customer in a round brass frame.
pub fn face(face: Option<&Face>, happy: bool, size: f32) -> impl Bundle {
    let node = Node {
        width: px(size),
        height: px(size),
        border: UiRect::all(px((size * 0.035).max(2.0))),
        border_radius: BorderRadius::MAX,
        flex_shrink: 0.0,
        ..default()
    };
    let color = if face.is_some() { Color::WHITE } else { crate::theme::TAN };
    let image = face.map(|face| face.image.clone()).unwrap_or_default();
    let mut image = ImageNode { image, color, ..default() };
    image.rect = face.map(|face| face.rect(happy));
    (node, image, BorderColor::all(crate::theme::GOLD), shadow(2.0), Pickable::IGNORE)
}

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
        button_base(look, label),
        Node {
            min_height: px(theme.button_height),
            padding: UiRect::axes(px(20), px(8)),
            border_radius: BorderRadius::all(px(11)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.0,
            ..default()
        },
    ));
    entity.with_child((
        theme.text_in(TextStyle::Name, Weight::Bold, text_color(theme, look, false), label),
        // In a column, a long name continues on the next line.
        TextLayout { justify: Justify::Center, ..default() },
        ButtonText,
        Pickable::IGNORE,
    ));
    entity
}

/// The picture on a round button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// Three lines.
    Menu,
    /// A question mark.
    Question,
}

/// The diameter of a round button.
pub const ICON_PX: f32 = 54.0;

/// A round button with a picture. Its name shows at the left while the mouse is on it.
pub fn icon_button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    look: ButtonLook,
    icon: Icon,
    label: &str,
) -> EntityCommands<'a> {
    let node = Node {
        width: px(ICON_PX),
        height: px(ICON_PX),
        flex_shrink: 0.0,
        border_radius: BorderRadius::MAX,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    let color = text_color(theme, look, false);
    own_button(parent, look, label, false, node, |p| {
        match icon {
            Icon::Menu => {
                p.spawn((column(5.0), Pickable::IGNORE)).with_children(|p| {
                    for _ in 0..3 {
                        let line = Node {
                            width: px(24),
                            height: px(4),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        };
                        p.spawn((line, BackgroundColor(color), Pickable::IGNORE));
                    }
                });
            }
            Icon::Question => {
                let (text, mut font, color) =
                    theme.text_in(TextStyle::Title, Weight::Bold, color, "?");
                // The button does not grow with the text size.
                font.font_size = FontSize::Px(28.0);
                p.spawn((text, font, color, ButtonText, Pickable::IGNORE));
            }
        }
        let name = Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            right: px(ICON_PX + 8.0),
            padding: UiRect::axes(px(14), px(5)),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        };
        let layout = TextLayout { linebreak: LineBreak::NoWrap, ..default() };
        p.spawn((name, BackgroundColor(BLACK.with_alpha(0.82)), OnMouse, Pickable::IGNORE))
            .with_child((theme.light_text(TextStyle::Name, label), layout, Pickable::IGNORE));
    })
}

/// One button for each value of a list. The current one has stitches, so colour is not the only sign.
/// `key` makes the focus key different from equal labels in other lists.
pub fn list_choice<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    key: &str,
    label: &str,
    current: bool,
) -> EntityCommands<'a> {
    let look = if current { ButtonLook::Chosen } else { ButtonLook::Normal };
    let mut entity = button(parent, theme, look, label);
    entity.insert(FocusKey(format!("{key} {label}")));
    if current {
        entity.insert(Selected);
    }
    entity
}

/// A square of one colour. The current one has a red line. `label` is the name of the colour,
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
        padding: UiRect::all(px(6)),
        ..default()
    };
    let mut entity = card(parent, theme, label, current, node, |p| {
        p.spawn((
            Node {
                width: percent(100),
                height: percent(100),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(color),
            Pickable::IGNORE,
        ));
    });
    entity.insert(FocusKey(format!("{key} {label}")));
    entity
}

/// A paper card with your own content. `node` gives its layout. `label` is for a screen reader.
pub fn card<'a>(
    parent: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    label: &str,
    selected: bool,
    node: Node,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) -> EntityCommands<'a> {
    let node = Node { border_radius: BorderRadius::all(px(theme.radius)), ..node };
    own_button(parent, ButtonLook::Card, label, selected, node, content)
}

/// A button with your own content and shape.
pub fn own_button<'a>(
    parent: &'a mut ChildSpawnerCommands,
    look: ButtonLook,
    label: &str,
    selected: bool,
    node: Node,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) -> EntityCommands<'a> {
    let mut entity = parent.spawn((button_base(look, label), node));
    if matches!(look, ButtonLook::Pocket | ButtonLook::Hole) {
        entity.remove::<BoxShadow>();
    }
    if selected {
        entity.insert(Selected);
    }
    entity.with_children(content);
    entity
}

fn button_base(look: ButtonLook, label: &str) -> impl Bundle + use<> {
    let mut shadow = shadow(4.0);
    // `lively` changes the last one.
    shadow.0.push(halo_style(0.0));
    (
        Button,
        look,
        skin_of(look, Light::Rest, false),
        shadow,
        Hovered::default(),
        TabIndex(0),
        FocusKey(label.into()),
        AccessibleLabel::new(label),
        Outline { width: px(3), offset: px(3), color: Color::NONE },
    )
}

fn skin_of(look: ButtonLook, light: Light, selected: bool) -> Skin {
    match look {
        ButtonLook::Main => Skin::sewn(Hide::Red, 6),
        ButtonLook::Chosen => Skin::sewn(Hide::Dark, 5),
        ButtonLook::Pocket if light == Light::Rest => Skin::Bare,
        ButtonLook::Normal | ButtonLook::Pocket => Skin::leather(Hide::Tan),
        ButtonLook::Patch => Skin::sewn(Hide::Tan, 5),
        ButtonLook::InHand => Skin::leather(Hide::Red),
        ButtonLook::Card => Skin::PAPER,
        ButtonLook::Hole => Skin::Socket { on: Ground::Dark },
    }
    .in_light(light)
    .select(selected && matches!(look, ButtonLook::Card | ButtonLook::Patch))
}

fn text_color(theme: &Theme, look: ButtonLook, disabled: bool) -> Color {
    let p = &theme.palette;
    match look {
        ButtonLook::Main | ButtonLook::Chosen | ButtonLook::InHand => p.cream,
        _ if disabled => p.ink.with_alpha(0.75),
        _ => p.ink,
    }
}

/// A picture, or an empty place when there is no picture.
pub fn picture(
    theme: &Theme,
    image: Option<&Handle<Image>>,
    width: Val,
    height: Val,
) -> impl Bundle {
    (
        Node {
            width,
            height,
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(px(theme.radius - 2.0)),
            ..default()
        },
        ImageNode {
            image: image.cloned().unwrap_or_default(),
            color: if image.is_some() { Color::WHITE } else { theme.palette.hover },
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// A row of 20 stitches that shows a value from 0 to 100. Put the number beside it.
/// `weak` marks the part to practise.
pub fn bar(parent: &mut ChildSpawnerCommands, on: Ground, value: u8, weak: bool) {
    let row = match Skin::row(value.into(), 100, 20, on) {
        Skin::Row { all, done, on, .. } => Skin::Row { all, done, on, weak },
        other => other,
    };
    let node =
        Node { flex_grow: 1.0, min_width: px(120), height: px(18), flex_shrink: 0.0, ..default() };
    parent.spawn((node, row, Pickable::IGNORE));
}

/// A red disc with a number. The same number is on the leather and in the text.
/// 0 is the good part: a light disc with a dark dot.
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

pub(crate) const THUMB_PX: f32 = 24.0;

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
            Node {
                width: percent(100),
                height: px(10),
                padding: UiRect::all(px(2)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            Skin::Socket { on: Ground::Paper },
            Pickable::IGNORE,
        ))
        .with_child((
            SliderFill,
            Node { height: percent(100), border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(theme.palette.mark),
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
                border_radius: BorderRadius::MAX,
                ..default()
            },
            Skin::Rivet,
            shadow(2.0),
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
    &'a mut Skin,
    &'a mut UiTransform,
    &'a Children,
);

pub(crate) fn paint_buttons(
    theme: Res<Theme>,
    mut buttons: Query<ButtonState, With<Button>>,
    mut texts: Query<&mut TextColor, With<ButtonText>>,
) {
    for (look, hovered, pressed, selected, disabled, mut skin, mut place, children) in &mut buttons
    {
        let light = match () {
            () if disabled => Light::Off,
            () if pressed => Light::Pressed,
            () if hovered.get() => Light::Lit,
            () => Light::Rest,
        };
        skin.set_if_neq(skin_of(*look, light, selected));
        // The leather goes down below the finger.
        let down = if light == Light::Pressed { 2.5 } else { 0.0 };
        let wanted = Val2::px(0.0, down);
        if place.translation != wanted {
            place.translation = wanted;
        }
        for child in children {
            if let Ok(mut color) = texts.get_mut(*child) {
                color.set_if_neq(TextColor(text_color(&theme, *look, disabled)));
            }
        }
    }
}

/// A text in a button that shows only while the mouse or the keyboard focus is on the button.
#[derive(Component)]
pub(crate) struct OnMouse;

pub(crate) fn show_on_mouse(
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    buttons: Query<&Hovered, With<Button>>,
    mut texts: Query<(&ChildOf, &mut Node), With<OnMouse>>,
) {
    for (parent, mut node) in &mut texts {
        let has_focus = visible.0 && focus.get() == Some(parent.parent());
        let on = has_focus || buttons.get(parent.parent()).is_ok_and(Hovered::get);
        let wanted = if on { Display::Flex } else { Display::None };
        if node.display != wanted {
            node.display = wanted;
        }
    }
}

/// The mouse is a hand on each button that the player can click.
pub(crate) fn show_hand(
    buttons: Query<&Hovered, (With<Button>, Without<InteractionDisabled>)>,
    mut windows: Query<(Entity, Option<&mut CursorIcon>), With<PrimaryWindow>>,
    mut commands: Commands,
) {
    let Ok((window, icon)) = windows.single_mut() else { return };
    let is_on = buttons.iter().any(Hovered::get);
    let wanted = if is_on { SystemCursorIcon::Pointer } else { SystemCursorIcon::Default };
    match icon {
        Some(mut icon) => _ = icon.set_if_neq(wanted.into()),
        None => _ = commands.entity(window).insert(CursorIcon::from(wanted)),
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
        let color = if on { theme.palette.gold } else { Color::NONE };
        if outline.color != color {
            outline.color = color;
        }
    }
}
