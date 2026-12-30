//! The broken bridge (`sylva_worldgen/src/bridge.rs`): the rope bridge that is let down from its
//! far side, and the great ram that climbs back when it goes over the edge of the last deck. A
//! guest is told of the first through `Regions`, and moves nothing of the second.

use super::Keeper;
use crate::{
    Body, Gait, Intent, Place, Player,
    fight::{Fighter, Vitals},
    foe::{Brain, Mood},
    region::Regions,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec3, Vec3Swizzles};
use bevy_time::Time;
use sylva_worldgen::{Great, GreatKind, RegionId, bridge};

/// How often the ram comes back over the edge in one fight, the share of its whole health it loses
/// each time, and how long it takes.
pub const CLIMBS: u8 = 2;
pub const CLIMB_COSTS: f32 = 0.25;
pub const CLIMB_WAIT: f32 = 0.9;
/// This far under its deck, it has gone over.
const OVER: f32 = 2.5;
/// How deep it waits, under the deck, before it is back. Not so deep that it forgets the fight.
const BELOW: f32 = 4.0;

/// On the keeper of a bridge: how often it has climbed back in this fight.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Climbs {
    pub used: u8,
    wait: f32,
}

fn bridge_of(place: &Place, region: RegionId) -> Option<&Great> {
    place.0.site(region).and_then(|site| site.great.as_deref()).filter(|great| great.kind == GreatKind::Bridge)
}

/// Whether a hero this close to the post can let the rope bridge down, and it still hangs.
pub fn post_in_reach(world: &sylva_worldgen::World, regions: &Regions, at: Vec3) -> Option<RegionId> {
    world.sites().filter_map(|site| Some((site.id, site.great.as_deref().filter(|great| great.kind == GreatKind::Bridge)?))).find_map(|(id, great)| {
        let post = bridge::post(great);
        let near = post.xz().distance(at.xz()) < bridge::POST_REACH && (at.y - post.y).abs() < 1.5;
        (near && !regions.roped.contains(&(id.x, id.y))).then_some(id)
    })
}

/// The rope bridges that were let down are there to be stood on. On every machine, host or guest.
pub(crate) fn ropes(mut place: ResMut<Place>, regions: Res<Regions>) {
    let roped: Vec<RegionId> = regions.roped.iter().map(|(x, y)| RegionId::new(*x, *y)).collect();
    // Only when it changed: whoever watches the land for changes is not to be woken.
    if place.0.ropes() != roped {
        place.bypass_change_detection().0.set_ropes(roped);
    }
}

/// The post by the second gap, on its far side, is let go by the key that opens things.
pub(crate) fn let_down(place: Res<Place>, mut regions: ResMut<Regions>, mut heroes: Query<(&Body, &mut Intent, &Vitals), With<Player>>) {
    for (body, mut intent, vitals) in &mut heroes {
        if !intent.reach_out || vitals.is_down() {
            continue;
        }
        if let Some(region) = post_in_reach(&place.0, &regions, body.at) {
            intent.reach_out = false;
            regions.roped.insert((region.x, region.y));
        }
    }
}

/// Thrown or run over the edge, the ram does not die: it is back at the middle of its deck a moment
/// later, much hurt. After twice, the edge holds it.
pub(crate) fn climbs(
    time: Res<Time>,
    place: Res<Place>,
    mut rams: Query<(&Keeper, &mut Climbs, &mut Body, &mut Fighter, &mut Vitals, &Brain, &Gait)>,
) {
    let dt = time.delta_secs();
    for (keeper, mut climbs, mut body, mut fighter, mut vitals, brain, gait) in &mut rams {
        let Some(great) = bridge_of(&place, keeper.region) else { continue };
        if vitals.is_down() {
            continue;
        }
        let middle = bridge::middle(great);
        if climbs.wait > 0.0 {
            climbs.wait -= dt;
            if climbs.wait <= 0.0 {
                *body = Body { yaw: body.yaw, ..Body::new(middle) };
            }
            continue;
        }
        if brain.mood == Mood::Rest && vitals.health >= vitals.health_most {
            climbs.used = 0;
        }
        if climbs.used >= CLIMBS {
            if !bridge::on_last(great, body.at.xz(), gait.radius) {
                let kept = bridge::kept_on_last(great, body.at.xz(), gait.radius);
                (body.at.x, body.at.z) = (kept.x, kept.y);
                body.shove = Default::default();
                if body.at.y < middle.y {
                    (body.at.y, body.velocity.y) = (middle.y, 0.0);
                }
            }
        } else if body.at.y < middle.y - OVER {
            climbs.used += 1;
            climbs.wait = CLIMB_WAIT;
            vitals.health = (vitals.health - vitals.health_most * CLIMB_COSTS).max(1.0);
            *body = Body { yaw: body.yaw, freeze: CLIMB_WAIT + 0.1, ..Body::new(middle - Vec3::Y * BELOW) };
            fighter.swing = None;
        }
    }
}

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;
