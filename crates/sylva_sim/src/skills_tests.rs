use super::*;
use crate::{
    foe::{Brain, foe},
    spell::SAP_MOST,
    testing::{arena, run, vitals, wish},
};
use bevy_app::App;
use bevy_math::{Vec2, Vec3};
use sylva_worldgen::{Dweller, RegionId};

/// These skills, with what has to be taken before them in their branch.
pub(crate) fn opened(wanted: &[Skill]) -> u64 {
    let mut all = Skills::default();
    for skill in wanted {
        let seed = skill.branch();
        for before in Skill::of(seed).filter(|before| before.row() < skill.row().min(Row::Spell)) {
            if all.spent(seed) < skill.row().opens() {
                all.taken |= before.bit();
            }
        }
        all.taken |= skill.bit();
        assert!(all.spent(seed) - skill.row().price() >= skill.row().opens());
    }
    all.taken
}

/// A hero with every point of every branch, these skills taken and these spells on the keys.
pub(crate) fn learnt(app: &mut App, hero: Entity, taken: &[Skill], keys: [Option<Spell>; 3]) {
    let mut arms = app.world_mut().get_mut::<Arms>(hero).unwrap();
    for seed in Seed::ALL {
        if !arms.found.has(seed) {
            arms.found.toggle(seed);
        }
    }
    let mut skills = app.world_mut().get_mut::<Skills>(hero).unwrap();
    (skills.away, skills.offered, skills.keys) = ([23; 5], 0b11111, keys);
    skills.taken = opened(taken);
    app.update();
}

/// A sturdy enemy that never thinks, `gap` metres ahead of the spawn.
pub(crate) fn still(app: &mut App, spawn: Vec3, gap: f32) -> Entity {
    let at = spawn - Vec3::Z * gap;
    let who = app.world_mut().spawn(foe(Dweller::Hollow, at, 3)).remove::<Brain>().id();
    let mut vitals = app.world_mut().get_mut::<Vitals>(who).unwrap();
    (vitals.health_most, vitals.health) = (2000.0, 2000.0);
    who
}

pub(crate) fn cast(app: &mut App, hero: Entity, ticks: usize) {
    app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = SAP_MOST;
    wish(app, hero, |i| (i.cast, i.face) = (Some(0), Some(Vec2::NEG_Y)));
    run(app, ticks);
}

pub(crate) fn hurt(app: &App, who: Entity) -> f32 {
    vitals(app, who).health_most - vitals(app, who).health
}

#[test]
fn a_branch_costs_twenty_three_and_opens_row_by_row() {
    let mut skills = Skills::default();
    assert_eq!(skills.may_take(Skill::Overflow, 23), Err(Not::Closed));
    assert_eq!(skills.may_take(Skill::DeepRoots, 0), Err(Not::Points));
    for skill in Skill::of(Seed::Bloom).filter(|skill| *skill != Skill::BloodLotus) {
        assert!(skills.take(skill, 23), "{skill:?}");
    }
    assert_eq!(skills.spent(Seed::Bloom), 23);
    assert_eq!(skills.may_take(Skill::BloodLotus, 99), Err(Not::Other), "one of the two, never both");
    skills.keys = [Some(Spell::Swarm), Some(Spell::Bloom), None];
    skills.forget(Seed::Bloom);
    assert_eq!((skills.spent(Seed::Bloom), skills.keys), (0, [None, Some(Spell::Bloom), None]));
}

#[test]
fn every_branch_that_is_written_is_written_whole() {
    for seed in Seed::ALL {
        let count = |row| Skill::of(seed).filter(|skill| skill.row() == row).count();
        assert_eq!([Row::Boost, Row::Change, Row::Spell, Row::Last].map(count), [4, 4, 2, 2]);
    }
    for (place, (skill, ..)) in TABLE.iter().enumerate() {
        assert_eq!(*skill as usize, place);
    }
}

#[test]
fn points_are_counted_from_what_was_planted_and_who_was_hunted() {
    let mut regions = Regions::default();
    let mut skills = Skills::default();
    skills.away[Seed::Ember as usize] = 7;
    let (one, two) = (RegionId::new(1, 0), RegionId::new(0, 1));
    regions.plant(one, Seed::Ember);
    regions.plant(two, Seed::Ember);
    regions.hunted.insert(one);
    assert_eq!(skills.points(&regions, Player(0), Seed::Ember), 7 + 2 * PER_TREE + PER_WANTED);
    assert_eq!(skills.points(&regions, Player(0), Seed::Bloom), 0);
}

#[test]
fn the_tree_only_changes_by_a_great_tree() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[], [None; 3]);
    let rest = app.world().resource::<Place>().0.around(spawn).rest;
    let far = rest + Vec3::X * 30.0;
    app.world_mut().get_mut::<Body>(hero).unwrap().at = far;
    wish(&mut app, hero, |i| i.lesson = Some(Lesson::Take(Skill::WhiteHeat)));
    app.update();
    assert!(!app.world().get::<Skills>(hero).unwrap().has(Skill::WhiteHeat));
    app.world_mut().get_mut::<Body>(hero).unwrap().at = rest;
    wish(&mut app, hero, |i| i.lesson = Some(Lesson::Take(Skill::WhiteHeat)));
    app.update();
    assert!(app.world().get::<Skills>(hero).unwrap().has(Skill::WhiteHeat));
    assert!(app.world().get::<Fighter>(hero).unwrap().knows(Skill::WhiteHeat));
}

#[test]
fn what_was_not_earned_is_given_back() {
    let (mut app, hero, _) = arena();
    learnt(&mut app, hero, &[Skill::WhiteHeat, Skill::WideFire, Skill::Chain], [None; 3]);
    app.world_mut().get_mut::<Skills>(hero).unwrap().away = [3; 5];
    app.update();
    assert_eq!(app.world().get::<Skills>(hero).unwrap().taken, 0);
}

#[test]
fn a_found_seed_takes_the_key_it_has_in_the_weapon() {
    let mut arms = Arms::hero();
    arms.gear.slots = 3;
    for seed in [Seed::Ember, Seed::Frost] {
        arms.found.toggle(seed);
    }
    arms.place(Seed::Ember, 1);
    arms.found.toggle(Seed::Gale);
    let mut skills = Skills::default();
    skills.offer(&arms);
    assert_eq!(skills.keys[1], Some(Spell::Ember));
    assert!(skills.keys.contains(&Some(Spell::Frost)) && skills.keys.contains(&Some(Spell::Gale)));
    let keys = skills.keys;
    skills.offer(&arms);
    assert_eq!(skills.keys, keys, "offered once");
}

#[test]
fn a_second_spring_raises_at_once_and_waits() {
    let (mut app, hero, _) = arena();
    learnt(&mut app, hero, &[Skill::SecondSpring], [None; 3]);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 0.0;
    app.update();
    assert_eq!(vitals(&app, hero).health, vitals(&app, hero).health_most / 2.0);
    run(&mut app, 200);
    app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 0.0;
    app.update();
    assert!(vitals(&app, hero).is_down(), "once every two minutes");
}

#[test]
fn a_glass_heart_takes_a_third_of_the_health_and_gives_it_back() {
    let (mut app, hero, _) = arena();
    learnt(&mut app, hero, &[Skill::GlassHeart], [None; 3]);
    assert_eq!((vitals(&app, hero).health_most, vitals(&app, hero).cut), (67.0, 33.0));
    app.world_mut().get_mut::<Skills>(hero).unwrap().taken = 0;
    app.update();
    assert_eq!((vitals(&app, hero).health_most, vitals(&app, hero).cut), (100.0, 0.0));
}

#[test]
fn an_enemy_a_spell_kills_explodes() {
    let (mut app, hero, spawn) = arena();
    learnt(&mut app, hero, &[Skill::Chain], [Some(Spell::Ember), None, None]);
    let first = still(&mut app, spawn, 7.0);
    let next = still(&mut app, spawn, 9.0);
    app.world_mut().get_mut::<Vitals>(first).unwrap().health = 1.0;
    cast(&mut app, hero, 120);
    assert!(vitals(&app, first).is_down());
    assert!(hurt(&app, next) > 25.0, "{}", hurt(&app, next));
}
