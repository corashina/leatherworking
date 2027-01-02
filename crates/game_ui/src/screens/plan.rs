//! The player plans the leather: the cutting list at the left, the sheets of the shop in the
//! middle, and the selected sheet with all pieces to scale at the right.

use super::*;
use crate::UiAction;
use crate::amount::{PlanView, SheetCheck, SheetView};
use crate::lively::Calls;
use crate::reveal::coins_text;
use crate::widgets::{card, coins, number};

const LIST: f32 = 340.0;
const SHEETS: f32 = 236.0;
/// The height of the picture to scale. Its width is the free space.
const PICTURE: Vec2 = Vec2::new(520.0, 272.0);

const QUESTION: [&str; 2] = [
    "Look at the area and at the longest piece. Then select a sheet.",
    "All pieces must fit on it. A large sheet costs more, but its rest stays for the next items.",
];

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let plan = &*v.plan;
    let beside = |p: &mut ChildSpawnerCommands| {
        if v.stages.shop {
            coins(p, theme, &v.purse);
        }
    };
    page(p, v, Place::Plan, "Plan the leather", beside, |p| {
        let columns =
            Node { flex_grow: 1.0, min_height: px(0), column_gap: px(theme.gap), ..default() };
        p.spawn(columns).with_children(|p| {
            let paper = |width, grow| Node {
                width,
                flex_grow: grow,
                flex_shrink: if grow > 0.0 { 1.0 } else { 0.0 },
                min_width: px(0),
                padding: UiRect::axes(px(20), px(16)),
                ..column(10.0)
            };
            p.spawn(paper_sheet(paper(px(LIST), 0.0))).with_children(|p| cutting_list(p, v));
            if !plan.sheets.is_empty() {
                let node = Node { width: px(SHEETS), flex_shrink: 0.0, ..column(0.0) };
                p.spawn(node).with_children(|p| sheets(p, v));
            }
            p.spawn(paper_sheet(paper(auto(), 1.0))).with_children(|p| answer(p, v));
        });
    });
}

fn cutting_list(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let plan = &*v.plan;
    p.spawn(Node { flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
        p.spawn(theme.text(TextStyle::Heading, plan.item.clone()));
        p.spawn(theme.soft_text(TextStyle::Small, plan.leather.clone()));
    });
    scroll_column(p, theme, &format!("cutting list {}", plan.item), 8.0, |p| {
        for (i, piece) in plan.pieces.iter().enumerate() {
            let node = Node { align_items: AlignItems::FlexStart, flex_shrink: 0.0, ..row(10.0) };
            p.spawn(node).with_children(|p| {
                number(p, theme, i + 1);
                let node =
                    Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), ..column(0.0) };
                p.spawn(node).with_children(|p| {
                    let ink = theme.palette.ink;
                    let name = piece.name.clone();
                    p.spawn(theme.text_in(TextStyle::Small, Weight::Bold, ink, name));
                    p.spawn(theme.text(TextStyle::Small, piece.size.clone()));
                });
                p.spawn(Node { flex_shrink: 0.0, ..default() })
                    .with_child(theme.text(TextStyle::Small, piece.area.clone()));
            });
        }
        p.spawn((
            Node { height: px(2), flex_shrink: 0.0, ..default() },
            BackgroundColor(theme.palette.line),
        ));
        for (i, (name, area)) in plan.sum.iter().enumerate() {
            let is_last = i + 1 == plan.sum.len();
            let style = if is_last { TextStyle::Name } else { TextStyle::Small };
            let node = Node {
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..row(10.0)
            };
            p.spawn(node).with_children(|p| {
                for text in [name, area] {
                    p.spawn(theme.text(style, text.clone()));
                }
            });
        }
        for note in &plan.notes {
            p.spawn(Node { flex_shrink: 0.0, ..default() })
                .with_child(theme.soft_text(TextStyle::Small, note.clone()));
        }
    });
}

fn sheets(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let picked = v.plan.check.as_ref().map(|check| &check.id);
    scroll_column(p, theme, "sheets", 8.0, |p| {
        for sheet in &v.plan.sheets {
            let selected = picked == Some(&sheet.id);
            let label = format!("{}, {}", sheet.name, sheet.size);
            let node = Node {
                width: percent(100),
                padding: UiRect::axes(px(14), px(7)),
                justify_content: JustifyContent::SpaceBetween,
                flex_shrink: 0.0,
                ..row(8.0)
            };
            card(p, theme, &label, selected, node, |p| sheet_card(p, theme, sheet))
                .insert((Do::PickSheet(sheet.id.clone()), FocusKey(format!("sheet {}", sheet.id))));
        }
    });
}

fn sheet_card(p: &mut ChildSpawnerCommands, theme: &Theme, sheet: &SheetView) {
    let side = |align| (Node { align_items: align, ..column(0.0) }, Pickable::IGNORE);
    let ignore = Pickable::IGNORE;
    p.spawn(side(AlignItems::FlexStart)).with_children(|p| {
        p.spawn((theme.text(TextStyle::Small, sheet.name.clone()), ignore));
        let ink = theme.palette.ink;
        let size = sheet.size.clone();
        p.spawn((theme.text_in(TextStyle::Name, Weight::Bold, ink, size), ignore));
    });
    p.spawn(side(AlignItems::FlexEnd)).with_children(|p| {
        p.spawn((theme.text(TextStyle::Small, sheet.area.clone()), ignore));
        p.spawn((theme.text(TextStyle::Small, coins_text(sheet.price)), ignore));
    });
}

fn answer(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let plan = &*v.plan;
    let node = Node { flex_grow: 1.0, min_height: px(0), ..column(8.0) };
    p.spawn(node).with_children(|p| {
        if let Some(check) = &plan.check {
            to_scale(p, theme, check);
            // Large text needs more height than there is.
            scroll_column(p, theme, "sheet answer", 4.0, |p| {
                p.spawn(theme.text(TextStyle::Heading, check.title.clone()));
                p.spawn(theme.text(TextStyle::Body, check.text.clone()));
            });
            return;
        }
        let (title, lines): (&str, &[&str]) = if plan.pieces.is_empty() {
            ("Select an item first", &["Go back, then select an item and a leather."])
        } else if let Some(why) = &plan.locked {
            ("You cannot buy this leather now", &[why.as_str()])
        } else if plan.sheets.is_empty() {
            ("You have the leather", &["You can start with this item."])
        } else {
            ("Which sheet do you need?", &QUESTION)
        };
        p.spawn(theme.text(TextStyle::Heading, title));
        for line in lines {
            p.spawn(theme.text(TextStyle::Body, *line));
        }
    });
    p.spawn(Node { flex_shrink: 0.0, ..column(8.0) }).with_children(|p| pay(p, theme, plan));
}

/// The sheet with its pieces, and the numbers of the cutting list on them.
fn to_scale(p: &mut ChildSpawnerCommands, theme: &Theme, check: &SheetCheck) {
    let size = fit(check.picture_size, PICTURE);
    let node = Node {
        width: px(size.x),
        height: px(size.y),
        align_self: AlignSelf::Center,
        flex_shrink: 0.0,
        ..default()
    };
    p.spawn((node, ImageNode::new(check.picture.clone()), Pickable::IGNORE)).with_children(|p| {
        for (value, at) in &check.numbers {
            let corner = *at * size - crate::widgets::NUMBER_PX * 0.5;
            number(p, theme, *value).entry::<Node>().and_modify(move |mut node| {
                node.position_type = PositionType::Absolute;
                (node.left, node.top) = (px(corner.x.round()), px(corner.y.round()));
            });
        }
    });
}

/// The last lines of the page: what to pay, and the buttons.
fn pay(p: &mut ChildSpawnerCommands, theme: &Theme, plan: &PlanView) {
    let to_buy = plan.tools.as_ref().or(plan.check.as_ref().and_then(|c| c.to_buy.as_ref()));
    let to_buy = to_buy.filter(|_| !plan.ready);
    if let Some(to_buy) = to_buy {
        p.spawn(theme.text(TextStyle::Small, to_buy.text.clone()));
    }
    let node = Node { justify_content: JustifyContent::SpaceBetween, ..wrapped_row(10.0) };
    p.spawn(node).with_children(|p| {
        button(p, theme, ButtonLook::Normal, "Back").insert(Do::Go(Place::Leather));
        if plan.ready {
            button(p, theme, ButtonLook::Main, "Start").insert((Do::Start, Calls));
        } else if let Some(to_buy) = to_buy {
            let label = format!("Buy for {}", coins_text(to_buy.price));
            let mut entity = button(p, theme, ButtonLook::Main, &label);
            entity.insert((
                Do::Send(UiAction::BuyAll(to_buy.offers.clone())),
                FocusKey("buy the leather".into()),
            ));
            if !to_buy.can_pay {
                entity.insert(bevy::ui::InteractionDisabled);
            }
        }
    });
}
