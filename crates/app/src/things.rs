//! The levels of the workshop bring small things into it. The list of things needs no place in the
//! save: the level gives it. An old save also keeps the things that its stars gave. In free mode the
//! workshop has all things.

use bevy::prelude::*;
use game_ui::view::Stages;
use leather_core::ecs::RoomThings;
use shop::ecs::Save;

use crate::levels::Progress;

struct Thing {
    /// The level of the workshop that brings it.
    level: u8,
    /// The stars that gave it before the workshop had levels.
    old_stars: usize,
    /// For the crate `workshop`.
    id: &'static str,
    name: &'static str,
}

const fn thing(level: u8, old_stars: usize, id: &'static str, name: &'static str) -> Thing {
    Thing { level, old_stars, id, name }
}

const THINGS: [Thing; 10] = [
    thing(2, 3, "small_plant", "a small plant"),
    thing(3, 8, "mug", "a mug"),
    thing(4, 15, "brass_lamp", "a brass lamp"),
    thing(6, 24, "record_player", "a record player"),
    thing(7, 34, "teapot", "a teapot"),
    thing(8, 45, "wall_picture", "a picture for the wall"),
    thing(9, 57, "wall_clock", "a wall clock"),
    thing(10, 72, "small_lights", "a row of small lights"),
    thing(11, 90, "flowers", "a vase of flowers"),
    thing(12, 120, "golden_star", "a golden star"),
];

/// The name of the thing that this level brings. `None` when the player already has it.
pub fn new(level: u8, old_stars: usize) -> Option<String> {
    let thing = THINGS.iter().find(|thing| thing.level == level)?;
    (thing.old_stars > old_stars).then(|| thing.name.into())
}

pub fn show(
    progress: Res<Progress>,
    stages: Res<Stages>,
    save: Res<Save>,
    mut room: ResMut<RoomThings>,
) {
    if !(progress.is_changed() || stages.is_changed()) {
        return;
    }
    let (level, old) = (save.0.shop().level(), progress.old_stars());
    let has = |thing: &&Thing| {
        stages.things
            && (stages.free || stages.shop && (thing.level <= level || thing.old_stars <= old))
    };
    let has = THINGS.iter().filter(has).map(|thing| thing.id.into());
    room.set_if_neq(RoomThings(has.collect()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_workshop_has_each_thing() {
        assert!(THINGS.iter().map(|thing| thing.id).eq(workshop::thing_ids()));
        let levels = shop::Prices::built_in().levels.len();
        assert!(THINGS.iter().all(|thing| usize::from(thing.level) <= levels));
    }

    #[test]
    fn a_thing_comes_one_time() {
        assert_eq!(new(3, 0).as_deref(), Some("a mug"));
        assert_eq!(new(3, 8), None, "the stars of an old save gave it");
        assert_eq!(new(5, 0), None, "this level brings a place for a customer");
    }
}
