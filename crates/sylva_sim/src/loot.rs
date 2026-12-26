//! What enemies leave behind and chests hold, and what hands do with it.

use crate::{
    Body, Intent, Place, Player,
    arms::{Arms, Gear, Knack, POWER_LIMIT, Rank, SLOTS_LIMIT, Seed, Weapon},
    fight::{Fighter, Struck, Vitals},
    foe::Foe,
};
use bevy_ecs::prelude::*;
use bevy_math::{Quat, Vec3};
use bevy_time::Time;
use sylva_worldgen::Dweller;

const REACH: f32 = 1.1;
/// From here it comes to the hero by itself.
const DRAWN_FROM: f32 = 2.6;
const LASTS: f32 = 120.0;
/// Health given by a seed that was already found, and life added by the heart-fruit.
const SAVOUR: f32 = 20.0;
const FRUIT: f32 = 20.0;
/// The most health anyone can reach.
pub const HEALTH_LIMIT: f32 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gift {
    Seed(Seed),
    /// Raises the most health one can have.
    HeartFruit,
    Gear(Gear),
}

#[derive(Component, Debug)]
pub struct Fallen {
    pub gift: Gift,
    pub at: Vec3,
    pub age: f32,
    /// How long it can be looked at before anybody takes it.
    waits: f32,
}

impl Fallen {
    pub fn new(gift: Gift, at: Vec3) -> Self {
        Self { gift, at, age: 0.0, waits: 0.7 }
    }
}

#[derive(Message, Clone, Copy, Debug)]
pub struct Picked {
    pub by: Entity,
    pub gift: Gift,
    pub at: Vec3,
    /// Never found before.
    pub new: bool,
}

/// Dice for what is found. The client shakes them once at the start of a game.
#[derive(Resource, Debug)]
pub struct Luck {
    dice: u32,
    /// Enemies beaten since the last weapon found: the next one is always closer.
    dry: u32,
}

impl Default for Luck {
    fn default() -> Self {
        Self::new(0x5eed)
    }
}

impl Luck {
    pub fn new(dice: u32) -> Self {
        Self { dice: dice | 1, dry: 0 }
    }

    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }

    fn below(&mut self, count: usize) -> usize {
        (self.roll() * count as f32) as usize
    }

    /// A weapon better than those one starts with. `rare` is the chance that it has a knack.
    pub fn find(&mut self, rare: f32) -> Gear {
        let kind = [Weapon::Staff, Weapon::Daggers][self.below(2)];
        if self.roll() < rare {
            let knack = Some(Knack::ALL[self.below(Knack::ALL.len())]);
            Gear { kind, rank: Rank::Rare, power: 15 + self.below((POWER_LIMIT - 14) as usize) as u32, slots: SLOTS_LIMIT, knack }
        } else {
            Gear { kind, rank: Rank::Fine, power: 11 + self.below(5) as u32, slots: 1 + self.below(2), knack: None }
        }
    }

    /// Whether an enemy leaves a weapon: a quarter of the time, and never five times without.
    fn leaves(&mut self) -> bool {
        let found = self.roll() < 0.25 + 0.19 * self.dry as f32;
        self.dry = if found { 0 } else { self.dry + 1 };
        found
    }
}

/// Weapons of another kind are kept by the heart-tree, and taken this close to its root.
pub const REST_REACH: f32 = 2.4;
pub const CHEST_REACH: f32 = 2.0;
/// Seconds without a blow before a weapon can be taken out of the bag.
pub const SETTLED: f32 = 4.0;

#[derive(Component, Debug)]
pub struct Chest {
    pub at: Vec3,
    pub yaw: f32,
    holds: Vec<Gift>,
    pub open: bool,
}

/// Chests are full again each time the game starts, for as long as the clearing is a test zone.
pub fn settle(mut commands: Commands, place: Res<Place>, mut luck: ResMut<Luck>) {
    for (i, (at, yaw)) in place.0.chests.iter().enumerate() {
        // The first one, beside the spawn, has what is hard to test otherwise.
        let holds = if i == 0 {
            vec![Gift::Seed(Seed::Ember), Gift::Gear(luck.find(1.0))]
        } else {
            vec![Gift::Gear(luck.find(0.5))]
        };
        commands.spawn(Chest { at: *at, yaw: *yaw, holds, open: false });
    }
}

/// What hands do outside of fights: chests, seeds, and weapons that change hands.
pub fn handle(
    mut commands: Commands,
    place: Res<Place>,
    mut heroes: Query<(&Body, &mut Intent, &mut Arms, &Fighter, &Vitals), With<Player>>,
    mut chests: Query<&mut Chest>,
) {
    for (body, mut intent, mut arms, fighter, vitals) in &mut heroes {
        // Looks before it takes, or the arms would seem to change at every tick.
        if intent.plant.is_none() && intent.hold.is_none() && intent.toss.is_none() && !intent.reach_out {
            continue;
        }
        let (plant, hold, toss) = (intent.plant.take(), intent.hold.take(), intent.toss.take());
        let reaches = std::mem::take(&mut intent.reach_out);
        if vitals.is_down() || vitals.arriving > 0.0 {
            continue;
        }
        if let Some(seed) = plant.filter(|seed| arms.found.has(*seed)) {
            arms.plant(seed);
        }
        let at_root = body.at.distance(place.0.rest) < REST_REACH;
        let free = fighter.swing.is_none();
        if let Some(which) = hold.filter(|which| free && arms.bag.get(*which).is_some_and(|gear| at_root || gear.kind == arms.weapon() && vitals.calm >= SETTLED)) {
            arms.hold(which);
        }
        if let Some(which) = toss.filter(|which| arms.may_toss(*which)) {
            arms.bag.remove(which);
        }
        if !reaches {
            continue;
        }
        if let Some(mut chest) = chests.iter_mut().find(|chest| !chest.open && chest.at.distance(body.at) < CHEST_REACH) {
            chest.open = true;
            let ahead = Quat::from_rotation_y(chest.yaw);
            let gifts = std::mem::take(&mut chest.holds);
            for (i, gift) in gifts.iter().enumerate() {
                let side = i as f32 - (gifts.len() - 1) as f32 / 2.0;
                let at = chest.at + ahead * Vec3::new(side * 1.3, 0.0, -1.3);
                let at = at.with_y(place.0.floor(at.x, at.z, chest.at.y + 0.5));
                // One after the other, once the lid is up.
                commands.spawn(Fallen { waits: 1.4 + i as f32 * 0.7, ..Fallen::new(*gift, at) });
            }
        }
    }
}

/// Each kind carries its own seed, so that players know whom to look for.
fn carried(kind: Dweller) -> Gift {
    match kind {
        Dweller::Hollow => Gift::Seed(Seed::Bloom),
        Dweller::Thistle => Gift::Seed(Seed::Thorn),
        Dweller::Boulder => Gift::Seed(Seed::Frost),
        Dweller::Elder => Gift::HeartFruit,
    }
}

pub fn leave(mut commands: Commands, mut news: MessageReader<Struck>, mut luck: ResMut<Luck>, foes: Query<(&Foe, &Body)>) {
    for hit in news.read().filter(|hit| hit.deadly) {
        let Ok((Foe(kind), body)) = foes.get(hit.victim) else { continue };
        commands.spawn(Fallen::new(carried(*kind), body.at));
        let elder = *kind == Dweller::Elder;
        if elder || luck.leaves() {
            let beside = Vec3::new(-body.yaw.cos(), 0.0, body.yaw.sin()) * 1.2;
            commands.spawn(Fallen::new(Gift::Gear(luck.find(if elder { 1.0 } else { 0.2 })), body.at + beside));
        }
    }
}

pub fn pick(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut gifts: Query<(Entity, &mut Fallen)>,
    mut heroes: Query<(Entity, &Body, &mut Arms, &mut Vitals), With<Player>>,
    mut news: MessageWriter<Picked>,
) {
    let dt = time.delta_secs();
    for (entity, mut fallen) in &mut gifts {
        fallen.age += dt;
        if fallen.age > LASTS {
            commands.entity(entity).despawn();
            continue;
        }
        if fallen.age < fallen.waits {
            continue;
        }
        let closest = heroes
            .iter_mut()
            .filter(|(_, _, _, vitals)| !vitals.is_down() && vitals.arriving == 0.0)
            .min_by(|a, b| a.1.at.distance(fallen.at).total_cmp(&b.1.at.distance(fallen.at)));
        let Some((by, body, mut arms, mut vitals)) = closest else { continue };
        // Weapons wait until there is room for them.
        if matches!(fallen.gift, Gift::Gear(gear) if !arms.has_room(gear.kind)) {
            continue;
        }
        let gap = body.at - fallen.at;
        if gap.length() < REACH {
            let new = match fallen.gift {
                Gift::Seed(seed) if !arms.found.has(seed) => {
                    arms.found.toggle(seed);
                    // Planted at once if there is room.
                    if arms.planted().count() < arms.gear.slots {
                        arms.plant(seed);
                    }
                    true
                }
                Gift::Seed(_) => {
                    vitals.heal(SAVOUR);
                    false
                }
                Gift::Gear(gear) => {
                    arms.bag.push(gear);
                    true
                }
                Gift::HeartFruit => {
                    let new = vitals.health_most < HEALTH_LIMIT;
                    vitals.health_most = (vitals.health_most + FRUIT).min(HEALTH_LIMIT);
                    vitals.health = vitals.health_most;
                    new
                }
            };
            news.write(Picked { by, gift: fallen.gift, at: fallen.at, new });
            commands.entity(entity).despawn();
        } else if gap.length() < DRAWN_FROM {
            fallen.at += gap.normalize() * 5.0 * dt;
            fallen.at.y = place.0.floor(fallen.at.x, fallen.at.z, fallen.at.y + 0.5);
        }
    }
}
