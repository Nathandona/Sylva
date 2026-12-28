use super::*;
use crate::testing::*;
use bevy_app::App;
use sylva_worldgen::Dweller;

fn knight() -> (App, Entity, Entity) {
    let (mut app, hero, spawn) = arena();
    app.world_mut().entity_mut(hero).insert(Arms::new(Weapon::Sword));
    let foe = dummy(&mut app, spawn, Dweller::Hollow, 1.5);
    run(&mut app, 2);
    (app, hero, foe)
}

fn mastery(app: &App, hero: Entity) -> &Mastery {
    app.world().get::<Mastery>(hero).unwrap()
}

fn swipe(app: &mut App, foe: Entity) {
    wish(app, foe, |intent| *intent = Intent { attack: true, face: Some(Vec2::Y), ..Default::default() });
}

#[test]
fn every_feat_has_two_changes_of_its_own_and_four_to_a_weapon() {
    for weapon in Weapon::HELD {
        assert_eq!(Feat::of(weapon).count(), 4);
    }
    let all: Vec<Perk> = Feat::ALL.into_iter().flat_map(Perk::of).collect();
    assert_eq!(all, Perk::ALL);
}

#[test]
fn a_choice_needs_its_feat_and_changes_only_at_a_great_tree() {
    let mut mastery = Mastery::default();
    assert!(!mastery.choose(Feat::Wall, 1, true, true));
    mastery.done = 1 << Feat::Wall as u16;
    assert!(!mastery.choose(Feat::Wall, 1, false, false), "not in a fight");
    assert!(mastery.choose(Feat::Wall, 1, false, true));
    assert!(!mastery.choose(Feat::Wall, 2, false, true), "taken: it is changed at a great tree");
    assert!(mastery.choose(Feat::Wall, 2, true, false));
    assert!(mastery.choose(Feat::Wall, 0, true, false));
}

#[test]
fn a_change_acts_only_with_its_weapon_in_hand() {
    let mut mastery = Mastery { done: u16::MAX, ..Default::default() };
    mastery.picks[Feat::Wall as usize] = 2;
    assert_eq!(mastery.perks(Weapon::Sword), 1 << Perk::Stride as u32);
    assert_eq!(mastery.perks(Weapon::Staff), 0);
}

#[test]
fn parrying_three_times_in_one_fight_is_a_feat() {
    let (mut app, hero, foe) = knight();
    for turn in 0..3 {
        assert!(!mastery(&app, hero).has_done(Feat::Parries), "{turn}");
        swipe(&mut app, foe);
        run(&mut app, 40);
        wish(&mut app, hero, |intent| (intent.heavy, intent.heavy_held, intent.look) = (true, true, Some(Vec2::NEG_Y)));
        run(&mut app, 14);
        wish(&mut app, hero, |intent| intent.heavy_held = false);
        run(&mut app, 100);
        app.world_mut().get_mut::<Vitals>(foe).unwrap().health = 500.0;
    }
    assert!(mastery(&app, hero).has_done(Feat::Parries), "{:?}", mastery(&app, hero));
}

#[test]
fn the_chosen_change_reaches_the_fighter() {
    let (mut app, hero, _) = knight();
    app.world_mut().get_mut::<Mastery>(hero).unwrap().done = 1 << Feat::Wall as u16;
    app.world_mut().get_mut::<Body>(hero).unwrap().quiet = 10.0;
    wish(&mut app, hero, |intent| intent.choose = Some((Feat::Wall as u8, 1)));
    run(&mut app, 2);
    assert!(app.world().get::<Fighter>(hero).unwrap().has(Perk::AllSides));
}
