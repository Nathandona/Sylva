//! The giant mushroom (`sylva_worldgen/src/mushroom.rs`): the light on its top is a great glimmer
//! that sleeps until somebody comes close, and sleeps again once all have gone. The fight is on the
//! dome: whoever stands on it is near enough for the glimmer (`places::answer`), and one that was
//! thrown off it rises back to its place. What has to be told to a guest is `Dormant`.

use super::{Dormant, Keeper, Shape};
use crate::{
    Body, Intent, Place, Player,
    fight::{Struck, Vitals},
    foe::{Brain, Mood},
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::{Great, GreatKind, RegionId, mushroom::on_dome};

/// The great glimmer is this wide, in metres from its middle.
pub const WIDTH: f32 = 0.85;
/// How near a hero comes before the light wakes, on its own floor.
pub const WAKES_AT: f32 = 7.0;
/// With nobody this near, it goes back to being a light.
pub const SLEEPS_PAST: f32 = 22.0;
/// Seconds it may be below its dome before it is back on it.
const FALLEN: f32 = 1.5;

/// The keeper of the mushroom of a region.
#[derive(Component, Clone, Copy, Debug)]
pub struct Light {
    pub region: RegionId,
    fallen: f32,
}

impl Light {
    pub fn new(region: RegionId) -> Self {
        Self { region, fallen: 0.0 }
    }
}

fn great(place: &Place, region: RegionId) -> Option<&Great> {
    place.0.site(region).and_then(|site| site.great.as_deref()).filter(|great| great.kind == GreatKind::Mushroom)
}

/// Whether a hero stands where the glimmer of a mushroom can come to them.
pub(crate) fn faces(place: &Place, region: RegionId, at: Vec3) -> bool {
    great(place, region).is_some_and(|great| on_dome(great, at))
}

pub(crate) fn wake(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut struck: MessageReader<Struck>,
    heroes: Query<(&Body, &Vitals), With<Player>>,
    mut lights: Query<(Entity, &mut Light, &mut Body, &mut Brain, &mut Intent, Has<Dormant>, &Vitals), (With<Keeper>, Without<Player>)>,
) {
    let hit: Vec<Entity> = struck.read().map(|hit| hit.victim).collect();
    for (entity, mut light, mut body, mut brain, mut intent, asleep, vitals) in &mut lights {
        let Some(great) = great(&place, light.region) else { continue };
        let mut up = heroes.iter().filter(|(_, vitals)| !vitals.is_down()).map(|(hero, _)| hero.at);
        if asleep {
            let close = up.any(|at| (at.y - body.at.y).abs() < 3.0 && at.xz().distance(body.at.xz()) < WAKES_AT);
            if close || hit.contains(&entity) {
                commands.entity(entity).remove::<Dormant>();
                brain.mood = Mood::Hunt;
            }
            continue;
        }
        if vitals.is_down() {
            continue;
        }
        light.fallen = if body.at.y < great.keep.y - 3.5 { light.fallen + time.delta_secs() } else { 0.0 };
        if light.fallen > FALLEN {
            light.fallen = 0.0;
            (body.at, body.before, body.velocity) = (great.keep, great.keep, Vec3::ZERO);
        }
        let home = brain.mood == Mood::Rest && body.at.distance(great.keep) < 3.0;
        if home && up.all(|at| at.distance(great.keep) > SLEEPS_PAST) {
            (body.at, body.before, body.velocity) = (great.keep, great.keep, Vec3::ZERO);
            // Nothing it had in mind carries on while it sleeps.
            *intent = Intent::default();
            commands.entity(entity).insert(Dormant(Shape::Light));
        }
    }
}
