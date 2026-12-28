//! What is at stake: health never comes back by itself. A hero carries a few flasks, rests at a
//! heart-tree to fill them, and leaves their sap and heart-seeds under a light where they fall.

use crate::skills::Skill;
use crate::{
    gardener::Gardener,
    Body, Intent, Place, Player,
    arms::Arms,
    fight::{ARRIVAL, Fighter, Struck, Vitals},
    foe::{Brain, Foe, Mood},
    loot::SETTLED,
    region::Regions,
    spell::SAP_MOST,
    wild::Lair,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::collections::{BTreeMap, HashSet};
use sylva_worldgen::terrain::CLOUD_LEVEL;

/// Flasks a hero sets out with. One more comes with each of these numbers of regions freed.
pub const FLASKS: u8 = 3;
pub const FLASK_MORE: [usize; 2] = [2, 4];
/// Share of all their health that one flask gives back.
pub const FLASK_HEALS: f32 = 0.4;
/// Seconds to drink, the share of the walking speed meanwhile, and how long a press waits for its turn.
pub const DRINK: f32 = 1.0;
pub const DRINK_PACE: f32 = 0.35;
const EARLY: f32 = 0.3;
/// How long health that was lost can still be won back by a bloom seed, in seconds.
pub const RALLY: f32 = 5.0;
/// Nobody rests while an enemy that hunts is this close.
const HUNTED: f32 = 14.0;
/// How close one walks to take back a light, and how close F reaches it.
pub const LIGHT_WALK: f32 = 1.5;
pub const LIGHT_REACH: f32 = 2.6;
/// How long a hero lies there while a friend stands, how close the friend has to be, how long it
/// takes to help them up, and the share of health they get.
pub const WAITS: f32 = 12.0;
pub const HELP_REACH: f32 = 1.9;
pub const HELPS: f32 = 2.0;
pub const REVIVED: f32 = 0.4;
/// How long a hero lies there with nobody to help.
pub const ALONE: f32 = 2.4;

/// Health lost a short while ago, that a bloom seed may give back.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Rally {
    /// Health as it was when last looked at.
    seen: f32,
    /// What was lost, by slices of time, the newest first.
    lost: [f32; SLICES],
    /// Time since the newest slice began. A guest has no use for it.
    #[serde(skip)]
    age: f32,
}

const SLICES: usize = 10;

impl Rally {
    pub(crate) fn new(health: f32) -> Self {
        Self { seen: health, ..Self::default() }
    }

    /// Whatever health went since the last time is remembered.
    pub(crate) fn note(&mut self, health: f32) {
        self.lost[0] += (self.seen - health).max(0.0);
        self.seen = health;
    }

    pub(crate) fn pass(&mut self, dt: f32) {
        // With nothing to give back there is no time to keep, and nothing to send to a guest.
        if self.lost == [0.0; SLICES] {
            self.age = 0.0;
            return;
        }
        self.age += dt;
        if self.age >= RALLY / SLICES as f32 {
            self.age -= RALLY / SLICES as f32;
            self.lost.rotate_right(1);
            self.lost[0] = 0.0;
        }
    }

    /// What a bloom seed can still give back.
    pub(crate) fn held(&self, health: f32) -> f32 {
        self.lost.iter().sum::<f32>() + (self.seen - health).max(0.0)
    }

    /// Health was given back, up to now: the oldest losses are the first to be made good.
    pub(crate) fn healed(&mut self, mut given: f32, health: f32) {
        for slice in self.lost.iter_mut().rev() {
            let taken = slice.min(given);
            (*slice, given) = (*slice - taken, given - taken);
        }
        self.seen = health;
    }
}

/// The flasks of a hero, and what they are doing with their hands besides fighting.
#[derive(Component, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Flasks {
    /// Empty ones.
    pub used: u8,
    pub most: u8,
    /// Seconds since this drink began.
    pub drinking: Option<f32>,
    /// Who is being helped up, and for how long.
    pub helping: Option<(Entity, f32)>,
    asked: f32,
    /// Where they fell and the sap they had, from the moment they did until they are up again.
    pub(crate) fell: Option<(Vec3, f32)>,
}

impl Default for Flasks {
    fn default() -> Self {
        Self { used: 0, most: FLASKS, drinking: None, helping: None, asked: 0.0, fell: None }
    }
}

impl Flasks {
    pub fn left(&self) -> u8 {
        self.most.saturating_sub(self.used)
    }

    pub fn fill(&mut self) {
        self.used = 0;
    }

    /// One empty flask is full again.
    pub(crate) fn refill(&mut self) {
        self.used = self.used.min(self.most).saturating_sub(1);
    }
}

/// The light where a hero fell: what waits to be taken back.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Remnant {
    pub at: Vec3,
    pub sap: f32,
    pub hearts: u32,
}

/// The light of each player, at most one.
#[derive(Resource, Default, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Remnants(pub BTreeMap<u8, Remnant>);

impl Remnants {
    /// A new death moves the light. The sap of the old one is lost, never a heart-seed.
    pub fn fall(&mut self, player: u8, at: Vec3, sap: f32, hearts: u32) {
        let old = self.0.remove(&player);
        if sap <= 0.0 && hearts == 0 {
            // Nothing new to keep: an old light with a heart-seed stays where it is.
            if let Some(old) = old.filter(|old| old.hearts > 0) {
                self.0.insert(player, Remnant { sap: 0.0, ..old });
            }
            return;
        }
        self.0.insert(player, Remnant { at, sap, hearts: hearts + old.map_or(0, |old| old.hearts) });
    }

    /// Heart-seeds that wait under a light.
    pub fn hearts(&self) -> u32 {
        self.0.values().map(|light| light.hearts).sum()
    }
}

/// Enemies that were beaten. The ordinary ones stay so until a hero rests; guardians that were left
/// behind come back after a while.
#[derive(Resource, Default, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Beaten {
    pub(crate) resting: std::collections::HashMap<Lair, f32>,
    pub down: HashSet<Lair>,
}

/// A hero reached for the root or the heart-tree.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Resting {
    pub who: Entity,
}

/// A hero rested: flasks and health are full, and the enemies are back.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Rested {
    pub who: Entity,
}

/// A hero was helped up by a friend.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Revived {
    pub who: Entity,
    pub by: Entity,
}

pub(crate) type Foes<'w, 's> = Query<'w, 's, (Entity, &'static Lair, &'static Foe, Option<&'static Brain>, &'static mut Vitals), Without<Player>>;

/// Puts every ordinary enemy back where it lives, whole.
fn bring_back(commands: &mut Commands, beaten: &mut Beaten, foes: &mut Foes, friends: &[Vec3]) {
    beaten.down.clear();
    for (entity, lair, foe, brain, mut vitals) in foes {
        // Resting across the world must not bring a defeated pack back around a friend.
        if friends.iter().any(|at| at.distance(vitals.returns_to()) <= crate::group::NEAR) {
            if vitals.is_down() && !foe.0.guards() { beaten.down.insert(*lair); }
            continue;
        }
        if foe.0.guards() {
            continue;
        }
        if vitals.is_down() {
            commands.entity(entity).despawn();
        } else if brain.is_none_or(|brain| brain.mood == Mood::Rest) {
            vitals.health = vitals.health_most;
        }
    }
}

/// Ordinary enemies do not come back by themselves.
pub(crate) fn count(mut beaten: ResMut<Beaten>, mut foes: Query<(&Lair, &Foe, &mut Vitals)>) {
    for (lair, foe, mut vitals) in &mut foes {
        if vitals.is_down() && !foe.0.guards() && !beaten.down.contains(lair) {
            vitals.never_returns();
            beaten.down.insert(*lair);
        }
    }
}

/// How many flasks a hero carries.
fn carries(freed: usize, arms: &Arms) -> u8 {
    let more = FLASK_MORE.iter().filter(|need| freed >= **need).count() as u8;
    (FLASKS + more).saturating_sub(arms.outfit.fewer_flasks())
}

type Drinker<'a> = (Entity, &'a mut Body, &'a mut Intent, &'a mut Fighter, &'a mut Vitals, &'a mut Flasks, &'a Arms, Option<&'a crate::laws::Under>);

/// Drinks take a moment, in which the hero only walks. A blow spills it, and a roll puts it away:
/// only a drink that works empties a flask.
pub(crate) fn drink(time: Res<Time>, regions: Res<Regions>, mut struck: MessageReader<Struck>, mut heroes: Query<Drinker>) {
    let dt = time.delta_secs();
    let hit: HashSet<Entity> = struck.read().map(|hit| hit.victim).collect();
    for (who, body, mut intent, mut fighter, mut vitals, mut flasks, arms, under) in &mut heroes {
        let most = carries(regions.freed(), arms);
        if flasks.most != most {
            flasks.most = most;
        }
        let cannot = vitals.is_down() || vitals.arriving > 0.0 || fighter.held > 0.0 || fighter.flinch > 0.0;
        // Where flasks heal nothing they are not even drunk.
        let dry = under.is_some_and(|under| under.0.has(sylva_worldgen::Law::Thirst));
        if std::mem::take(&mut intent.drink) && !dry && flasks.left() > 0 && vitals.health < vitals.health_most {
            flasks.asked = EARLY;
        }
        flasks.asked = (flasks.asked - dt).max(0.0);
        if flasks.drinking.is_some() && (cannot || hit.contains(&who) || intent.roll) {
            flasks.drinking = None;
        }
        let free = !cannot && !intent.roll && fighter.swing.is_none() && body.roll == 0.0 && body.grounded && flasks.helping.is_none();
        if flasks.drinking.is_none() && flasks.asked > 0.0 && free {
            (flasks.drinking, flasks.asked) = (Some(0.0), 0.0);
        }
        fighter.sipping = flasks.drinking.is_some() || flasks.helping.is_some();
        let Some(since) = flasks.drinking else { continue };
        (intent.attack, intent.heavy, intent.jump, intent.run, intent.cast) = (false, false, false, false, None);
        let since = since + dt;
        if since < DRINK * arms.outfit.sips() {
            flasks.drinking = Some(since);
            continue;
        }
        flasks.drinking = None;
        flasks.used = flasks.used.min(flasks.most) + 1;
        let heals = vitals.health_most * FLASK_HEALS;
        vitals.heal(heals);
    }
}

/// F at the root or the heart-tree: out of a fight, the hero is made whole and the world goes back
/// to how it was.
#[allow(clippy::type_complexity)]
pub(crate) fn rest(
    mut commands: Commands,
    mut asked: MessageReader<Resting>,
    players: Query<(Entity, &Body), With<Player>>,
    mut beaten: ResMut<Beaten>,
    mut heroes: Query<(&Body, &mut Vitals, &mut Flasks), With<Player>>,
    mut foes: Foes,
    hunters: Query<(&Body, &Brain), Without<Player>>,
    mut news: MessageWriter<Rested>,
) {
    for &Resting { who } in asked.read() {
        let Ok((body, mut vitals, mut flasks)) = heroes.get_mut(who) else { continue };
        let hunted = hunters.iter().any(|(foe, brain)| brain.mood != Mood::Rest && foe.at.distance(body.at) < HUNTED);
        if vitals.is_down() || vitals.arriving > 0.0 || vitals.calm < SETTLED || hunted {
            continue;
        }
        vitals.health = vitals.health_most;
        vitals.stamina = vitals.stamina_most;
        flasks.fill();
        let friends: Vec<_> = players.iter().filter(|(hero, _)| *hero != who).map(|(_, b)| b.at).collect();
        bring_back(&mut commands, &mut beaten, &mut foes, &friends);
        news.write(Rested { who });
    }
}

/// Friends help each other up: F beside one who is down, and stay there unharmed.
#[allow(clippy::type_complexity)]
pub(crate) fn revive(
    time: Res<Time>,
    mut struck: MessageReader<Struck>,
    mut heroes: Query<(Entity, &Body, &Intent, &mut Vitals, &mut Flasks, &mut Fighter), With<Player>>,
    mut news: MessageWriter<Revived>,
) {
    let dt = time.delta_secs();
    let hit: HashSet<Entity> = struck.read().map(|hit| hit.victim).collect();
    let down: Vec<(Entity, Vec3)> = heroes.iter().filter(|(.., vitals, _, _)| vitals.is_down()).map(|(who, body, ..)| (who, body.at)).collect();
    let mut helped = Vec::new();
    for (by, body, intent, vitals, mut flasks, fighter) in &mut heroes {
        let beside = |at: Vec3| body.at.distance(at) < HELP_REACH;
        let able = !vitals.is_down() && vitals.arriving == 0.0 && !hit.contains(&by) && fighter.flinch == 0.0 && !intent.roll && !intent.attack && !intent.heavy;
        if flasks.helping.is_some_and(|(who, _)| !able || !down.iter().any(|(other, at)| *other == who && beside(*at))) {
            flasks.helping = None;
        }
        if intent.reach_out && able && flasks.helping.is_none() {
            flasks.helping = down.iter().find(|(_, at)| beside(*at)).map(|(who, _)| (*who, 0.0));
            flasks.drinking = None;
        }
        if let Some((who, since)) = flasks.helping {
            flasks.helping = Some((who, since + dt));
            // Kind hands: in half the time, and they rise with twice the health.
            let kind = fighter.knows(Skill::KindHands);
            if since + dt >= HELPS * if kind { 0.5 } else { 1.0 } {
                flasks.helping = None;
                helped.push((who, by, if kind { 2.0 } else { 1.0 }));
            }
        }
    }
    for (who, by, times) in helped {
        let Ok((_, _, _, mut vitals, mut flasks, mut fighter)) = heroes.get_mut(who) else { continue };
        if !vitals.is_down() {
            continue;
        }
        vitals.health = vitals.health_most * REVIVED * times;
        (vitals.down, vitals.calm, vitals.arriving) = (0.0, 0.0, ARRIVAL);
        flasks.fell = None;
        *fighter = Fighter::new(fighter.side);
        news.write(Revived { who, by });
    }
}

/// Notes where a hero falls, and how long they may wait there for a friend.
pub(crate) fn fall(
    place: Res<Place>,
    mut heroes: Query<(Entity, &Body, &mut Vitals, &mut Flasks), With<Player>>,
    hunters: Query<(&Body, &Vitals, Option<&Brain>, Has<Gardener>), Without<Player>>,
) {
    let up: Vec<Vec3> = heroes.iter().filter(|(_, _, vitals, _)| !vitals.is_down()).map(|(_, body, ..)| body.at).collect();
    let helped: Vec<Entity> = heroes.iter().filter_map(|(.., flasks)| flasks.helping.map(|(who, _)| who)).collect();
    for (who, body, mut vitals, mut flasks) in &mut heroes {
        if !vitals.is_down() {
            continue;
        }
        // While the friends near still fight, nobody is sent away from them: the time to be
        // helped up starts again once it is calm. The arena is wider than a fight.
        let friends = up.iter().any(|at| at.distance(body.at) <= crate::group::NEAR);
        let fought = || hunters.iter().any(|(foe, alive, brain, keeper)| {
            !alive.is_down() && (keeper && foe.at.distance(body.at) < 2.0 * crate::group::NEAR
                || brain.is_some_and(|brain| brain.mood != Mood::Rest) && foe.at.distance(body.at) <= crate::group::NEAR)
        });
        let mut waits = match friends {
            false => ALONE,
            true if fought() => vitals.down + WAITS,
            true => WAITS.max(vitals.waits() + ALONE),
        };
        if helped.contains(&who) {
            waits = waits.max(vitals.down + 0.5);
        }
        // If the last friend falls, everyone starts the return together. Otherwise the
        // first to rise beside a heart-tree could keep the rest on the ground.
        if waits == ALONE && vitals.waits() > 0.0 {
            vitals.down = 0.0;
        }
        vitals.wait(waits);
        if flasks.fell.is_none() {
            // Never out over the clouds, where nobody could go.
            let over = body.at.y < CLOUD_LEVEL || !body.grounded && place.0.terrain.surface(body.at.x, body.at.z) < CLOUD_LEVEL;
            let at = if over { body.firm } else { body.at.with_y(place.0.floor(body.at.x, body.at.z, body.at.y + 0.5)) };
            flasks.fell = Some((at, vitals.sap));
            flasks.drinking = None;
        }
    }
}

/// Back from death: what was carried stays under a light, and it is as after a rest.
pub(crate) fn rise(
    mut commands: Commands,
    mut beaten: ResMut<Beaten>,
    mut remnants: ResMut<Remnants>,
    players: Query<(&Player, &Body)>,
    mut heroes: Query<(&Player, &Vitals, &mut Flasks, &mut Arms)>,
    mut foes: Foes,
) {
    for (player, vitals, mut flasks, mut arms) in &mut heroes {
        let Some((at, sap)) = flasks.fell else { continue };
        if vitals.is_down() {
            continue;
        }
        flasks.fell = None;
        flasks.fill();
        remnants.fall(player.0, at, sap, std::mem::take(&mut arms.hearts));
        let friends: Vec<_> = players.iter().filter(|(other, _)| *other != player).map(|(_, b)| b.at).collect();
        bring_back(&mut commands, &mut beaten, &mut foes, &friends);
    }
}

/// Whoever comes back to their light takes what it kept, by walking to it or with F.
pub(crate) fn take(mut remnants: ResMut<Remnants>, mut heroes: Query<(&Player, &Body, &Intent, &mut Vitals, &mut Arms, &Flasks)>) {
    for (player, body, intent, mut vitals, mut arms, flasks) in &mut heroes {
        let Some(light) = remnants.0.get(&player.0).copied() else { continue };
        let far = body.at.xz().distance(light.at.xz());
        let near = (body.at.y - light.at.y).abs() < 2.5 && (far < LIGHT_WALK || intent.reach_out && far < LIGHT_REACH);
        if !near || vitals.is_down() || vitals.arriving > 0.0 || flasks.fell.is_some() {
            continue;
        }
        remnants.0.remove(&player.0);
        vitals.sap = (vitals.sap + light.sap).min(SAP_MOST);
        arms.hearts += light.hearts;
    }
}

/// Keeps track of what was lost a moment ago.
pub(crate) fn remember(time: Res<Time>, mut everyone: Query<&mut Vitals>) {
    let dt = time.delta_secs();
    for mut vitals in &mut everyone {
        vitals.remember(dt);
    }
}

#[cfg(test)]
#[path = "risk_tests.rs"]
mod tests;
