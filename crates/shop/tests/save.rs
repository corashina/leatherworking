mod common;

use std::collections::BTreeMap;

use common::*;
use shop::*;

/// A browser storage that is only a map.
#[derive(Default)]
struct Storage(BTreeMap<String, String>);

impl Storage {
    fn write(&mut self, save: &mut SaveGame) -> Option<Changes> {
        let changes = save.take_changes()?;
        if changes.clear {
            self.0.clear();
        }
        self.0.extend(changes.put.clone());
        for key in &changes.delete {
            self.0.remove(key);
        }
        Some(changes)
    }

    fn read(&self, c: &Catalog) -> SaveGame {
        SaveGame::from_storage(c, self.0.clone()).unwrap().unwrap()
    }
}

/// Makes a key fob with a bench record and a photo. Gives its id.
fn make(save: &mut SaveGame, c: &Catalog) -> u32 {
    save.act(c, start("key_fob", "veg_tan")).unwrap();
    save.act(c, ShopAction::NewFreeSheet { mode: Mode::Shop }).unwrap();
    let scrap = save.shop().scrap().id;
    save.act(c, use_leather(scrap, square(0.0, 0.0, 30.0))).unwrap();
    save.set_part(work_part(Mode::Shop), "{\"cut\":[1,2]}".into());
    let ShopEvent::Finished { made, .. } = save.act(c, finish(80)).unwrap() else { panic!() };
    save.set_part(&photo_part(made), "data:image/png;base64,AAAA".into());
    made
}

#[test]
fn each_change_goes_to_the_storage_and_comes_back() {
    let c = catalog();
    let mut save = SaveGame::new(&c, 3);
    let mut storage = Storage(BTreeMap::from([("old".into(), "from another game".into())]));
    assert!(storage.write(&mut save).unwrap().clear);
    assert!(!storage.0.contains_key("old"));
    assert_eq!(storage.write(&mut save), None);

    let made = make(&mut save, &c);
    storage.write(&mut save);
    assert_eq!(storage.read(&c), save);
    assert_eq!(save.part(&item_part(made)), Some("{\"cut\":[1,2]}"));
    assert_eq!(save.part("work"), None);

    save.set_part("settings", "{}".into());
    let changes = storage.write(&mut save).unwrap();
    assert_eq!(changes.put.keys().collect::<Vec<_>>(), ["part/settings"], "only this changed");
    save.set_part("settings", "{}".into());
    assert!(!save.has_changes());

    // The records of a sold item go away. Its photo stays.
    save.act(&c, ShopAction::Sell { made }).unwrap();
    let changes = storage.write(&mut save).unwrap();
    assert_eq!(changes.delete, [format!("part/item/{made}")]);
    let loaded = storage.read(&c);
    assert_eq!(loaded, save);
    assert!(loaded.part(&photo_part(made)).is_some());
}

#[test]
fn an_unfinished_item_survives_a_restart() {
    let c = catalog();
    let (mut save, mut storage) = (SaveGame::new(&c, 3), Storage::default());
    save.act(&c, start("key_fob", "veg_tan")).unwrap();
    save.set_part(work_part(Mode::Shop), "half a cut".into());
    storage.write(&mut save);
    let loaded = storage.read(&c);
    assert_eq!(loaded.shop().job(Mode::Shop).unwrap().item, "key_fob");
    assert_eq!(loaded.part("work"), Some("half a cut"));
}

#[test]
fn a_failed_save_is_sent_again_in_full() {
    let c = catalog();
    let (mut save, mut storage) = (SaveGame::new(&c, 3), Storage::default());
    make(&mut save, &c);
    save.take_changes();
    save.save_all_again();
    storage.write(&mut save);
    assert_eq!(storage.read(&c), save);
}

#[test]
fn export_and_import_give_the_same_game() {
    let c = catalog();
    let mut save = SaveGame::new(&c, 3);
    make(&mut save, &c);
    let mut imported = SaveGame::import(&c, &save.export()).unwrap();
    assert_eq!(imported.shop(), save.shop());
    assert_eq!(imported.part("photo/3"), save.part("photo/3"));
    let mut storage = Storage(BTreeMap::from([("part/item/99".into(), "other game".into())]));
    assert!(storage.write(&mut imported).unwrap().clear);
    assert!(!storage.0.contains_key("part/item/99"));
    assert_eq!(storage.read(&c), imported);
}

#[test]
fn bad_files_give_a_clear_error() {
    let c = catalog();
    let import = |text: &str| SaveGame::import(&c, text).unwrap_err();
    let good = SaveGame::new(&c, 3).export();
    assert_eq!(import(""), SaveError::NotASave);
    assert_eq!(import("[1, 2]"), SaveError::NotASave);
    assert_eq!(import("{\"format\":\"other\",\"version\":1}"), SaveError::NotASave);
    assert_eq!(import(&good.replace("\"version\":1", "\"version\":2")), SaveError::TooNew(2));
    let broken = good.replace("\"coins\":50", "\"coins\":-1");
    assert!(matches!(import(&broken), SaveError::Broken(_)));
    assert_eq!(SaveGame::from_storage(&c, BTreeMap::new()), Ok(None));
    let no_shop = BTreeMap::from([("part/work".to_owned(), String::new())]);
    assert_eq!(SaveGame::from_storage(&c, no_shop), Err(SaveError::NotASave));
}

#[test]
fn an_old_save_gets_the_tools_that_it_must_have() {
    let c = catalog();
    let text = SaveGame::new(&c, 3).export().replace("\"craft_knife\":\"basic\",", "");
    let save = SaveGame::import(&c, &text).unwrap();
    assert_eq!(save.shop().tool_level("craft_knife"), Some(ToolLevel::Basic));
}

/// This file stays as it is. If this test fails, old saves of the player do not load.
#[test]
fn a_version_1_file_loads() {
    let c = catalog();
    let save = SaveGame::import(&c, include_str!("save_v1.json")).unwrap();
    assert_eq!(save.shop().made().len(), 2);
    assert_eq!(save.shop().shelf().count(), 1);
    assert_eq!(save.shop().sheets().len(), 1);
    assert_eq!(save.shop().job(Mode::Practice).unwrap().item, "card_holder");
    assert_eq!(save.part("settings"), Some("{\"music\":0.5}"));
    // This file is older than the orders.
    assert_eq!(save.shop().orders().len(), 3);
    assert!(save.shop().made().iter().all(|made| made.details == Details::default()));
}
