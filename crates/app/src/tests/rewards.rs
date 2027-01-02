//! The rewards after a finished item: surprises, the collection and the sale.

use bevy::ecs::message::MessageCursor;
use game_ui::guide::{CollectionView, FindPicture, LevelResult};
use game_ui::nav::Do;
use tool_models::ToolFinish;

use super::progress::{click, full_game, reload_page};
use super::trade::{CAREFUL, coins, play};
use super::*;

fn result(app: &App) -> &LevelResult {
    app.world().resource::<LevelResult>()
}

fn count(app: &App) -> (usize, usize) {
    app.world().resource::<CollectionView>().count()
}

pub fn make_fob(app: &mut App) {
    click(app, Do::PickLevel("key_fob".into()));
    if place(app) == Place::Leather {
        click(app, Do::Start);
    }
    play(app, "end", CAREFUL);
    assert_eq!(place(app), Place::Result, "{}", notice(app));
}

#[test]
fn the_first_item_brings_a_leather_and_a_look_for_the_tools() {
    let mut app = full_game();
    assert_eq!(count(&app), (0, 36), "24 leathers and 12 finishes");
    make_fob(&mut app);
    let first = result(&app).clone();
    assert_eq!(first.number, 1);
    assert!(first.is_best && !first.is_new_best(), "the first time is not a new best");
    assert_eq!(first.swatch.as_ref().map(|swatch| (swatch.done, swatch.all)), Some((1, 6)));
    assert!(matches!(first.finds[0].picture, FindPicture::Finish(_)), "{:?}", first.finds);
    assert!(!first.goals.is_empty() && first.goals.iter().all(|goal| goal.done < goal.all));
    assert_eq!(count(&app), (2, 36));
    let look = *app.world().resource::<ToolFinish>();
    assert!(look.0.is_some());

    // The look and the leather stay after a restart, and the player can put the look away.
    reload_page(&mut app);
    assert_eq!((count(&app), *app.world().resource::<ToolFinish>()), ((2, 36), look));
    act(&mut app, UiAction::UseFinish(None));
    assert_eq!(*app.world().resource::<ToolFinish>(), ToolFinish(None));
    reload_page(&mut app);
    assert_eq!(*app.world().resource::<ToolFinish>(), ToolFinish(None));

    // The same leather is not new again.
    make_fob(&mut app);
    assert_eq!((result(&app).number, &result(&app).swatch), (2, &None));
}

#[test]
fn the_sale_stays_on_the_result() {
    let mut app = full_game();
    make_fob(&mut app);
    let before = coins(&app);
    let price = app.world().resource::<ResultView>().price.unwrap();
    click(&mut app, Do::Send(UiAction::Sell));
    assert_eq!((place(&app), coins(&app)), (Place::Result, before + price));
    let view = app.world().resource::<ResultView>();
    assert_eq!((view.sale.as_ref().map(|sale| sale.price), view.price), (Some(price), None));
    // The stars stay, and the reveal does not start again.
    assert_eq!((result(&app).number, result(&app).stars.len()), (1, 3));
    go(&mut app, Place::Choose);
    make_fob(&mut app);
    assert_eq!(app.world().resource::<ResultView>().sale, None);
}

#[test]
fn practice_and_exercises_bring_no_surprise() {
    let mut app = full_game();
    act(&mut app, UiAction::StartPractice { item: "key_fob".into(), leather: "veg_tan".into() });
    play(&mut app, "end", CAREFUL);
    assert_eq!((place(&app), result(&app)), (Place::Result, &LevelResult::default()));
    assert_eq!((count(&app).0, save(&app).part("finds")), (0, None));
}

#[test]
fn free_mode_has_all_looks_and_no_surprises() {
    let mut app = full_game();
    act(&mut app, UiAction::SetFreeMode(true));
    assert_eq!(count(&app).0, 12);
    act(&mut app, UiAction::UseFinish(Some("gold".into())));
    assert_eq!(app.world().resource::<ToolFinish>().0.map(|look| look.id), Some("gold"));
    super::free::open(&mut app, "card_holder", "goatskin");
    play(&mut app, "end", CAREFUL);
    assert_eq!(place(&app), Place::Result, "{}", notice(&app));
    assert!(result(&app).finds.is_empty() && result(&app).swatch.is_some());
    go(&mut app, Place::Choose);
    // The normal game does not get these.
    act(&mut app, UiAction::SetFreeMode(false));
    assert_eq!((count(&app).0, *app.world().resource::<ToolFinish>()), (0, ToolFinish(None)));
}

#[test]
fn a_save_from_before_the_finds_keeps_its_leathers() {
    let mut app = full_game();
    make_fob(&mut app);
    click(&mut app, Do::Send(UiAction::Sell));
    go(&mut app, Place::Choose);
    app.world_mut().resource_mut::<Save>().0.remove_part("finds");
    reload_page(&mut app);
    assert_eq!(notice(&app), "");
    assert_eq!(count(&app).0, 1, "a sold item also counts");
    assert_eq!(*app.world().resource::<ToolFinish>(), ToolFinish(None));
}

#[test]
fn the_stars_and_the_surprise_come_one_after_the_other() {
    let mut app = full_game();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_millis(40),
    ));
    let mut cursor = MessageCursor::<game_ui::RevealCue>::default();
    make_fob(&mut app);
    let mut cues = Vec::new();
    for _ in 0..300 {
        cues.extend(cursor.read(app.world().resource()).copied());
        app.update();
    }
    use game_ui::RevealCue::*;
    let stars = result(&app).stars.iter().filter(|star| star.earned).count();
    let landed: Vec<_> = cues.iter().filter(|cue| matches!(cue, Star { .. })).collect();
    assert_eq!(landed.len(), stars, "{cues:?}");
    let at = |wanted| cues.iter().position(|cue| *cue == wanted);
    assert!(at(Parcel) < at(Find) && at(Find).is_some(), "{cues:?}");
    assert_eq!(cues.last(), Some(&End { skipped: false }));
}
