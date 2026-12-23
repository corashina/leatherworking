//! Shows each screen with example data.
//!
//! `cargo run -p game_ui --example preview` opens a window.
//! `cargo run -p game_ui --example preview -- <folder> [width height text_size]` saves a picture
//! of each screen, without a window. `PICTURES=<folder>` gives it example pictures.

use std::path::PathBuf;

use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use game_ui::nav::{OpenPage, Question, ShopPage, ShopTab};
use game_ui::scroll::scroll_column;
use game_ui::view::*;
use game_ui::widgets::*;
use game_ui::*;

/// The frames between the change of screen and the picture. Fonts and pictures load in this time.
const WAIT: u32 = 30;

#[derive(Resource)]
struct Capture {
    folder: PathBuf,
    size: UVec2,
    text_size: u16,
    target: Handle<Image>,
    frame: u32,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number =
        |i: usize, standard: u32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(standard);
    let mut app = App::new();
    let assets = AssetPlugin {
        file_path: std::env::var("PICTURES").unwrap_or_else(|_| "assets".into()),
        ..default()
    };
    if let Some(folder) = args.first() {
        std::fs::create_dir_all(folder).expect("the folder must be writable");
        app.add_plugins(
            DefaultPlugins
                .set(assets)
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::default())
        .insert_resource(Capture {
            folder: folder.into(),
            size: UVec2::new(number(1, 1280), number(2, 720)),
            text_size: number(3, 100) as u16,
            target: default(),
            frame: 0,
        })
        .add_systems(Startup, make_target)
        .add_systems(First, capture);
    } else {
        app.add_plugins(DefaultPlugins.set(assets)).add_systems(
            Startup,
            |mut commands: Commands| {
                commands.spawn(Camera2d);
            },
        );
    }
    app.add_plugins(GameUiPlugin)
        .insert_resource(ClearColor(Color::srgb_u8(58, 56, 50)))
        .add_systems(Startup, (fill, fill_shop, fill_orders))
        .add_systems(Update, show_controls.after(GameUiSet))
        .add_systems(Update, |mut actions: MessageReader<UiAction>| {
            for action in actions.read() {
                info!("{action:?}");
            }
        })
        .run();
}

fn wish(text: &str, bonus: u32, met: Option<bool>) -> WishView {
    WishView { text: text.into(), bonus, met }
}

fn example_offer() -> OrderOffer {
    OrderOffer {
        order: "2".into(),
        made: "1".into(),
        customer: "Hugo".into(),
        price: 73,
        quality: 82,
        wishes: vec![
            wish("Waxy pull-up cowhide", 15, Some(true)),
            wish("Letters HM", 10, Some(false)),
            wish("Stitches 75 or more", 10, Some(true)),
        ],
    }
}

fn fill_orders(files: Res<AssetServer>, mut orders: ResMut<OrdersView>) {
    let has_pictures = std::env::var("PICTURES").is_ok();
    let picture = |name: &str| has_pictures.then(|| files.load(format!("{name}.png")));
    let order = |id: &str, item: &str, image: &str, customer: &str, reason: &str| OrderView {
        id: id.into(),
        item: item.into(),
        picture: picture(image),
        customer: customer.into(),
        reason: reason.into(),
        price: "Quality 80 and all wishes: 62 coins. The shop pays 48.".into(),
        ..default()
    };
    *orders = OrdersView {
        coins: 128,
        done: 4,
        thanks: None,
        orders: vec![
            OrderView {
                wishes: vec![
                    wish("Smooth veg-tan cowhide", 15, None),
                    wish("Letters RV", 10, None),
                ],
                chosen: true,
                ..order("1", "Key fob", "fob", "Rosa, baker", "I lose my keys in my bag each day.")
            },
            OrderView {
                offer: Some(example_offer()),
                ..order("2", "Card holder", "card", "Hugo, piano tuner", "I carry only four cards.")
            },
            OrderView {
                wishes: vec![
                    wish("Select leather or better", 10, None),
                    wish("Edges 75 or more", 10, None),
                ],
                need: Some("Buy these tools first: edge paint tool, wing divider.".into()),
                ..order(
                    "3",
                    "Folding wallet",
                    "wallet",
                    "Mei, architect",
                    "My wallet is ten years old, and its seams are open.",
                )
            },
        ],
    };
}

fn fill_shop(files: Res<AssetServer>, mut shop: ResMut<ShopView>, mut question: ResMut<Question>) {
    let has_pictures = std::env::var("PICTURES").is_ok();
    let picture = |name: &str| has_pictures.then(|| files.load(format!("{name}.png")));
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let tool = |group: &str, name: &str, price: u32, owned: usize| Goods {
        id: name.into(),
        name: name.into(),
        group: group.into(),
        text: "Makes a row of holes for the thread. A better chisel keeps the holes in line."
            .into(),
        picture: picture("move"),
        locked: (owned == 9).then(|| "Tier 3 is not open yet.".into()),
        stock: None,
        columns: words(&["Basic", "Good", "Master"]),
        rows: vec![GoodsRow {
            name: String::new(),
            offers: [price, price * 5 / 2, price * 6]
                .into_iter()
                .enumerate()
                .map(|(i, price)| Offer {
                    id: format!("{name} {i}"),
                    price,
                    owned: owned != 9 && i < owned,
                })
                .collect(),
        }],
    };
    let leather = |name: &str, image: &str, price: u32| Goods {
        id: name.into(),
        name: name.into(),
        group: "Open".into(),
        text: "Select and prime leather have fewer scars. Items from them have a higher price."
            .into(),
        picture: picture(image),
        locked: None,
        stock: Some("You have 2 sheets.".into()),
        columns: words(&["Standard", "Select", "Prime"]),
        rows: [
            ("300 x 200 mm", 6),
            ("360 x 250 mm", 9),
            ("600 x 400 mm", 24),
            ("1250 x 100 mm", 13),
        ]
        .map(|(size, area)| GoodsRow {
            name: size.into(),
            offers: [10, 14, 20]
                .map(|grade| Offer {
                    id: format!("{name} {size} {grade}"),
                    price: price * area * grade / 100,
                    owned: false,
                })
                .into(),
        })
        .into(),
    };
    *shop = ShopView {
        coins: 1286,
        next: Some(NextTier {
            text: "Make 2 items with quality 60 or more.".into(),
            done: 1,
            needed: 2,
        }),
        tools: vec![
            tool("Punch and join", "Stitching chisel", 18, 1),
            tool("Punch and join", "Mallet", 12, 2),
            tool("Punch and join", "Stitching pony", 40, 0),
            tool("Cut", "Craft knife", 8, 1),
            tool("Cut", "Skiving knife", 30, 9),
            tool("Edges", "Edge beveller", 14, 0),
            tool("Edges", "Wood slicker", 6, 1),
        ],
        leathers: vec![
            leather("Smooth veg-tan", "s1", 14),
            leather("Waxy pull-up", "s2", 18),
            leather("Carpincho", "s3", 26),
        ],
        scrap: Some("Smooth veg-tan, 150 x 100 mm.".into()),
    };
    *question = Question {
        title: "Start a new game?".into(),
        text: "You lose your current game. Export it first to keep it.".into(),
        yes: "Start a new game".into(),
        action: UiAction::NewGame,
    };
}

/// Shows how a different crate fills a screen, for example the character screen.
fn show_controls(
    mut commands: Commands,
    theme: Res<Theme>,
    roots: Query<(Entity, &ScreenRoot), Added<ScreenRoot>>,
) {
    let Some((root, _)) = roots.iter().find(|(_, r)| **r == ScreenRoot::Place(Place::Character))
    else {
        return;
    };
    let side = Node {
        position_type: PositionType::Absolute,
        right: px(0),
        width: px(420),
        height: percent(100),
        padding: UiRect::all(px(32)),
        ..column(theme.gap)
    };
    commands.entity(root).with_children(|p| {
        p.spawn((side, BackgroundColor(theme.palette.sheet))).with_children(|p| {
            p.spawn(theme.text(TextStyle::Title, "Character"));
            scroll_column(p, &theme, "character", theme.gap, |p| {
                p.spawn(theme.text(TextStyle::Name, "Height"));
                slider(p, &theme, "Height", 0.6, (0.0, 1.0), 0.01);
                p.spawn(theme.text(TextStyle::Name, "Hair colour: brown"));
                p.spawn(wrapped_row(8.0)).with_children(|p| {
                    let colors = [
                        ("Black", 0x1c1a1a),
                        ("Brown", 0x5a3a28),
                        ("Copper", 0xa5542b),
                        ("Blond", 0xd8b878),
                        ("Grey", 0xb9b9b6),
                    ];
                    for (name, hex) in colors {
                        let color = Srgba::from_u8_array_no_alpha([
                            (hex >> 16) as u8,
                            (hex >> 8) as u8,
                            hex as u8,
                        ]);
                        color_choice(p, &theme, "hair", name, color.into(), name == "Brown");
                    }
                });
                p.spawn(theme.text(TextStyle::Name, "Hair"));
                p.spawn(wrapped_row(8.0)).with_children(|p| {
                    for name in ["Short", "Long", "Curls", "Ponytail", "Braid", "None"] {
                        list_choice(p, &theme, "hair", name, name == "Curls");
                    }
                });
            });
        });
    });
}

fn make_target(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut capture: ResMut<Capture>,
    mut scale: ResMut<UiScale>,
    mut settings: ResMut<Settings>,
) {
    let mut image = Image::new_target_texture(
        capture.size.x,
        capture.size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    capture.target = images.add(image);
    commands.spawn((
        Camera2d,
        IsDefaultUiCamera,
        RenderTarget::Image(capture.target.clone().into()),
    ));
    // There is no window to take the scale from.
    scale.0 = theme::scale_for(capture.size.as_vec2());
    settings.text_size = capture.text_size;
}

type Setup = fn(&mut Screens, &mut OpenPage, &mut ResultView, &mut StepView, &mut ShopPage);

const SCREENS: &[(&str, Setup)] = &[
    ("choose", |_, _, _, _, _| {}),
    ("bench", |s, _, _, _, _| s.go(Place::Bench)),
    ("help", |s, _, _, _, _| s.open(Panel::Help)),
    ("notice", |_, _, _, _, _| {}),
    ("menu", |s, _, _, _, _| s.open(Panel::Menu)),
    ("settings", |s, _, _, _, _| s.open(Panel::Settings)),
    ("tool_book", |s, _, _, _, _| {
        s.go(Place::Bench);
        s.open(Panel::ToolBook);
    }),
    ("leather_book", |_, page, _, _, _| page.leathers = true),
    ("result", |s, _, _, _, _| s.go(Place::Result)),
    ("result_price", |_, _, r, _, _| r.price = Some(34)),
    ("result_order", |_, _, r, _, _| {
        r.order = Some(OrderOffer { customer: "Rosa".into(), price: 41, ..example_offer() });
    }),
    ("orders", |s, _, _, _, _| s.go(Place::Orders)),
    ("shelf", |s, _, _, _, _| s.go(Place::Shelf)),
    ("shop_tools", |s, _, _, _, _| s.go(Place::Shop)),
    ("shop_leathers", |_, _, _, _, page| page.tab = ShopTab::Leathers),
    ("shop_sell", |_, _, _, _, page| page.tab = ShopTab::Sell),
    ("question", |s, _, _, _, _| s.open(Panel::Question)),
    ("controls", |s, _, _, _, _| s.go(Place::Character)),
    ("long_item", |s, _, _, step, _| {
        s.go(Place::Bench);
        (step.item, step.number, step.count) = ("Bag".into(), 47, 96);
        step.groups = [("Cut", 22), ("Glue", 12), ("Punch", 18), ("Stitch", 26), ("Edges", 18)]
            .map(|(name, count)| StepGroup { name: name.into(), count })
            .into();
    }),
    ("exercises", |s, _, _, _, _| s.go(Place::Exercises)),
    ("exercise_result", |s, _, r, _, _| {
        s.go(Place::Result);
        let change =
            |text: &str, change: &str| ChangeView { text: text.into(), change: change.into() };
        (r.item, r.quality, r.picture) = ("Even holes".into(), 74, None);
        r.exercise = Some(ExerciseResult {
            good: Some("The holes are fully open.".into()),
            good_is_marked: true,
            changes: vec![
                change("The spaces are not equal.", "Put the first tooth in the last hole."),
                change("The tool was turned at 3 holes.", "Keep the teeth in line with the row."),
            ],
            best_before: Some(68),
        });
    }),
];

#[expect(clippy::too_many_arguments, reason = "each screen needs different data")]
fn capture(
    mut commands: Commands,
    mut capture: ResMut<Capture>,
    mut screens: ResMut<Screens>,
    mut page: ResMut<OpenPage>,
    mut result: ResMut<ResultView>,
    mut step: ResMut<StepView>,
    mut shop: ResMut<ShopPage>,
    mut notice: ResMut<Notice>,
    mut exit: MessageWriter<AppExit>,
) {
    let (index, part) = ((capture.frame / WAIT) as usize, capture.frame % WAIT);
    capture.frame += 1;
    let Some((name, setup)) = SCREENS.get(index) else {
        if index > SCREENS.len() {
            exit.write(AppExit::Success);
        }
        return;
    };
    if part == 0 {
        setup(&mut screens, &mut page, &mut result, &mut step, &mut shop);
        let text = "The last change is not saved. The browser has no more space.";
        notice.0 = (*name == "notice").then(|| text.into());
    }
    if part == WAIT - 2 {
        commands
            .spawn(Screenshot::image(capture.target.clone()))
            .observe(save_to_disk(capture.folder.join(format!("{name}.png"))));
    }
}

#[expect(clippy::too_many_arguments, reason = "it fills each resource once")]
fn fill(
    files: Res<AssetServer>,
    mut catalog: ResMut<Catalog>,
    mut choice: ResMut<Choice>,
    mut step: ResMut<StepView>,
    mut help: ResMut<HelpView>,
    mut book: ResMut<ToolBook>,
    mut result: ResMut<ResultView>,
    mut shelf: ResMut<Shelf>,
    mut stages: ResMut<Stages>,
    mut exercises: ResMut<Exercises>,
) {
    let has_pictures = std::env::var("PICTURES").is_ok();
    let picture = |name: &str| has_pictures.then(|| files.load(format!("{name}.png")));
    let exercise = |(i, name): (usize, &str)| ExerciseView {
        id: name.into(),
        name: name.into(),
        goal: "The line has the same distance from the edge everywhere.".into(),
        picture: picture("move"),
        best: (i % 3 == 0).then_some(74),
    };
    let names = ["Straight cut", "Stitch line", "Even holes", "Saddle stitch", "Smooth edge"];
    exercises.0 = names.into_iter().enumerate().map(exercise).collect();
    *stages = Stages { shop: true, character: true, shelf_scene: false };
    let items = [
        ("key_fob", "Key fob", 5, "Cut, burnish, rivet", 9, 11, "fob"),
        ("card_holder", "Card holder", 15, "Glue, punch, stitch", 14, 16, "card"),
        ("wallet", "Folding wallet", 30, "Skive, fold, layers", 17, 21, "wal"),
    ];
    catalog.items = items
        .map(|(id, name, minutes, skills, steps, tools, image)| ItemView {
            id: id.into(),
            name: name.into(),
            minutes,
            skills: skills.into(),
            steps,
            tools,
            picture: picture(image),
            locked: (id == "wallet").then(|| "Make two card holders first.".into()),
            not_suitable: vec![],
        })
        .into();
    let leathers = [
        ("veg", "Smooth veg-tan", "Stamp: yes. Edge: burnish.", "s1"),
        ("pull", "Waxy pull-up", "Stamp: weak. Edge: burnish or paint.", "s2"),
        ("carp", "Carpincho", "Stamp: no. Edge: fold or paint.", "s3"),
    ];
    catalog.leathers = leathers
        .map(|(id, name, facts, image)| LeatherView {
            id: id.into(),
            name: name.into(),
            facts: facts.into(),
            picture: picture(image),
            locked: None,
        })
        .into();
    *choice = Choice { item: Some("card_holder".into()), leather: Some("veg".into()) };
    *step = StepView {
        groups: vec![],
        item: "Card holder".into(),
        leather: "smooth veg-tan".into(),
        number: 9,
        count: 14,
        name: "Punch the holes".into(),
        tool: "Stitching chisel, 4 mm".into(),
        task: "Hold the left button at the ring for half a second, then release it.".into(),
        can_skip: false,
        can_go_back: true,
        can_go_next: false,
        can_finish_row: false,
        note: Some("Glue comes before the holes.".into()),
        designs: default(),
        colors: ColorChoice {
            title: "Thread colour".into(),
            colors: [("Natural", [219, 204, 173]), ("Red", [164, 38, 34]), ("Blue", [44, 82, 140])]
                .map(|(name, rgb)| Swatch { id: name.into(), name: name.into(), color: Some(rgb) })
                .into(),
            selected: "Red".into(),
        },
        letters: None,
        tenths: 0,
    };
    *help = HelpView {
        what: "Put the first tooth in the last hole. Hold the left button to lift the mallet. \
               Release to hit."
            .into(),
        why: "Even holes make even stitches. A tilted chisel makes a crooked line on the back."
            .into(),
        mistake: "The holes on the back are not in line.".into(),
        movement: picture("move"),
    };
    let texts = |first: &str| {
        let second = "This text comes from the data files.";
        vec![
            ("What it is for".into(), first.into()),
            ("At a real bench".into(), second.into()),
            ("A usual mistake".into(), second.into()),
        ]
    };
    let tools = [
        ("Measure and mark", "Steel ruler"),
        ("Measure and mark", "Scratch awl"),
        ("Measure and mark", "Wing divider"),
        ("Cut", "Craft knife"),
        ("Cut", "Cutting mat"),
        ("Cut", "Skiving knife"),
        ("Punch and join", "Stitching chisel"),
        ("Punch and join", "Mallet"),
        ("Edge", "Edge beveler"),
        ("Edge", "Wood burnisher"),
    ];
    book.tools = tools
        .map(|(group, name)| BookEntry {
            id: name.into(),
            name: name.into(),
            group: group.into(),
            texts: texts("This text comes from the data files."),
            picture: picture("move"),
        })
        .into();
    book.leathers = leathers
        .map(|(id, name, facts, image)| BookEntry {
            id: id.into(),
            name: name.into(),
            group: "Stage 1".into(),
            texts: texts(facts),
            picture: picture(image),
        })
        .into();
    let part = |name: &str, value, good: &str, practise: &str| PartView {
        name: name.into(),
        value,
        good: good.into(),
        practise: practise.into(),
    };
    *result = ResultView {
        practice: false,
        item: "Card holder".into(),
        leather: "Smooth veg-tan".into(),
        quality: 82,
        parts: vec![
            part("Stitches and thread ends", 86, "", ""),
            part("Marks, cuts and skiving", 88, "Your cuts stay near the line.", ""),
            part("Edges", 71, "", "Burnish the edge for longer. The left side is still rough."),
            part("Holes", 84, "", ""),
            part("Glue, folds and hardware", 80, "", ""),
            part("Surface", 78, "", ""),
        ],
        price: None,
        order: None,
        picture: picture("card"),
        exercise: None,
    };
    shelf.items = items
        .iter()
        .enumerate()
        .map(|(i, (id, name, .., image))| ShelfItem {
            id: format!("{id}{i}"),
            name: (*name).into(),
            leather: leathers[2 - i].1.into(),
            quality: 60 + 11 * i as u8,
            picture: picture(image),
            sold: i == 0,
            offer: (i > 0).then(|| 20 + 14 * i as u32),
        })
        .collect();
}
