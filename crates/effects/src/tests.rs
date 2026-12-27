use std::time::Duration;

use bevy::time::TimeUpdateStrategy;
use craft::ecs::{Bench, CraftInput, CraftOutput, CraftPlugin, HeldTool};
use craft::robot::{Player, gestures, play_step};
use craft::{Gesture, ItemWork};
use leather_core::ecs::{ContractPlugin, ToolKick, to_world};
use leather_render::arrange;

use super::*;
use crate::bits::{MOST_LIGHTS, MOST_PIECES};

const FRAME_S: f32 = 1.0 / 60.0;

#[derive(Resource, Default)]
struct Heard(Vec<Impact>);

/// The effects without a window. The camera looks at the bench.
fn game() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, TransformPlugin, ContractPlugin, CraftPlugin, EffectsPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)))
        .init_resource::<Settings>()
        .init_resource::<Drawings>()
        .init_resource::<Heard>()
        .add_systems(Last, |mut new: MessageReader<Impact>, mut heard: ResMut<Heard>| {
            heard.0.extend(new.read());
        });
    app.world_mut().spawn((
        BenchCamera,
        Projection::default(),
        Transform::from_xyz(0.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    app.update();
    app
}

/// Puts an item on the bench, before the work of a step.
fn start(app: &mut App, item: &str, step: &str) {
    let mut work = ItemWork::start(item, "veg_tan", "AB").unwrap();
    while work.step().unwrap().id != step {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    show(app, work);
}

fn show(app: &mut App, work: ItemWork) {
    let world = app.world_mut();
    world.insert_resource(HeldTool(work.tool().map(Into::into)));
    world.insert_resource(arrange(&work));
    world.insert_resource(Bench(work));
    app.update();
    app.world_mut().resource_mut::<Heard>().0.clear();
}

/// The same as `app` does with a gesture.
fn send(app: &mut App, gesture: Gesture) {
    let world = app.world_mut();
    let result = world.resource_mut::<Bench>().0.apply(gesture.clone());
    world.write_message(CraftInput(gesture));
    world.write_message(CraftOutput(result));
    app.update();
}

fn heard(app: &App, tier: Tier) -> usize {
    app.world().resource::<Heard>().0.iter().filter(|impact| impact.tier == tier).count()
}

fn impact(app: &mut App, tier: Tier) {
    let gold = Impact::new(tier).at(Vec3::ZERO).burst(Burst::Gold);
    app.world_mut().write_message(gold);
    app.update();
}

fn wait(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / FRAME_S).ceil() as usize {
        app.update();
    }
}

/// The picture of the camera and its place.
fn camera(app: &mut App) -> (Transform, Transform) {
    let mut cameras =
        app.world_mut().query_filtered::<(&GlobalTransform, &Transform), With<BenchCamera>>();
    let (shown, place) = cameras.single(app.world()).unwrap();
    (shown.compute_transform(), *place)
}

fn is_shaken(app: &mut App) -> bool {
    let (shown, place) = camera(app);
    shown.translation.distance(place.translation) > 1e-4
}

#[test]
fn a_shake_moves_only_the_picture_and_ends() {
    let mut app = game();
    let (_, place) = camera(&mut app);
    impact(&mut app, Tier::Large);
    assert!(is_shaken(&mut app));
    assert_eq!(camera(&mut app).1, place, "the mouse uses this place");
    wait(&mut app, 0.6);
    let (shown, _) = camera(&mut app);
    assert!(app.world().resource::<Shake>().is_over());
    assert!(shown.translation.distance(place.translation) < 1e-6, "it goes back to its place");
    assert!(shown.rotation.angle_between(place.rotation) < 1e-3);
}

#[test]
fn a_small_impact_does_not_shake() {
    let mut app = game();
    impact(&mut app, Tier::Small);
    let (shown, place) = camera(&mut app);
    assert!(shown.translation.distance(place.translation) < 0.02);
}

#[test]
fn the_picture_is_still_while_a_tool_works() {
    let mut app = game();
    app.world_mut().resource_mut::<ToolPose>().effort = 1.0;
    wait(&mut app, 0.3);
    impact(&mut app, Tier::Large);
    assert!(!is_shaken(&mut app));
}

#[test]
fn the_last_cut_shakes_while_the_player_still_holds_the_button() {
    let mut app = game();
    start(&mut app, "key_fob", "cut");
    app.world_mut().resource_mut::<ToolPose>().effort = 1.0;
    wait(&mut app, 0.3);
    play(&mut app);
    assert!(app.world().resource::<Bench>().0.progress() >= 1.0);
    wait(&mut app, 0.05);
    assert!(is_shaken(&mut app));
}

#[test]
fn the_settings_stop_the_shake_and_the_glow() {
    for settings in
        [Settings { shake: 0.0, ..default() }, Settings { less_motion: true, ..default() }]
    {
        let mut app = game();
        app.insert_resource(settings);
        impact(&mut app, Tier::Large);
        assert!(!is_shaken(&mut app));
    }
    for fewer_flashes in [false, true] {
        let mut app = game();
        app.insert_resource(Settings { fewer_flashes, ..default() });
        impact(&mut app, Tier::Large);
        let bits = app.world().resource::<Bits>();
        assert_eq!(bits.iter().any(|bit| bit.kind == Kind::Glow), !fewer_flashes);
        assert!(bits.iter().any(|bit| bit.kind == Kind::Spark), "the player still sees it");
    }
}

#[test]
fn a_stop_ends_and_the_bits_go_away() {
    let mut app = game();
    impact(&mut app, Tier::Large);
    // The second one comes during the stop.
    app.update();
    impact(&mut app, Tier::Large);
    let start = app.world().resource::<Bits>().iter().next().unwrap().at;
    assert!(app.world().resource::<Kick>().is_stopped());
    app.update();
    assert_eq!(app.world().resource::<Bits>().iter().next().unwrap().at, start, "it stops");
    wait(&mut app, 0.15);
    assert!(!app.world().resource::<Kick>().is_stopped());
    assert!(app.world().resource::<ToolKick>().stop.is_none());
    wait(&mut app, 1.3);
    assert!(app.world().resource::<Bits>().is_empty());
    assert_eq!(*app.world().resource::<ToolKick>(), ToolKick::default());
}

#[test]
fn many_impacts_become_small_and_large_ones_are_rare() {
    let mut pace = Pace::default();
    let mut count = [0; 3];
    for _ in 0..60 {
        count[pace.limit(Tier::Large) as usize] += 1;
        pace.now += FRAME_S;
    }
    assert!(count[2] <= 3, "not more than three large flashes in one second: {count:?}");
    assert!(count[1] <= 9, "{count:?}");
}

#[test]
fn a_hit_and_its_combo_are_one_moment() {
    let mut pace = Pace { now: 3.0, ..default() };
    assert_eq!(pace.limit(Tier::Medium), Tier::Medium);
    assert_eq!(pace.limit(Tier::Medium), Tier::Medium);
    pace.now += FRAME_S;
    assert_eq!(pace.limit(Tier::Medium), Tier::Small);
}

#[test]
fn the_number_of_bits_has_a_limit() {
    let mut bits = Bits::default();
    for kind in [Kind::Crumb, Kind::Puff] {
        bits.spray(Spray { count: 5000.0, ..Spray::new(kind) });
    }
    let pieces = bits.iter().filter(|bit| bit.kind.is_piece()).count();
    assert!(pieces <= MOST_PIECES && bits.iter().count() - pieces <= MOST_LIGHTS);
    bits.step(FRAME_S);
    let before = bits.iter().count();
    bits.spray(Spray { count: 5000.0, ..Spray::new(Kind::Spark) });
    assert!(bits.iter().count() - before < 10, "the time gives new bits");
}

#[test]
fn a_full_hit_is_stronger_than_a_weak_one() {
    let hits = |force: f32| {
        let mut app = game();
        start(&mut app, "key_fob", "punch");
        let next = app.world().resource::<Bench>().0.next_hit().unwrap();
        send(&mut app, Gesture::Hit { at: next.at, angle_rad: next.angle_rad, force });
        let at = app.world().resource::<Heard>().0[0].at.unwrap();
        assert!(at.distance(to_world(next.at, at.y * 10.0)) < 1e-3, "it is at the hole");
        let bits = app.world().resource::<Bits>().iter().count();
        (heard(&app, Tier::Small), heard(&app, Tier::Medium), bits)
    };
    let (weak, full) = (hits(0.3), hits(1.0));
    assert_eq!((weak.0, weak.1), (1, 0));
    assert_eq!((full.0, full.1), (0, 1));
    assert!(weak.2 > 0 && full.2 > weak.2, "{weak:?} {full:?}");
}

#[test]
fn a_tool_goes_up_before_a_hit_and_down_at_the_hit() {
    let mut app = game();
    start(&mut app, "key_fob", "punch");
    *app.world_mut().resource_mut::<ToolPose>() =
        ToolPose { visible: true, effort: 1.0, ..default() };
    wait(&mut app, 0.3);
    let high = app.world().resource::<ToolKick>().lift_mm;
    assert!(high > 6.0, "{high}");
    app.world_mut().resource_mut::<ToolPose>().effort = 0.0;
    let next = app.world().resource::<Bench>().0.next_hit().unwrap();
    send(&mut app, Gesture::Hit { at: next.at, angle_rad: next.angle_rad, force: 1.0 });
    let kick = app.world().resource::<ToolKick>().clone();
    assert!(kick.lift_mm < 1.0 && kick.length < 1.0, "{kick:?}");
    assert!(kick.stop.is_some());
    wait(&mut app, 1.0);
    assert_eq!(*app.world().resource::<ToolKick>(), ToolKick::default());
}

/// Plays a step in small parts, as a player does.
fn play(app: &mut App) {
    for _ in 0..20_000 {
        let work = &app.world().resource::<Bench>().0;
        let next = gestures(work, &Player::PERFECT);
        if next.is_empty() || work.progress() >= 1.0 {
            return;
        }
        for gesture in next {
            send(app, gesture);
        }
    }
    panic!("the step does not end");
}

#[test]
fn a_free_piece_is_large_and_a_complete_step_is_gold() {
    let mut app = game();
    start(&mut app, "key_fob", "cut");
    play(&mut app);
    let pieces = app.world().resource::<Bench>().0.job().pieces().count();
    assert_eq!(heard(&app, Tier::Large), pieces);
    let is_gold = |app: &App| {
        let heard = &app.world().resource::<Heard>().0;
        heard.iter().filter(|impact| impact.burst == Burst::Gold).count()
    };
    assert_eq!(is_gold(&app), 1);
    // The player already saw the end of this step.
    send(&mut app, Gesture::NextStep);
    assert_eq!(is_gold(&app), 1);
}

#[test]
fn each_step_of_an_item_has_an_answer() {
    for item in ["key_fob", "card_holder"] {
        let mut app = game();
        show(&mut app, ItemWork::start(item, "veg_tan", "AB").unwrap());
        while let Some(step) = app.world().resource::<Bench>().0.step() {
            let before = app.world().resource::<Heard>().0.len();
            play(&mut app);
            assert!(app.world().resource::<Heard>().0.len() > before, "{item} {}", step.id);
            send(&mut app, Gesture::NextStep);
        }
        assert_eq!(app.world().resource::<Heard>().0.last().unwrap().tier, Tier::Large);
        app.world_mut().remove_resource::<Bench>();
        wait(&mut app, 1.3);
        assert!(app.world().resource::<Bits>().is_empty());
    }
}
