//! Trials: at the heart-tree of a freed region its guardian is called again, with hardships chosen
//! beforehand. Each adds to a score, and the best score won at a tree is kept with the world.
//! Nobody loses anything by losing: what was carried is given back, and no light is left.

use crate::{
    Body, Intent, Place, Player,
    arms::{Arms, Temper},
    fight::{ARRIVAL, Fighter, Vitals},
    foe::{Brain, Foe, Mood, foe, strengthen},
    group::NEAR,
    laws::{TWIN, Twin},
    loot::{Fallen, Gift, Luck, SETTLED},
    region::{Regions, TREE_REACH},
    risk::{Beaten, Flasks},
    spell::{Refused, Why},
    wild::Lair,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::{Law, Laws, RegionId, Site};

/// The most a score can be, and the seconds a trial has when time is one of its hardships.
pub const MOST: u8 = 20;
pub const HURRIED: f32 = 150.0;
/// Further from the tree than this, a hero is no longer in the trial.
const LEAVES: f32 = NEAR * 2.5;
/// How much faster a swift guardian strikes, in percent, and seconds its body lies there after.
const SWIFT: u32 = 25;
const LIES: f32 = 6.0;
/// From these scores the weapon won is rare, and then flawless.
pub const RARE: u8 = 8;
pub const FLAWLESS: u8 = 14;
/// Seconds before the guardian comes back by itself.
const RESTS: f32 = 180.0;
/// Seconds a trial waits for one whose line was cut: a guest tries again by itself for 30.
const WAIT: f32 = 35.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hardship {
    OneFlask,
    Swift,
    Hurried,
    NoSpells,
    NoHelp,
    Twin,
    Thirst,
    Still,
}

impl Hardship {
    pub const ALL: [Hardship; 8] = [Hardship::OneFlask, Hardship::Swift, Hardship::Hurried, Hardship::NoSpells, Hardship::NoHelp, Hardship::Twin, Hardship::Thirst, Hardship::Still];

    pub fn points(self) -> u8 {
        match self {
            Hardship::Twin => 5,
            Hardship::Swift | Hardship::Thirst => 4,
            Hardship::OneFlask | Hardship::Hurried | Hardship::NoSpells | Hardship::Still => 3,
            Hardship::NoHelp => 2,
        }
    }

    pub fn bit(self) -> u8 {
        1 << self as u8
    }

    /// The law it brings to the place, if it is one.
    fn law(self) -> Option<Law> {
        match self {
            Hardship::Twin => Some(Law::Twins),
            Hardship::Thirst => Some(Law::Thirst),
            Hardship::Still => Some(Law::Still),
            _ => None,
        }
    }
}

/// The hardships of a choice, with what makes no sense together taken out: where flasks heal
/// nothing, it is no hardship to have one of them.
pub fn chosen(mask: u8) -> u8 {
    if mask & Hardship::Thirst.bit() != 0 { mask & !Hardship::OneFlask.bit() } else { mask }
}

/// From 1, with nothing chosen, to `MOST`.
pub fn score(mask: u8) -> u8 {
    Hardship::ALL.into_iter().filter(|hardship| chosen(mask) & hardship.bit() != 0).fold(1, |sum, hardship| sum + hardship.points()).min(MOST)
}

/// The trial being fought, as all are told of it.
#[derive(Clone, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Trial {
    pub region: RegionId,
    pub hardships: u8,
    pub age: f32,
    /// Who takes part, by their number.
    pub heroes: Vec<u8>,
    /// The empty flasks each of them came with, by their number: it is what their save says, so
    /// that leaving costs nothing.
    pub came: Vec<(u8, u8)>,
}

impl Trial {
    pub fn has(&self, hardship: Hardship) -> bool {
        self.hardships & hardship.bit() != 0
    }

    pub fn laws(&self) -> Laws {
        Hardship::ALL.into_iter().filter(|hardship| self.has(*hardship)).filter_map(Hardship::law).fold(Laws::default(), Laws::with)
    }
}

#[derive(Resource, Clone, Default, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Trials {
    pub running: Option<Trial>,
}

impl Trials {
    /// The empty flasks the hero of this number came to the trial with, if they are in one.
    pub fn came_with(&self, player: u8) -> Option<u8> {
        let trial = self.running.as_ref().filter(|trial| trial.heroes.contains(&player))?;
        trial.came.iter().find(|(who, _)| *who == player).map(|(_, used)| *used)
    }
}

/// A trial began.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Called {
    pub by: Entity,
    pub region: RegionId,
    pub score: u8,
}

/// A trial is over. `better` when its score is the best won at that tree.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Over {
    pub region: RegionId,
    pub won: bool,
    pub score: u8,
    pub better: bool,
}

/// One who was called for a trial. It leaves nothing of its own.
#[derive(Component)]
pub struct Tried;

/// The body of one called, on its way out.
#[derive(Component)]
pub struct Leaving(f32);

/// What only the host has to remember of a trial.
#[derive(Resource, Default)]
pub struct Kept {
    /// What each hero carried before, to give it back: their number, sap and empty flasks.
    carried: Vec<(u8, f32, u8)>,
    /// Those whose line was cut, who are still in it.
    away: Vec<Away>,
}

struct Away {
    player: u8,
    /// The age of the trial at which they are waited for no more.
    until: f32,
    vitals: Vitals,
    flasks: Flasks,
}

/// A hero is going out of the world. Whoever chose to go is out of the trial. One whose line was
/// cut is waited for a while, with what they had left.
pub fn departs(trials: &mut Trials, kept: &mut Kept, player: u8, cut: bool, vitals: &Vitals, flasks: &Flasks) {
    let Some(trial) = trials.running.as_mut().filter(|trial| trial.heroes.contains(&player)) else { return };
    kept.away.retain(|away| away.player != player);
    if cut {
        kept.away.push(Away { player, until: trial.age + WAIT, vitals: *vitals, flasks: *flasks });
    } else {
        trial.heroes.retain(|hero| *hero != player);
    }
}

/// A hero comes into the world. One who was waited for goes on as they were, not as their save
/// says: it holds the flasks they came to the trial with.
pub fn returns(trials: &Trials, kept: &mut Kept, player: u8, vitals: &mut Vitals, flasks: &mut Flasks) {
    let Some(i) = kept.away.iter().position(|away| away.player == player) else { return };
    let away = kept.away.swap_remove(i);
    if trials.running.as_ref().is_some_and(|trial| trial.heroes.contains(&player)) {
        (vitals.health, vitals.sap, vitals.down) = (away.vitals.health.min(vitals.health_most), away.vitals.sap, away.vitals.down);
        (flasks.used, flasks.most) = (away.flasks.used, away.flasks.most);
    }
}

/// The kind of guardian a region has, and where it stands.
fn keeper(site: &Site) -> Option<(usize, sylva_worldgen::Dweller, Vec3)> {
    site.lairs.iter().enumerate().find(|(_, (kind, _))| kind.guards()).map(|(which, (kind, home))| (which, *kind, *home))
}

/// Whether the tree of this site can be tried: its guardian was beaten, and it has one.
pub fn may_be_tried(regions: &Regions, site: &Site) -> bool {
    site.id != site.terrain.first_tree() && (regions.tamed.contains(&site.id) || regions.planted(site.id).is_some()) && keeper(site).is_some()
}

/// Whether nobody near the tree is in a fight. `hunters` are those who hunt right now.
pub fn at_peace<'a>(tree: Vec3, heroes: impl IntoIterator<Item = (&'a Body, &'a Vitals)>, hunters: impl IntoIterator<Item = Vec3>) -> bool {
    hunters.into_iter().all(|at| at.distance(tree) > NEAR)
        && heroes.into_iter().filter(|(body, _)| body.at.distance(tree) <= NEAR).all(|(_, vitals)| !vitals.is_down() && vitals.calm >= SETTLED)
}

type Takers<'w, 's> = Query<'w, 's, (Entity, &'static Player, &'static Body, &'static mut Intent, &'static mut Vitals, &'static mut Flasks, &'static Arms), Without<Foe>>;

/// Calls the guardian when a hero asks at a freed heart-tree and all is quiet.
#[allow(clippy::too_many_arguments)]
pub(crate) fn begin(
    mut commands: Commands,
    place: Res<Place>,
    regions: Res<Regions>,
    mut trials: ResMut<Trials>,
    mut kept: ResMut<Kept>,
    mut beaten: ResMut<Beaten>,
    mut heroes: Takers,
    hunters: Query<(&Body, &Brain, &Vitals), Without<Player>>,
    old: Query<(Entity, &Lair), With<Foe>>,
    mut news: MessageWriter<Called>,
) {
    let Some((by, mask, at)) = heroes.iter_mut().find_map(|(who, _, body, mut intent, ..)| intent.trial.take().map(|mask| (who, chosen(mask), body.at))) else { return };
    let site = place.0.around(at);
    let Some((which, kind, home)) = keeper(site) else { return };
    let tree = site.heart_tree;
    let hunted = hunters.iter().filter(|(_, brain, vitals)| brain.mood != Mood::Rest && !vitals.is_down()).map(|(body, ..)| body.at);
    let here = heroes.iter().map(|(_, _, body, _, vitals, ..)| (body, vitals));
    if trials.running.is_some() || !may_be_tried(&regions, site) || at.distance(tree) >= TREE_REACH || !at_peace(tree, here, hunted) {
        return;
    }
    let lairs = [Lair { region: site.id, which }, Lair { region: site.id, which: TWIN }];
    for (old, lair) in &old {
        if lairs.contains(lair) {
            commands.entity(old).despawn();
        }
    }
    lairs.iter().for_each(|lair| {
        beaten.resting.remove(lair);
        beaten.down.remove(lair);
    });
    // Alone there is nobody to help up: it would be points for nothing.
    let friends = heroes.iter().filter(|(_, _, body, _, vitals, ..)| !vitals.is_down() && body.at.distance(tree) <= NEAR).count();
    let mask = if friends < 2 { mask & !Hardship::NoHelp.bit() } else { mask };
    let trial = Trial { region: site.id, hardships: mask, age: 0.0, heroes: Vec::new(), came: Vec::new() };
    *kept = Kept::default();
    let (mut taking, mut came) = (Vec::new(), Vec::new());
    for (_, player, body, _, mut vitals, mut flasks, _) in &mut heroes {
        if vitals.is_down() || body.at.distance(tree) > NEAR {
            continue;
        }
        taking.push(player.0);
        kept.carried.push((player.0, vitals.sap, flasks.used));
        came.push((player.0, flasks.used));
        vitals.health = vitals.health_most;
        flasks.fill();
        if trial.has(Hardship::OneFlask) {
            flasks.used = flasks.most.saturating_sub(1);
        }
    }
    let dice = 7919 * which as u32 + (site.id.x * 31 + site.id.y * 1009).unsigned_abs() + 1;
    let mut boss = commands.spawn((foe(kind, home, dice), lairs[0], Tried));
    strengthen(&mut boss, kind, home, place.0.terrain.far(site.id));
    let mut brain = Brain::new(home, dice);
    brain.mood = Mood::Hunt;
    boss.insert(brain);
    if trial.has(Hardship::Swift) {
        boss.queue(|mut boss: bevy_ecs::world::EntityWorldMut| {
            if let Some(mut arms) = boss.get_mut::<Arms>() {
                arms.gear.temper = Some((Temper::Swift, SWIFT));
            }
        });
    }
    news.write(Called { by, region: site.id, score: score(mask) });
    trials.running = Some(Trial { heroes: taking, came, ..trial });
}

/// Takes the spells away where they are not allowed, before anything is done with the keys, and
/// says no as when sap is missing.
pub(crate) fn hinder(trials: Res<Trials>, mut heroes: Query<(Entity, &Player, &mut Intent, &Fighter)>, mut refused: MessageWriter<Refused>) {
    let Some(trial) = trials.running.as_ref().filter(|trial| trial.has(Hardship::NoSpells)) else { return };
    for (who, player, mut intent, fighter) in &mut heroes {
        if trial.heroes.contains(&player.0)
            && let Some(slot) = intent.cast.take()
            && fighter.spells.get(slot as usize).is_some_and(Option::is_some)
        {
            refused.write(Refused { by: who, why: Why::Sap });
        }
    }
}

/// Follows the trial until it is won or lost.
#[allow(clippy::too_many_arguments)]
pub(crate) fn watch(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut regions: ResMut<Regions>,
    mut trials: ResMut<Trials>,
    mut kept: ResMut<Kept>,
    mut beaten: ResMut<Beaten>,
    mut luck: ResMut<Luck>,
    mut heroes: Takers,
    mut fighters: Query<&mut Fighter, With<Player>>,
    mut tried: Query<(Entity, &Lair, &mut Vitals, Has<Twin>), (With<Tried>, Without<Leaving>, Without<Player>)>,
    mut news: MessageWriter<Over>,
) {
    let Some(mut trial) = trials.running.clone() else { return };
    trial.age += time.delta_secs();
    let tree = place.0.site(trial.region).map(|site| site.heart_tree);
    // Whoever was cut off and has not come back in time is out too.
    let age = trial.age;
    kept.away.retain(|away| {
        let waited = age <= away.until;
        if !waited {
            trial.heroes.retain(|hero| *hero != away.player);
        }
        waited
    });
    let (mut here, mut standing) = (0, 0);
    let mut gone = Vec::new();
    for (_, player, body, _, vitals, mut flasks, _) in &mut heroes {
        if !trial.heroes.contains(&player.0) {
            continue;
        }
        // No light is left, and nothing is lost.
        flasks.fell = None;
        if trial.has(Hardship::NoHelp) {
            flasks.helping = None;
        }
        if tree.is_none_or(|tree| body.at.xz().distance(tree.xz()) > LEAVES) {
            gone.push(player.0);
        } else {
            here += 1;
            standing += !vitals.is_down() as u32;
        }
    }
    let keeper_down = tried.iter().any(|(_, _, vitals, twin)| !twin && vitals.is_down());
    let won = keeper_down && tried.iter().all(|(_, _, vitals, _)| vitals.is_down());
    let late = trial.has(Hardship::Hurried) && trial.age > HURRIED;
    // With nobody of the trial here, it waits for those who were cut off.
    let beaten_all = standing == 0 && (here > 0 || kept.away.is_empty());
    let lost = !won && (late || beaten_all || tried.is_empty());
    // Whoever walked away takes back what they carried.
    let back = |player: u8, flasks: &mut Flasks, vitals: &mut Vitals| {
        if let Some((_, sap, used)) = kept.carried.iter().find(|(who, ..)| *who == player) {
            (vitals.sap, flasks.used) = (*sap, *used);
        }
        if !vitals.is_down() {
            vitals.health = vitals.health_most;
        }
    };
    let ended = won || lost;
    let score = score(trial.hardships);
    let best = regions.best.get(&(trial.region.x, trial.region.y)).copied().unwrap_or(0);
    let better = won && score > best;
    if ended || !gone.is_empty() {
        for (who, player, _, _, mut vitals, mut flasks, arms) in &mut heroes {
            if !trial.heroes.contains(&player.0) || !ended && !gone.contains(&player.0) {
                continue;
            }
            // Whoever lies there is raised where they are: once the trial is over, the fall
            // would be noted again, and cost a light.
            if vitals.is_down() {
                (vitals.health, vitals.down, vitals.arriving) = (vitals.health_most, 0.0, ARRIVAL);
                if let Ok(mut fighter) = fighters.get_mut(who) {
                    *fighter = Fighter::new(fighter.side);
                }
            }
            back(player.0, &mut flasks, &mut vitals);
            if !better || gone.contains(&player.0) {
                continue;
            }
            let Some(tree) = tree else { continue };
            let mut gear = luck.of(*player).find(if score >= RARE { 1.0 } else { 0.0 }, place.0.terrain.far(trial.region));
            gear.kind = arms.weapon();
            if score >= FLAWLESS && let Some((temper, _)) = gear.temper {
                gear.temper = Some((temper, temper.range().1));
            }
            // By their place in the group: a seat may be far up.
            let place_in = trial.heroes.iter().position(|hero| *hero == player.0).unwrap_or(0);
            let at = tree + Vec3::new(place_in as f32 * 1.2 - 1.8, 0.0, 3.0);
            let at = at.with_y(place.0.floor(at.x, at.z, tree.y + 1.0));
            // It waits with the world until taken, whatever becomes of the game.
            let owed = regions.owe(trial.region, player.0, Gift::Gear(gear), at);
            commands.spawn(Fallen { owner: Some(*player), stays: true, owed: Some(owed), ..Fallen::new(Gift::Gear(gear), at) });
        }
        trial.heroes.retain(|hero| !gone.contains(hero));
    }
    if ended {
        if better {
            regions.best.insert((trial.region.x, trial.region.y), score);
        }
        for (entity, lair, mut vitals, _) in &mut tried {
            vitals.never_returns();
            beaten.resting.insert(*lair, RESTS);
            if won {
                commands.entity(entity).insert(Leaving(LIES));
            } else {
                commands.entity(entity).despawn();
            }
        }
        news.write(Over { region: trial.region, won, score, better });
        trials.running = None;
    } else {
        trials.running = Some(trial);
    }
}

pub(crate) fn leave(mut commands: Commands, time: Res<Time>, mut bodies: Query<(Entity, &mut Leaving)>) {
    for (entity, mut leaving) in &mut bodies {
        leaving.0 -= time.delta_secs();
        if leaving.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Place, fight::Side, skills::tests::learnt, testing::*};
    use bevy_app::App;
    use sylva_worldgen::{HOME, World};

    /// A hero at the heart-tree of the first region, which was freed, and a friend beside them.
    fn freed() -> (App, Entity, Entity, Vec3) {
        let (mut app, hero, _) = arena();
        let tree = app.world().resource::<Place>().0.home().heart_tree;
        let at = tree + Vec3::Z * 3.0;
        let at = at.with_y(app.world().resource::<Place>().0.floor(at.x, at.z, tree.y + 1.0));
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body::new(at);
        let friend = app.world_mut().spawn((Player(1), Arms::hero(), Body::new(at + Vec3::X), Fighter::new(Side::Heroes), Vitals::hero(at))).id();
        app.world_mut().resource_mut::<Regions>().tamed.insert(HOME);
        // The arena is emptied: the elder has to have somewhere to stand.
        let guardian = World::new(7).home().lairs.iter().copied().find(|(kind, _)| kind.guards()).unwrap();
        app.world_mut().resource_mut::<Place>().0.home_mut().lairs.push(guardian);
        run(&mut app, 2);
        (app, hero, friend, at)
    }

    fn ask(app: &mut App, hero: Entity, mask: u8) {
        wish(app, hero, |i| i.trial = Some(mask));
        run(app, 3);
    }

    fn keeper(app: &mut App) -> Vec<Entity> {
        app.world_mut().query_filtered::<Entity, With<Tried>>().iter(app.world()).collect()
    }

    #[test]
    fn no_spells_means_none() {
        let (mut app, hero, _, _) = freed();
        learnt(&mut app, hero, &[], [Some(crate::skills::Spell::Gale), None, None]);
        ask(&mut app, hero, Hardship::NoSpells.bit());
        app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = 100.0;
        app.world_mut().resource_mut::<bevy_ecs::message::Messages<crate::spell::Spelled>>().clear();
        wish(&mut app, hero, |i| i.cast = Some(0));
        let (mut cast, mut refused) = (0, 0);
        for _ in 0..90 {
            app.update();
            cast += app.world_mut().resource_mut::<bevy_ecs::message::Messages<crate::spell::Spelled>>().drain().count();
            refused += app.world_mut().resource_mut::<bevy_ecs::message::Messages<Refused>>().drain().count();
        }
        assert_eq!((cast, refused, app.world().get::<Vitals>(hero).unwrap().sap), (0, 1, 100.0));
    }

    #[test]
    fn a_rams_fall_strikes_whom_a_trial_calls() {
        let (mut app, hero, _, _) = freed();
        app.world_mut().get_mut::<Arms>(hero).unwrap().gear.knack = Some(crate::arms::Knack::RamsFall);
        ask(&mut app, hero, 0);
        let boss = keeper(&mut app)[0];
        let ground = app.world().get::<Body>(boss).unwrap().at;
        app.world_mut().entity_mut(boss).remove::<crate::foe::Brain>();
        run(&mut app, 60 * 6);
        let whole = app.world().get::<Vitals>(boss).unwrap().health;
        let from = app.world().get::<Body>(boss).unwrap().at + Vec3::new(1.5, 6.0, 0.0);
        *app.world_mut().get_mut::<Body>(hero).unwrap() = Body { grounded: false, ..Body::new(from) };
        let mut kept = app.world_mut().get_mut::<crate::named::Kept>(hero).unwrap();
        kept.glided_to(from);
        run(&mut app, 60 * 3);
        assert!(app.world().resource::<Trials>().running.is_some(), "the trial ended");
        assert!(app.world().get::<Vitals>(boss).unwrap().health < whole, "not struck, it stood at {ground}");
    }

    #[test]
    fn a_score_grows_with_the_hardships_up_to_twenty() {
        assert_eq!(score(0), 1);
        assert_eq!(score(Hardship::Twin.bit() | Hardship::NoHelp.bit()), 8);
        assert_eq!(score(u8::MAX), MOST);
        // Where flasks heal nothing, having one is no hardship.
        assert_eq!(score(Hardship::Thirst.bit() | Hardship::OneFlask.bit()), score(Hardship::Thirst.bit()));
    }

    #[test]
    fn alone_there_are_no_points_for_going_without_help() {
        let (mut app, hero, friend, _) = freed();
        app.world_mut().despawn(friend);
        ask(&mut app, hero, Hardship::NoHelp.bit());
        assert_eq!(app.world().resource::<Trials>().running.as_ref().unwrap().hardships, 0);
    }

    #[test]
    fn all_who_are_near_take_part_and_nothing_is_lost_by_losing() {
        let (mut app, hero, friend, _) = freed();
        app.world_mut().get_mut::<Vitals>(hero).unwrap().sap = 40.0;
        app.world_mut().get_mut::<Arms>(hero).unwrap().hearts = 1;
        ask(&mut app, hero, Hardship::OneFlask.bit());
        let trial = app.world().resource::<Trials>().running.clone().unwrap();
        assert_eq!(trial.heroes, vec![0, 1]);
        assert_eq!(app.world().get::<Flasks>(friend).unwrap().left(), 1);
        assert_eq!(keeper(&mut app).len(), 1);
        for who in [hero, friend] {
            app.world_mut().get_mut::<Vitals>(who).unwrap().health = 0.0;
        }
        run(&mut app, 3);
        assert_eq!(app.world().resource::<Trials>().running, None);
        assert!(app.world().resource::<crate::risk::Remnants>().0.is_empty());
        assert_eq!(app.world().get::<Arms>(hero).unwrap().hearts, 1);
        assert_eq!(app.world().get::<Vitals>(hero).unwrap().sap, 40.0);
        assert_eq!(app.world().get::<Flasks>(friend).unwrap().left(), 3);
        assert!(keeper(&mut app).is_empty());
        assert!(app.world().resource::<Regions>().best.is_empty());
    }

    /// Both carry sap and a heart-seed, the trial is on, and an ordinary enemy was beaten before.
    fn carrying() -> (App, Entity, Entity, Lair) {
        let (mut app, hero, friend, _) = freed();
        for who in [hero, friend] {
            app.world_mut().get_mut::<Vitals>(who).unwrap().sap = 40.0;
            app.world_mut().get_mut::<Arms>(who).unwrap().hearts = 1;
        }
        ask(&mut app, hero, 0);
        let other = Lair { region: RegionId::new(3, 3), which: 0 };
        app.world_mut().resource_mut::<Beaten>().down.insert(other);
        (app, hero, friend, other)
    }

    /// Long after all are up again.
    fn nothing_was_lost(app: &mut App, heroes: [Entity; 2], other: Lair) {
        run(app, 60 * 20);
        assert_eq!(app.world().resource::<Trials>().running, None);
        assert!(app.world().resource::<crate::risk::Remnants>().0.is_empty(), "no light");
        for who in heroes {
            let vitals = app.world().get::<Vitals>(who).unwrap();
            assert!(!vitals.is_down());
            assert_eq!((vitals.sap, app.world().get::<Arms>(who).unwrap().hearts), (40.0, 1));
        }
        assert!(app.world().resource::<Beaten>().down.contains(&other), "nobody was brought back");
    }

    #[test]
    fn a_fall_in_a_lost_trial_costs_nothing_later() {
        let (mut app, hero, friend, other) = carrying();
        for who in [hero, friend] {
            app.world_mut().get_mut::<Vitals>(who).unwrap().health = 0.0;
        }
        nothing_was_lost(&mut app, [hero, friend], other);
    }

    #[test]
    fn a_friend_down_when_a_trial_is_won_loses_nothing() {
        let (mut app, hero, friend, other) = carrying();
        app.world_mut().get_mut::<Vitals>(friend).unwrap().health = 0.0;
        run(&mut app, 3);
        let boss = keeper(&mut app)[0];
        app.world_mut().get_mut::<Vitals>(boss).unwrap().health = 0.0;
        nothing_was_lost(&mut app, [hero, friend], other);
    }

    #[test]
    fn winning_gives_each_a_weapon_once_for_each_better_score() {
        let (mut app, hero, _, at) = freed();
        let gifts = |app: &mut App| app.world_mut().query::<&Fallen>().iter(app.world()).filter(|gift| matches!(gift.gift, Gift::Gear(_))).count();
        let win = |app: &mut App, mask: u8| {
            app.world_mut().get_mut::<Body>(hero).unwrap().at = at;
            app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 100.0;
            ask(app, hero, mask);
            let boss = keeper(app)[0];
            app.world_mut().get_mut::<Vitals>(boss).unwrap().health = 0.0;
            run(app, 60 * 8);
        };
        win(&mut app, 0);
        assert_eq!(app.world().resource::<Regions>().best.get(&(0, 0)), Some(&1));
        assert_eq!(gifts(&mut app), 2);
        win(&mut app, 0);
        assert_eq!(gifts(&mut app), 2, "no better score, no more");
        win(&mut app, Hardship::Twin.bit() | Hardship::Swift.bit());
        assert_eq!(app.world().resource::<Regions>().best.get(&(0, 0)), Some(&1), "both have to fall");
    }

    #[test]
    fn a_weapon_won_falls_near_the_tree_whatever_the_seat() {
        let (mut app, hero, friend, _) = freed();
        app.world_mut().entity_mut(friend).insert(Player(200));
        ask(&mut app, hero, 0);
        let boss = keeper(&mut app)[0];
        app.world_mut().get_mut::<Vitals>(boss).unwrap().health = 0.0;
        run(&mut app, 30);
        let tree = app.world().resource::<Place>().0.home().heart_tree;
        let far: Vec<f32> = app.world_mut().query::<&Fallen>().iter(app.world()).map(|fallen| fallen.at.distance(tree)).collect();
        assert!(far.len() == 2 && far.iter().all(|far| *far < 8.0), "{far:?}");
    }

    #[test]
    fn a_weapon_won_waits_with_the_world_until_taken() {
        let (mut app, hero, friend, _) = freed();
        ask(&mut app, hero, 0);
        let boss = keeper(&mut app)[0];
        app.world_mut().get_mut::<Vitals>(boss).unwrap().health = 0.0;
        run(&mut app, 30);
        assert_eq!(app.world().resource::<Regions>().owed.len(), 2);
        let lying = |app: &mut App| app.world_mut().query::<(Entity, &Fallen)>().iter(app.world()).filter(|(_, gift)| gift.owed.is_some()).map(|(id, gift)| (id, gift.owner)).collect::<Vec<_>>();
        // The game is closed and opened again: what lay there is gone, and is laid again, once.
        for (id, _) in lying(&mut app) {
            app.world_mut().despawn(id);
        }
        run(&mut app, 5);
        let again = lying(&mut app);
        assert_eq!(again.len(), 2);
        for (id, owner) in again {
            let taker = if owner == Some(Player(0)) { hero } else { friend };
            app.world_mut().get_mut::<Fallen>(id).unwrap().called_by = Some(taker);
        }
        run(&mut app, 60);
        assert!(app.world().resource::<Regions>().owed.is_empty() && lying(&mut app).is_empty());
    }

    /// Both (or the hero alone) have one empty flask of their own, and a trial with one flask is on.
    fn one_flask(alone: bool) -> (App, Entity, Entity, Vec3) {
        let (mut app, hero, friend, at) = freed();
        for who in [hero, friend] {
            app.world_mut().get_mut::<Flasks>(who).unwrap().used = 1;
        }
        if alone {
            app.world_mut().despawn(hero);
        }
        ask(&mut app, if alone { friend } else { hero }, Hardship::OneFlask.bit());
        assert_eq!(left(&app, friend), 1);
        // The guardian stands still: the waits are long, and it would win them.
        let boss = keeper(&mut app)[0];
        app.world_mut().entity_mut(boss).remove::<Brain>();
        (app, hero, friend, at)
    }

    fn left(app: &App, who: Entity) -> u8 {
        app.world().get::<Flasks>(who).unwrap().left()
    }

    fn takers(app: &App) -> Option<Vec<u8>> {
        app.world().resource::<Trials>().running.as_ref().map(|trial| trial.heroes.clone())
    }

    /// The friend's game is gone, as the network tells it.
    fn go(app: &mut App, friend: Entity, cut: bool) {
        let (vitals, flasks) = (*app.world().get::<Vitals>(friend).unwrap(), *app.world().get::<Flasks>(friend).unwrap());
        app.world_mut().resource_scope(|world, mut trials: Mut<Trials>| departs(&mut trials, &mut world.resource_mut::<Kept>(), 1, cut, &vitals, &flasks));
        app.world_mut().despawn(friend);
        run(app, 3);
    }

    /// And comes again, with what their save says: the flasks they came to the trial with.
    fn come(app: &mut App, at: Vec3) -> Entity {
        let (mut vitals, mut flasks) = (Vitals::hero(at), Flasks::default());
        flasks.used = 1;
        app.world_mut().resource_scope(|world, trials: Mut<Trials>| returns(&trials, &mut world.resource_mut::<Kept>(), 1, &mut vitals, &mut flasks));
        let friend = app.world_mut().spawn((Player(1), Arms::hero(), Body::new(at + Vec3::X), Fighter::new(Side::Heroes), vitals, flasks)).id();
        run(app, 3);
        friend
    }

    fn win(app: &mut App) {
        let boss = keeper(app)[0];
        app.world_mut().get_mut::<Vitals>(boss).unwrap().health = 0.0;
        run(app, 60 * 8);
        assert_eq!(app.world().resource::<Trials>().running, None);
    }

    fn weapons(app: &mut App) -> Vec<Option<Player>> {
        app.world_mut().query::<&Fallen>().iter(app.world()).filter(|fallen| matches!(fallen.gift, Gift::Gear(_))).map(|fallen| fallen.owner).collect()
    }

    /// A new trial is begun as usual, by and with whoever left the last one.
    fn again(app: &mut App, by: Entity, at: Vec3) {
        app.world_mut().get_mut::<Body>(by).unwrap().at = at;
        app.world_mut().get_mut::<Vitals>(by).unwrap().calm = 100.0;
        ask(app, by, Hardship::OneFlask.bit());
        assert!(takers(app).is_some_and(|heroes| heroes.contains(&1)));
    }

    #[test]
    fn whoever_walks_away_is_out_and_the_others_go_on() {
        let (mut app, _, friend, at) = one_flask(false);
        app.world_mut().get_mut::<Body>(friend).unwrap().at = at + Vec3::X * 200.0;
        run(&mut app, 3);
        assert_eq!((takers(&app), left(&app, friend)), (Some(vec![0]), 2));
        app.world_mut().get_mut::<Body>(friend).unwrap().at = at;
        run(&mut app, 3);
        assert_eq!((takers(&app), left(&app, friend)), (Some(vec![0]), 2), "back, but not in it");
        win(&mut app);
        assert_eq!((weapons(&mut app), left(&app, friend)), (vec![Some(Player(0))], 2));
        again(&mut app, friend, at);
    }

    #[test]
    fn whoever_walks_away_alone_ends_it() {
        let (mut app, _, friend, at) = one_flask(true);
        app.world_mut().get_mut::<Body>(friend).unwrap().at = at + Vec3::X * 200.0;
        run(&mut app, 3);
        assert_eq!((takers(&app), left(&app, friend)), (None, 2));
        assert!(keeper(&mut app).is_empty() && weapons(&mut app).is_empty());
        again(&mut app, friend, at);
    }

    #[test]
    fn a_guest_who_goes_home_is_out_when_they_come_back() {
        let (mut app, hero, friend, at) = one_flask(false);
        go(&mut app, friend, false);
        assert_eq!(takers(&app), Some(vec![0]));
        let friend = come(&mut app, at);
        assert_eq!((takers(&app), left(&app, friend), left(&app, hero)), (Some(vec![0]), 2, 1));
        win(&mut app);
        assert_eq!((weapons(&mut app), left(&app, friend)), (vec![Some(Player(0))], 2));
        again(&mut app, friend, at);
    }

    #[test]
    fn a_guest_alone_who_goes_home_ends_it() {
        let (mut app, _, friend, at) = one_flask(true);
        go(&mut app, friend, false);
        assert_eq!(takers(&app), None);
        assert!(keeper(&mut app).is_empty());
        let friend = come(&mut app, at);
        assert_eq!(left(&app, friend), 2);
        again(&mut app, friend, at);
    }

    #[test]
    fn a_guest_cut_off_goes_on_with_what_was_left() {
        for alone in [false, true] {
            let (mut app, _, friend, at) = one_flask(alone);
            app.world_mut().get_mut::<Flasks>(friend).unwrap().used += 1;
            app.world_mut().get_mut::<Vitals>(friend).unwrap().health = 12.0;
            go(&mut app, friend, true);
            run(&mut app, 60 * 20);
            assert!(takers(&app).is_some_and(|heroes| heroes.contains(&1)), "waited for, alone {alone}");
            assert_eq!(keeper(&mut app).len(), 1);
            let friend = come(&mut app, at);
            assert_eq!((left(&app, friend), app.world().get::<Vitals>(friend).unwrap().health), (0, 12.0));
            win(&mut app);
            assert_eq!(left(&app, friend), 2, "their own, given back once");
        }
    }

    #[test]
    fn a_guest_cut_off_for_too_long_is_out() {
        for alone in [false, true] {
            let (mut app, _, friend, at) = one_flask(alone);
            go(&mut app, friend, true);
            run(&mut app, 60 * WAIT as usize + 30);
            assert_eq!(takers(&app), (!alone).then(|| vec![0]));
            let friend = come(&mut app, at);
            assert_eq!(left(&app, friend), 2);
            assert!(takers(&app).is_none_or(|heroes| heroes == [0]));
        }
    }

    #[test]
    fn a_fall_of_all_who_are_there_loses_it_though_one_is_waited_for() {
        let (mut app, hero, friend, at) = one_flask(false);
        go(&mut app, friend, true);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().health = 0.0;
        run(&mut app, 3);
        assert_eq!(takers(&app), None);
        let friend = come(&mut app, at);
        assert_eq!(left(&app, friend), 2);
    }

    #[test]
    fn nobody_calls_it_in_a_fight_or_at_a_wild_tree() {
        let (mut app, hero, _, at) = freed();
        app.world_mut().resource_mut::<Regions>().tamed.clear();
        ask(&mut app, hero, 0);
        assert_eq!(app.world().resource::<Trials>().running, None);
        app.world_mut().resource_mut::<Regions>().tamed.insert(HOME);
        app.world_mut().get_mut::<Vitals>(hero).unwrap().calm = 0.0;
        app.world_mut().get_mut::<Body>(hero).unwrap().at = at;
        ask(&mut app, hero, 0);
        assert_eq!(app.world().resource::<Trials>().running, None);
    }
}
