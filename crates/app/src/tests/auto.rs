//! Automatic tools: the game gives the correct tool in each step.

use craft::ecs::HeldTool;
use game_ui::guide::{GuideView, LevelResult, StepState, ToolState};
use leather_core::ecs::Ruler;

use super::*;
use crate::levels::Progress;

fn game_with_auto() -> App {
    let mut app = game_with(|stages| stages.levels = true);
    set_auto(&mut app, true);
    app
}

fn set_auto(app: &mut App, on: bool) {
    app.world_mut().resource_mut::<Settings>().auto_tools = on;
    settle(app);
}

fn view(app: &App) -> &GuideView {
    app.world().resource::<GuideView>()
}

fn held(app: &App) -> Option<&str> {
    app.world().resource::<HeldTool>().0.as_deref()
}

fn ruler(app: &App) -> bool {
    app.world().resource::<Ruler>().on
}

fn stars(app: &App) -> Vec<bool> {
    app.world().resource::<LevelResult>().stars.iter().map(|star| star.earned).collect()
}

#[test]
fn each_step_has_its_tool_in_the_hand() {
    let mut app = game_with_auto();
    start(&mut app, "card_holder", "veg_tan");
    let steps: Vec<String> = work(&app).own_steps().iter().map(|step| step.id.clone()).collect();
    for id in &steps {
        play_to(&mut app, id);
        settle(&mut app);
        let tool = work(&app).tool();
        assert_eq!(held(&app), tool, "{id}");
        let guide = view(&app);
        assert!(guide.auto_tools && guide.has_tool(), "{id}");
        // One tool, or none for the fingers. Nothing to choose from.
        let tools: Vec<_> = guide.tools.iter().map(|slot| (&*slot.id, slot.state)).collect();
        assert_eq!(
            tools,
            tool.map(|tool| (tool, ToolState::InHand)).into_iter().collect::<Vec<_>>()
        );
        assert_eq!((&guide.ruler, &guide.wrong), (&None, &None), "{id}");
    }
}

#[test]
fn a_wrong_tool_cannot_come_into_the_hand() {
    let mut app = game_with_auto();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "mark");
    act(&mut app, UiAction::TakeTool("wool_dauber".into()));
    assert_eq!(held(&app), Some("scratch_awl"));
    assert_eq!(view(&app).wrong, None);
}

#[test]
fn automatic_tools_cost_no_star() {
    let mut app = game_with_auto();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "end");
    assert_eq!(stars(&app), [true, true, true]);
}

#[test]
fn the_ruler_comes_for_each_new_item_but_the_player_can_put_it_away() {
    let mut app = game_with_auto();
    start(&mut app, "card_holder", "veg_tan");
    assert!(ruler(&app));
    play_to(&mut app, "mark");
    act(&mut app, UiAction::UseRuler);
    assert!(!ruler(&app));
    play_to(&mut app, "cut");
    assert!(!ruler(&app), "it stays away in this item");
    play_to(&mut app, "end");
    start(&mut app, "card_holder", "veg_tan");
    assert!(ruler(&app));
}

#[test]
fn an_exercise_and_a_rush_round_have_no_automatic_ruler() {
    let mut app = game_with_auto();
    command(&mut app, Command::Exercise("practice_straight_cut".into()));
    assert!(!ruler(&app) && held(&app) == work(&app).tool());

    start(&mut app, "card_holder", "veg_tan");
    assert!(ruler(&app));
    act(&mut app, UiAction::StartRush);
    settle(&mut app);
    assert!(!ruler(&app), "a round is the same for all players");
}

#[test]
fn the_player_can_change_the_mode_during_a_step() {
    let mut app = game_with_auto();
    start(&mut app, "card_holder", "veg_tan");
    play_to(&mut app, "mark");
    set_auto(&mut app, false);
    assert_eq!(held(&app), Some("scratch_awl"), "the tool stays in the hand");
    assert!(!ruler(&app) && !view(&app).auto_tools);
    assert!(view(&app).tools.len() > 1);

    act(&mut app, UiAction::TakeTool("wool_dauber".into()));
    assert!(view(&app).wrong.is_some());
    set_auto(&mut app, true);
    assert_eq!((held(&app), &view(&app).wrong), (Some("scratch_awl"), &None));
    assert!(ruler(&app));
    assert_eq!(view(&app).steps[1].state, StepState::Now);
}

#[test]
fn only_a_new_player_starts_with_automatic_tools() {
    let auto = |app: &App| app.world().resource::<Settings>().auto_tools;
    let new = |stages: &mut Stages| {
        (stages.levels, stages.shop, stages.quick) = (true, true, true);
    };
    let mut app = game_with(new);
    assert!(auto(&app) && app.world().resource::<Progress>().is_new_player());
    assert!(view(&app).auto_tools, "the first item is on the bench");

    // A new game keeps the choice of the player.
    let by_hand = Settings { auto_tools: false, ..app.world().resource::<Settings>().clone() };
    app.insert_resource(by_hand.clone());
    act(&mut app, UiAction::ChangeSettings(by_hand));
    act(&mut app, UiAction::NewGame);
    settle(&mut app);
    assert!(!auto(&app));

    // A save from before this setting.
    let text = save(&app)
        .export()
        .replace(r#","auto_tools":false"#, "")
        .replace(r#",\"auto_tools\":false"#, "");
    assert!(!text.contains("auto_tools"), "{text}");
    let mut app = game_with(new);
    let old = SaveGame::import(&app.world().resource::<ShopCatalog>().0, &text).unwrap();
    app.world_mut().resource_mut::<Save>().0 = old;
    app.world_mut().write_message(SaveOutput::Loaded);
    settle(&mut app);
    assert!(!auto(&app));
}
