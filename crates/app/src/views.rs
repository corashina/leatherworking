//! Fills the resources that the screens show.

use bevy::prelude::*;
use craft::ecs::{Bench, CraftOutput};
use craft::{Change, Feedback, Gesture, ItemWork, OFF_SHEET, PartScores, Refused, Target};
use game_audio::Volumes;
use game_ui::guide::Cutouts;
use game_ui::view::*;
use game_ui::{Place, Screens, Settings};
use leather_data::{
    Color, ColorUse, Edge, Fact, Leather, Reaction, Stamp, Tan, ToolGroup, catalog,
};
use shop::SaveGame;
use shop::ecs::{Save, ShopCatalog};
use workshop::{ShelfModels, WantedItems};

use crate::cutouts::add_cutouts;
use crate::designs::{self, DesignPictures};
use crate::exercises::{self, Results, is_exercise};
use crate::flow::FlowSet;
use crate::pictures::Pictures;
use crate::rush::Rush;
use crate::save::{Made, has_work, read_made};
use crate::shop_views::is_open;
use crate::trade::{Trade, read_shop_item};

/// The items and leathers of this version.
pub const ITEMS: [&str; 40] = [
    "key_fob",
    "bookmark",
    "coaster",
    "cable_wrap",
    "luggage_tag",
    "tassel",
    "card_holder",
    "coin_pouch",
    "glasses_case",
    "passport_cover",
    "valet_tray",
    "drawstring_pouch",
    "phone_sleeve",
    "mate_cup_cover",
    "polishing_mitt",
    "folding_wallet",
    "belt",
    "notebook_cover",
    "watch_strap",
    "braided_bracelet",
    "dog_lead",
    "dog_collar",
    "knife_sheath",
    "rawhide_key_ring",
    "tool_roll",
    "belt_pouch",
    "clutch",
    "zip_wallet",
    "shoulder_bag",
    "tote",
    "flap_purse",
    "travel_bag",
    "satchel",
    "backpack",
    "apron",
    "gloves",
    "hat",
    "ankle_boots",
    "vest",
    "jacket",
];
pub const LEATHERS: [&str; 24] = [
    "veg_tan",
    "pull_up",
    "carpincho",
    "bridle",
    "latigo",
    "harness",
    "calfskin",
    "goatskin",
    "kangaroo",
    "deerskin",
    "pebbled_cowhide",
    "embossed_cowhide",
    "garment_cowhide",
    "lambskin_nappa",
    "nubuck",
    "suede_split",
    "water_buffalo",
    "ostrich",
    "shell_cordovan",
    "patent",
    "hair_on_cowhide",
    "shearling",
    "rawhide",
    "sole_leather",
];

pub struct ViewsPlugin;

impl Plugin for ViewsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Scores>()
            .init_resource::<Pictures>()
            .init_resource::<DesignPictures>()
            .insert_resource(tool_book())
            .add_systems(Startup, (add_cutouts, add_book_pictures).chain())
            .add_systems(
                Update,
                (show_catalog.after(FlowSet::Leave).run_if(not(is_open)), set_volumes),
            )
            .add_systems(
                Update,
                (
                    show_step,
                    show_help,
                    (score, show_result).chain(),
                    show_shelf.run_if(not(is_open)),
                    fill_shelf,
                )
                    .after(FlowSet::Leave),
            );
    }
}

/// The scores of the item on the bench. They change only when the step changes.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Scores {
    pub parts: PartScores,
    pub quality: u8,
}

fn set_volumes(settings: Res<Settings>, mut volumes: ResMut<Volumes>) {
    volumes.set_if_neq(Volumes { sound: settings.sound, music: settings.music });
}

/// The number of steps depends on the leather that the player selected.
pub fn show_catalog(
    choice: Res<Choice>,
    stages: Res<Stages>,
    screens: Res<Screens>,
    save: Res<Save>,
    pictures: Res<Pictures>,
    mut view: ResMut<Catalog>,
    mut shown: Local<Option<String>>,
) {
    let leather = choice.leather.as_deref().unwrap_or(LEATHERS[0]);
    // The shop fills the same view, so it must be new after a change of the mode.
    let comes = screens.is_changed() && screens.place() == Place::Choose;
    if shown.as_deref() != Some(leather) || stages.is_changed() || comes {
        *view = catalog_view(leather);
        for item in &mut view.items {
            item.picture = pictures.get(&item.id);
            item.ready = unfinished_first(&save.0, item);
        }
        for leather in &mut view.leathers {
            leather.picture = pictures.get(&leather.id);
        }
        *shown = Some(leather.into());
    }
}

/// The leathers of an item that the player started. The leather of the unfinished work is first, so
/// the player continues it. Empty without unfinished work.
fn unfinished_first(save: &SaveGame, item: &ItemView) -> Vec<Id> {
    let suits = |id: &&str| !item.not_suitable.iter().any(|(bad, _)| bad == id);
    let is_started = |id: &&str| has_work(save, &item.id, id);
    let (mut ready, others): (Vec<&str>, Vec<&str>) =
        LEATHERS.into_iter().filter(suits).partition(is_started);
    if !ready.is_empty() {
        ready.extend(others);
    }
    ready.into_iter().map(Id::from).collect()
}

fn add_book_pictures(pictures: Res<Pictures>, cutouts: Res<Cutouts>, mut book: ResMut<ToolBook>) {
    for page in &mut book.tools {
        page.picture = cutouts.tools.get(&page.id).map(|cutout| cutout.image.clone());
    }
    for page in &mut book.leathers {
        page.picture = pictures.get(&page.id);
    }
}

pub fn catalog_view(leather: &str) -> Catalog {
    let data = catalog();
    let item = |id| {
        let item = data.item(id)?;
        let job = data.job(id, leather).ok();
        let refusal = |leather: &&str| Some((leather.to_string(), data.job(id, leather).err()?));
        Some(ItemView {
            id: item.id.clone(),
            name: item.name.clone(),
            minutes: item.minutes,
            skills: item.new_skill.clone(),
            steps: job.map_or(0, |job| job.steps().count()),
            tools: job.map_or(0, |job| job.tools().len()),
            not_suitable: LEATHERS.iter().filter_map(refusal).collect(),
            outer_mm: job.map(|job| job.suits.outer_mm),
            ..default()
        })
    };
    let leathers = LEATHERS.iter().filter_map(|id| data.leather(id));
    Catalog {
        items: ITEMS.into_iter().filter_map(item).collect(),
        leathers: leathers
            .map(|l| LeatherView {
                id: l.id.clone(),
                name: l.name.clone(),
                about: about(l),
                ..default()
            })
            .collect(),
        ..default()
    }
}

/// All facts for the choice of a leather, without the ones that have no source.
fn about(l: &Leather) -> LeatherAbout {
    let known = |fact| !l.open_facts.contains(&fact);
    let letters = match l.stamp {
        Stamp::Yes => "They show clearly.",
        Stamp::Weak => "They are faint.",
        Stamp::No => "This leather does not keep them.",
    };
    LeatherAbout {
        kind: l.name.clone(),
        grade: None,
        tan: known(Fact::Tan).then(|| tan_name(l.tan).into()),
        look: known(Fact::Look).then(|| l.look.clone()),
        used_for: l.used_for.clone(),
        tip: l.tip.clone(),
        firmness: l.firmness,
        thickness_mm: known(Fact::Thickness).then_some(l.thickness_mm),
        habits: l.reactions.iter().map(|reaction| habit(*reaction).into()).collect(),
        letters: known(Fact::Stamp).then(|| letters.into()),
        edges: known(Fact::Edge).then(|| edges_line(&l.edges)),
        price: None,
    }
}

fn habit(reaction: Reaction) -> &'static str {
    match reaction {
        Reaction::DarkensWet => "Water makes it darker.",
        Reaction::PullUp => "It becomes lighter where it bends. A warm rub brings the colour back.",
        Reaction::Nap => "It is soft like velvet. A finger leaves a mark.",
        Reaction::Hair => "It has real hair or wool.",
        Reaction::Rolls => "A bend stays smooth and makes no crease.",
        Reaction::WetForm => "Wet leather keeps the shape that you give it.",
        Reaction::Gloss => "Its surface shines like glass.",
    }
}

fn tan_name(tan: Tan) -> &'static str {
    match tan {
        Tan::Vegetable => "Vegetable tanned.",
        Tan::Chrome => "Chrome tanned.",
        Tan::Combination => "Tanned with plants and chrome.",
        Tan::None => "Not tanned.",
    }
}

fn edges_line(edges: &[Edge]) -> String {
    let name = |edge: &Edge| match edge {
        Edge::Burnish => "polished",
        Edge::Paint => "painted",
        Edge::Fold => "folded",
        Edge::Raw => "natural",
        Edge::Bind => "bound",
    };
    let names: Vec<_> = edges.iter().map(name).collect();
    match names.split_last() {
        Some((last, [])) => format!("They are {last}."),
        Some((last, others)) => format!("They can be {} or {last}.", others.join(", ")),
        None => String::new(),
    }
}

fn stamp_name(stamp: Stamp) -> &'static str {
    match stamp {
        Stamp::Yes => "yes",
        Stamp::Weak => "weak",
        Stamp::No => "no",
    }
}

fn edge_names(edges: &[Edge]) -> String {
    let name = |edge: &Edge| match edge {
        Edge::Burnish => "burnish",
        Edge::Paint => "paint",
        Edge::Fold => "fold",
        Edge::Raw => "no finish",
        Edge::Bind => "bind",
    };
    edges.iter().map(name).collect::<Vec<_>>().join(", ")
}

fn tool_book() -> ToolBook {
    let data = catalog();
    let text = |title: &str, text: &str| (title.to_string(), text.to_string());
    let mut tools: Vec<_> = data.tools.iter().collect();
    tools.sort_by_key(|t| t.group);
    let tools = tools.into_iter().map(|t| BookEntry {
        id: t.id.clone(),
        name: t.name.clone(),
        group: group_name(t.group).into(),
        texts: vec![
            text("What it is for", &t.purpose),
            text("At a real bench", &t.real_use),
            text("A common mistake", &t.mistake),
        ],
        picture: None,
    });
    let leathers = LEATHERS.iter().filter_map(|id| data.leather(id)).map(leather_page);
    ToolBook { tools: tools.collect(), leathers: leathers.collect() }
}

fn leather_page(l: &Leather) -> BookEntry {
    // The data has no source for the open facts, so the book does not show them.
    let known = |fact| !l.open_facts.contains(&fact);
    let mut texts = Vec::new();
    let mut add = |title: &str, text: String| texts.push((title.to_string(), text));
    if known(Fact::Look) {
        add("How it looks", l.look.clone());
    }
    add("What it is used for", l.used_for.clone());
    if known(Fact::Tan) {
        add("How it is made", tan_name(l.tan).into());
    }
    if known(Fact::Thickness) {
        let [low, high] = l.thickness_mm;
        add("Thickness", format!("{low} to {high} mm."));
    }
    if known(Fact::Stamp) {
        add("Stamp", format!("{}.", stamp_name(l.stamp)));
    }
    if known(Fact::Edge) {
        add("Edges", format!("{}.", edge_names(&l.edges)));
    }
    add("Tip", l.tip.clone());
    BookEntry {
        id: l.id.clone(),
        name: l.name.clone(),
        group: "Leather".into(),
        texts,
        picture: None,
    }
}

pub fn group_name(group: ToolGroup) -> &'static str {
    match group {
        ToolGroup::Measure => "Measure and mark",
        ToolGroup::Cut => "Cut",
        ToolGroup::Surface => "Surface",
        ToolGroup::Punch => "Punch",
        ToolGroup::Stitch => "Stitch",
        ToolGroup::Decorate => "Decorate",
        ToolGroup::Edge => "Edges",
        ToolGroup::Assembly => "Join",
    }
}

fn show_step(
    bench: Option<Res<Bench>>,
    trade: Trade,
    save: Res<Save>,
    pictures: Option<Res<DesignPictures>>,
    mut outputs: MessageReader<CraftOutput>,
    mut view: ResMut<StepView>,
    mut note: Local<Option<String>>,
) {
    let mut new_note = false;
    for CraftOutput(result) in outputs.read() {
        match result {
            Err(Refused::TooEarly(line)) => *note = Some((*line).into()),
            Ok(Change::None) | Err(_) => continue,
            Ok(_) => *note = None,
        }
        new_note = true;
    }
    let Some(bench) = bench else {
        *note = None;
        return;
    };
    if bench.is_changed() || new_note {
        let mut new = step_view(&bench.0, note.clone(), pictures.as_deref());
        trade.name_step(&save.0, &bench.0, &mut new);
        // The customer selected the letters of an order.
        if trade.order_letters(&save.0, bench.0.item(), trade.mode()).is_some() {
            new.letters = None;
        }
        view.set_if_neq(new);
    }
}

/// Empty when the item is finished.
fn step_view(work: &ItemWork, note: Option<String>, pictures: Option<&DesignPictures>) -> StepView {
    let Some(step) = work.step() else { return default() };
    let (data, job) = (catalog(), work.job());
    let tool = work.tool().and_then(|id| data.tool(id));
    let part = || work.part()?.text().map(String::from);
    // The player sees immediately why there is no button for the next step.
    let off_sheet = || (!work.off_sheet().is_empty()).then(|| OFF_SHEET.into());
    let steps = work.own_steps();
    StepView {
        item: job.item.name.clone(),
        leather: job.leather.name.to_lowercase(),
        number: steps.iter().position(|s| s.id == step.id).map_or(0, |i| i + 1),
        count: steps.len(),
        groups: Vec::new(),
        name: data.help.get(&step.action.kind()).map_or_else(String::new, |h| h.name.clone()),
        tool: tool.map_or_else(String::new, |t| t.name.clone()),
        task: task(work).into(),
        // The first part is already on the leather, so a later part cannot be skipped.
        can_skip: step.optional && work.part().is_none_or(|part| part.index == 0),
        can_go_back: work.clone().apply(Gesture::Back).is_ok(),
        can_go_next: work.can_go_next(),
        can_finish_row: work.can_finish_row(),
        note: note.or_else(off_sheet).or_else(part),
        letters: work.can_change_letters().then(|| work.initials().into()),
        tenths: (work.progress() * 10.0) as u8,
        colors: work.open_color().map(|what| color_choice(work, what)).unwrap_or_default(),
        designs: designs::choice(work, pictures),
    }
}

fn color_choice(work: &ItemWork, what: ColorUse) -> ColorChoice {
    let title = match what {
        ColorUse::Dye => "Dye colour",
        ColorUse::Thread => "Thread colour",
        ColorUse::Edge => "Paint colour",
        ColorUse::Metal => "Metal colour",
    };
    let swatch = |c: &Color| Swatch { id: c.id.clone(), name: c.name.clone(), color: c.rgb };
    ColorChoice {
        title: title.into(),
        colors: catalog().colors_for(what).iter().map(swatch).collect(),
        selected: work.color_for(what).id.clone(),
    }
}

/// What the player does now. `mouse_help` has more details.
pub fn task(work: &ItemWork) -> &'static str {
    // The player can still move a design that is selected.
    let has_design = matches!(work.target(), Target::Design { .. });
    if work.can_go_next() && !has_design {
        return "This step is complete. Press Next step.";
    }
    match work.target() {
        Target::Layout { .. } => "Click in each outline to put its pattern there.",
        Target::Paths(_) => "Hold the left button on the line and follow it. Start at any place.",
        Target::Hits(_) => {
            "Hold the left button at a mark for half a second, then release it. Use any order."
        }
        Target::Stitches { .. } | Target::Pulls { .. } => {
            "Hold the left button at the ring or a hole, pull away from the line, then release it."
        }
        Target::Edge(_) => "Hold the left button and rub along the full edge.",
        Target::Area { .. } => "Hold the left button and rub the full marked surface.",
        // The line of the part tells it.
        Target::Design { laid: None, .. } => "",
        Target::Design { .. } => "Press Next step when the design is in its place.",
        Target::Ground { .. } => "Hold the left button and rub all of the ground.",
        Target::PressArea { .. } => "Hold the left button and press on all of the area.",
        Target::Press { .. } => "Hold the left button on the line and move slowly along it.",
    }
}

/// How to do the gesture of this target. `bench` gives the control.
fn mouse_help(target: &Target) -> &'static str {
    match target {
        Target::Layout { .. } => {
            "Mouse: click in an outline to put its pattern there. Or drag the pattern to a \
             different place. While you drag, the wheel or R turns it."
        }
        Target::Paths(_) => {
            "Mouse: hold the left button on the line and follow it. Start at any place, and go in \
             the direction that you like. You can stop and go on at a different place."
        }
        Target::Design { .. } => {
            "Mouse: drag the design to its place. The wheel turns it while you drag."
        }
        Target::Hits(_) => {
            "Mouse: hold the left button at a mark for half a second, then release it. The ring \
             shows a good next place. A longer hold is a harder hit. Q and E turn the tool."
        }
        Target::Stitches { .. } | Target::Pulls { .. } => {
            "Mouse: hold the left button at the ring or a hole, pull in the direction of the \
             arrow, then release it. A longer pull is a tighter thread."
        }
        Target::Edge(_) => "Mouse: hold the left button and rub along the full edge.",
        Target::Area { .. } => "Mouse: hold the left button and rub the full marked surface.",
        Target::Ground { .. } => {
            "Mouse: hold the left button and move over the ground, beside the picture."
        }
        Target::PressArea { .. } => "Mouse: hold the left button and press on all of the area.",
        Target::Press { .. } => {
            "Mouse: hold the left button on the line, then move slowly along it."
        }
    }
}

fn show_help(bench: Option<Res<Bench>>, mut view: ResMut<HelpView>) {
    let Some(work) = bench.as_ref().filter(|b| b.is_changed()).map(|b| &b.0) else { return };
    let Some(step) = work.step() else { return };
    let Some(help) = catalog().help.get(&step.action.kind()) else { return };
    let what = match &step.note {
        Some(note) => format!("{note} {}", help.what),
        None => help.what.clone(),
    };
    let what = format!("{what} {}", mouse_help(&work.target()));
    let (why, mistake) = (help.why.clone(), help.mistake.clone());
    view.set_if_neq(HelpView { what, why, mistake, movement: None });
}

/// All scores of a wallet take 10 ms. They use only complete steps, so a new step is the only
/// reason to calculate them again.
fn score(
    bench: Option<Res<Bench>>,
    shop: Res<ShopCatalog>,
    mut scores: ResMut<Scores>,
    mut last: Local<Option<(String, String, Option<&'static str>)>>,
) {
    let key = bench.as_ref().map(|b| {
        let step = b.0.step().map(|s| s.id.as_str());
        (b.0.item().to_string(), b.0.leather().to_string(), step)
    });
    if *last == key {
        return;
    }
    *last = key;
    let parts = bench.map(|b| b.0.part_scores()).unwrap_or_default();
    let quality = shop.0.prices().part_weights.quality(&parts);
    *scores = Scores { parts, quality };
}

/// `shop_views` adds the price.
pub fn show_result(
    bench: Option<Res<Bench>>,
    scores: Res<Scores>,
    results: Res<Results>,
    rush: Res<Rush>,
    mut view: ResMut<ResultView>,
) {
    if rush.is_on() {
        return;
    }
    let Some(bench) = bench.filter(|b| scores.is_changed() && b.0.step().is_none()) else { return };
    let job = bench.0.job();
    *view = ResultView {
        item: job.item.name.clone(),
        leather: job.leather.name.to_lowercase(),
        quality: scores.quality,
        parts: part_views(&scores.parts, &bench.0.feedback()),
        exercise: is_exercise(&bench.0).then(|| exercises::result(&bench.0, &results)),
        ..default()
    };
}

/// The texts are about the largest change and the best work of each part. A part without them has
/// the general text.
fn part_views(scores: &PartScores, feedback: &Feedback) -> Vec<PartView> {
    let part = |name: &str, read: fn(&PartScores) -> Option<u8>, good: &str, practise: &str| {
        let best = feedback.good.iter().find(|f| f.is_in(read));
        let change = feedback.change.iter().find(|f| f.is_in(read));
        Some(PartView {
            name: name.into(),
            value: read(scores)?,
            good: best.map_or_else(|| good.into(), |f| f.text.clone()),
            practise: change
                .map_or_else(|| practise.into(), |f| format!("{} {}", f.text, f.change)),
        })
    };
    [
        part(
            "Stitches",
            |scores| scores.stitches,
            "The stitches have the same tension.",
            "Pull each stitch with the same force.",
        ),
        part(
            "Cuts",
            |scores| scores.cuts,
            "The lines and cuts are exact.",
            "Move the tool slowly and stay on the line.",
        ),
        part(
            "Edges",
            |scores| scores.edges,
            "The edges are smooth.",
            "Keep the tool on the edge along the full length.",
        ),
        part(
            "Holes",
            |scores| scores.holes,
            "The holes are straight and open.",
            "Put the tool on the mark, then hit it with full force.",
        ),
        part(
            "Assembly",
            |scores| scores.assembly,
            "The pieces fit well.",
            "Work slowly, and use the same force everywhere.",
        ),
        part(
            "Surface",
            |scores| scores.surface,
            "The surface is even.",
            "Use even strokes on the full surface.",
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Reads the items that the 3D shelf wants, one in each frame.
fn fill_shelf(
    wanted: Res<WantedItems>,
    stages: Res<Stages>,
    save: Res<Save>,
    mut items: ResMut<ShelfModels>,
) {
    // The shelf is closed. After a new game, another item can have the same number.
    if wanted.0.is_empty() && !items.0.is_empty() {
        items.0.clear();
    }
    let Some(id) = wanted.0.iter().find(|id| !items.0.contains_key(*id)) else { return };
    let work = if stages.shop { read_shop_item(&save.0, id) } else { read_made(&save.0, id) };
    let drawings = work.map(|work| leather_render::finished(&work).item);
    items.0.insert(id.clone(), drawings.unwrap_or_default());
}

/// The newest item is first.
fn show_shelf(made: Res<Made>, mut view: ResMut<Shelf>) {
    if !made.is_changed() {
        return;
    }
    let data = catalog();
    let item = |m: &crate::save::MadeItem| ShelfItem {
        id: m.id.to_string(),
        name: data.item(&m.item).map_or_else(|| m.item.clone(), |i| i.name.clone()),
        leather: data
            .leather(&m.leather)
            .map_or_else(|| m.leather.clone(), |l| l.name.to_lowercase()),
        quality: m.quality,
        ..default()
    };
    view.items = made.0.iter().rev().map(item).collect();
}
