//! A careless hand gives a cut at the wrong place, but never a rough edge.

use craft::robot::{Player, play_step};
use craft::{Gesture, ItemWork, MAX_LINE_ERROR_MM, Target};
use leather_core::{Point, angle_along, distance_to_path, path_length, point_along, signed_area};
use leather_data::{StepKind, catalog};

/// A simple source of numbers from -1 to 1.
struct Chance(u32);

impl Chance {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 23) as f32 - 1.0
    }
}

/// The cut step of an item, before the first cut.
fn before_cut(item: &str) -> Option<ItemWork> {
    let leather = &catalog().item(item)?.leathers.first()?.leather;
    let mut work = ItemWork::start(item, leather, "AB").ok()?;
    while work.step()?.action.kind() != StepKind::Cut {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).unwrap();
    }
    Some(work)
}

/// Goes along each line from 1 to 4 places, in the two directions. The hand trembles, and it goes
/// slowly from one side to the other.
fn cut_carelessly(work: &mut ItemWork, chance: &mut Chance, tremble_mm: f32, sway_mm: f32) {
    let Target::Paths(paths) = work.target() else { panic!("a cut") };
    for path in &paths {
        let length = path_length(&path.path);
        let parts = 1 + ((chance.next() + 1.0) * 2.0) as usize;
        let mut order: Vec<usize> = (0..parts).collect();
        if chance.next() > 0.0 {
            order.reverse();
        }
        for part in order {
            let (from, to) = (part as f32 / parts as f32, (part + 1) as f32 / parts as f32);
            let back = chance.next() > 0.0;
            let phase = chance.next() * 3.0;
            let count = (length * (to - from) / 0.7).ceil().max(1.0) as usize;
            for i in 0..=count {
                let along = if back { count - i } else { i } as f32 / count as f32;
                let mm = length * (from + (to - from) * along);
                let (at, angle) = (point_along(&path.path, mm), angle_along(&path.path, mm));
                let side = sway_mm * (mm / 15.0 + phase).sin();
                let at = Point {
                    x: at.x - side * angle.sin() + tremble_mm * chance.next(),
                    y: at.y + side * angle.cos() + tremble_mm * chance.next(),
                };
                work.apply(Gesture::Follow { at }).unwrap();
            }
            work.apply(Gesture::Lift).unwrap();
        }
    }
    // What is still open.
    play_step(work, &Player::PERFECT);
}

fn cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    let side = |p: Point, q: Point, r: Point| {
        (q.x - p.x) as f64 * (r.y - p.y) as f64 - (q.y - p.y) as f64 * (r.x - p.x) as f64
    };
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// The faults of a rough edge.
fn faults(outline: &[Point], pattern: &[Point]) -> Vec<String> {
    let mut faults = Vec::new();
    let n = outline.len();
    let at = |i: usize| outline[i % n];
    for i in 0..n {
        for j in i + 2..n {
            if (j + 1) % n != i && cross(at(i), at(i + 1), at(j), at(j + 1)) {
                faults.push(format!("crosses itself at {:?}", at(i)));
            }
        }
    }
    let closed: Vec<Point> = pattern.iter().chain(pattern.first()).copied().collect();
    let line: Vec<Point> = outline.iter().chain(outline.first()).copied().collect();
    let turn = |line: &[Point], mm: f32| {
        const NEAR_MM: f32 = 0.6;
        let length = path_length(line);
        let p = |mm: f32| point_along(line, mm.rem_euclid(length));
        let (a, b, c) = (p(mm - NEAR_MM), p(mm), p(mm + NEAR_MM));
        let way = |a: Point, b: Point| (b.y - a.y).atan2(b.x - a.x);
        let turn = way(b, c) - way(a, b);
        turn.sin().atan2(turn.cos()).abs().to_degrees()
    };
    let corners: Vec<Point> = (0..(path_length(&closed) / 0.2) as usize)
        .map(|i| i as f32 * 0.2)
        .filter(|mm| turn(&closed, *mm) > 12.0)
        .map(|mm| point_along(&closed, mm))
        .collect();
    for i in 0..(path_length(&line) / 0.2) as usize {
        let mm = i as f32 * 0.2;
        let (p, turn) = (point_along(&line, mm), turn(&line, mm));
        if turn > 25.0 && !corners.iter().any(|c| c.distance(p) < 5.0) {
            faults.push(format!("turns by {turn:.0} degrees at {p:?}"));
        }
        // The two strokes of a narrow corner meet farther away.
        if distance_to_path(p, &closed) > 2.0 * MAX_LINE_ERROR_MM {
            faults.push(format!("is too far away at {p:?}"));
        }
    }
    faults
}

fn check(share: usize) {
    let items = catalog().items.iter().enumerate().filter(|(i, _)| i % 4 == share);
    let mut all = Vec::new();
    let mut cuts = 0;
    for (i, item) in items {
        for (n, (tremble_mm, sway_mm)) in [(0.4, 0.5), (1.5, 1.5), (0.0, 6.0)].iter().enumerate() {
            let Some(mut work) = before_cut(&item.id) else { continue };
            let mut chance = Chance((i * 10 + n) as u32);
            cut_carelessly(&mut work, &mut chance, *tremble_mm, *sway_mm);
            assert_eq!(ItemWork::from_text(&work.to_text()).unwrap(), work);
            let job = work.job();
            for piece in job.pieces().filter(|piece| !piece.ready_cut) {
                let view = work.piece_view(&piece.id);
                if !view.cut_free {
                    continue;
                }
                cuts += 1;
                let pattern = job.cut_outline(piece);
                assert!(signed_area(&view.outline) > 0.0);
                for fault in faults(&view.outline, pattern) {
                    all.push(format!("{} {} hand {n}: {fault}", item.id, piece.id));
                }
            }
        }
    }
    assert!(cuts > 20, "{cuts}");
    assert!(all.is_empty(), "{} faults in {cuts} cuts:\n{}", all.len(), all.join("\n"));
}

#[test]
fn a_careless_hand_makes_clean_edges_1() {
    check(0);
}

#[test]
fn a_careless_hand_makes_clean_edges_2() {
    check(1);
}

#[test]
fn a_careless_hand_makes_clean_edges_3() {
    check(2);
}

#[test]
fn a_careless_hand_makes_clean_edges_4() {
    check(3);
}

/// The same work as an old version of the game kept it: each tremble of the hand is in the record.
fn old_text(work: &ItemWork, chance: &mut Chance) -> String {
    let mut text: serde_json::Value = serde_json::from_str(&work.to_text()).unwrap();
    text.as_object_mut().unwrap().remove("steady");
    let last = text["log"].as_array_mut().unwrap().last_mut().unwrap();
    for path in last["paths"].as_array_mut().unwrap() {
        let ints: Vec<i64> =
            path["points"].as_array().unwrap().iter().map(|n| n.as_i64().unwrap()).collect();
        let (mut x, mut y) = (0, 0);
        let points = ints.chunks_exact(2).map(|step| {
            (x, y) = (x + step[0], y + step[1]);
            Point { x: x as f32 / 100.0, y: y as f32 / 100.0 }
        });
        let points: Vec<Point> = points.collect();
        let count = path_length(&points).ceil().max(1.0) as usize;
        let (mut x, mut y) = (0, 0);
        let mut old = Vec::new();
        for i in 0..=count {
            let p = point_along(&points, path_length(&points) * i as f32 / count as f32);
            let rough = |mm: f32, chance: &mut Chance| ((mm + 1.5 * chance.next()) * 100.0) as i64;
            let to = (rough(p.x, chance), rough(p.y, chance));
            old.extend([to.0 - x, to.1 - y]);
            (x, y) = to;
        }
        path["points"] = old.into();
    }
    text.to_string()
}

#[test]
fn an_old_rough_cut_becomes_clean() {
    for (i, id) in ["key_fob", "card_holder", "belt", "satchel", "hat"].into_iter().enumerate() {
        let mut work = before_cut(id).unwrap();
        play_step(&mut work, &Player::PERFECT);
        let text = old_text(&work, &mut Chance(i as u32));
        let new = ItemWork::from_text(&text).unwrap();
        assert_eq!(new.progress(), 1.0, "{id}");
        assert!(new.can_go_next());
        let job = new.job();
        let cut = job.pieces().filter(|p| new.piece_view(&p.id).cut_free && !p.ready_cut);
        let mut pieces = 0;
        for piece in cut {
            pieces += 1;
            let view = new.piece_view(&piece.id);
            let faults = faults(&view.outline, job.cut_outline(piece));
            assert!(faults.is_empty(), "{id} {}: {faults:?}", piece.id);
        }
        assert!(pieces > 0);
        assert_eq!(ItemWork::from_text(&new.to_text()).unwrap(), new, "{id}");
    }
}
