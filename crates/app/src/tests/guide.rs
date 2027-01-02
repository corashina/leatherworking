//! Tool choice, step scores and levels in the full game.

use craft::ecs::{HeldTool, Picked};
use game_ui::Units;
use game_ui::guide::{GuideView, LevelResult, Levels, NextPlace, StepResult, StepState, ToolState};
use leather_core::ecs::{Example, RoomThings};
use leather_data::StepKind;

use super::trade::{CAREFUL, make, sell, shop_game};
use super::*;

fn game_with_levels() -> App {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    app
}

fn view(app: &App) -> &GuideView {
    app.world().resource::<GuideView>()
}

fn levels(app: &App) -> &Levels {
    app.world().resource::<Levels>()
}

fn take(app: &mut App, tool: &str) {
    act(app, UiAction::TakeTool(tool.into()));
}

fn state(app: &App, tool: &str) -> ToolState {
    view(app).tools.iter().find(|slot| slot.id == tool).expect("the tool is there").state
}

fn finish_item(app: &mut App, item: &str, player: Player) {
    start(app, item, "veg_tan");
    command(app, Command::Play { until: Some("end".into()), player });
    assert_eq!(place(app), Place::Result, "{item}");
}

#[test]
fn without_levels_the_game_gives_the_tool() {
    let mut app = game();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "mark");
    assert!(!app.world().resource::<Picked>().on);
    assert_eq!(app.world().resource::<HeldTool>().0.as_deref(), Some("scratch_awl"));
    assert_eq!(*view(&app), GuideView::default());
}

#[test]
fn the_player_selects_the_tool() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    assert!(view(&app).fingers, "the patterns need no tool");
    assert_eq!((view(&app).done, view(&app).all, &*view(&app).unit), (0, 1, "patterns"));

    play_to(&mut app, "mark");
    let guide = view(&app);
    assert_eq!(guide.job, "Draw the outline of each piece on the leather.");
    assert_eq!((guide.tools.len(), guide.fingers), (craft::TRAY, false));
    assert_eq!(
        guide.tools.iter().map(|t| t.key).collect::<Vec<_>>(),
        (1..=craft::TRAY as u8).collect::<Vec<_>>()
    );
    assert!(guide.tools.iter().all(|slot| slot.state == ToolState::Free));
    assert_eq!(app.world().resource::<HeldTool>().0, None);

    // Each other tool on the tray is wrong here.
    let other = guide.tools.iter().map(|t| t.id.clone()).find(|id| id != "scratch_awl").unwrap();
    take(&mut app, &other);
    assert_eq!(state(&app, &other), ToolState::InHand);
    assert!(view(&app).wrong.as_ref().unwrap().starts_with("Not this tool."));

    take(&mut app, "scratch_awl");
    assert_eq!(state(&app, &other), ToolState::Wrong);
    assert_eq!(state(&app, "scratch_awl"), ToolState::InHand);
    assert_eq!(view(&app).wrong, None);
    assert_eq!(app.world().resource::<HeldTool>().0.as_deref(), Some("scratch_awl"));

    // The next step forgets the wrong tools, but the hand keeps its tool.
    play_to(&mut app, "cut");
    assert_eq!(state(&app, &other), ToolState::Free);
    assert_eq!(state(&app, "scratch_awl"), ToolState::InHand);
}

#[test]
fn the_ruler_lies_beside_the_tool_in_the_hand() {
    use leather_core::ecs::Ruler;
    let mut app = game_with_levels();
    let is_on = |app: &App| app.world().resource::<Ruler>().on;
    start(&mut app, "card_holder", "veg_tan");
    act(&mut app, UiAction::UseRuler);
    assert!(!is_on(&app) && view(&app).ruler.is_none(), "patterns need no ruler");

    play_to(&mut app, "mark");
    take(&mut app, "scratch_awl");
    assert_eq!(view(&app).ruler.as_ref().unwrap().state, ToolState::Free);
    act(&mut app, UiAction::UseRuler);
    assert!(is_on(&app));
    assert_eq!(view(&app).ruler.as_ref().unwrap().state, ToolState::InHand);
    assert_eq!(state(&app, "scratch_awl"), ToolState::InHand);
    assert_eq!(view(&app).wrong, None);

    // It stays for the next step.
    play_to(&mut app, "cut");
    assert_eq!(view(&app).ruler.as_ref().unwrap().state, ToolState::InHand);
    act(&mut app, UiAction::UseRuler);
    assert!(!is_on(&app));
    assert_eq!(view(&app).ruler.as_ref().unwrap().state, ToolState::Free);
}

#[test]
fn each_step_gives_a_score() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "cut");
    let result = app.world().resource::<StepResult>();
    assert_eq!((result.count, &*result.name, result.score), (2, "Mark", 100));
    assert_eq!(result.lost_star, None);
    let steps = &view(&app).steps;
    assert_eq!(steps.len(), 10);
    assert_eq!((steps[1].state, steps[1].score), (StepState::Done, Some(100)));
    assert_eq!((steps[2].state, steps[2].score), (StepState::Now, None));
    assert_eq!(steps[3].state, StepState::Open);

    let careless = Player { error_mm: 1.5, tension: 1.0 };
    command(&mut app, Command::Play { until: None, player: careless });
    act(&mut app, UiAction::NextStep);
    let result = app.world().resource::<StepResult>().clone();
    assert!(result.score < 70 && !result.line.is_empty(), "{result:?}");
    act(&mut app, UiAction::SkipStep);
    assert_eq!(view(&app).steps[3].state, StepState::Skipped);
}

#[test]
fn a_finished_level_gives_stars_and_opens_the_next_group() {
    let mut app = game_with_levels();
    app.world_mut().resource_mut::<Stages>().things = true;
    let groups = &levels(&app).groups;
    assert_eq!(groups.len(), 6);
    assert_eq!(groups.iter().map(|g| g.levels.len()).sum::<usize>(), crate::views::ITEMS.len());
    assert!(groups[0].locked.is_none() && groups[1..].iter().all(|g| g.locked.is_some()));
    let catalog = app.world().resource::<Catalog>();
    assert_eq!(catalog.item("card_holder").unwrap().locked, groups[1].locked);
    assert_eq!(levels(&app).next.as_deref(), Some("key_fob"));

    finish_item(&mut app, "key_fob", Player::PERFECT);
    let result = app.world().resource::<LevelResult>().clone();
    assert_eq!((result.id.as_deref(), result.new_stars), (Some("key_fob"), 3), "{result:?}");
    assert_eq!((result.best_before, result.opened.len()), (None, 0));
    assert_eq!(result.new_things, ["a small plant"]);
    assert_eq!(app.world().resource::<RoomThings>().0, ["small_plant"]);
    assert_eq!(levels(&app).next_thing().unwrap().name, "a mug");
    assert_eq!(result.next.as_deref(), Some("bookmark"));

    finish_item(&mut app, "bookmark", Player::PERFECT);
    let result = app.world().resource::<LevelResult>().clone();
    assert!(result.opened.contains(&"Card holder".into()), "{result:?}");
    assert_eq!(result.next.as_deref(), Some("card_holder"));

    // The stars stay after a restart, and a worse item does not remove them.
    let mut app = restart(app);
    let mut stages = app.world_mut().resource_mut::<Stages>();
    (stages.levels, stages.things) = (true, true);
    settle(&mut app);
    assert_eq!(app.world().resource::<RoomThings>().0, ["small_plant"]);
    go(&mut app, Place::Choose);
    assert!(levels(&app).groups[1].locked.is_none());
    assert_eq!(app.world().resource::<Catalog>().item("card_holder").unwrap().locked, None);
    finish_item(&mut app, "key_fob", Player { error_mm: 2.0, tension: 1.0 });
    let result = app.world().resource::<LevelResult>().clone();
    assert!(!result.stars[1].earned && result.new_stars == 0, "{result:?}");
    assert!(result.best_before.unwrap() >= 95);
    assert_eq!(levels(&app).groups[0].levels[0].earned(), 3);
}

#[test]
fn the_names_of_the_tools_always_show_only_in_the_first_group() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    assert!(!view(&app).names_on_mouse);
    finish_item(&mut app, "key_fob", Player::PERFECT);
    finish_item(&mut app, "bookmark", Player::PERFECT);
    start(&mut app, "card_holder", "veg_tan");
    assert!(view(&app).names_on_mouse);
}

#[test]
fn a_wrong_tool_costs_the_tool_star() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "mark");
    take(&mut app, "wool_dauber");
    // The game remembers it after a restart.
    let mut app = restart(app);
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    finish_item(&mut app, "key_fob", Player::PERFECT);
    let result = app.world().resource::<LevelResult>().clone();
    assert_eq!(result.stars.iter().map(|s| s.earned).collect::<Vec<_>>(), [true, true, false]);

    // New work starts with a clean record.
    finish_item(&mut app, "key_fob", Player::PERFECT);
    assert_eq!(app.world().resource::<LevelResult>().new_stars, 1);
}

#[test]
fn after_two_wrong_tools_the_game_points_at_the_correct_one() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "mark");
    take(&mut app, "wool_dauber");
    assert_eq!(state(&app, "scratch_awl"), ToolState::Free);
    take(&mut app, "bone_folder");
    assert_eq!(state(&app, "scratch_awl"), ToolState::Shown);
    take(&mut app, "scratch_awl");
    assert_eq!(state(&app, "scratch_awl"), ToolState::InHand);
    play_to(&mut app, "cut");
    let tool = work(&app).tool().unwrap();
    assert_eq!(state(&app, tool), ToolState::Free, "the next step is a new try");
}

#[test]
fn an_old_save_keeps_its_items_as_levels() {
    let mut app = game();
    finish_item(&mut app, "key_fob", Player::PERFECT);
    finish_item(&mut app, "bookmark", Player::PERFECT);
    app.world_mut().resource_mut::<Save>().0.remove_part("levels");
    let mut app = restart(app);
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    let levels = levels(&app);
    assert_eq!(levels.groups[0].levels[0].earned(), 2);
    assert!(levels.groups[1].locked.is_none());
}

#[test]
fn show_me_moves_a_tool_until_the_player_works() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "mark");
    act(&mut app, UiAction::ShowMe);
    assert!(view(&app).example);
    assert_eq!(state(&app, "scratch_awl"), ToolState::Shown);
    let example = app.world().resource::<Example>().clone();
    assert_eq!(example.tool.as_deref(), Some("scratch_awl"));
    assert!(example.pose.visible);
    assert_eq!(work(&app).progress(), 0.0, "the example does no work");

    let first = work(&app).example().remove(0);
    send(&mut app, first);
    settle(&mut app);
    assert!(!view(&app).example);
    assert_eq!(*app.world().resource::<Example>(), Example::default());

    // A second one stops it too.
    act(&mut app, UiAction::ShowMe);
    act(&mut app, UiAction::ShowMe);
    assert!(!view(&app).example);
}

#[test]
fn help_opens_by_itself_only_the_first_time() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    let help = |app: &App| view(app).bubble.clone().unwrap();
    assert_eq!(
        (help(&app).tool, &*help(&app).text),
        (None, "Click in each outline to put its pattern there.")
    );
    play_to(&mut app, "mark");
    let bubble = help(&app);
    assert_eq!(bubble.tool.as_deref(), Some("scratch_awl"));
    assert_eq!(bubble.title, "Take the scratch awl");
    take(&mut app, "scratch_awl");
    let work = help(&app);
    assert_eq!(work.tool, None);
    command(&mut app, Command::Play { until: None, player: Player::PERFECT });
    assert!(help(&app).tool.is_none() && help(&app).text != work.text, "the step is complete");

    finish_item(&mut app, "key_fob", Player::PERFECT);
    start(&mut app, "card_holder", "veg_tan");
    assert_eq!(view(&app).bubble, None);
    play_to(&mut app, "cut");
    assert_eq!(view(&app).bubble, None);
    play_to(&mut app, "stitch_rim");
    assert!(view(&app).bubble.is_some(), "sewing is new");
}

#[test]
fn a_setting_turns_off_the_help_that_opens_by_itself() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    assert!(view(&app).bubble.is_some());
    app.insert_resource(Settings { first_help: false, ..default() });
    settle(&mut app);
    assert_eq!(view(&app).bubble, None);
    act(&mut app, UiAction::ShowMe);
    assert!(view(&app).example, "the button works without the setting");
}

#[test]
fn a_new_player_can_start_each_level_of_the_first_group_that_has_tools() {
    let mut app = shop_game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    let ready =
        |app: &App, item: &str| app.world().resource::<Catalog>().item(item).unwrap().ready.clone();
    assert_eq!(ready(&app, "key_fob"), ["veg_tan/scrap"]);
    assert!(ready(&app, "card_holder").is_empty(), "the second group is locked");
    // The choice before was a leather that the player does not have.
    let choice =
        |leather: &str| Choice { item: Some("key_fob".into()), leather: Some(leather.into()) };
    let check = |app: &App, leather: &str| choice(leather).check(app.world().resource::<Catalog>());
    assert!(check(&app, "veg_tan/scrap").is_ok());
    assert!(check(&app, "carpincho").is_err());
}

#[test]
fn with_the_shop_the_same_item_two_times_opens_the_next_group() {
    let mut app = shop_game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    let second = |app: &App| {
        let group = &levels(app).groups[1];
        (group.locked.is_some(), group.open_done)
    };
    assert_eq!(second(&app), (true, 0));
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    sell(&mut app);
    go(&mut app, Place::Choose);
    assert_eq!(second(&app), (true, 1));
    // An item that is not finished shows on its level.
    act(&mut app, UiAction::Start { item: "key_fob".into(), leather: "veg_tan/scrap".into() });
    play_to(&mut app, "cut");
    go(&mut app, Place::Choose);
    assert!(levels(&app).groups[0].levels[0].started.is_some());
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    go(&mut app, Place::Choose);
    assert_eq!(second(&app), (false, 2));
}

#[test]
fn one_button_buys_all_that_a_level_needs() {
    let mut app = shop_game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    sell(&mut app);
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    assert_eq!(notice(&app), "", "the result has the news");
    let result = app.world().resource::<LevelResult>();
    assert!(result.opened.contains(&"Card holder".to_string()), "{result:?}");
    assert!(result.news.as_ref().unwrap().contains("Customers"));
    sell(&mut app);

    go(&mut app, Place::Choose);
    let choice = Choice { item: Some("card_holder".into()), leather: Some("veg_tan/scrap".into()) };
    app.insert_resource(choice);
    settle(&mut app);
    let to_buy = |app: &App| app.world().resource::<Catalog>().to_buy.clone();
    let list = to_buy(&app).unwrap();
    assert!(
        list.text.starts_with("You need: ") && list.text.contains("stitching chisel"),
        "{list:?}"
    );
    let before = super::trade::coins(&app);
    assert_eq!(list.can_pay, list.price <= before);
    assert!(list.can_pay, "two key fobs are enough: {list:?}, {before} coins");
    act(&mut app, UiAction::BuyAll(list.offers));
    settle(&mut app);
    assert_eq!(super::trade::coins(&app), before - list.price);
    assert_eq!(to_buy(&app), None);
    let (choice, catalog) = (app.world().resource::<Choice>(), app.world().resource::<Catalog>());
    assert!(choice.check(catalog).is_ok(), "the work can start: {choice:?}");

    // The third key fob opens nothing new.
    make(&mut app, "key_fob", "veg_tan/scrap", CAREFUL);
    assert!(app.world().resource::<LevelResult>().opened.is_empty());
}

#[test]
fn practice_gives_no_stars() {
    let mut app = shop_game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    act(&mut app, UiAction::StartPractice { item: "key_fob".into(), leather: "veg_tan".into() });
    play_to(&mut app, "end");
    assert_eq!(app.world().resource::<LevelResult>().id, None);
    go(&mut app, Place::Choose);
    assert_eq!(levels(&app).groups[0].levels[0].earned(), 0);
}

#[test]
fn a_ring_shows_where_to_start_on_an_edge() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    let edge = work(&app).job().steps().find(|s| s.action.kind() == StepKind::FinishEdge);
    let edge = edge.unwrap().id.clone();
    play_to(&mut app, &edge);
    settle(&mut app);
    assert!(app.world().resource::<NextPlace>().0.is_some());
}

#[test]
fn the_length_of_the_work_is_in_the_units_of_the_player() {
    let mut app = game_with_levels();
    start(&mut app, "knife_sheath", "veg_tan");
    play_to(&mut app, "cut");
    let (cm, unit) = (view(&app).all, view(&app).unit.clone());
    assert_eq!((view(&app).done, unit.as_str()), (0, "cm"));
    app.world_mut().resource_mut::<Settings>().units = Units::Inches;
    settle(&mut app);
    assert_eq!((view(&app).done, view(&app).unit.as_str()), (0, "in"));
    assert_eq!(view(&app).all, (cm as f32 / 2.54).round() as usize);
}
