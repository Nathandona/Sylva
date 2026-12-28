//! The views of spells and reactions for `--capture`: each is played out tick by tick, and drawn at
//! its moment.

use crate::{camera::Orbit, capture::Capture, menu::Menu, notice::Notices};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    time::TimeUpdateStrategy,
};
use std::time::{Duration, Instant};
use sylva_sim::{
    Body, Intent, Place, Player, TICKS_PER_SECOND,
    arms::{Arms, Gear, Seed, Weapon},
    fight::{Fighter, Vitals},
    foe::{Foe, foe},
    magic::Shot,
    skills::{Skill, Skills, Spell},
    spell::{Dodged, Field, Reacted, Reaction, Returned, SAP_MOST},
};
use sylva_worldgen::Dweller;

/// What the hero or the enemies are asked to do.
#[derive(Clone, Copy)]
enum Cue {
    Cast(u8),
    Heavy,
    /// The first enemy strikes.
    Theirs,
    /// Roll at the last moment of their blow.
    Slip,
    /// Push once a shot is close.
    Push,
    /// A plain attack of the hero.
    Strike,
}

#[derive(Clone, Copy, PartialEq)]
enum News {
    Reacted(Reaction),
    Dodged,
    Returned,
}

enum Until {
    Tick(u32),
    /// So many ticks after it happened.
    After(News, u32),
}

struct Scene {
    name: &'static str,
    weapon: Weapon,
    seeds: &'static [Seed],
    /// What the enemies are, and where from the hero: right, and ahead.
    foes: &'static [(Dweller, f32, f32)],
    cues: &'static [(u32, Cue)],
    until: Until,
    /// The spells on the keys, when they are not those of the seeds.
    learnt: &'static [Spell],
}

use Cue::{Cast, Heavy, Push, Slip, Strike, Theirs};
use Dweller::{Hollow, Thistle};
use Seed::{Bloom, Ember, Frost, Gale, Thorn};
use Weapon::{Daggers, Staff, Sword};

const AHEAD: &[(Dweller, f32, f32)] = &[(Hollow, 0.0, 6.0), (Hollow, 1.4, 6.6), (Hollow, -1.5, 5.6)];
const ROUND: &[(Dweller, f32, f32)] = &[(Hollow, 0.2, 1.8), (Hollow, 1.6, 0.6), (Hollow, -1.6, 0.9)];
/// Within reach of the staff's roots, when they are not charged.
const NEAR: &[(Dweller, f32, f32)] = &[(Hollow, 0.0, 4.2), (Hollow, 1.4, 4.8), (Hollow, -1.5, 4.0)];
const ONE: &[(Dweller, f32, f32)] = &[(Hollow, 0.0, 3.6)];

const fn scene(name: &'static str, weapon: Weapon, seeds: &'static [Seed], foes: &'static [(Dweller, f32, f32)], cues: &'static [(u32, Cue)], until: Until) -> Scene {
    Scene { name, weapon, seeds, foes, cues, until, learnt: &[] }
}

/// A scene of a spell that is learnt in the skill tree.
const fn taught(name: &'static str, weapon: Weapon, learnt: &'static [Spell], foes: &'static [(Dweller, f32, f32)], until: u32) -> Scene {
    Scene { name, weapon, seeds: &[], foes, cues: ONCE, until: Until::Tick(until), learnt }
}

const ONCE: &[(u32, Cue)] = &[(0, Cast(0))];

const SCENES: &[Scene] = &[
    scene("s70-frost-staff", Staff, &[Frost], AHEAD, ONCE, Until::Tick(60)),
    scene("s71-thorn-staff", Staff, &[Thorn], AHEAD, ONCE, Until::Tick(90)),
    scene("s72-bloom-staff", Staff, &[Bloom], AHEAD, ONCE, Until::Tick(75)),
    scene("s73-ember-fall", Staff, &[Ember], AHEAD, ONCE, Until::Tick(44)),
    scene("s73-ember-staff", Staff, &[Ember], AHEAD, ONCE, Until::Tick(66)),
    scene("s73-ember-ground", Staff, &[Ember], AHEAD, ONCE, Until::Tick(130)),
    scene("s74-gale-staff", Staff, &[Gale], AHEAD, ONCE, Until::Tick(90)),
    scene("s75-frost-daggers", Daggers, &[Frost], ROUND, ONCE, Until::Tick(34)),
    scene("s76-thorn-daggers", Daggers, &[Thorn], ONE, ONCE, Until::Tick(60)),
    scene("s77-bloom-daggers", Daggers, &[Bloom], ONE, ONCE, Until::Tick(60)),
    scene("s78-ember-daggers", Daggers, &[Ember], ONE, ONCE, Until::Tick(60)),
    scene("s79-gale-dive", Daggers, &[Gale], ONE, ONCE, Until::Tick(46)),
    scene("s79-gale-daggers", Daggers, &[Gale], ONE, ONCE, Until::Tick(72)),
    scene("s80-shatter", Staff, &[Frost], NEAR, &[(0, Cast(0)), (60, Heavy)], Until::After(News::Reacted(Reaction::Shatter), 5)),
    scene("s81-ignite", Staff, &[Thorn, Ember], AHEAD, &[(0, Cast(0)), (60, Cast(1))], Until::After(News::Reacted(Reaction::Ignite), 5)),
    scene("s82-firestorm", Staff, &[Ember, Gale], AHEAD, &[(0, Cast(0)), (52, Cast(1))], Until::After(News::Reacted(Reaction::Firestorm), 28)),
    scene("s83-slam", Daggers, &[Gale], &[(Hollow, 0.0, 4.0), (Hollow, 0.0, 5.3)], ONCE, Until::After(News::Reacted(Reaction::Slam), 6)),
    scene("s84-dodge", Staff, &[Frost], &[(Hollow, 0.0, 1.7)], &[(10, Theirs), (11, Slip)], Until::After(News::Dodged, 6)),
    scene("s85-returned", Staff, &[Frost], &[(Thistle, 0.0, 5.5)], &[(10, Theirs), (11, Push)], Until::After(News::Returned, 7)),
    scene("s86-many", Staff, &[Thorn, Bloom, Gale], AHEAD, &[(60, Cast(0)), (120, Cast(1)), (180, Cast(2))], Until::Tick(330)),
    taught("s87-swarm-staff", Staff, &[Spell::Swarm], AHEAD, 22),
    taught("s88-bud-staff", Staff, &[Spell::Sleeping], AHEAD, 50),
    taught("s88-asleep-staff", Staff, &[Spell::Sleeping], AHEAD, 100),
    taught("s88-asleep-sword", Sword, &[Spell::Sleeping], ROUND, 40),
    taught("s89-cinders-staff", Staff, &[Spell::Cinders], AHEAD, 60),
    taught("s89-cinders-sword", Sword, &[Spell::Cinders], ROUND, 45),
    taught("s89-meteor-falls", Staff, &[Spell::Meteor], AHEAD, 108),
    taught("s89-meteor-staff", Staff, &[Spell::Meteor], AHEAD, 138),
    taught("s89-meteor-sword", Sword, &[Spell::Meteor], ROUND, 70),
    taught("s89-swarm-daggers", Daggers, &[Spell::Swarm], AHEAD, 22),
    taught("s89-swarm-sword", Sword, &[Spell::Swarm], ROUND, 22),
    taught("s88-bud-daggers", Daggers, &[Spell::Sleeping], ROUND, 50),
    taught("s89-cinders-daggers", Daggers, &[Spell::Cinders], AHEAD, 130),
    taught("s89-meteor-daggers", Daggers, &[Spell::Meteor], AHEAD, 108),
    taught("k1-hail-staff", Staff, &[Spell::Hail], AHEAD, 80),
    taught("k1-hail-daggers", Daggers, &[Spell::Hail], ROUND, 80),
    taught("k1-hail-sword", Sword, &[Spell::Hail], AHEAD, 80),
    taught("k2-double-staff", Staff, &[Spell::Double], AHEAD, 70),
    taught("k2-double-daggers", Daggers, &[Spell::Double], ROUND, 50),
    taught("k2-double-sword", Sword, &[Spell::Double], ROUND, 60),
    taught("k2-double-bursts", Staff, &[Spell::Double], AHEAD, 330),
    taught("k3-bark-staff", Staff, &[Spell::Bark], AHEAD, 60),
    taught("k3-bark-daggers", Daggers, &[Spell::Bark], ROUND, 45),
    taught("k3-bark-sword", Sword, &[Spell::Bark], ROUND, 45),
    taught("k4-roots-staff", Staff, &[Spell::Roots], AHEAD, 36),
    taught("k4-roots-daggers", Daggers, &[Spell::Roots], AHEAD, 36),
    taught("k4-roots-sword", Sword, &[Spell::Roots], AHEAD, 36),
    taught("k5-step-staff", Staff, &[Spell::Step], NEAR, 30),
    taught("k5-step-daggers", Daggers, &[Spell::Step], AHEAD, 24),
    taught("k5-step-sword", Sword, &[Spell::Step], NEAR, 26),
    taught("k5-updraft-staff", Staff, &[Spell::Updraft], AHEAD, 50),
    taught("k5-updraft-daggers", Daggers, &[Spell::Updraft], ROUND, 30),
    taught("k5-updraft-sword", Sword, &[Spell::Updraft], ROUND, 50),
    Scene { name: "k6-storm", weapon: Sword, seeds: &[], foes: &[(Hollow, 0.0, 1.7)], cues: &[(0, Strike), (30, Strike), (60, Strike), (90, Strike), (120, Strike)], until: Until::Tick(152), learnt: &[Spell::Step] },
];

/// The one with several fields alive, whose frames are counted: before any spell, then with all.
const MANY: &str = "s86-many";
const CALM: (u32, u32) = (10, 58);
const FULL: (u32, u32) = (210, 310);

pub fn is_scene(name: &str) -> bool {
    SCENES.iter().any(|scene| scene.name == name)
}

/// The health of those a scene brings, which tells them from whoever lives there.
const STURDY: f32 = 600.0;
/// Ticks before a scene begins, for what the last one left to be gone.
const SETTLE: u32 = 50;

#[derive(Default)]
pub struct Played {
    /// When what is waited for happened.
    happened: Option<u32>,
    /// Cues that still wait for their moment.
    slips: bool,
    pushes: bool,
    drawn: Option<u32>,
    since: Option<Instant>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn play(
    mut commands: Commands,
    mut capture: ResMut<Capture>,
    mut hero: Single<(&mut Body, &mut Intent, &mut Vitals, &mut Arms, &mut Skills), With<Player>>,
    mut foes: Query<(Entity, &Fighter, &mut Vitals), (With<Foe>, Without<Player>)>,
    (shots, fields): (Query<&Shot>, Query<Entity, With<Field>>),
    (mut reacted, mut dodged, mut returned): (MessageReader<Reacted>, MessageReader<Dodged>, MessageReader<Returned>),
    (place, mut orbit, mut menu, mut notices): (Res<Place>, ResMut<Orbit>, ResMut<Menu>, ResMut<Notices>),
    mut time: ResMut<TimeUpdateStrategy>,
    mut played: Local<Played>,
) {
    let heard: Vec<News> = reacted
        .read()
        .map(|news| News::Reacted(news.kind))
        .chain(dodged.read().map(|_| News::Dodged))
        .chain(returned.read().map(|_| News::Returned))
        .collect();
    let Some((view, frame)) = capture.current() else { return };
    let Some(scene) = SCENES.iter().find(|scene| scene.name == view.name) else {
        if matches!(*time, TimeUpdateStrategy::ManualDuration(_)) {
            *time = TimeUpdateStrategy::Automatic;
        }
        return;
    };
    let (body, intent, vitals, arms, skills) = &mut *hero;
    let settle = if capture.first() { SETTLE * 6 } else { SETTLE };
    if frame <= 4 {
        // One tick for each frame, however slow the drawing is.
        *time = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / TICKS_PER_SECOND));
        *played = Played::default();
        menu.page = None;
        notices.waiting.clear();
    }
    let ground = |x: f32, z: f32| Vec3::new(x, place.0.terrain.surface(x, z), z);
    let at = ground(view.at.x, view.at.y);
    *orbit = Orbit { yaw: view.yaw, pitch: view.pitch, distance: view.distance, ..default() };
    if frame == 4 {
        fields.iter().for_each(|field| commands.entity(field).despawn());
        foes.iter().for_each(|(foe, ..)| commands.entity(foe).despawn());
    }
    if frame == 5 {
        arms.gear = Gear { slots: 3, ..Gear::worn(scene.weapon) };
        arms.bag.clear();
        for seed in Seed::ALL {
            if !arms.found.has(seed) {
                arms.found.toggle(seed);
            }
            if arms.seeds.has(seed) {
                arms.seeds.toggle(seed);
            }
        }
        scene.seeds.iter().for_each(|seed| arms.plant(*seed));
        // Both grown branches, without their last powers, and the keys as the scene wants them.
        **skills = Skills { offered: u8::MAX, ..Skills::default() };
        for seed in Seed::ALL {
            skills.away[seed as usize] = 30;
        }
        if !scene.learnt.is_empty() {
            let last = [Skill::SecondSpring, Skill::BloodLotus, Skill::GlassHeart, Skill::EndlessFuse, Skill::AbsoluteZero, Skill::IceBilliards, Skill::PunchingBag, Skill::OldOak, Skill::Storm, Skill::EyeOfStorm];
            // Only the branches of its spells, so that no other leaves its mark on the scene.
            let mut branches: Vec<Seed> = scene.learnt.iter().map(|spell| spell.seed()).collect();
            branches.dedup();
            // The one view of the Storm has its last power, to have the blade fly.
            let storm = scene.name == "k6-storm";
            skills.taken = branches.into_iter().flat_map(Skill::of).filter(|skill| !last.contains(skill) || storm && *skill == Skill::Storm).fold(0, |all, skill| all | skill.bit());
        }
        let keys = scene.learnt.iter().copied().chain(scene.seeds.iter().map(|seed| Spell::of(*seed)));
        for (key, spell) in skills.keys.iter_mut().zip(keys) {
            *key = Some(spell);
        }
        for (kind, right, ahead) in scene.foes {
            let home = ground(at.x + right, at.z - ahead);
            // Sturdy, to be seen with what is on them. They only pose.
            let mut spawned = commands.spawn(foe(*kind, home, 1));
            spawned.remove::<sylva_sim::foe::Brain>().insert((Vitals::foe(home, STURDY, 25.0), Intent { face: Some(Vec2::Y), ..default() }));
        }
    }
    if frame < settle {
        // Held in place until the scene begins.
        **body = Body::new(at);
        **vitals = Vitals::hero(at);
        vitals.sap = SAP_MOST;
        return;
    }
    let tick = frame - settle;
    // A wound ends the row of the Storm: nobody else may come near while it is counted.
    if scene.name == "k6-storm" {
        foes.iter().filter(|(.., health)| health.health_most != STURDY).for_each(|(foe, ..)| { commands.entity(foe).try_remove::<sylva_sim::foe::Brain>().try_insert(Intent::default()); });
    }
    (vitals.health, vitals.stamina) = (vitals.health_most, vitals.stamina_most);
    let mut rolls = false;
    for (foe, fighter, mut health) in &mut foes {
        let staged = health.health_most == STURDY;
        health.health = health.health_most;
        // They turn towards the hero and stay where the rules put them.
        if tick == 0 {
            commands.entity(foe).insert(Intent { face: Some(Vec2::Y), ..default() });
        }
        let close = |shot: &Shot| shot.side == fighter.side && shot.at.distance(body.at + Vec3::Y) < 3.2;
        // Rolled aside as the blow arrives.
        if played.slips && staged && fighter.swing.is_some_and(|attack| fighter.since >= attack.blow().windup - 0.06) {
            intent.roll = true;
            intent.walk = Vec2::X;
            (played.slips, rolls) = (false, true);
        }
        if played.pushes && shots.iter().any(close) {
            intent.attack = true;
            played.pushes = false;
        }
    }
    intent.look = Some(Vec2::NEG_Y);
    if tick > 0 && !rolls {
        // The trail of the daggers is left behind one's steps: walked to be seen.
        intent.walk = if scene.name == "s89-cinders-daggers" { Vec2::X } else { Vec2::ZERO };
    }
    for (when, cue) in scene.cues {
        if *when != tick {
            continue;
        }
        match cue {
            Cast(slot) => {
                vitals.sap = SAP_MOST * 0.9;
                intent.cast = Some(*slot);
            }
            Heavy => intent.heavy = true,
            Theirs => {
                if let Some((foe, ..)) = foes.iter().find(|(.., health)| health.health_most == STURDY) {
                    let attack = Intent { face: Some(Vec2::Y), attack: true, ..default() };
                    commands.entity(foe).insert(attack);
                }
            }
            Slip => played.slips = true,
            Push => played.pushes = true,
            Strike => intent.attack = true,
        }
    }
    let when = match scene.until {
        Until::Tick(when) => Some(when),
        Until::After(news, wait) => {
            if heard.contains(&news) {
                played.happened.get_or_insert(tick);
            }
            played.happened.map(|happened| happened + wait)
        }
    };
    if scene.name == MANY {
        for (from, to, label) in [(CALM.0, CALM.1, "before the spells"), (FULL.0, FULL.1, "with brambles, lotus and whirlwind")] {
            if tick == from {
                played.since = Some(Instant::now());
            }
            if tick == to
                && let Some(since) = played.since.take()
            {
                println!("{:.1} ms per frame {label}", since.elapsed().as_secs_f64() * 1000.0 / (to - from) as f64);
            }
        }
    }
    if played.drawn.is_none() && (when == Some(tick) || tick > 600) {
        if tick > 600 {
            println!("{}: what was waited for never happened", scene.name);
        }
        let path = capture.folder.join(format!("{}.png", scene.name));
        commands.spawn(Screenshot::image(capture.target.clone())).observe(save_to_disk(path));
        played.drawn = Some(tick);
        println!("{}: drawn at tick {tick}", scene.name);
    }
    if played.drawn.is_some_and(|drawn| tick > drawn + 8) {
        capture.next();
    }
}
