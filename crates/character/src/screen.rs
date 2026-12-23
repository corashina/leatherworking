//! The screen where the player makes the character.
//!
//! 1. Add `CharacterScreenPlugin` after `game_ui::GameUiPlugin`.
//! 2. Put the saved `Look` into `PlayerLook`. Save `PlayerLook` when it changes.
//! 3. The screen opens with `Screens::go(Place::Character)`.
//! 4. While it is open, it has its own camera, and the other cameras of the window stop.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, SliderValue, ValueChange};
use game_ui::screens::{EDGE, place_buttons};
use game_ui::scroll::scroll_column;
use game_ui::view::Stages;
use game_ui::widgets::{
    ButtonLook, FocusKey, button, color_choice, column, dark_panel, list_choice, paper_sheet,
    slider, wrapped_row,
};
use game_ui::{GameUiSet, Place, ScreenRoot, TextStyle, Theme};

use crate::draw::CharacterPlugin;
use crate::look::*;
use crate::stage::{self, Focus, StageView};
use crate::worn::{PLACES, Wardrobe, place_of};

/// The width of the panel on the right.
pub(crate) const PANEL_PX: f32 = 464.0;
/// A part of the screen that covers the character. The camera leaves space for it.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cover {
    Top,
    Bottom,
}

/// The character of the player.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct PlayerLook(pub Look);

pub struct CharacterScreenPlugin;

impl Plugin for CharacterScreenPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<CharacterPlugin>() {
            app.add_plugins(CharacterPlugin);
        }
        app.init_resource::<PlayerLook>()
            .init_resource::<Page>()
            .init_resource::<StageView>()
            .init_resource::<Wardrobe>()
            .add_systems(
                Update,
                (
                    build,
                    move_turn_slider,
                    stage::stop_other_cameras,
                    stage::open_and_close,
                    stage::mouse,
                    stage::follow_look,
                    stage::place_camera,
                )
                    .chain()
                    .after(GameUiSet),
            );
        app.world_mut().resource_mut::<Stages>().character = true;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Body,
    Head,
    Eyes,
    Nose,
    Mouth,
    Ears,
    Hair,
    Colors,
    Clothes,
    Leather,
}

impl Tab {
    const ALL: [(Self, &'static str); 10] = [
        (Self::Body, "Body"),
        (Self::Head, "Head"),
        (Self::Eyes, "Eyes"),
        (Self::Nose, "Nose"),
        (Self::Mouth, "Mouth"),
        (Self::Ears, "Ears"),
        (Self::Hair, "Hair"),
        (Self::Colors, "Colours"),
        (Self::Clothes, "Clothes"),
        (Self::Leather, "Leather"),
    ];

    fn sliders(self) -> Option<Group> {
        match self {
            Self::Body => Some(Group::Body),
            Self::Head => Some(Group::Head),
            Self::Eyes => Some(Group::Eyes),
            Self::Nose => Some(Group::Nose),
            Self::Mouth => Some(Group::Mouth),
            Self::Ears => Some(Group::Ears),
            Self::Hair | Self::Colors | Self::Clothes | Self::Leather => None,
        }
    }

    fn focus(self) -> Focus {
        match self {
            Self::Body | Self::Clothes | Self::Leather => Focus::Body,
            _ => Focus::Head,
        }
    }
}

/// The open tab. The controls are built again when this changes.
/// A slider does not change it, so the slider stays while the player moves it.
#[derive(Resource, Default)]
struct Page(Tab);

#[derive(Component)]
struct TurnSlider;

#[expect(clippy::too_many_arguments, reason = "the screen shows values from many resources")]
fn build(
    mut commands: Commands,
    page: Res<Page>,
    look: Res<PlayerLook>,
    wardrobe: Res<Wardrobe>,
    theme: Res<Theme>,
    stages: Res<Stages>,
    view: Res<StageView>,
    roots: Query<(Entity, Ref<ScreenRoot>)>,
) {
    let here = |r: &ScreenRoot| *r == ScreenRoot::Place(Place::Character);
    let Some((root, state)) = roots.iter().find(|(_, r)| here(r)) else { return };
    let new_items = page.0 == Tab::Leather && wardrobe.is_changed();
    if !(state.is_added() || page.is_changed() || new_items) {
        return;
    }
    commands.entity(root).despawn_children().with_children(|p| {
        let top = Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            right: px(PANEL_PX),
            ..default()
        };
        p.spawn((top, Cover::Top, Pickable::IGNORE))
            .with_children(|p| place_buttons(p, &theme, &stages, Place::Character));
        let bottom = Node {
            position_type: PositionType::Absolute,
            left: px(EDGE),
            right: px(PANEL_PX + EDGE),
            bottom: px(EDGE),
            padding: UiRect::axes(px(26), px(18)),
            ..column(theme.gap * 0.5)
        };
        p.spawn((paper_sheet(bottom), Cover::Bottom))
            .with_children(|p| poses(p, &theme, look.0.pose, view.turn));
        let side = Node {
            position_type: PositionType::Absolute,
            right: px(EDGE),
            top: px(EDGE),
            bottom: px(EDGE),
            width: px(PANEL_PX - EDGE),
            padding: UiRect::axes(px(28), px(26)),
            ..column(theme.gap)
        };
        p.spawn(dark_panel(side)).with_children(|p| {
            p.spawn(theme.light_text(TextStyle::Title, "Character"));
            p.spawn(Node { flex_shrink: 0.0, ..wrapped_row(theme.gap * 0.5) }).with_children(|p| {
                for (tab, name) in Tab::ALL {
                    list_choice(p, &theme, "tab", name, tab == page.0).observe(
                        move |_: On<Activate>,
                              mut page: ResMut<Page>,
                              mut view: ResMut<StageView>| {
                            page.0 = tab;
                            view.look_at(tab.focus());
                        },
                    );
                }
            });
            let sheet = Node {
                min_height: px(0),
                flex_grow: 1.0,
                flex_basis: px(0),
                padding: UiRect::axes(px(20), px(18)),
                ..column(0.0)
            };
            p.spawn(paper_sheet(sheet)).with_children(|p| {
                scroll_column(p, &theme, &format!("character {:?}", page.0), theme.gap, |p| {
                    match page.0 {
                        Tab::Hair => hair(p, &theme, &look.0),
                        Tab::Colors => colors(p, &theme, &look.0.colors),
                        Tab::Clothes => clothes(p, &theme, &look.0.outfit),
                        Tab::Leather => leather(p, &theme, &look.0, &wardrobe),
                        tab => shapes(p, &theme, &look.0.values, tab),
                    }
                });
            });
        });
    });
}

fn poses(p: &mut ChildSpawnerCommands, theme: &Theme, now: Pose, turn: f32) {
    p.spawn(wrapped_row(theme.gap * 0.5)).with_children(|p| {
        for &pose in Pose::ALL {
            choice(p, theme, "pose", pose.label(), pose == now, move |look| look.pose = pose);
        }
    });
    line(p, theme, "Turn", 12.0, |p| {
        slider(p, theme, "Turn", turn.to_degrees(), (-180.0, 180.0), 5.0)
            .insert(TurnSlider)
            .observe(|change: On<ValueChange<f32>>, mut view: ResMut<StageView>| {
                view.turn = change.value.to_radians();
            });
    });
}

/// The mouse can turn the character too.
fn move_turn_slider(
    mut commands: Commands,
    view: Res<StageView>,
    sliders: Query<(Entity, &SliderValue), With<TurnSlider>>,
) {
    for (entity, value) in &sliders {
        let new = view.turn.to_degrees();
        if (value.0 - new).abs() > 0.1 {
            commands.entity(entity).insert(SliderValue(new));
        }
    }
}

/// Percent of the line.
const NAME_WIDTH: f32 = 36.0;

/// A name on the left and a slider on the right.
fn line(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    name: &str,
    name_width: f32,
    control: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let row = Node {
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        width: percent(100),
        ..default()
    };
    p.spawn(row).with_children(|p| {
        p.spawn((
            theme.text(TextStyle::Body, name),
            Node { width: percent(name_width), flex_shrink: 0.0, ..default() },
        ));
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), ..default() }).with_children(control);
    });
}

fn shapes(p: &mut ChildSpawnerCommands, theme: &Theme, values: &Values, tab: Tab) {
    let Some(group) = tab.sliders() else { return };
    p.spawn(Node { flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
        for s in SLIDERS.iter().filter(|s| s.group == group) {
            line(p, theme, s.label, NAME_WIDTH, |p| {
                let label = format!("{group:?}: {}", s.label);
                slider(p, theme, &label, values.get(s), (s.low, s.high), 0.05)
                    .insert(FocusKey(s.id.into()))
                    .observe(
                        |change: On<ValueChange<f32>>,
                         mut commands: Commands,
                         mut look: ResMut<PlayerLook>| {
                            commands.entity(change.source).insert(SliderValue(change.value));
                            look.0.values.set(s.id, change.value);
                        },
                    );
            });
        }
    });
    p.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|p| {
        button(p, theme, ButtonLook::Normal, "Use the start values").observe(
            move |_: On<Activate>, mut look: ResMut<PlayerLook>, mut page: ResMut<Page>| {
                look.0.values.reset(group);
                page.set_changed();
            },
        );
    });
}

/// One value of a list.
fn choice(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    key: &str,
    label: &str,
    current: bool,
    change: impl Fn(&mut Look) + Send + Sync + 'static,
) {
    list_choice(p, theme, key, label, current).observe(
        move |_: On<Activate>, mut look: ResMut<PlayerLook>, mut page: ResMut<Page>| {
            change(&mut look.0);
            page.set_changed();
        },
    );
}

fn list(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    name: &str,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    p.spawn(Node { flex_shrink: 0.0, ..column(theme.gap * 0.5) }).with_children(|p| {
        p.spawn(theme.text(TextStyle::Name, name));
        p.spawn(wrapped_row(theme.gap * 0.5)).with_children(content);
    });
}

type Palette = &'static [(&'static str, Rgb)];

const SKIN: Palette = &[
    ("porcelain", [240, 204, 184]),
    ("ivory", [230, 188, 160]),
    ("beige", [214, 164, 134]),
    ("sand", [202, 152, 114]),
    ("honey", [186, 134, 96]),
    ("olive", [166, 122, 86]),
    ("bronze", [150, 102, 70]),
    ("chestnut", [128, 84, 60]),
    ("brown", [104, 66, 46]),
    ("umber", [82, 52, 38]),
    ("ebony", [60, 40, 32]),
];
const EYES: Palette = &[
    ("dark brown", [62, 40, 26]),
    ("brown", [104, 74, 46]),
    ("hazel", [128, 104, 58]),
    ("amber", [160, 110, 48]),
    ("green", [92, 122, 82]),
    ("grey", [122, 132, 136]),
    ("blue", [86, 124, 158]),
    ("light blue", [138, 172, 194]),
];
const HAIR: Palette = &[
    ("black", [26, 22, 22]),
    ("dark brown", [58, 38, 28]),
    ("brown", [90, 58, 40]),
    ("light brown", [128, 90, 60]),
    ("dark blond", [160, 124, 80]),
    ("blond", [206, 172, 114]),
    ("copper", [158, 78, 42]),
    ("red", [124, 44, 30]),
    ("grey", [142, 142, 140]),
    ("white", [222, 220, 214]),
    ("rose", [196, 118, 132]),
    ("blue", [58, 84, 124]),
];
const LIPS: Palette = &[
    ("red", [172, 62, 66]),
    ("dark red", [112, 28, 38]),
    ("coral", [208, 96, 80]),
    ("rose", [198, 104, 116]),
    ("berry", [132, 48, 84]),
    ("nude", [178, 120, 100]),
    ("brown", [118, 70, 56]),
];
const SHADOWS: Palette = &[
    ("rust", [128, 84, 78]),
    ("sand", [176, 142, 112]),
    ("grey", [92, 90, 94]),
    ("plum", [110, 68, 96]),
    ("green", [84, 108, 86]),
    ("blue", [76, 98, 130]),
];
const FABRICS: Palette = &[
    ("cream", [222, 214, 198]),
    ("white", [236, 236, 232]),
    ("grey", [136, 138, 138]),
    ("charcoal", [58, 60, 64]),
    ("black", [30, 30, 32]),
    ("denim", [62, 78, 104]),
    ("sky blue", [138, 168, 190]),
    ("sage", [122, 140, 112]),
    ("forest green", [50, 78, 58]),
    ("mustard", [196, 150, 60]),
    ("terracotta", [174, 88, 62]),
    ("wine", [112, 40, 50]),
    ("rose", [206, 150, 148]),
    ("brown", [104, 76, 56]),
];
/// The start colour of the shoes is a little lighter than cream.
const SHOES: Palette = &[
    ("off-white", [232, 228, 218]),
    ("grey", [136, 138, 138]),
    ("charcoal", [58, 60, 64]),
    ("black", [30, 30, 32]),
    ("denim", [62, 78, 104]),
    ("forest green", [50, 78, 58]),
    ("mustard", [196, 150, 60]),
    ("terracotta", [174, 88, 62]),
    ("wine", [112, 40, 50]),
    ("brown", [104, 76, 56]),
];

fn palette(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    name: &str,
    colors: Palette,
    now: Rgb,
    set: fn(&mut Look, Rgb),
) {
    let title = match colors.iter().find(|(_, c)| *c == now) {
        Some((color, _)) => format!("{name}: {color}"),
        None => name.into(),
    };
    list(p, theme, &title, |p| {
        for &(label, rgb) in colors {
            let color = Color::srgb_u8(rgb[0], rgb[1], rgb[2]);
            color_choice(p, theme, name, label, color, rgb == now).observe(
                move |_: On<Activate>, mut look: ResMut<PlayerLook>, mut page: ResMut<Page>| {
                    set(&mut look.0, rgb);
                    page.set_changed();
                },
            );
        }
    });
}

fn amount(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    name: &str,
    now: f32,
    set: fn(&mut Colors, f32),
) {
    line(p, theme, name, NAME_WIDTH, |p| {
        slider(p, theme, name, now, (0.0, 1.0), 0.05).observe(
            move |change: On<ValueChange<f32>>,
                  mut commands: Commands,
                  mut look: ResMut<PlayerLook>| {
                commands.entity(change.source).insert(SliderValue(change.value));
                set(&mut look.0.colors, change.value);
            },
        );
    });
}

/// The player selects a makeup colour and wants to see it.
fn make_visible(amount: &mut f32) {
    if *amount == 0.0 {
        *amount = 0.6;
    }
}

fn hair(p: &mut ChildSpawnerCommands, theme: &Theme, now: &Look) {
    list(p, theme, "Style", |p| {
        for &hair in Hair::ALL {
            choice(p, theme, "hair", hair.label(), hair == now.hair, move |l| l.hair = hair);
        }
    });
    palette(p, theme, "Hair colour", HAIR, now.colors.hair, |l, c| l.colors.hair = c);
    list(p, theme, "Facial hair", |p| {
        for &hair in FacialHair::ALL {
            let current = hair == now.facial_hair;
            choice(p, theme, "facial hair", hair.label(), current, move |l| l.facial_hair = hair);
        }
    });
}

fn colors(p: &mut ChildSpawnerCommands, theme: &Theme, now: &Colors) {
    palette(p, theme, "Skin", SKIN, now.skin, |l, c| l.colors.skin = c);
    amount(p, theme, "Freckles", now.freckles, |c, v| c.freckles = v);
    palette(p, theme, "Eyes", EYES, now.eyes, |l, c| l.colors.eyes = c);
    palette(p, theme, "Lipstick", LIPS, now.lip_color, |l, c| {
        l.colors.lip_color = c;
        make_visible(&mut l.colors.lipstick);
    });
    amount(p, theme, "Lipstick amount", now.lipstick, |c, v| c.lipstick = v);
    palette(p, theme, "Eye shadow", SHADOWS, now.eye_shadow_color, |l, c| {
        l.colors.eye_shadow_color = c;
        make_visible(&mut l.colors.eye_shadow);
    });
    amount(p, theme, "Eye shadow amount", now.eye_shadow, |c, v| c.eye_shadow = v);
    amount(p, theme, "Eye liner", now.eye_liner, |c, v| c.eye_liner = v);
    amount(p, theme, "Blush", now.blush, |c, v| c.blush = v);
}

/// A top and a bottom always go together. Without them, a new part starts with the usual other part.
fn parts(wear: Wear) -> (Top, Bottom) {
    match wear {
        Wear::Parts { top, bottom } => (top, bottom),
        Wear::Dress(_) => default(),
    }
}

fn clothes(p: &mut ChildSpawnerCommands, theme: &Theme, now: &Outfit) {
    let (worn, dress) = match now.wear {
        Wear::Parts { top, bottom } => (Some((top, bottom)), None),
        Wear::Dress(dress) => (None, Some(dress)),
    };
    list(p, theme, "Top", |p| {
        for &top in Top::ALL {
            let current = worn.is_some_and(|w| w.0 == top);
            choice(p, theme, "top", top.label(), current, move |look| {
                look.outfit.wear = Wear::Parts { top, bottom: parts(look.outfit.wear).1 };
            });
        }
    });
    list(p, theme, "Trousers and skirts", |p| {
        for &bottom in Bottom::ALL {
            let current = worn.is_some_and(|w| w.1 == bottom);
            choice(p, theme, "bottom", bottom.label(), current, move |look| {
                look.outfit.wear = Wear::Parts { top: parts(look.outfit.wear).0, bottom };
            });
        }
    });
    list(p, theme, "Dress", |p| {
        for &d in Dress::ALL {
            choice(p, theme, "dress", d.label(), dress == Some(d), move |look| {
                look.outfit.wear = Wear::Dress(d);
            });
        }
    });
    list(p, theme, "Shoes", |p| {
        for &shoes in Shoes::ALL {
            choice(p, theme, "shoes", shoes.label(), now.shoes == shoes, move |look| {
                look.outfit.shoes = shoes;
            });
        }
    });
    let top = if dress.is_some() { "Dress colour" } else { "Top colour" };
    palette(p, theme, top, FABRICS, now.top_color, |l, c| l.outfit.top_color = c);
    if dress.is_none() {
        palette(p, theme, "Lower colour", FABRICS, now.bottom_color, |l, c| {
            l.outfit.bottom_color = c;
        });
    }
    if now.shoes != Shoes::None {
        palette(p, theme, "Shoe colour", SHOES, now.shoe_color, |l, c| l.outfit.shoe_color = c);
    }
}

/// The items that the player made, for each place on the body.
fn leather(p: &mut ChildSpawnerCommands, theme: &Theme, look: &Look, wardrobe: &Wardrobe) {
    if wardrobe.items().is_empty() {
        let line = "Here you wear the leather items that you made. \
                    There is no item on your shelf that you can wear.";
        p.spawn(theme.text(TextStyle::Body, line));
        return;
    }
    for (place, name) in PLACES {
        let here = || wardrobe.items().iter().filter(move |i| place_of(&i.item) == Some(place));
        if here().next().is_none() {
            continue;
        }
        list(p, theme, name, |p| {
            let empty = !here().any(|i| look.worn.contains(&i.id));
            list_choice(p, theme, name, "None", empty).observe(
                move |_: On<Activate>,
                      mut look: ResMut<PlayerLook>,
                      mut page: ResMut<Page>,
                      wardrobe: Res<Wardrobe>| {
                    wardrobe.take_off(&mut look.0, Some(place));
                    page.set_changed();
                },
            );
            for item in here() {
                let id = item.id;
                let worn = look.worn.contains(&id);
                list_choice(p, theme, &format!("wear {id}"), &item.label, worn).observe(
                    move |_: On<Activate>,
                          mut look: ResMut<PlayerLook>,
                          mut page: ResMut<Page>,
                          wardrobe: Res<Wardrobe>| {
                        wardrobe.put_on(&mut look.0, id);
                        page.set_changed();
                    },
                );
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_start_colour_has_a_name() {
        let (c, o) = (Colors::default(), Outfit::default());
        for (palette, color) in [
            (SKIN, c.skin),
            (EYES, c.eyes),
            (HAIR, c.hair),
            (LIPS, c.lip_color),
            (SHADOWS, c.eye_shadow_color),
            (FABRICS, o.top_color),
            (FABRICS, o.bottom_color),
            (SHOES, o.shoe_color),
        ] {
            assert!(palette.iter().any(|(_, rgb)| *rgb == color), "{color:?}");
        }
    }

    #[test]
    fn each_slider_has_a_tab() {
        for s in SLIDERS {
            assert!(Tab::ALL.iter().any(|(tab, _)| tab.sliders() == Some(s.group)), "{}", s.id);
        }
    }
}
