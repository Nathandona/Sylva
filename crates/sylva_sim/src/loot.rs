//! What enemies leave behind.

use crate::{
    Body, Place, Player,
    arms::{Arms, Seed},
    fight::{Struck, Vitals},
    foe::Foe,
};
use bevy_ecs::prelude::*;
use bevy_math::Vec3;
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
}

#[derive(Component, Debug)]
pub struct Fallen {
    pub gift: Gift,
    pub at: Vec3,
    pub age: f32,
}

#[derive(Message, Clone, Copy, Debug)]
pub struct Picked {
    pub by: Entity,
    pub gift: Gift,
    pub at: Vec3,
    /// Never found before.
    pub new: bool,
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

pub fn leave(mut commands: Commands, mut news: MessageReader<Struck>, foes: Query<(&Foe, &Body)>) {
    for hit in news.read().filter(|hit| hit.deadly) {
        if let Ok((Foe(kind), body)) = foes.get(hit.victim) {
            commands.spawn(Fallen { gift: carried(*kind), at: body.at, age: 0.0 });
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
        // Time to see what it is.
        if fallen.age < 0.7 {
            continue;
        }
        let closest = heroes
            .iter_mut()
            .filter(|(_, _, _, vitals)| !vitals.is_down() && vitals.arriving == 0.0)
            .min_by(|a, b| a.1.at.distance(fallen.at).total_cmp(&b.1.at.distance(fallen.at)));
        let Some((by, body, mut arms, mut vitals)) = closest else { continue };
        let gap = body.at - fallen.at;
        if gap.length() < REACH {
            let new = match fallen.gift {
                Gift::Seed(seed) if !arms.found.has(seed) => {
                    arms.found.toggle(seed);
                    arms.seeds.toggle(seed);
                    true
                }
                Gift::Seed(_) => {
                    vitals.heal(SAVOUR);
                    false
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
