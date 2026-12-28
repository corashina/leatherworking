//! Rush mode: one press is one action.

use craft::ecs::Quick;
use craft::rush::all_pieces;
use leather_data::catalog;

use super::*;

/// The bench with this piece of rush mode.
fn piece(id: &str) -> Game {
    let mut game = Game::empty();
    game.0.insert_resource(Quick(true)).insert_resource(Bench(work(id)));
    game.settle();
    game
}

fn work(id: &str) -> ItemWork {
    let piece = all_pieces().into_iter().find(|piece| piece.item == id).unwrap();
    piece.start().unwrap()
}

#[test]
fn a_click_is_a_full_hit_at_the_press() {
    let mut g = piece("rush_zigzag");
    for count in 1..=5 {
        g.point(g.next().at);
        g.press();
        g.frames(1);
        let hits = hits(&g);
        assert_eq!((hits.len(), hits.last().unwrap().2), (count, 1.0), "before the release");
        g.release();
        g.frames(1);
        assert_eq!(super::hits(&g).len(), count, "the release does nothing");
    }
    assert!(g.work().can_go_next());
}

#[test]
fn a_long_pull_is_a_correct_stitch_before_the_release() {
    // The mouse can also jump far in one frame.
    for far in [16.0, 60.0] {
        let mut g = piece("rush_seam");
        let next = g.work().next_place().unwrap();
        let (sin, cos) = next.angle_rad.sin_cos();
        g.point(next.at);
        g.press();
        g.frames(1);
        g.point(shifted(next.at, -8.0 * sin, 8.0 * cos));
        g.frames(1);
        assert!(!g.actions().iter().any(|a| matches!(a, Gesture::Pull { .. })), "too short");
        g.point(shifted(next.at, -far * sin, far * cos));
        g.frames(3);
        let tension = |a: &Gesture| match a {
            Gesture::Pull { tension } => Some(*tension),
            _ => None,
        };
        let pulls: Vec<f32> = g.actions().iter().filter_map(tension).collect();
        assert_eq!(pulls.len(), 1);
        assert!((pulls[0] - 1.0).abs() < 0.01, "{pulls:?}");
    }
}

#[test]
fn the_keys_for_a_step_and_a_row_do_nothing() {
    let mut g = piece("rush_row");
    g.point(g.next().at);
    g.press();
    g.release();
    g.frames(2);
    let before = g.actions().len();
    g.key(KeyCode::KeyF);
    g.key(KeyCode::Enter);
    assert_eq!(g.actions().len(), before);
}

/// The next piece comes while the button is still down.
#[test]
fn a_new_piece_waits_for_a_new_press() {
    let mut g = piece("rush_ring");
    g.point(g.next().at);
    g.press();
    g.frames(1);
    g.0.insert_resource(Bench(work("rush_dye")));
    g.frames(30);
    assert_eq!(g.work().progress(), 0.0);
    g.release();
    g.frames(1);
    g.press();
    g.frames(30);
    assert!(g.work().progress() > 0.0);
}

#[test]
fn the_mouse_makes_each_piece_and_a_good_player_gets_a_good_score() {
    for rush in &catalog().rush {
        let id = rush.item.id.as_str();
        let mut g = piece(id);
        for _ in 0..40 {
            if g.work().can_go_next() {
                break;
            }
            g.work_on_piece();
        }
        assert!(g.work().can_go_next(), "{id}");
        let mut work = g.work().clone();
        work.apply(Gesture::NextStep).unwrap();
        let (_, score) = work.step_scores().pop().unwrap();
        assert!(score >= 90, "{id}: {score}");
    }
}

/// The player does not lift the knife at a sharp corner.
#[test]
fn one_stroke_goes_around_each_shape() {
    for rush in catalog().rush.iter().filter(|rush| rush.practise[0].starts_with("cut_")) {
        let id = rush.item.id.as_str();
        let mut g = piece(id);
        let outline = &rush.item.pieces[0].outline.0;
        // It starts in the middle of a line, and goes a little over the start.
        let start = outline[0].lerp(outline[1], 0.5);
        let mut path = vec![start];
        path.extend(outline[1..].iter().chain(&outline[..2]).copied());
        g.drag(&path, 4.0);
        assert!(g.work().can_go_next(), "{id}: {}", g.work().progress());
    }
}
