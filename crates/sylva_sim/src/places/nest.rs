//! The giant nest (`sylva_worldgen/src/nest.rs`): boulders that sleep among the eggs, and the
//! greatest of them, which keeps the nest. They wake when one comes very near or strikes them,
//! and each time the keeper's roll ends against the rim one more wakes, but never more than two
//! awake beside it. What has to be told to a guest is `Dormant` and the message `Rattled`.

use super::{Dormant, Keeper};
use crate::{
    Body, Gait, Place, Player,
    arms::Attack,
    fight::{FLINCH, Fighter, Struck, Vitals},
    foe::{Brain, Mood},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use sylva_worldgen::{GreatKind, RegionId, nest::BOWL};

/// How near a hero comes before a false egg wakes, and the great one.
pub const NEAR: f32 = 2.6;
pub const KEEPER_NEAR: f32 = 5.0;
/// Sleepers awake beside the keeper, at most.
pub const AWAKE: usize = 2;
/// The great egg is this wide, in metres from its middle.
pub const KEEPER_WIDTH: f32 = 1.05;
/// Seconds it is dazed when its roll ends against the rim or an egg.
const DAZED: f32 = 1.2;

/// One of the clutch: it stays in its bowl.
#[derive(Component, Clone, Copy, Debug)]
pub struct Clutch(pub RegionId);

/// The roll of a great boulder met something, or an egg woke: what stands near shakes.
#[derive(Message, Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Rattled {
    pub at: Vec3,
}

pub(crate) fn wake(
    mut commands: Commands,
    mut struck: MessageReader<Struck>,
    mut news: MessageWriter<Rattled>,
    heroes: Query<(&Body, &Vitals), With<Player>>,
    mut asleep: Query<(Entity, &Body, &mut Brain, Has<Keeper>), (With<Dormant>, With<Clutch>)>,
) {
    let hit: Vec<Entity> = struck.read().map(|hit| hit.victim).collect();
    for (entity, body, mut brain, keeper) in &mut asleep {
        let near = if keeper { KEEPER_NEAR } else { NEAR };
        let close = heroes.iter().any(|(hero, vitals)| !vitals.is_down() && hero.at.distance(body.at) < near + if keeper { KEEPER_WIDTH } else { 0.0 });
        if close || hit.contains(&entity) {
            commands.entity(entity).remove::<Dormant>();
            brain.mood = Mood::Hunt;
            news.write(Rattled { at: body.at });
        }
    }
}

/// The clutch never leaves the bowl, and the keeper's roll ends against its rim or an egg.
pub(crate) fn pen(
    mut commands: Commands,
    place: Res<Place>,
    mut news: MessageWriter<Rattled>,
    mut clutch: Query<(Entity, &Clutch, &mut Body, &mut Brain, &mut Fighter, &Gait, &Vitals, Has<Keeper>, Has<Dormant>)>,
) {
    // Where a sleeper is woken by the shake, and how many are up already.
    let mut shaken: Vec<(RegionId, Vec3)> = Vec::new();
    for (_, egg, mut body, _, mut fighter, gait, vitals, keeper, _) in &mut clutch {
        let Some(great) = place.0.site(egg.0).and_then(|site| site.great.as_deref()).filter(|great| great.kind == GreatKind::Nest) else { continue };
        let middle = great.at.xz();
        let out = body.at.xz() - middle;
        let most = BOWL - gait.radius;
        let rim = out.length() > most;
        if rim {
            let back = middle + out.normalize() * most;
            (body.at.x, body.at.z) = (back.x, back.y);
        }
        if !keeper || vitals.is_down() || fighter.swing != Some(Attack::Tumble) || !fighter.striking() {
            continue;
        }
        // An egg, a wall, the rim: whatever it ran into, it is dazed.
        let ahead = body.at.xz() + body.forward() * (gait.radius + 0.35);
        let wall = place.0.floor(ahead.x, ahead.y, body.at.y) - body.at.y > 0.6;
        if rim || wall {
            fighter.dazed(DAZED.max(FLINCH));
            body.shove = body.forward() * -4.0;
            // The rim stops it a little short of the edge of the bowl.
            if rim || ahead.distance(middle) > BOWL - 1.0 {
                shaken.push((egg.0, body.at));
            }
        }
    }
    for (region, at) in shaken {
        news.write(Rattled { at });
        let awake = clutch.iter().filter(|(_, egg, .., vitals, keeper, asleep)| egg.0 == region && !keeper && !asleep && !vitals.is_down()).count();
        if awake >= AWAKE {
            continue;
        }
        let nearest = clutch.iter().filter(|(_, egg, .., asleep)| egg.0 == region && *asleep).min_by(|a, b| a.2.at.distance(at).total_cmp(&b.2.at.distance(at))).map(|(entity, ..)| entity);
        if let Some(entity) = nearest {
            commands.entity(entity).remove::<Dormant>();
            if let Ok((_, _, _, mut brain, ..)) = clutch.get_mut(entity) {
                brain.mood = Mood::Hunt;
            }
        }
    }
}
