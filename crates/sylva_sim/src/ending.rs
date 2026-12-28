//! The way to the end. Every planting breaks one of the roots that close the First Tree, and wakes
//! a stronger answer on the roads. Behind the roots wait three chambers, then the Gardener
//! (`gardener.rs`). The seed that grows in the First Tree at last gives the world one law for good.
//! The place itself is laid out in `first_tree.rs` of the world.

use crate::{
    elites::Elite,
    Body, Place, Player,
    arms::{Arms, Seed, Seeds},
    fight::{BLEEDING, Fighter, Side, Struck, Vitals},
    foe::{foe, strengthen},
    magic::Blast,
    region::{Planted, Regions},
    gardener::WAKES as WAKES_THE_KEEPER,
    risk::Remnants,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use bevy_time::Time;
use std::collections::{HashMap, HashSet};
use sylva_worldgen::{Dweller, RegionId, first_tree::{ARENA, ARENA_AT, CHAMBERS_AT, GATE_AT, ground_at}, noise::hash};

/// The roots open with this many regions planted, holding at least this many kinds of seed.
pub const TO_OPEN: usize = 5;
pub const KINDS: usize = 3;
/// After this many plantings, elites walk the roads: more of them, and more often, each time.
pub const ANSWERS: [usize; 3] = [1, 3, 4];
/// Seconds between two of them, after each of those.
const EVERY: [f32; 3] = [200.0, 150.0, 110.0];
/// One comes this far from a hero who is this close to a road, never near a heart-tree.
const COMES: (f32, f32) = (45.0, 75.0);
const ON_ROAD: f32 = 16.0;
const FROM_TREE: f32 = 90.0;
/// And leaves once all heroes are this far.
const LEFT: f32 = 140.0;
/// Those who wait in the chambers, in each of the three, and one more for each further hero.
const WAIT: [usize; 3] = [3, 4, 4];
/// They are as strong as those this many regions from the start.
const STRONG: u32 = 3;
/// A chamber wakes when a hero comes this close to its middle.
const WAKES: f32 = 12.5;

/// The laws: how much longer ice holds, what a beaten enemy gives back, and how hard it bursts.
const LONGER: f32 = 1.5;
const GIVES: f32 = 6.0;
const BURSTS: f32 = 22.0;

/// What is kept of the whole game.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Tally {
    pub deaths: u32,
    /// A seed grows in the First Tree. The endgame will read this.
    pub ended: bool,
}

/// How far the roots have given way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Regions planted, the First Tree aside.
    pub planted: usize,
    /// Kinds of seed in them.
    pub kinds: usize,
}

impl Progress {
    /// Roots that died back, out of `TO_OPEN`.
    pub fn broken(self) -> usize {
        self.planted.min(TO_OPEN)
    }

    pub fn open(self) -> bool {
        self.planted >= TO_OPEN && self.kinds >= KINDS
    }

    /// How hard the roads answer: 0 for not yet.
    pub fn answer(self) -> usize {
        ANSWERS.iter().filter(|after| self.planted >= **after).count()
    }
}

pub fn progress(regions: &Regions, first: RegionId) -> Progress {
    let outside = || regions.all_planted().filter(|(id, _)| *id != first);
    let kinds = Seed::ALL.into_iter().filter(|seed| outside().any(|(_, other)| other == *seed)).count();
    Progress { planted: outside().count(), kinds }
}

/// The law of the world, once a seed grows in the First Tree.
pub fn law(regions: &Regions, first: RegionId) -> Option<Seed> {
    regions.planted(first)
}

/// Whether a hero is in the last place: past the roots, or just before them.
pub fn inside(place: &Place, at: Vec3) -> bool {
    let (out, aside) = place.0.terrain.last().measure(at.xz());
    (0.0..GATE_AT).contains(&out) && aside.abs() < ARENA + 1.0
}

/// The roots draw back once enough was planted.
pub fn unseal(mut place: ResMut<Place>, regions: Res<Regions>) {
    let first = place.0.terrain.first_tree();
    let shut = place.0.site(first).is_some_and(|site| !site.open);
    if shut && progress(&regions, first).open() {
        place.0.open_gate(first);
    }
}

/// Death in the last place starts again from the way in, not from far away. Whoever walks out
/// again returns where they did before.
pub fn shelter(place: Res<Place>, mut before: Local<HashMap<Entity, Vec3>>, mut heroes: Query<(Entity, &Body, &mut Vitals), With<Player>>) {
    let first = place.0.terrain.first_tree();
    let Some(site) = place.0.site(first) else { return };
    for (hero, body, mut vitals) in &mut heroes {
        if vitals.is_down() {
            continue;
        }
        if inside(&place, body.at) {
            if vitals.returns_to() != site.spawn {
                before.insert(hero, vitals.returns_to());
                vitals.return_to(site.spawn);
            }
        } else if let Some(old) = before.remove(&hero)
            && vitals.returns_to() == site.spawn
        {
            vitals.return_to(old);
        }
    }
}

/// Where a light lies after a death against the Gardener: at the edge of the arena, on the side one
/// comes from, where it can be taken back before the fight wakes again.
pub fn threshold(place: &Place) -> Vec3 {
    ground_at(&place.0.terrain, place.0.terrain.last().at(ARENA_AT + WAKES_THE_KEEPER + 1.0, 0.0))
}

pub fn light(place: Res<Place>, regions: Res<Regions>, mut remnants: ResMut<Remnants>) {
    if regions.tamed.contains(&place.0.terrain.first_tree()) {
        return;
    }
    let middle = place.0.terrain.last().at(ARENA_AT, 0.0);
    if !remnants.0.values().any(|light| light.at.xz().distance(middle) < WAKES_THE_KEEPER + 0.5) {
        return;
    }
    let safe = threshold(&place);
    for light in remnants.0.values_mut() {
        if light.at.xz().distance(middle) < WAKES_THE_KEEPER + 0.5 {
            light.at = safe;
        }
    }
}

/// An elite that walks a road, and how long it has been down.
#[derive(Component, Default, Debug)]
pub struct Patrol(f32);

#[derive(Resource, Default, Debug)]
pub struct Patrols {
    /// Seconds waited since the last one.
    waited: f32,
    count: i32,
}

pub fn patrols(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    regions: Res<Regions>,
    mut patrols: ResMut<Patrols>,
    heroes: Query<(&Body, &Vitals), With<Player>>,
    mut walking: Query<(Entity, &Body, &mut Patrol, &mut Vitals), Without<Player>>,
) {
    let dt = time.delta_secs();
    let mut there = 0;
    for (entity, body, mut patrol, mut vitals) in &mut walking {
        if vitals.is_down() {
            vitals.never_returns();
            patrol.0 += dt;
        } else {
            there += 1;
        }
        if patrol.0 > 8.0 || heroes.iter().all(|(hero, _)| hero.at.xz().distance(body.at.xz()) > LEFT) {
            commands.entity(entity).despawn();
        }
    }
    let land = place.0.terrain;
    let first = land.first_tree();
    let answer = progress(&regions, first).answer();
    if answer == 0 || regions.tamed.contains(&first) {
        return;
    }
    patrols.waited += dt;
    if patrols.waited < EVERY[answer - 1] || there >= answer {
        return;
    }
    for (body, vitals) in &heroes {
        let here = body.at.xz();
        let region = land.region(here);
        if vitals.is_down() || land.shape(here.x, here.y).road > ON_ROAD || land.heart(region).distance(here) < FROM_TREE || region == first {
            continue;
        }
        let spots: Vec<Vec2> = land.along_roads(region, 6.0).into_iter().map(|(p, _)| p).filter(|p| (COMES.0..COMES.1).contains(&p.distance(here)) && land.heart(region).distance(*p) > 40.0 && !place.0.blocked(*p, 0.7)).collect();
        if spots.is_empty() {
            continue;
        }
        patrols.count += 1;
        patrols.waited = 0.0;
        let p = spots[(hash(patrols.count, land.seed + 910, 3) * spots.len() as f32) as usize % spots.len()];
        let at = ground_at(&land, p);
        // One of those who live there, grown into an elite.
        let kind = place.0.site(region).and_then(|site| site.lairs.iter().map(|(kind, _)| *kind).find(|kind| Elite::of(*kind).is_some())).unwrap_or(Dweller::Thistle);
        let mut elite = commands.spawn((foe(kind, at, 977 * patrols.count as u32 + 1), Patrol::default()));
        strengthen(&mut elite, kind, at, land.far(region));
        elite.insert_if_new(Elite::of(kind).expect("it was chosen for that"));
        break;
    }
}

/// One who waits in a chamber.
#[derive(Component, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Waiting(pub usize);

#[derive(Resource, Default, Debug)]
pub struct Chambers {
    woken: [bool; 3],
    /// Emptied: they stay so until the game is left.
    pub cleared: [bool; 3],
    /// Seconds without a living hero inside.
    alone: f32,
}

/// The kinds of enemies of the lands one has been to.
pub fn met(place: &Place, regions: &Regions) -> Vec<Dweller> {
    let land = place.0.terrain;
    let mut seen: Vec<RegionId> = regions.reached.iter().copied().collect();
    seen.sort_unstable_by_key(|id| (id.x, id.y));
    seen.insert(0, sylva_worldgen::HOME);
    let mut kinds = Vec::new();
    for kind in seen.into_iter().flat_map(|id| land.biome(id).folk()) {
        if !kinds.contains(kind) {
            kinds.push(*kind);
        }
    }
    kinds
}

pub fn chambers(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    regions: Res<Regions>,
    mut state: ResMut<Chambers>,
    heroes: Query<(&Body, &Vitals), With<Player>>,
    waiting: Query<(Entity, &Waiting, &Vitals), Without<Player>>,
) {
    let last = place.0.terrain.last();
    let first = place.0.terrain.first_tree();
    let present = heroes.iter().filter(|(body, vitals)| !vitals.is_down() && inside(&place, body.at)).count();
    state.alone = if present > 0 { 0.0 } else { state.alone + time.delta_secs() };
    for i in 0..3 {
        if state.woken[i] && !state.cleared[i] {
            let mut there = waiting.iter().filter(|(_, chamber, _)| chamber.0 == i).peekable();
            if there.peek().is_some() && there.all(|(.., vitals)| vitals.is_down()) {
                state.cleared[i] = true;
            }
        }
    }
    // Everyone fell or left: those who are left go back to their places.
    if state.alone > 2.0 {
        for (entity, chamber, _) in &waiting {
            if !state.cleared[chamber.0] {
                commands.entity(entity).despawn();
            }
        }
        state.woken = state.cleared;
        return;
    }
    if regions.tamed.contains(&first) || !progress(&regions, first).open() {
        return;
    }
    let kinds = met(&place, &regions);
    for (i, out) in CHAMBERS_AT.into_iter().enumerate() {
        let middle = last.at(out, 0.0);
        if state.woken[i] || !heroes.iter().any(|(body, vitals)| !vitals.is_down() && body.at.xz().distance(middle) < WAKES) {
            continue;
        }
        state.woken[i] = true;
        let count = WAIT[i] + crate::group::near(ground_at(&place.0.terrain, middle), heroes.iter().map(|(b, _)| b.at)) - 1;
        // The last chamber has a hunter too.
        let hunter = (i == 2).then_some(Dweller::Stalker);
        let folk = (0..count).map(|k| kinds[(i * 3 + k) % kinds.len()]).chain(hunter);
        for (k, kind) in folk.enumerate() {
            let angle = k as f32 / (count + 1) as f32 * std::f32::consts::TAU + i as f32;
            // Further in than the way in of the chamber.
            let at = ground_at(&place.0.terrain, last.at(out - 2.0, 0.0) + Vec2::from_angle(angle) * 6.0);
            let mut spawned = commands.spawn((foe(kind, at, 131 * (i as u32 * 16 + k as u32) + 1), Waiting(i)));
            spawned.insert(Body { yaw: (-last.axis.x).atan2(-last.axis.y), ..Body::new(at) });
            strengthen(&mut spawned, kind, at, STRONG);
        }
    }
}

/// Those of the chambers do not come back while the fight goes on.
pub fn stay_down(mut waiting: Query<&mut Vitals, With<Waiting>>) {
    for mut vitals in &mut waiting {
        if vitals.is_down() {
            vitals.never_returns();
        }
    }
}

/// Deaths are counted, and the end is remembered.
pub fn tally(mut tally: ResMut<Tally>, place: Res<Place>, mut planted: MessageReader<Planted>, heroes: Query<(Entity, &Vitals), With<Player>>, mut down: Local<HashSet<Entity>>) {
    for (hero, vitals) in &heroes {
        if !vitals.is_down() {
            down.remove(&hero);
        } else if down.insert(hero) {
            tally.deaths += 1;
        }
    }
    let first = place.0.terrain.first_tree();
    if planted.read().any(|planted| planted.region == first) {
        tally.ended = true;
    }
}

/// What the seed in the First Tree does to the whole world, for good. Gale's columns of wind are
/// raised by `region::adapt`.
pub fn laws(
    mut commands: Commands,
    regions: Res<Regions>,
    place: Res<Place>,
    mut news: MessageReader<Struck>,
    mut everyone: Query<(Entity, &Body, &mut Fighter, &mut Vitals)>,
    arms: Query<&Arms>,
    mut stretched: Local<HashSet<Entity>>,
) {
    let Some(law) = law(&regions, place.0.terrain.first_tree()) else {
        news.clear();
        return;
    };
    if law == Seed::Frost {
        // Every prison, whoever made it: enemies frozen or held stay so for longer.
        for (who, _, mut fighter, _) in &mut everyone {
            if fighter.side != Side::Foes {
                continue;
            }
            if fighter.marks.frozen == 0.0 && fighter.held == 0.0 {
                stretched.remove(&who);
            } else if stretched.insert(who) {
                fighter.marks.frozen *= LONGER;
                fighter.held *= LONGER;
            }
        }
    }
    for hit in news.read() {
        let hero = |who: Entity| everyone.get(who).is_ok_and(|(_, _, fighter, _)| fighter.side == Side::Heroes);
        match law {
            // Thorns grow on everyone: whoever strikes a hero up close bleeds.
            Seed::Thorn if hero(hit.victim) && !hero(hit.by) && hit.attack.is_swing() => {
                if let Ok((_, _, mut fighter, _)) = everyone.get_mut(hit.by) {
                    fighter.cut(Some(hit.victim), BLEEDING);
                }
            }
            Seed::Bloom if hit.deadly && hero(hit.by) && !hero(hit.victim) => {
                if let Ok((.., mut vitals)) = everyone.get_mut(hit.by) {
                    vitals.heal(GIVES);
                }
            }
            // The fallen burst, and their fire only finds their own kind.
            Seed::Ember if hit.deadly && !hero(hit.victim) => {
                let Ok((_, body, ..)) = everyone.get(hit.victim) else { continue };
                let mut seeds = Seeds::default();
                seeds.toggle(Seed::Ember);
                let damage = BURSTS * arms.get(hit.by).map_or(1.0, Arms::might);
                commands.spawn(Blast::new(hit.by, Side::Heroes, seeds, body.at, damage));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "ending_tests.rs"]
mod tests;
