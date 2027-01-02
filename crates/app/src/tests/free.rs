//! Free mode: all is open, and the normal game does not change.

use character::Wardrobe;
use game_ui::guide::{LevelResult, Levels};
use game_ui::nav::Do;
use leather_core::ecs::RoomThings;
use shop::{Mode, Shop};

use super::progress::{can_start, click, full_game, reload_page};
use super::trade::{CAREFUL, coins, play};
use super::*;
use crate::views::{ITEMS, LEATHERS};

fn set_free(app: &mut App, on: bool) {
    click(app, Do::Send(UiAction::SetFreeMode(on)));
    assert_eq!(app.world().resource::<Stages>().free, on);
    assert_eq!(app.world().resource::<Stages>().shop, !on);
}

fn levels(app: &App) -> &Levels {
    app.world().resource::<Levels>()
}

fn stars(app: &App) -> usize {
    let levels = levels(app).groups.iter().flat_map(|group| &group.levels);
    levels.map(|level| level.earned()).sum()
}

fn shelf(app: &App) -> Vec<&str> {
    app.world().resource::<Shelf>().items.iter().map(|item| item.name.as_str()).collect()
}

fn choice(app: &App) -> Choice {
    app.world().resource::<Choice>().clone()
}

pub fn open(app: &mut App, item: &str, leather: &str) {
    click(app, Do::SelectLeather(leather.into()));
    click(app, Do::PickLevel(item.into()));
    if place(app) == Place::Leather {
        click(app, Do::Start);
    }
    assert_eq!(place(app), Place::Bench, "{item} {leather}: {}", notice(app));
}

#[test]
fn a_new_player_can_start_each_item_in_each_leather_that_suits_it() {
    let mut app = full_game();
    set_free(&mut app, true);
    assert_eq!(levels(&app).groups.iter().map(|group| group.levels.len()).sum::<usize>(), 40);
    let catalog = app.world().resource::<Catalog>();
    assert_eq!((catalog.items.len(), catalog.leathers.len()), (40, 24));
    assert!(catalog.items.iter().all(|item| item.locked.is_none()));
    assert!(catalog.leathers.iter().all(|leather| leather.locked.is_none()));
    assert!(catalog.to_buy.is_none());
    assert_eq!(choice(&app).item.as_deref(), Some("key_fob"), "the easy items are first");
    for item in ITEMS {
        for leather in LEATHERS {
            if leather_data::catalog().job(item, leather).is_err() {
                continue;
            }
            click(&mut app, Do::SelectLeather(leather.into()));
            click(&mut app, Do::PickLevel(item.into()));
            if place(&app) == Place::Leather {
                assert_eq!(can_start(&app), Ok(()), "{item} {leather}");
                click(&mut app, Do::Start);
            }
            assert_eq!(place(&app), Place::Bench, "{item} {leather}: {}", notice(&app));
            assert_eq!((work(&app).item(), work(&app).leather()), (item, leather));
            go(&mut app, Place::Choose);
        }
    }
}

#[test]
fn a_hard_item_can_be_finished_and_the_normal_game_does_not_change() {
    let mut app = full_game();
    open(&mut app, "key_fob", "veg_tan/scrap");
    play(&mut app, "end", CAREFUL);
    go(&mut app, Place::Choose);
    let before: Shop = save(&app).shop().clone();
    let normal_stars = stars(&app);
    assert!(normal_stars > 0);

    set_free(&mut app, true);
    assert_eq!(shelf(&app), [""; 0]);
    assert_eq!(stars(&app), 0);
    assert_eq!(app.world().resource::<RoomThings>().0.len(), 10, "the room has all things");
    open(&mut app, "satchel", "bridle");
    play(&mut app, "end", CAREFUL);
    assert_eq!(place(&app), Place::Result, "at {}: {}", step(&app), notice(&app));
    let result = app.world().resource::<LevelResult>();
    assert!(result.stars[0].earned && result.new_level.is_none());
    assert_eq!(result.next.as_deref(), Some("backpack"), "the player goes on from this level");
    let result = app.world().resource::<ResultView>();
    assert!(result.price.is_none() && result.order.is_none() && !result.practice);
    act(&mut app, UiAction::PutOnShelf);
    go(&mut app, Place::Choose);
    assert_eq!(shelf(&app), ["Satchel"]);
    let free_stars = stars(&app);
    assert!(free_stars > 0);

    // The same after a reload.
    reload_page(&mut app);
    assert!(app.world().resource::<Stages>().free);
    assert_eq!((shelf(&app), stars(&app)), (vec!["Satchel"], free_stars));

    set_free(&mut app, false);
    assert_eq!(*save(&app).shop(), before);
    assert_eq!((shelf(&app), stars(&app)), (vec!["Key fob"], normal_stars));
    assert_eq!(coins(&app), before.coins());
    assert_eq!(levels(&app).groups.len(), 1, "only the key fob is made");
    reload_page(&mut app);
    assert!(!app.world().resource::<Stages>().free);
    assert_eq!((shelf(&app), stars(&app)), (vec!["Key fob"], normal_stars));
    assert_eq!(*save(&app).shop(), before, "the free items do not go to the shop");

    set_free(&mut app, true);
    assert_eq!((shelf(&app), stars(&app)), (vec!["Satchel"], free_stars));
}

#[test]
fn unfinished_work_stays_in_its_mode() {
    let mut app = full_game();
    open(&mut app, "key_fob", "veg_tan/scrap");
    play(&mut app, "cut", CAREFUL);
    let normal = work(&app).clone();
    go(&mut app, Place::Choose);

    set_free(&mut app, true);
    // The same item starts from the beginning here.
    open(&mut app, "key_fob", "veg_tan");
    assert_eq!(step(&app), "choose");
    go(&mut app, Place::Choose);
    open(&mut app, "card_holder", "goatskin");
    play(&mut app, "cut", CAREFUL);
    let free = work(&app).clone();
    // A reload opens the bench again.
    reload_page(&mut app);
    assert_eq!(place(&app), Place::Bench);
    assert!(*work(&app) == free);
    go(&mut app, Place::Choose);
    reload_page(&mut app);
    app.insert_resource(Choice::default());
    // The leather of this work is selected.
    click(&mut app, Do::PickLevel("card_holder".into()));
    assert_eq!(choice(&app).leather.as_deref(), Some("goatskin"));
    click(&mut app, Do::Start);
    assert!(*work(&app) == free);
    go(&mut app, Place::Choose);

    set_free(&mut app, false);
    assert_eq!(choice(&app).item.as_deref(), Some("key_fob"), "the unfinished work is selected");
    assert_eq!(can_start(&app), Ok(()));
    click(&mut app, Do::Start);
    assert!(*work(&app) == normal);
    assert_eq!(save(&app).shop().job(Mode::Shop).unwrap().item, "key_fob");
    play(&mut app, "end", CAREFUL);
    assert_eq!(place(&app), Place::Result);
    go(&mut app, Place::Choose);

    set_free(&mut app, true);
    open(&mut app, "card_holder", "goatskin");
    assert!(*work(&app) == free);
}

#[test]
fn an_item_can_be_made_again() {
    let mut app = full_game();
    // The normal game remembers the grade of the leather.
    open(&mut app, "key_fob", "veg_tan/scrap");
    go(&mut app, Place::Choose);
    set_free(&mut app, true);
    open(&mut app, "coaster", "bridle");
    play(&mut app, "cut", CAREFUL);
    act(&mut app, UiAction::StartOver);
    assert_eq!((place(&app), step(&app)), (Place::Bench, "choose"), "{}", notice(&app));
    play(&mut app, "end", CAREFUL);
    click(&mut app, Do::Send(UiAction::MakeAgain));
    assert_eq!((place(&app), step(&app)), (Place::Bench, "choose"), "{}", notice(&app));
    assert_eq!((work(&app).item(), work(&app).leather()), ("coaster", "bridle"));
}

#[test]
fn the_mode_does_not_change_while_an_item_is_on_the_bench() {
    let mut app = full_game();
    open(&mut app, "key_fob", "veg_tan/scrap");
    act(&mut app, UiAction::SetFreeMode(true));
    assert!(!app.world().resource::<Stages>().free);
    assert_eq!(place(&app), Place::Bench);
}

#[test]
fn free_mode_has_the_help_of_the_best_tools() {
    let quality = |free: bool| {
        let mut app = full_game();
        if free {
            set_free(&mut app, true);
        }
        open(&mut app, "key_fob", if free { "veg_tan" } else { "veg_tan/scrap" });
        play(&mut app, "end", Player { error_mm: 1.2, tension: 1.3 });
        app.world().resource::<ResultView>().quality
    };
    let (normal, free) = (quality(false), quality(true));
    assert!(free > normal, "{normal} {free}");
}

#[test]
fn the_character_wears_the_items_of_the_mode() {
    let mut app = full_game();
    let worn = |app: &App| app.world().resource::<PlayerLook>().0.worn.clone();
    set_free(&mut app, true);
    open(&mut app, "belt", "veg_tan");
    play(&mut app, "end", CAREFUL);
    go(&mut app, Place::Character);
    let wardrobe = app.world().resource::<Wardrobe>();
    let belt = wardrobe.items()[0].id;
    let mut look = app.world().resource::<PlayerLook>().0.clone();
    wardrobe.put_on(&mut look, belt);
    look.values.set("height", 0.5);
    app.world_mut().resource_mut::<PlayerLook>().0 = look.clone();
    settle(&mut app);
    go(&mut app, Place::Choose);
    set_free(&mut app, false);
    assert_eq!(worn(&app), [0; 0]);
    let normal = &app.world().resource::<PlayerLook>().0;
    assert_eq!(normal.values, look.values, "the body is the same in both modes");
    set_free(&mut app, true);
    reload_page(&mut app);
    assert_eq!(worn(&app), [belt]);
}

#[test]
fn help_does_not_start_again_after_a_change_of_the_mode() {
    use crate::levels::Progress;
    let mut app = full_game();
    assert!(app.world().resource::<Progress>().is_first_item());
    open(&mut app, "key_fob", "veg_tan/scrap");
    play(&mut app, "end", CAREFUL);
    go(&mut app, Place::Choose);
    set_free(&mut app, true);
    let progress = app.world().resource::<Progress>();
    assert!(!progress.is_first_item());
    assert!(!progress.is_learning(leather_data::StepKind::Cut));
}

#[test]
fn a_new_game_goes_back_to_the_normal_game() {
    let mut app = full_game();
    set_free(&mut app, true);
    open(&mut app, "coaster", "veg_tan");
    play(&mut app, "end", CAREFUL);
    go(&mut app, Place::Choose);
    app.world_mut().write_message(SaveInput::NewGame);
    settle(&mut app);
    let stages = app.world().resource::<Stages>();
    assert!(!stages.free && stages.shop);
    set_free(&mut app, true);
    assert_eq!(shelf(&app), [""; 0]);
}

/// Changes the mode at many places, and checks that the player can always go on.
#[test]
fn a_player_who_changes_the_mode_often_can_always_go_on() {
    let mut app = full_game();
    let mut free = false;
    for (n, item) in ITEMS.into_iter().enumerate() {
        free = !free;
        set_free(&mut app, free);
        // In the normal game the player has only free scrap.
        let item = if free { item } else { "key_fob" };
        click(&mut app, Do::PickLevel(item.into()));
        if place(&app) == Place::Leather {
            assert_eq!(can_start(&app), Ok(()), "{item} free: {free}, {:?}", choice(&app));
            click(&mut app, Do::Start);
        }
        assert_eq!((place(&app), work(&app).item()), (Place::Bench, item), "{}", notice(&app));
        command(&mut app, Command::Play { until: None, player: CAREFUL });
        let first = step(&app).to_string();
        act(&mut app, UiAction::NextStep);
        assert_ne!(step(&app), first, "{item} free: {free}: {}", notice(&app));
        // The key fob is finished after some rounds.
        if n % 3 == 0 && place(&app) == Place::Bench {
            reload_page(&mut app);
            assert_eq!(place(&app), Place::Bench, "{item} free: {free}: {}", notice(&app));
        }
        go(&mut app, Place::Choose);
    }
}
