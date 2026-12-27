//! Combos and the live score in the full game.

use craft::ecs::LiveScore;
use game_ui::guide::{ScoreResult, ScoreView, StepResult};
use leather_core::ecs::Impact;

use super::*;

fn game_with_levels() -> App {
    let mut app = game();
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    app
}

fn live(app: &App) -> &LiveScore {
    app.world().resource::<LiveScore>()
}

fn view(app: &App) -> ScoreView {
    *app.world().resource::<ScoreView>()
}

fn result(app: &App) -> ScoreResult {
    *app.world().resource::<ScoreResult>()
}

fn pull(app: &mut App, tension: f32) {
    send(app, Gesture::Pull { tension });
}

fn finish(app: &mut App, item: &str, player: Player) {
    start(app, item, "veg_tan");
    command(app, Command::Play { until: Some("end".into()), player });
    assert_eq!(place(app), Place::Result);
}

#[test]
fn good_stitches_make_a_combo_with_notes() {
    #[derive(Resource, Default)]
    struct Notes(Vec<u8>);
    let mut app = game_with_levels();
    app.init_resource::<Notes>().add_systems(
        Last,
        |mut impacts: MessageReader<Impact>, mut notes: ResMut<Notes>| {
            notes.0.extend(impacts.read().filter_map(|impact| impact.note));
        },
    );
    start(&mut app, "folding_wallet", "veg_tan");
    play_to(&mut app, "stitch_rim");
    app.world_mut().resource_mut::<LiveScore>().reset();
    app.world_mut().resource_mut::<Notes>().0.clear();
    (0..6).for_each(|_| pull(&mut app, 1.0));
    let shown = view(&app);
    assert!(shown.on && shown.shows_points);
    assert_eq!((shown.combo, shown.multiplier, shown.points), (6, 2, 800));
    assert_eq!((shown.from, shown.next), (5, Some(15)));
    assert_eq!(app.world().resource::<Notes>().0, [0, 1, 2, 3, 4, 5]);

    pull(&mut app, 1.45);
    let shown = view(&app);
    assert_eq!((shown.combo, shown.best_combo, shown.multiplier), (0, 6, 1));
    assert_eq!(shown.points, 810, "a mistake takes no points away");
}

#[test]
fn the_score_continues_after_a_restart() {
    let mut app = game();
    start(&mut app, "folding_wallet", "veg_tan");
    play_to(&mut app, "stitch_rim");
    (0..3).for_each(|_| pull(&mut app, 1.0));
    let before = live(&app).run.clone();
    assert!(before.combo > 3 && before.points > 0);
    let mut app = restart(app);
    assert_eq!(live(&app).run, before);
    pull(&mut app, 1.0);
    assert_eq!(live(&app).run.combo, before.combo + 1);
}

#[test]
fn work_from_an_old_save_starts_at_0() {
    let mut app = game();
    start(&mut app, "folding_wallet", "veg_tan");
    play_to(&mut app, "stitch_rim");
    pull(&mut app, 1.0);
    app.world_mut().resource_mut::<Save>().0.remove_part("score/bench/folding_wallet/veg_tan");
    let mut app = restart(app);
    assert_eq!((live(&app).run.points, live(&app).run.combo), (0, 0));
    pull(&mut app, 1.0);
    assert_eq!((live(&app).run.points, live(&app).run.combo), (100, 1));
}

#[test]
fn the_step_score_tells_its_points() {
    let mut app = game_with_levels();
    start(&mut app, "key_fob", "veg_tan");
    play_to(&mut app, "cut");
    let step = app.world().resource::<StepResult>();
    assert_eq!((step.score, step.points, step.clean), (100, 2000, true));
}

#[test]
fn a_finished_level_keeps_its_best_points() {
    let mut app = game_with_levels();
    finish(&mut app, "key_fob", Player { error_mm: 0.6, tension: 1.0 });
    let first = result(&app);
    assert!(first.points > 0 && first.share < 80, "{first:?}");
    assert_eq!(first.best_before, None);
    assert!(!view(&app).on, "the work is complete");
    assert!(app.world().resource::<Save>().0.part("score/bench/key_fob/veg_tan").is_none());

    finish(&mut app, "key_fob", Player::PERFECT);
    let second = result(&app);
    assert_eq!((second.best_before, second.share), (Some(first.points), 100));
    assert_eq!((second.perfect, second.best_combo), (second.beats, second.beats));

    // The best points are in the save.
    let mut app = restart(app);
    app.world_mut().resource_mut::<Stages>().levels = true;
    settle(&mut app);
    finish(&mut app, "key_fob", Player { error_mm: 0.6, tension: 1.0 });
    assert_eq!(result(&app).best_before, Some(second.points));
}

#[test]
fn a_chain_keeps_the_combo_for_the_next_item() {
    let mut app = game();
    start(&mut app, "key_fob", "veg_tan");
    {
        let mut live = app.world_mut().resource_mut::<LiveScore>();
        live.chain = true;
        live.reset();
    }
    finish(&mut app, "key_fob", Player::PERFECT);
    let first = live(&app).run.clone();
    assert!(first.combo > 50);
    finish(&mut app, "coaster", Player::PERFECT);
    assert!(live(&app).run.combo > first.combo && live(&app).run.points > first.points);
    assert!(!view(&app).shows_points);
}
