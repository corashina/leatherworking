//! Stars bring small things into the workshop. The list of things needs no place in the save: the
//! number of stars gives it. In free mode the workshop has all things.

use bevy::prelude::*;
use game_ui::guide::{NearGoal, Thing};
use game_ui::view::Stages;
use leather_core::ecs::RoomThings;

use crate::levels::Progress;

/// The stars, the id for the crate `workshop`, and the name in the text. All levels have 120 stars.
const THINGS: [(usize, &str, &str); 10] = [
    (3, "small_plant", "a small plant"),
    (8, "mug", "a mug"),
    (15, "brass_lamp", "a brass lamp"),
    (24, "record_player", "a record player"),
    (34, "teapot", "a teapot"),
    (45, "wall_picture", "a picture for the wall"),
    (57, "wall_clock", "a wall clock"),
    (72, "small_lights", "a row of small lights"),
    (90, "flowers", "a vase of flowers"),
    (120, "golden_star", "a golden star"),
];

pub fn all() -> Vec<Thing> {
    THINGS.iter().map(|&(stars, _, name)| Thing { name: name.into(), stars }).collect()
}

/// The names of the things that come between two numbers of stars.
pub fn new(before: usize, now: usize) -> Vec<String> {
    let is_new = |(stars, ..): &&(usize, &str, &str)| (before + 1..=now).contains(stars);
    THINGS.iter().filter(is_new).map(|(_, _, name)| (*name).into()).collect()
}

/// The nearest thing that is not in the workshop. `before` and `now` are numbers of stars.
pub fn near(before: usize, now: usize) -> Option<NearGoal> {
    let i = THINGS.iter().position(|(stars, ..)| *stars > now)?;
    let (all, _, name) = THINGS[i];
    // The row of stitches starts at the thing before.
    let start = i.checked_sub(1).map_or(0, |i| THINGS[i].0);
    let more = match all - now {
        1 => "1 more star".into(),
        n => format!("{n} more stars"),
    };
    Some(NearGoal {
        text: format!("{more} for {name}"),
        before: before.saturating_sub(start),
        done: now - start,
        all: all - start,
    })
}

pub fn show(progress: Res<Progress>, stages: Res<Stages>, mut room: ResMut<RoomThings>) {
    if progress.is_changed() || stages.is_changed() {
        let stars = match (stages.things, stages.free) {
            (false, _) => 0,
            (true, false) => progress.stars(),
            (true, true) => usize::MAX,
        };
        let has = THINGS.iter().filter(|(needed, ..)| *needed <= stars);
        room.set_if_neq(RoomThings(has.map(|(_, id, _)| (*id).into()).collect()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::levels::STARS;
    use crate::views::ITEMS;

    #[test]
    fn all_stars_bring_all_things() {
        assert!(THINGS.is_sorted_by_key(|(stars, ..)| *stars));
        assert_eq!(THINGS[THINGS.len() - 1].0, ITEMS.len() * STARS);
    }

    #[test]
    fn the_workshop_has_each_thing() {
        assert!(THINGS.iter().map(|(_, id, _)| *id).eq(workshop::thing_ids()));
    }

    #[test]
    fn the_next_thing_is_near() {
        let goal = near(3, 6).unwrap();
        assert_eq!(goal.text, "2 more stars for a mug");
        assert_eq!((goal.before, goal.done, goal.all), (0, 3, 5));
        assert_eq!(near(119, 120), None);
    }

    #[test]
    fn a_thing_is_new_only_one_time() {
        assert_eq!(new(0, 2), [""; 0]);
        assert_eq!(new(2, 3), ["a small plant"]);
        assert_eq!(new(3, 5), [""; 0]);
        assert_eq!(new(6, 15), ["a mug", "a brass lamp"]);
    }
}
