//! The cursed shrine (`shrine.rs` of the world says where one stands). A bowl is lit, its curse
//! falls on the ring and enemies of the region climb out of the ground. Once they are beaten one
//! chooses: open the chest, which ends it for good, or light the next bowl, whose curse comes on
//! top of the others. Whoever leaves or falls with all the others loses what was at stake, and
//! nothing of their own: the shrine sleeps until the next morning.

use crate::{
    Body, Intent, Place, Player,
    elites::{Elite, Rule},
    fight::{ARRIVAL, Fighter, Vitals},
    foe::{Brain, Foe, Mood, foe, strengthen},
    hours::Clock,
    laws::Rises,
    loot::{CHEST_REACH, Fallen, Gift, Luck},
    packs::Called,
    region::Regions,
    risk::Flasks,
    wear::Wear,
    wild::Lair,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use sylva_worldgen::{
    Dweller, FindKind, Law, RegionId,
    detours::turned,
    noise::hash,
    shrine::{BOWLS, CHEST, FIGURE, RING, cursed},
};

/// The place of its chest among the chests opened in a region: apart from all others.
pub const SHRINE_CHEST: usize = 102;
/// How close one stands to a bowl to light it, and to the figure to open it.
pub const BOWL_REACH: f32 = 1.35;
pub const OPEN_REACH: f32 = 1.4;
/// Seconds with nobody standing in the ring before it goes dark, the same while a guest whose line
/// was cut is waited for, and the same once all who were in it are down (long enough to see it).
const EMPTY: f64 = 5.0;
const WAITED: f64 = 35.0;
const FALLEN: f64 = 1.6;
/// Seconds the ground shows where one will climb out, and between two of them.
pub const WARNS: f64 = 1.6;
const APART: f64 = 0.45;
/// How many climb out at each bowl for a hero alone, and the most there are at once.
pub const RISE: [usize; 3] = [3, 4, 5];
const MOST: usize = 15;

/// What a shrine is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    /// Unlit, and waiting.
    Ready,
    /// Gone dark, until the next morning.
    Asleep,
    /// A round is fought.
    Fighting,
    /// A round was won: open the chest, or light the next bowl.
    Calm,
    /// Its chest was opened, once in this world.
    Spent,
}

/// One who is about to climb out of the ground.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rising {
    pub at: Vec3,
    pub kind: Dweller,
    pub elite: bool,
    /// When, in the seconds the world was played.
    pub when: f64,
}

/// One hero of the fight, and how many rounds they were there for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Share {
    pub player: u8,
    pub rounds: u8,
    /// In the round that is fought.
    pub now: bool,
}

/// The shrine of a region, as everyone is told of it.
#[derive(Component, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Shrine {
    pub region: RegionId,
    pub at: Vec3,
    pub yaw: f32,
    pub stage: Stage,
    /// Bowls that burn.
    pub lit: u8,
    pub rising: Vec<Rising>,
    pub shares: Vec<Share>,
    /// Since when nobody stands in the ring.
    empty: Option<f64>,
}

/// An enemy that climbed out of a shrine. It leaves nothing, and goes when the shrine goes dark.
#[derive(Component, Clone, Copy, Debug)]
pub struct Cursed(pub RegionId);

impl Shrine {
    pub fn new(region: RegionId, at: Vec3, yaw: f32) -> Self {
        Self { region, at, yaw, stage: Stage::Ready, lit: 0, rising: Vec::new(), shares: Vec::new(), empty: None }
    }

    /// A spot of the shrine, on its own ground.
    pub fn spot(&self, local: Vec2) -> Vec2 {
        self.at.xz() + turned(self.yaw, local)
    }

    pub fn within(&self, at: Vec3) -> bool {
        at.xz().distance(self.at.xz()) < RING && (at.y - self.at.y).abs() < 4.0
    }
}

/// What the key would do beside a shrine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Light this bowl.
    Light(usize),
    Open,
    /// The chest is shut until a bowl was lit.
    Shut,
    Asleep,
}

/// What a hero who stands there is offered. The client asks the same, to show what the key will do.
pub fn asks(shrine: &Shrine, at: Vec3) -> Option<Ask> {
    if !shrine.within(at) {
        return None;
    }
    let near = |local: Vec2, reach: f32| at.xz().distance(shrine.spot(local)) < reach;
    let chest = near(CHEST, OPEN_REACH);
    let next = BOWLS.get(shrine.lit as usize).is_some_and(|bowl| near(*bowl, BOWL_REACH));
    match shrine.stage {
        Stage::Ready if next => Some(Ask::Light(shrine.lit as usize)),
        Stage::Calm if next => Some(Ask::Light(shrine.lit as usize)),
        Stage::Calm if chest => Some(Ask::Open),
        Stage::Ready if chest => Some(Ask::Shut),
        Stage::Asleep if chest || BOWLS.iter().any(|bowl| near(*bowl, BOWL_REACH)) => Some(Ask::Asleep),
        _ => None,
    }
}

/// Who climbs out at this bowl (from 1), for this many heroes: those of the land, mixed, and at
/// the last bowl one of them an elite.
pub fn wave(folk: &[Dweller], bowl: u8, heroes: usize, turn: usize) -> Vec<(Dweller, bool)> {
    let alone = RISE[(bowl.clamp(1, 3) - 1) as usize];
    // Each friend brings two more for every three of those one meets alone.
    let count = (alone + alone * 2 * (heroes.max(1) - 1) / 3).min(MOST);
    (0..count).map(|i| (folk[(turn + i * 3 / 2 + bowl as usize) % folk.len()], bowl == 3 && i == 0)).collect()
}

/// The pieces a hero is owed for this many rounds. One: what the chest of a camp holds. Two: a
/// weapon and something to wear, both most often rare, the weapon as from a region further. Three:
/// those, and a rare weapon on top, as from two regions further.
pub(crate) fn reward(rounds: u8, far: u32, luck: &mut Luck) -> Vec<Gift> {
    let common: Vec<Wear> = Wear::ALL.into_iter().filter(|wear| wear.grows_with().is_none()).collect();
    let wear = |luck: &mut Luck, rare: f32| {
        let wear = common[luck.below(common.len())];
        Gift::Wear(luck.sew(wear, rare))
    };
    match rounds {
        0 => Vec::new(),
        1 if luck.below(2) == 0 => vec![wear(luck, 0.5)],
        1 => vec![Gift::Gear(luck.find(0.5, far))],
        _ => {
            let mut out = vec![Gift::Gear(luck.find(0.75, far + 1)), wear(luck, 0.75)];
            if rounds >= 3 {
                out.push(Gift::Gear(luck.find(1.0, far + 2)));
            }
            out
        }
    }
}

/// Shrines come with their region.
pub(crate) fn lay(mut commands: Commands, place: Res<Place>, shrines: Query<(Entity, &Shrine)>) {
    if !place.is_changed() {
        return;
    }
    for (entity, shrine) in &shrines {
        if place.0.site(shrine.region).is_none() {
            commands.entity(entity).despawn();
        }
    }
    for site in place.0.sites() {
        if shrines.iter().any(|(_, shrine)| shrine.region == site.id) {
            continue;
        }
        if let Some(find) = site.finds.iter().find(|find| find.kind == FindKind::Shrine) {
            commands.spawn(Shrine::new(site.id, find.at, find.yaw));
        }
    }
}

/// Where the next one climbs out: in the ring, clear of the bowls and the figure, never under a
/// hero and not on top of one another.
fn point(shrine: &Shrine, place: &Place, heroes: &[Vec3], dice: i32) -> Vec3 {
    let mut best = (f32::MIN, shrine.spot(Vec2::new(0.0, -4.0)));
    for i in 0..40 {
        let roll = |salt: i32| hash(dice, i * 7 + salt, 1461);
        let p = shrine.spot(Vec2::from_angle(roll(0) * std::f32::consts::TAU) * (2.4 + roll(1) * 3.0));
        let clear = p.distance(shrine.spot(FIGURE)) > 2.1 && BOWLS.iter().all(|bowl| p.distance(shrine.spot(*bowl)) > 1.0);
        if !clear {
            continue;
        }
        let heroes = heroes.iter().map(|hero| hero.xz().distance(p)).fold(9.0, f32::min);
        let others = shrine.rising.iter().map(|one| one.at.xz().distance(p)).fold(9.0, f32::min);
        let score = heroes.min(3.5) * 2.0 + others.min(1.6);
        if score > best.0 {
            best = (score, p);
        }
        if heroes >= 3.5 && others >= 1.6 {
            break;
        }
    }
    let p = best.1;
    Vec3::new(p.x, place.0.floor(p.x, p.y, shrine.at.y + 1.5), p.y)
}

type Askers<'w, 's> = Query<'w, 's, (&'static Player, &'static Body, &'static mut Intent, &'static Vitals, &'static Flasks), Without<Foe>>;

/// The key beside a bowl or the figure.
#[allow(clippy::too_many_arguments)]
pub(crate) fn touch(
    mut commands: Commands,
    clock: Res<Clock>,
    place: Res<Place>,
    mut regions: ResMut<Regions>,
    mut luck: ResMut<Luck>,
    mut shrines: Query<&mut Shrine>,
    mut heroes: Askers,
    fallen: Query<&Fallen>,
) {
    if shrines.is_empty() || !heroes.iter().any(|(_, _, intent, ..)| intent.reach_out) {
        return;
    }
    // Who stands where, before anything is asked.
    let everyone: Vec<(u8, Vec3, bool)> = heroes.iter().map(|(player, body, _, vitals, _)| (player.0, body.at, vitals.is_down())).collect();
    for (player, body, mut intent, vitals, flasks) in &mut heroes {
        if !intent.reach_out || vitals.is_down() || vitals.arriving > 0.0 || flasks.helping.is_some() {
            continue;
        }
        // What lies there to be taken comes first.
        if fallen.iter().any(|gift| gift.for_player(*player) && gift.at.distance(body.at) < CHEST_REACH) {
            continue;
        }
        for mut shrine in &mut shrines {
            let Some(ask) = asks(&shrine, body.at) else { continue };
            intent.reach_out = false;
            // Helping up comes first.
            if everyone.iter().any(|(_, at, down)| *down && shrine.within(*at)) {
                continue;
            }
            match ask {
                Ask::Light(bowl) => {
                    let standing: Vec<(u8, Vec3)> = everyone.iter().filter(|(_, at, down)| !down && shrine.within(*at)).map(|(player, at, _)| (*player, *at)).collect();
                    light(&mut shrine, &place, &clock, bowl as u8 + 1, &standing);
                    regions.shrines.insert((shrine.region.x, shrine.region.y), clock.day());
                }
                Ask::Open => open(&mut commands, &mut shrine, &place, &mut regions, &mut luck, player.0),
                Ask::Shut | Ask::Asleep => {}
            }
        }
    }
}

fn light(shrine: &mut Shrine, place: &Place, clock: &Clock, bowl: u8, standing: &[(u8, Vec3)]) {
    shrine.lit = bowl;
    shrine.stage = Stage::Fighting;
    shrine.empty = None;
    for &(player, _) in standing {
        join(shrine, player);
    }
    let here: Vec<Vec3> = standing.iter().map(|(_, at)| *at).collect();
    let folk = place.0.terrain.character_at(shrine.at.xz()).folk();
    let turn = (hash(shrine.region.x, shrine.region.y, place.0.terrain.seed + 1462) * folk.len() as f32) as usize;
    for (i, (kind, elite)) in wave(folk, bowl, standing.len(), turn).into_iter().enumerate() {
        let dice = (shrine.at.x * 31.0 + shrine.at.z * 17.0) as i32 + bowl as i32 * 101 + i as i32;
        let at = point(shrine, place, &here, dice);
        shrine.rising.push(Rising { at, kind, elite, when: clock.played + WARNS + i as f64 * APART });
    }
}

/// Whoever stands in the ring takes part in the round.
fn join(shrine: &mut Shrine, player: u8) {
    match shrine.shares.iter_mut().find(|share| share.player == player) {
        Some(share) => share.now = true,
        None => shrine.shares.push(Share { player, rounds: 0, now: true }),
    }
}

/// The chest opens: each hero of the fight is owed their pieces, which wait until taken, whether
/// they are there or not.
fn open(commands: &mut Commands, shrine: &mut Shrine, place: &Place, regions: &mut Regions, luck: &mut Luck, by: u8) {
    regions.opened.insert(Lair { region: shrine.region, which: SHRINE_CHEST });
    let far = place.0.terrain.far(shrine.region);
    let mut shares = shrine.shares.clone();
    // Whoever opens it is served first.
    shares.sort_by_key(|share| (share.player != by, share.player));
    let gifts: Vec<(u8, Gift)> = shares.iter().flat_map(|share| reward(share.rounds, far, luck.of(Player(share.player))).into_iter().map(move |gift| (share.player, gift))).collect();
    for (i, (player, gift)) in gifts.into_iter().enumerate() {
        // Fanned out before the figure.
        let p = shrine.spot(Vec2::new((i % 5) as f32 * 1.1 - 2.2, 2.0 - (i / 5) as f32 * 1.1));
        let at = Vec3::new(p.x, place.0.floor(p.x, p.y, shrine.at.y + 1.5), p.y);
        let owed = regions.owe(shrine.region, player, gift, at);
        commands.spawn(Fallen { owner: Some(Player(player)), stays: true, owed: Some(owed), ..Fallen::new(gift, at) });
    }
    shrine.stage = Stage::Spent;
    shrine.shares.clear();
}

type Heroes<'w, 's> = Query<'w, 's, (&'static Player, &'static Body, &'static mut Vitals, &'static mut Flasks, &'static mut Fighter), Without<Foe>>;
type Risen<'w, 's> = Query<'w, 's, (Entity, &'static Body, Option<&'static Cursed>, Has<Called>, &'static Vitals, Has<Rises>), With<Foe>>;

/// Follows each shrine: who climbs out, when a round is won, and when it goes dark or wakes.
pub(crate) fn tend(
    mut commands: Commands,
    clock: Res<Clock>,
    place: Res<Place>,
    mut regions: ResMut<Regions>,
    mut shrines: Query<&mut Shrine>,
    mut heroes: Heroes,
    foes: Risen,
) {
    let now = clock.played;
    for mut held in &mut shrines {
        let mut shrine = held.clone();
        let key = (shrine.region.x, shrine.region.y);
        if !matches!(shrine.stage, Stage::Fighting | Stage::Calm) {
            shrine.stage = if regions.opened.contains(&Lair { region: shrine.region, which: SHRINE_CHEST }) {
                Stage::Spent
            } else if regions.shrines.get(&key).is_some_and(|slept| *slept >= clock.day()) {
                Stage::Asleep
            } else {
                Stage::Ready
            };
            if shrine != *held {
                *held = shrine;
            }
            continue;
        }
        let standing: Vec<(u8, Vec3)> = heroes.iter().filter(|(_, body, vitals, ..)| !vitals.is_down() && shrine.within(body.at)).map(|(player, body, ..)| (player.0, body.at)).collect();
        let lies = heroes.iter().any(|(_, body, vitals, ..)| vitals.is_down() && shrine.within(body.at));
        // One whose line was cut has no hero here, and is waited for.
        let away = shrine.shares.iter().any(|share| !heroes.iter().any(|(player, ..)| player.0 == share.player));
        let mut born = false;
        if shrine.stage == Stage::Fighting {
            for (player, _) in &standing {
                join(&mut shrine, *player);
            }
            // Those they call or split off belong to the shrine too.
            for (foe, body, cursed, called, ..) in &foes {
                if cursed.is_none() && called && shrine.within(body.at) {
                    commands.entity(foe).insert(Cursed(shrine.region));
                }
            }
            let here: Vec<Vec3> = standing.iter().map(|(_, at)| *at).collect();
            let far = place.0.terrain.far(shrine.region);
            let mut i = 0;
            while i < shrine.rising.len() {
                let one = shrine.rising[i];
                if one.when > now || standing.is_empty() {
                    i += 1;
                    continue;
                }
                // A hero has come to stand on it: somewhere else, with a new warning.
                if here.iter().any(|hero| hero.xz().distance(one.at.xz()) < 1.6) {
                    let at = point(&shrine, &place, &here, (now * 60.0) as i32 + i as i32);
                    shrine.rising[i] = Rising { at, when: now + WARNS * 0.6, ..one };
                    i += 1;
                    continue;
                }
                shrine.rising.remove(i);
                born = true;
                let dice = 7919 * (i as u32 + 1) + (now * 60.0) as u32;
                let mut brain = Brain::new(one.at, dice);
                brain.mood = Mood::Hunt;
                let mut new = commands.spawn((foe(one.kind, one.at, dice), Cursed(shrine.region), Called));
                new.insert(brain);
                strengthen(&mut new, one.kind, one.at, far);
                if one.elite {
                    new.insert(Elite::of(one.kind).unwrap_or(Elite::with(Rule::Plain)));
                }
            }
        }
        shrine.empty = if standing.is_empty() { shrine.empty.or(Some(now)) } else { None };
        let patience = if lies { FALLEN } else if away { WAITED } else { EMPTY };
        if shrine.empty.is_some_and(|since| now - since >= patience) {
            for (foe, _, cursed, ..) in &foes {
                if cursed.is_some_and(|cursed| cursed.0 == shrine.region) {
                    commands.entity(foe).despawn();
                }
            }
            // Whoever lies there is raised where they are: nothing of theirs is lost.
            for (player, body, mut vitals, mut flasks, mut fighter) in &mut heroes {
                let part = shrine.within(body.at) || shrine.shares.iter().any(|share| share.player == player.0 && body.at.distance(shrine.at) < crate::group::NEAR);
                if !part || !vitals.is_down() {
                    continue;
                }
                (vitals.health, vitals.down, vitals.arriving) = (vitals.health_most, 0.0, ARRIVAL);
                flasks.fell = None;
                *fighter = Fighter::new(fighter.side);
            }
            regions.shrines.insert(key, clock.day());
            (shrine.stage, shrine.lit, shrine.empty) = (Stage::Asleep, 0, None);
            shrine.rising.clear();
            shrine.shares.clear();
        } else if shrine.stage == Stage::Fighting && !born && shrine.rising.is_empty() && !foes.iter().any(|(_, _, cursed, _, vitals, rises)| cursed.is_some_and(|cursed| cursed.0 == shrine.region) && (!vitals.is_down() || rises)) {
            shrine.stage = Stage::Calm;
            for share in &mut shrine.shares {
                share.rounds += std::mem::take(&mut share.now) as u8;
            }
        }
        if shrine != *held {
            *held = shrine;
        }
    }
}

/// The laws a shrine lays on whoever of its fight stands at `at`.
pub(crate) fn laws<'a>(shrines: impl IntoIterator<Item = &'a Shrine>, place: &Place, at: Vec3) -> sylva_worldgen::Laws {
    shrines
        .into_iter()
        .filter(|shrine| shrine.stage == Stage::Fighting && shrine.within(at))
        .filter_map(|shrine| Some(cursed(place.0.terrain.curses(shrine.region)?, shrine.lit)))
        .fold(Default::default(), sylva_worldgen::Laws::and)
}

/// The curses a shrine could be under, in the order of its bowls.
pub fn curses(world: &sylva_worldgen::World, region: RegionId) -> [Law; 3] {
    world.terrain.curses(region).unwrap_or([Law::Thirst, Law::Still, Law::Burst])
}

#[cfg(test)]
#[path = "shrine_tests.rs"]
mod tests;
