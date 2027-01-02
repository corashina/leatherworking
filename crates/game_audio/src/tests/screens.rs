use bevy::ui_widgets::Activate;
use game_ui::{Panel, Place, Screens};
use shop::ecs::ShopOutput;
use shop::{Mode, ShopError, ShopEvent};

use super::*;

struct Desk {
    app: App,
    sounds: MessageCursor<PlaySound>,
}

impl Desk {
    fn new() -> Self {
        let mut app = App::new();
        add_audio(&mut app);
        app.init_resource::<Screens>();
        app.update();
        Self { app, sounds: default() }
    }

    fn heard(&mut self) -> Vec<Sound> {
        self.app.update();
        let messages = self.app.world().resource::<Messages<PlaySound>>();
        self.sounds.read(messages).map(|play| play.sound).collect()
    }

    fn screens(&mut self, change: impl FnOnce(&mut Screens)) -> Vec<Sound> {
        change(&mut self.app.world_mut().resource_mut::<Screens>());
        self.heard()
    }

    fn shop(&mut self, result: Result<ShopEvent, ShopError>) -> Vec<Sound> {
        self.app.world_mut().write_message(ShopOutput(result));
        self.heard()
    }

    fn ui(&mut self, action: UiAction) -> Vec<Sound> {
        self.app.world_mut().write_message(action);
        self.heard()
    }
}

#[test]
fn the_first_screen_is_silent_and_the_next_one_turns_a_page() {
    let mut desk = Desk::new();
    assert_eq!(desk.heard(), []);
    assert_eq!(desk.screens(|s| s.go(Place::Bench)), [Sound::UiPage]);
    assert_eq!(desk.heard(), []);
}

#[test]
fn a_panel_opens_and_closes() {
    let mut desk = Desk::new();
    desk.screens(|s| s.go(Place::Bench));
    assert_eq!(desk.screens(|s| s.open(Panel::Menu)), [Sound::UiOpen]);
    assert_eq!(desk.screens(|s| s.open(Panel::Settings)), [Sound::UiOpen]);
    assert_eq!(desk.screens(|s| s.escape()), [Sound::UiClose]);
    assert_eq!(desk.screens(|s| s.go(Place::Choose)), [Sound::UiPage], "one sound, not two");
}

#[test]
fn a_button_makes_a_sound() {
    let mut desk = Desk::new();
    let button = desk.app.world_mut().spawn_empty().id();
    desk.app.world_mut().trigger(Activate { entity: button });
    assert_eq!(desk.heard(), [Sound::UiPress]);
}

#[test]
fn the_photo_and_the_shelf_have_a_sound() {
    let mut desk = Desk::new();
    assert_eq!(desk.ui(UiAction::SavePhoto), [Sound::Photo]);
    assert_eq!(desk.ui(UiAction::PutOnShelf), [Sound::ShelfPlace]);
    assert_eq!(desk.ui(UiAction::Sell), [], "the shop tells if the sale is good");
}

#[test]
fn the_shop_sounds_tell_the_result() {
    let mut desk = Desk::new();
    assert_eq!(desk.shop(Ok(ShopEvent::Sold { made: 1, price: 30 })), [Sound::CoinsIn]);
    let sheet = ShopEvent::SheetBought { sheet: 1, cost: 10 };
    assert_eq!(desk.shop(Ok(sheet)), [Sound::CoinsOut, Sound::SheetUnroll]);
    let poor = ShopError::NotEnoughCoins { cost: 5, coins: 1 };
    assert_eq!(desk.shop(Err(poor)), [Sound::CoinsNone]);
    assert_eq!(desk.shop(Ok(ShopEvent::Started { mode: Mode::Shop })), []);
    let done = ShopEvent::Finished { made: 1, quality: 80, price: 20, opened_tier: Some(2) };
    assert_eq!(desk.shop(Ok(done)), [], "the reveal has the sound");
}

#[test]
fn each_star_has_a_higher_tone() {
    let mut desk = Desk::new();
    let mut tones = Vec::new();
    for number in 0..3 {
        desk.app.world_mut().write_message(RevealCue::Star { number, last: number == 2 });
        desk.app.update();
        let plays = desk.app.world().resource::<Messages<PlaySound>>();
        let mut cursor = plays.get_cursor();
        let stars = cursor.read(plays).filter(|play| play.sound == Sound::StarLand);
        tones.push(stars.map(|play| play.speed).fold(0.0, f32::max));
    }
    assert!(tones[0] > 0.0 && tones.is_sorted_by(|a, b| a < b), "{tones:?}");
}

#[test]
fn the_music_is_low_during_a_guitar_sign() {
    let mut desk = Desk::new();
    let part = |desk: &Desk| desk.app.world().resource::<music::Quiet>().part;
    let wait = |desk: &mut Desk, seconds: f32| {
        for _ in 0..(seconds / FRAME_S) as usize {
            desk.app.update();
        }
    };
    let sign = PlaySound { sound: Sound::ItemDone, file: 0, speed: 1.0, delay_s: 1.5, volume: 1.0 };
    desk.app.world_mut().write_message(sign);
    wait(&mut desk, 0.5);
    assert_eq!(part(&desk), 1.0);
    wait(&mut desk, 2.0);
    assert!(part(&desk) < 0.2);
    wait(&mut desk, 4.0);
    assert_eq!(part(&desk), 1.0);
}

#[test]
fn the_note_of_a_goal_has_its_sound_when_it_shows() {
    use game_ui::goals::GoalShown;
    let mut desk = Desk::new();
    let mut note = |has_coins| {
        desk.app.world_mut().write_message(GoalShown { has_coins });
        desk.heard()
    };
    assert_eq!(note(true), [Sound::NewThing, Sound::CoinsIn]);
    assert_eq!(note(false), [Sound::NewThing]);
}
