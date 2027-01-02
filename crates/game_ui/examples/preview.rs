//! Shows each screen with example data.
//!
//! `cargo run -p game_ui --example preview` opens a window.
//! `cargo run -p game_ui --example preview -- <folder> [width height text_size]` saves a picture
//! of each screen, without a window. `PICTURES=$PWD/crates/app/pictures` gives it the
//! pictures of the game. `ONLY=bench,choose` saves only these screens. `FREE=1` shows free mode.
//! `QUICK=1` shows signs and quick steps.

use std::path::PathBuf;
use std::time::Duration;

use bevy::app::ScheduleRunnerPlugin;
use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::{TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use game_ui::amount::*;
use game_ui::goals::*;
use game_ui::guide::*;
use game_ui::nav::{OpenPage, Question, ShopPage, ShopTab, ShowsMore};
use game_ui::rush::{
    DailyGain, DailyView, RushBest, RushClock, RushGain, RushResult, RushSpecial, RushTwist,
    RushView, SpecialColor,
};
use game_ui::scroll::scroll_column;
use game_ui::view::*;
use game_ui::widgets::*;
use game_ui::*;

/// The frames between the change of screen and the picture. Fonts and pictures load in this time.
const WAIT: u32 = 60;
const FRAME: Duration = Duration::from_millis(25);
const REVEAL_FRAMES: u32 = 240;

#[derive(Resource)]
struct Capture {
    folder: PathBuf,
    size: UVec2,
    text_size: u16,
    target: Handle<Image>,
    frame: u32,
    /// The frames of the reveal.
    reveal: u32,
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
            reveal: 0,
        })
        // The computer can be slow. The movements must still be equal in all pictures.
        .insert_resource(TimeUpdateStrategy::ManualDuration(FRAME))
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
        .init_resource::<Faces>()
        .insert_resource(ClearColor(Color::srgb_u8(58, 56, 50)))
        .add_systems(Startup, (fill, fill_shop, fill_orders, fill_levels, fill_plan))
        .insert_resource(ScoreView {
            on: true,
            points: 12_450,
            shows_points: true,
            combo: 23,
            best_combo: 23,
            multiplier: 3,
            from: 15,
            next: Some(30),
        })
        .add_systems(Update, show_controls.after(GameUiSet))
        .add_systems(Update, |mut actions: MessageReader<UiAction>| {
            for action in actions.read() {
                info!("{action:?}");
            }
        })
        .run();
}

/// The levels of the game: the group, the id and the stars.
const LEVELS: [&[(&str, usize)]; 3] = [
    &[
        ("key_fob", 3),
        ("cable_wrap", 2),
        ("coaster", 3),
        ("bookmark", 2),
        ("tassel", 1),
        ("luggage_tag", 3),
        ("polishing_mitt", 2),
    ],
    &[
        ("drawstring_pouch", 2),
        ("coin_pouch", 1),
        ("card_holder", 0),
        ("valet_tray", 0),
        ("passport_cover", 0),
        ("glasses_case", 0),
        ("phone_sleeve", 0),
    ],
    &[
        ("mate_cup_cover", 0),
        ("braided_bracelet", 0),
        ("dog_lead", 0),
        ("folding_wallet", 0),
        ("notebook_cover", 0),
        ("belt", 0),
    ],
];

fn title(id: &str) -> String {
    let name = id.replace('_', " ");
    let (first, rest) = name.split_at(1);
    first.to_uppercase() + rest
}

fn stars(earned: usize) -> Vec<Star> {
    ["Finish the item", "Quality 75 or more", "Take each correct tool the first time"]
        .into_iter()
        .enumerate()
        .map(|(i, goal)| Star { goal: goal.into(), earned: i < earned })
        .collect()
}

/// A folding wallet. `PLAN_CHECK=1` shows the answer for a sheet.
fn fill_plan(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut plan: ResMut<PlanView>,
) {
    let piece = |(name, size, area): (&str, &str, &str)| PieceView {
        name: name.into(),
        size: size.into(),
        area: area.into(),
    };
    let sheet = |(name, size, area, price): (&str, &str, &str, u32)| SheetView {
        id: name.to_lowercase(),
        name: name.into(),
        size: size.into(),
        area: area.into(),
        price,
    };
    let line = |(name, area): (&str, &str)| (name.to_string(), area.to_string());
    *plan = PlanView {
        item: "Folding wallet".into(),
        leather: "Vegetable-tanned cowhide".into(),
        coins: 120,
        pieces: [
            ("Outside", "22 x 9.5 cm", "2.1 dm²"),
            ("2 x Large pocket", "10.5 x 9 cm", "1.9 dm²"),
            ("4 x Card pocket", "10.5 x 6 cm", "1.4 dm²"),
        ]
        .map(piece)
        .into(),
        sum: [
            ("All pieces", "5 dm²"),
            ("Waste, about 15%", "0.9 dm²"),
            ("Leather to buy", "5.9 dm²"),
        ]
        .map(line)
        .into(),
        notes: [
            "The longest piece is 22 cm.",
            "Thickness: 1 mm to 1.2 mm.",
            "1 dm² is a square of 10 x 10 cm.",
            "A full skin has no straight edges. Then buy 15 to 25% more.",
        ]
        .map(String::from)
        .into(),
        sheets: [
            ("Panel", "30 x 20 cm", "6 dm²", 12),
            ("Square panel", "30 x 30 cm", "9 dm²", 18),
            ("Strap", "125 x 10 cm", "12.5 dm²", 25),
            ("Long panel", "60 x 30 cm", "18 dm²", 36),
            ("Large panel", "60 x 40 cm", "24 dm²", 48),
            ("Half of a side", "105 x 100 cm", "105 dm²", 210),
            ("Side, half of a cow", "210 x 100 cm", "210 dm²", 420),
        ]
        .map(sheet)
        .into(),
        ..default()
    };
    commands.insert_resource(ScoreResult {
        points: 48_210,
        best_before: Some(39_400),
        best_combo: 64,
        perfect: 301,
        beats: 483,
        share: 71,
    });
    commands.insert_resource(LeatherUsed(Some(
        "At home you need 2.4 dm² of smooth veg-tan, 1 mm to 1.2 mm thick. Buy a sheet of \
         30 x 20 cm."
            .into(),
    )));
    if std::env::var("PLAN_CHECK").is_ok() {
        plan.check = Some(SheetCheck {
            id: "square panel".into(),
            fits: true,
            best: true,
            title: "Good choice".into(),
            text: "The pieces use 56% of the sheet. No other size costs less.".into(),
            picture: images.add(Image::default()),
            picture_size: Vec2::splat(544.0),
            numbers: vec![(1, Vec2::new(0.4, 0.2)), (2, Vec2::new(0.2, 0.6))],
            to_buy: Some(ToBuy {
                text: "You need: a sheet of leather.".into(),
                price: 18,
                offers: vec!["sheet".into()],
                can_pay: true,
                needs_leather: true,
            }),
        });
    }
}

const BAG: [&str; 6] =
    ["veg_tan", "pull_up", "pebbled_cowhide", "embossed_cowhide", "suede_split", "nubuck"];
const SOFT: [&str; 6] =
    ["carpincho", "goatskin", "calfskin", "deerskin", "lambskin_nappa", "garment_cowhide"];
const STRAP: [&str; 6] =
    ["bridle", "harness", "latigo", "water_buffalo", "rawhide", "sole_leather"];
const RARE: [&str; 6] =
    ["kangaroo", "hair_on_cowhide", "shearling", "patent", "ostrich", "shell_cordovan"];

#[expect(clippy::too_many_arguments, reason = "it fills each resource once")]
fn fill_levels(
    mut images: ResMut<Assets<Image>>,
    mut levels: ResMut<Levels>,
    mut guide: ResMut<GuideView>,
    mut result: ResMut<LevelResult>,
    mut cutouts: ResMut<Cutouts>,
    mut next: ResMut<NextPlace>,
    mut collection: ResMut<CollectionView>,
    files: Res<AssetServer>,
) {
    let has_pictures = std::env::var("PICTURES").is_ok();
    let picture = |name: &str| has_pictures.then(|| files.load(format!("{name}.webp")));
    let look = |i: usize, name: &str, metal: [u8; 3], handle: [u8; 3]| FinishView {
        id: name.into(),
        name: name.into(),
        metal: Color::srgb_u8(metal[0], metal[1], metal[2]),
        handle: Color::srgb_u8(handle[0], handle[1], handle[2]),
        owned: i < 3,
        how: "Find it after a finished item.".into(),
        chosen: i == 0,
    };
    let looks = [
        look(0, "Brass and walnut", [226, 178, 88], [116, 74, 46]),
        look(1, "Copper and oak", [222, 128, 88], [190, 146, 96]),
        look(2, "Blue steel", [74, 112, 186], [206, 172, 128]),
        look(3, "Pure gold", [255, 204, 92], [44, 30, 26]),
    ];
    let mut number = 0;
    for (i, group) in LEVELS.into_iter().enumerate() {
        let mut level = |&(id, earned): &(&str, usize)| {
            number += 1;
            LevelView {
                id: id.into(),
                name: title(id),
                number,
                stars: stars(earned),
                best: (earned > 0).then_some(60 + 9 * earned as u8),
                started: (id == "card_holder").then_some(0.4),
            }
        };
        let line = "Make 2 items of group 2 with quality 60 or more.";
        levels.groups.push(LevelGroup {
            number: i + 1,
            levels: group.iter().map(&mut level).collect(),
            locked: (i == 2).then(|| line.into()),
            open_done: 1,
            open_all: 2,
        });
    }
    levels.next = Some("card_holder".into());
    let thing = |stars, name: &str| Thing { name: name.into(), stars };
    levels.things = vec![thing(3, "a small plant"), thing(40, "a teapot")];
    *result = LevelResult {
        id: Some("card_holder".into()),
        stars: stars(2),
        new_stars: 2,
        best_before: Some(79),
        opened: vec!["Folding wallet".into(), "Belt".into()],
        news: Some("Customers now order items from you.".into()),
        new_things: vec!["a brass lamp".into()],
        next: Some("folding_wallet".into()),
        number: 0,
        is_best: true,
        order: Vec::new(),
        opened_items: vec!["folding_wallet".into(), "belt".into()],
        opened_group: Some(group_name(3)),
        swatch: Some(NewSwatch {
            leather: "Goatskin".into(),
            picture: picture("goatskin"),
            set: "Soft skins".into(),
            done: 3,
            all: 6,
        }),
        finds: vec![
            FindView {
                title: "A free prime sheet".into(),
                text: "Goatskin. It is in your stock.".into(),
                picture: FindPicture::Leather(picture("goatskin")),
            },
            FindView {
                title: "Blue steel".into(),
                text: "A new look for all your tools.".into(),
                picture: FindPicture::Finish(looks[2].clone()),
            },
        ],
        goals: vec![NearGoal { text: "2 more stars for a mug".into(), before: 2, done: 4, all: 6 }],
    };
    let set = |(name, reward, leathers): (&str, &str, [&str; 6])| SwatchSet {
        name: name.into(),
        reward: reward.into(),
        swatches: leathers
            .into_iter()
            .enumerate()
            .map(|(i, id)| LeatherSwatch { name: title(id), picture: picture(id), owned: i < 4 })
            .collect(),
    };
    *collection = CollectionView {
        sets: [
            ("Bag leathers", "Copper and oak", BAG),
            ("Soft skins", "Rose gold", SOFT),
            ("Strap leathers", "Night black", STRAP),
            ("Rare leathers", "Pure gold", RARE),
        ]
        .map(set)
        .into(),
        finishes: looks.into(),
    };
    let tools = [
        ("steel_ruler", "Steel ruler"),
        ("scratch_awl", "Scratch awl"),
        ("craft_knife", "Craft knife"),
        ("stitching_chisel_4mm", "Stitching chisel, 4 mm"),
        ("mallet", "Mallet"),
    ];
    let state = |i| match i {
        1 => ToolState::Wrong,
        3 => ToolState::InHand,
        _ => ToolState::Free,
    };
    *guide = GuideView {
        job: "Make the row of holes for the stitches.".into(),
        done: 15,
        all: 36,
        unit: "holes".into(),
        tools: tools
            .iter()
            .enumerate()
            .map(|(i, (id, name))| ToolSlot {
                id: (*id).into(),
                name: (*name).into(),
                key: i as u8 + 1,
                state: state(i),
            })
            .collect(),
        ruler: Some(ToolSlot {
            id: "steel_ruler".into(),
            name: "Steel ruler".into(),
            state: ToolState::InHand,
            ..default()
        }),
        names_on_mouse: true,
        bubble: Some(Bubble {
            text: "Put the first tooth in the last hole. Then hold the left button.".into(),
            ..default()
        }),
        ..default()
    };
    if std::env::var("QUICK").is_ok() {
        (guide.job, guide.bubble) = (String::new(), None);
        (guide.sign, guide.can_finish) = (Some(Sign::Finish), true);
    }
    next.0 = Some(ScreenPlace { at: Vec2::new(560.0, 380.0), in_view: true });
    let Ok(folder) = std::env::var("PICTURES") else { return };
    let mut read = |path: String| {
        let bytes = std::fs::read(format!("{folder}/{path}.webp")).ok()?;
        let image = Image::from_buffer(
            &bytes,
            ImageType::Extension("webp"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::linear(),
            RenderAssetUsages::RENDER_WORLD,
        );
        let image = image.expect("a correct picture");
        Some(Cutout { size: image.size_f32(), image: images.add(image) })
    };
    for (id, _) in LEVELS.into_iter().flatten() {
        if let Some(cutout) = read(format!("items/{id}")) {
            cutouts.items.insert((*id).into(), cutout);
        }
    }
    for (id, _) in tools {
        if let Some(cutout) = read(format!("tools/{id}")) {
            cutouts.tools.insert(id.into(), cutout);
        }
    }
}

fn wish(text: &str, bonus: u32, met: Option<bool>) -> WishView {
    WishView { text: text.into(), bonus, met }
}

fn goal(name: &str, text: &str, met: Option<bool>) -> Option<BonusView> {
    Some(BonusView { name: name.into(), text: text.into(), bonus: 25, met })
}

/// The pictures of the customers. The result screen has no access to the files.
#[derive(Resource, Clone)]
struct Faces(Option<Handle<Image>>);

impl FromWorld for Faces {
    fn from_world(world: &mut World) -> Self {
        let files = world.resource::<AssetServer>();
        Self(std::env::var("PICTURES").is_ok().then(|| files.load("customers.webp")))
    }
}

impl Faces {
    fn get(&self, column: usize) -> Option<Face> {
        Some(Face { image: self.0.clone()?, column })
    }
}

fn example_offer() -> OrderOffer {
    OrderOffer {
        face: None,
        goal: goal("Hot streak", "20 in a row", Some(true)),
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

fn fill_orders(files: Res<AssetServer>, faces: Res<Faces>, mut orders: ResMut<OrdersView>) {
    let has_pictures = std::env::var("PICTURES").is_ok();
    let picture = |name: &str| has_pictures.then(|| files.load(format!("{name}.webp")));
    let order = |id: &str, item: &str, image: &str, customer: &str, reason: &str| OrderView {
        id: id.into(),
        item: item.into(),
        picture: picture(image),
        customer: customer.into(),
        reason: reason.into(),
        price: "Pays 62 coins. The shop: 48.".into(),
        ..default()
    };
    *orders = OrdersView {
        coins: 128,
        done: 4,
        thanks: None,
        people: (0..16)
            .map(|i| Person { name: "Rosa".into(), face: faces.get(i), happy: i % 3 == 0 })
            .collect(),
        orders: vec![
            OrderView {
                face: faces.get(0),
                goal: goal("Hot streak", "20 in a row", None),
                wishes: vec![
                    wish("Smooth veg-tan cowhide", 15, None),
                    wish("Letters RV", 10, None),
                ],
                chosen: true,
                ..order(
                    "1",
                    "Key fob",
                    "key_fob",
                    "Rosa, baker",
                    "I lose my keys in my bag each day.",
                )
            },
            OrderView {
                face: faces.get(7),
                goal: example_offer().goal,
                offer: Some(OrderOffer { face: faces.get(7), ..example_offer() }),
                ..order(
                    "2",
                    "Card holder",
                    "card_holder",
                    "Hugo, piano tuner",
                    "I carry only four cards.",
                )
            },
            OrderView {
                face: faces.get(8),
                goal: goal("Riddle", "\"The deep sea.\"", None),
                starts: true,
                wishes: vec![
                    wish("Select leather or better", 10, None),
                    wish("Edges 75 or more", 10, None),
                ],
                need: Some("Buy these tools first: edge paint tool, wing divider.".into()),
                ..order(
                    "3",
                    "Folding wallet",
                    "folding_wallet",
                    "Mei, architect",
                    "My wallet is ten years old, and its seams are open.",
                )
            },
        ],
    };
}

fn fill_shop(files: Res<AssetServer>, mut shop: ResMut<ShopView>, mut question: ResMut<Question>) {
    let has_pictures = std::env::var("PICTURES").is_ok();
    let picture = |name: &str| has_pictures.then(|| files.load(format!("{name}.webp")));
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let tool = |group: &str, name: &str, price: u32, owned: usize| Goods {
        id: name.into(),
        name: name.into(),
        group: group.into(),
        text: "Makes a row of holes for the thread. A better chisel keeps the holes in line."
            .into(),
        picture: picture("tools/stitching_chisel_4mm"),
        locked: (owned == 9).then(|| "Group 3 is not open yet.".into()),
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
            leather("Smooth veg-tan", "veg_tan", 14),
            leather("Waxy pull-up", "pull_up", 18),
            leather("Carpincho", "carpincho", 26),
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

type Setup = fn(
    &mut Screens,
    &mut OpenPage,
    &mut ResultView,
    &mut StepView,
    &mut ShopPage,
    &mut LevelResult,
);

const SCREENS: &[(&str, Setup)] = &[
    ("choose", |_, _, _, _, _, _| {}),
    ("leather", |s, _, _, _, _, _| s.go(Place::Leather)),
    ("leather_more", |_, _, _, _, _, _| {}),
    ("bench", |s, _, _, _, _, _| s.go(Place::Bench)),
    ("bench_auto", |_, _, _, _, _, _| {}),
    ("bench_done", |_, _, _, step, _, _| step.can_go_next = true),
    ("help", |s, _, _, step, _, _| {
        step.can_go_next = false;
        s.open(Panel::Help);
    }),
    ("notice", |_, _, _, _, _, _| {}),
    ("menu", |s, _, _, _, _, _| s.open(Panel::Menu)),
    ("settings", |s, _, _, _, _, _| s.open(Panel::Settings)),
    ("more_settings", |s, _, _, _, _, _| s.open(Panel::MoreSettings)),
    ("letters", |s, _, _, _, _, _| s.open(Panel::Letters)),
    ("home_menu", |s, _, _, _, _, _| {
        s.go(Place::Choose);
        s.open(Panel::Menu);
    }),
    ("tool_book", |s, _, _, _, _, _| {
        s.go(Place::Bench);
        s.open(Panel::ToolBook);
    }),
    ("leather_book", |_, page, _, _, _, _| page.leathers = true),
    ("result", |s, _, _, _, _, _| s.go(Place::Result)),
    ("result_more", |_, _, _, _, _, _| {}),
    ("result_price", |_, _, r, _, _, _| r.price = Some(34)),
    ("result_order", |_, _, r, _, _, _| {
        r.order = Some(OrderOffer { customer: "Rosa".into(), price: 41, ..example_offer() });
    }),
    ("result_sold", |_, _, r, _, _, _| {
        (r.price, r.order) = (None, None);
        let thanks = "Rosa pays 41 coins: \"It is exactly what I want. Thank you!\"";
        r.sale = Some(Sale { price: 41, thanks: Some(thanks.into()), ..default() });
    }),
    // The parts come one after the other. This gives many pictures.
    ("reveal", |_, _, r, _, _, level| {
        (r.price, r.sale, r.picture) = (Some(34), None, None);
        level.number += 1;
    }),
    ("reveal_order", |_, _, r, _, _, level| {
        r.order = Some(OrderOffer { customer: "Hugo".into(), ..example_offer() });
        (level.number, level.order) = (level.number + 1, vec![true, false, true, true]);
        level.finds.truncate(1);
        level.news = None;
    }),
    // The player gave the item, and a parcel comes.
    ("reveal_gift", |_, _, r, _, _, _| {
        (r.price, r.order) = (None, None);
        r.sale = Some(Sale {
            price: 73,
            thanks: Some("Hugo: \"Every stitch in tune!\"".into()),
            happy: true,
            gift: Some(FindView {
                title: "A free prime sheet".into(),
                text: "Goatskin, panel".into(),
                ..default()
            }),
            ..default()
        });
    }),
    ("bench_customer", |s, _, r, _, _, _| {
        r.sale = None;
        s.go(Place::Bench);
    }),
    ("bench_happy", |_, _, _, _, _, _| {}),
    ("collection", |s, _, _, _, _, _| {
        s.go(Place::Choose);
        s.open(Panel::Collection);
    }),
    ("orders", |s, _, _, _, _, _| s.go(Place::Orders)),
    ("shelf", |s, _, _, _, _, _| s.go(Place::Shelf)),
    ("sold", |s, _, _, _, _, _| s.open(Panel::Sold)),
    ("shop_tools", |s, _, _, _, _, _| s.go(Place::Shop)),
    ("shop_leathers", |_, _, _, _, page, _| page.tab = ShopTab::Leathers),
    ("plan", |s, _, _, _, _, _| s.go(Place::Plan)),
    ("shop_sell", |_, _, _, _, page, _| page.tab = ShopTab::Sell),
    ("question", |s, _, _, _, _, _| s.open(Panel::Question)),
    ("controls", |s, _, _, _, _, _| s.go(Place::Character)),
    ("long_item", |s, _, _, step, _, _| {
        s.go(Place::Bench);
        (step.item, step.number, step.count) = ("Bag".into(), 47, 96);
        step.groups = [("Cut", 22), ("Glue", 12), ("Punch", 18), ("Stitch", 26), ("Edges", 18)]
            .map(|(name, count)| StepGroup { name: name.into(), count })
            .into();
    }),
    ("rush", |s, _, _, _, _, _| s.go(Place::Rush)),
    ("rush_bench", |s, _, _, _, _, _| s.go(Place::Bench)),
    ("rush_last_seconds", |_, _, _, _, _, _| {}),
    ("rush_gold", |_, _, _, _, _, _| {}),
    ("rush_gift", |_, _, _, _, _, _| {}),
    ("rush_final", |_, _, _, _, _, _| {}),
    ("rush_pause", |s, _, _, _, _, _| s.open(Panel::Menu)),
    ("rush_result", |s, _, _, _, _, _| s.go(Place::Rush)),
    ("rush_daily", |s, _, _, _, _, _| s.go(Place::Rush)),
    ("goals", |s, _, _, _, _, _| s.open(Panel::Goals)),
    ("goal_note", |s, _, _, _, _, _| s.go(Place::Choose)),
    ("exercises", |s, _, _, _, _, _| s.go(Place::Exercises)),
    ("exercise_result", |s, _, r, _, _, _| {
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
    (mut result, mut level): (ResMut<ResultView>, ResMut<LevelResult>),
    mut step: ResMut<StepView>,
    mut shop: ResMut<ShopPage>,
    mut notice: ResMut<Notice>,
    (mut rush, mut clock): (ResMut<RushView>, ResMut<RushClock>),
    (mut pops, mut notes): (MessageWriter<ScorePop>, MessageWriter<GoalReached>),
    (faces, mut customer): (Res<Faces>, ResMut<CustomerView>),
    (mut more, mut settings): (ResMut<ShowsMore>, ResMut<Settings>),
    mut guide: ResMut<GuideView>,
    mut says: MessageWriter<CustomerSays>,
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
    let only = std::env::var("ONLY").unwrap_or_default();
    let wanted = only.is_empty() || only.split(',').any(|one| one == *name);
    if part == 0 {
        setup(&mut screens, &mut page, &mut result, &mut step, &mut shop, &mut level);
        let text = "The last change is not saved. The browser has no more space.";
        notice.0 = (*name == "notice").then(|| text.into());
        (*rush, *clock) = example_rush(name);
        result.order.iter_mut().for_each(|order| order.face = faces.get(7));
        result.sale.iter_mut().for_each(|sale| sale.face = faces.get(7));
        if wanted {
            settings.auto_tools = *name == "bench_auto";
            guide.auto_tools = settings.auto_tools;
        }
        let met = *name == "bench_happy";
        *customer = CustomerView {
            on: met || *name == "bench_customer",
            name: "Hugo".into(),
            face: faces.get(7),
            goal: "Hot streak".into(),
            text: "20 in a row".into(),
            done: if met { 20 } else { 13 },
            all: 20,
            met,
        };
    }
    if customer.on && part == WAIT / 2 {
        let text = if customer.met { "Every stitch in tune!" } else { "My cards need a home." };
        says.write(CustomerSays { text: text.into(), happy: customer.met });
    }
    // A new screen hides the less important parts.
    if part == 2 {
        more.0 = name.ends_with("_more");
    }
    // These go away fast, so they come just before the picture.
    if rush.on && part == WAIT - 12 {
        rush.word.0 += 1;
        rush.gain.0 += 1;
    }
    if !wanted {
        // The next screen starts at once.
        capture.frame = (index as u32 + 1) * WAIT;
    }
    // A word stays less than one second, so it comes just before the picture.
    if wanted && part == WAIT - 8 {
        let word = |x: f32, praise, points, new_multiplier| ScorePop {
            at: capture.size.as_vec2() * Vec2::new(x, 0.62),
            praise,
            points,
            new_multiplier,
            ended: 0,
            flows: false,
        };
        pops.write(word(0.38, Praise::Great, 180, None));
        pops.write(word(0.52, Praise::Perfect, 300, None));
        pops.write(word(0.66, Praise::Perfect, 400, Some(4)));
    }
    if wanted && *name == "goal_note" && part == WAIT - 14 {
        let text = "Make a combo of 120".into();
        let (view, _) = example_goals().look.expect("the example has a look");
        let look = Some(FinishView { owned: true, ..view });
        notes.write(GoalReached { text, badge: 2, coins: 20, look });
    }
    let (target, folder) = (capture.target.clone(), capture.folder.clone());
    let mut save = |name: String| {
        commands
            .spawn(Screenshot::image(target.clone()))
            .observe(save_to_disk(folder.join(format!("{name}.png"))));
    };
    if wanted && name.starts_with("reveal") {
        // It needs more time than the other screens, so the clock of the pictures waits.
        let now = capture.reveal;
        capture.reveal += 1;
        if now % 6 == 0 {
            save(format!("{name}_{:02}", now / 6));
        }
        if now < REVEAL_FRAMES {
            capture.frame = index as u32 * WAIT + 1;
        } else {
            capture.reveal = 0;
        }
    } else if wanted && part == WAIT - 2 {
        save((*name).into());
    }
}

fn example_goals() -> GoalsView {
    let goal = |text: &str, value, goal, badges: usize| GoalView {
        text: text.into(),
        value,
        goal,
        badges,
        coins: [10, 20, 40, 80][badges.min(3)],
    };
    let group =
        |name: &str, goals: [GoalView; 4]| GoalGroup { name: name.into(), goals: goals.into() };
    let look = FinishView {
        name: "Ocean blue".into(),
        metal: Color::srgb_u8(58, 178, 190),
        handle: Color::srgb_u8(224, 192, 142),
        ..default()
    };
    let near = |text: &str, before, done, all| NearGoal { text: text.into(), before, done, all };
    GoalsView {
        groups: vec![
            group(
                "Levels",
                [
                    goal("Finish 8 levels", 7, 8, 1),
                    goal("Earn 25 stars", 19, 25, 1),
                    goal("All 3 stars in 6 levels", 3, 6, 1),
                    goal("Use 3 different leathers", 2, 3, 0),
                ],
            ),
            group(
                "Combos",
                [
                    goal("Make a combo of 120", 93, 120, 1),
                    goal("Do 1 000 perfect moves", 412, 1_000, 1),
                    goal("Complete 10 clean steps", 6, 10, 0),
                    goal("3 000 000 points with one item", 1_041_480, 3_000_000, 3),
                ],
            ),
            group(
                "Rush",
                [
                    goal("1 000 000 points in one round", 1_159_920, 1_000_000, 4),
                    goal("Complete 100 pieces", 83, 100, 1),
                    goal("Complete 3 gold pieces", 2, 3, 0),
                    goal("Play the challenge on 5 days", 3, 5, 1),
                ],
            ),
        ],
        look: Some((look, 16)),
        near: vec![near("Do 1 000 perfect moves: 412 of 1 000", 300, 412, 1_000)],
        near_rush: Some(near("Complete 100 pieces: 83 of 100", 62, 83, 100)),
    }
}

fn example_rush(name: &str) -> (RushView, RushClock) {
    let is_last = name == "rush_last_seconds";
    let result = RushResult {
        points: 159_920,
        stars: 2,
        pieces: 21,
        perfect: 9,
        specials: 4,
        did_final: true,
        best_combo: 38,
        level: 6,
        seconds: 104.0,
        best_before: Some(141_300),
        daily: (name == "rush_daily").then_some(DailyGain { stamp_coins: Some(10), reward: None }),
    };
    let gain = RushGain {
        word: "Perfect!".into(),
        points: 1_880,
        seconds: 4.2,
        is_fast: true,
        extra: String::new(),
        lead: name.ends_with("_gold").then_some(3_240),
    };
    let rule = |name: &str, rule: &str| RushTwist { name: name.into(), rule: rule.into() };
    let daily = DailyView {
        rules: vec![
            rule("Gold rush", "Many gold pieces come."),
            rule("Fast hands", "A fast piece gives ×3 points."),
        ],
        tomorrow: "Gift day and Steady hands".into(),
        best: (name != "rush").then_some(159_920),
        stars: if name == "rush" { 0 } else { 2 },
        stamps: 3,
        stamps_all: 5,
        reward: "White ice".into(),
    };
    let special = |color, name: &str, gives: &str| {
        Some(RushSpecial { color, name: name.into(), gives: gives.into() })
    };
    let (gain, special, power, word, note) = match name {
        "rush_gold" => {
            let gold = special(SpecialColor::Gold, "Gold piece", "×5 points");
            (gain, gold, Some("Double points".into()), String::new(), String::new())
        }
        "rush_gift" => {
            let gain = RushGain { points: 18_800, extra: "Gold ×5".into(), ..gain };
            let gift = special(SpecialColor::Red, "Gift", "Open it!");
            (gain, gift, None, "Slow clock!".into(), String::new())
        }
        "rush_final" => (gain, None, None, "Final piece!".into(), "×5 points. 15 seconds.".into()),
        "rush_last_seconds" => (gain, None, None, String::new(), String::new()),
        _ => (gain, None, None, "Level 3".into(), String::new()),
    };
    let view = RushView {
        on: name.starts_with("rush_") && !matches!(name, "rush_result" | "rush_daily"),
        special,
        power,
        note,
        is_final: name == "rush_final",
        next: Some(RushTwist {
            name: "Hammer party".into(),
            rule: "Only pieces that need the hammer.".into(),
        }),
        verb: "Punch!".into(),
        hint: "Click on each mark.".into(),
        level: 3,
        pieces: 10,
        in_level: (2, 4),
        word: (0, word),
        gain: (0, gain),
        goals: [5_000, 50_000, 300_000],
        best: (name != "rush").then_some(RushBest { points: 159_920, pieces: 21 }),
        result: matches!(name, "rush_result" | "rush_daily").then_some(result),
        daily,
        ..default()
    };
    let left_s = if is_last { 6.4 } else { 33.0 };
    (view, RushClock { left_s, points: 12_480, power_s: 6.0, power_full_s: 10.0 })
}

#[expect(clippy::too_many_arguments, reason = "it fills each resource once")]
fn fill(
    mut commands: Commands,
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
    let picture = |name: &str| has_pictures.then(|| files.load(format!("{name}.webp")));
    let exercise = |(i, name): (usize, &str)| ExerciseView {
        id: name.into(),
        name: name.into(),
        goal: "The line has the same distance from the edge everywhere.".into(),
        picture: picture("tools/stitching_chisel_4mm"),
        best: (i % 3 == 0).then_some(74),
    };
    let names = ["Straight cut", "Stitch line", "Even holes", "Saddle stitch", "Smooth edge"];
    exercises.0 = names.into_iter().enumerate().map(exercise).collect();
    let free = std::env::var("FREE").is_ok();
    let quick = std::env::var("QUICK").is_ok();
    commands.insert_resource(example_goals());
    *stages = Stages {
        new_daily: true,
        shop: !free,
        character: true,
        levels: true,
        orders: !free,
        free,
        quick,
        ..default()
    };
    let items = [
        ("key_fob", "Key fob", 5, "Cut, burnish, rivet", 9, 11, "key_fob"),
        ("card_holder", "Card holder", 15, "Glue, punch, stitch", 14, 16, "card_holder"),
        ("folding_wallet", "Folding wallet", 30, "Skive, fold, layers", 17, 21, "folding_wallet"),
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
            locked: (id == "folding_wallet").then(|| "Make two card holders first.".into()),
            ..default()
        })
        .into();
    let leathers = [
        ("veg", "Smooth veg-tan cowhide", "standard", "veg_tan"),
        ("veg_scrap", "Smooth veg-tan cowhide", "free scrap", "veg_tan"),
        ("pull", "Waxy pull-up cowhide", "standard", "pull_up"),
        ("bridle", "Bridle leather", "select", "bridle"),
        ("calf", "Calfskin", "standard", "calfskin"),
        ("goat", "Goatskin", "standard", "goatskin"),
        ("nubuck", "Nubuck", "standard", "nubuck"),
        ("ostrich", "Ostrich", "prime", "ostrich"),
        ("cordovan", "Shell cordovan", "standard", "shell_cordovan"),
        ("patent", "Patent leather", "standard", "patent"),
        ("shearling", "Shearling", "standard", "shearling"),
    ];
    catalog.leathers = leathers
        .map(|(id, name, grade, image)| LeatherView {
            id: id.into(),
            name: format!("{name}, {grade}"),
            picture: picture(image),
            locked: (id == "ostrich").then(|| "You have no sheet of it. The shop sells it.".into()),
            for_sale: id == "ostrich",
            about: LeatherAbout {
                kind: name.into(),
                grade: Some(grade.into()),
                tan: Some("Vegetable tanned.".into()),
                look: Some(
                    "A pale, smooth surface with fine pores. The sun makes it brown.".into(),
                ),
                used_for: "Wallets, belts, cases and all items with letters or carved pictures."
                    .into(),
                tip: "Make it a little wet before you press letters into it.".into(),
                firmness: 0.6,
                thickness_mm: Some([1.2, 3.6]),
                habits: vec![
                    "Water makes it darker.".into(),
                    "Wet leather keeps the shape that you give it.".into(),
                ],
                letters: Some("They show clearly.".into()),
                edges: Some("They can be polished, painted or natural.".into()),
                price: Some("The price of the item is 20% higher.".into()),
            },
        })
        .into();
    catalog.amount = Some("4.2 dm² in 4 pieces, 1.2 mm thick.".into());
    catalog.items[1].outer_mm = Some(1.4);
    let hair = "This leather has hair, so it is too thick for a card holder.";
    catalog.items[1].not_suitable = vec![("shearling".into(), hair.into())];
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
        movement: picture("tools/stitching_chisel_4mm"),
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
            picture: picture("tools/stitching_chisel_4mm"),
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
        picture: picture("card_holder"),
        exercise: None,
        sale: None,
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
            offer: Some(20 + 14 * i as u32),
        })
        .collect();
    let sold = |i: usize| {
        let (_, name, .., image) = &items[i % items.len()];
        SoldItem {
            name: (*name).into(),
            leather: leathers[i % leathers.len()].1.into(),
            quality: 92 - 5 * i as u8,
            picture: picture(image),
            price: 20 + 14 * i as u32,
            buyer: if i % 3 == 1 { "Rosa".into() } else { "the shop".into() },
        }
    };
    shelf.sold = (0..9).map(sold).collect();
}
