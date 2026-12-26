//! Keeps the endless world alive around heroes: the ground they may touch, the enemies and chests
//! close to them, and the heart-trees they have reached.

use crate::{
    Body, Place, Player,
    arms::Arms,
    fight::Vitals,
    foe::{Brain, Mood, foe, strengthen},
    loot::{Chest, Luck, fill},
    movement::heading,
    region::Regions,
};
use bevy_ecs::prelude::*;
use bevy_math::{Vec2, Vec3Swizzles};
use bevy_time::Time;
use std::collections::HashMap;
use sylva_worldgen::RegionId;

/// Enemies are there this close to a hero, and gone this far from all of them.
const WAKES: f32 = 88.0;
const LEAVES: f32 = 118.0;
/// How close to a heart-tree one has to come to be able to return there.
pub const GLADE: f32 = 15.0;

/// Which enemy of its region this is, or which chest.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Lair {
    pub region: RegionId,
    pub which: usize,
}

/// Enemies that were beaten and then left behind, and how long they still rest.
#[derive(Resource, Default, Debug)]
pub struct Beaten(HashMap<Lair, f32>);

/// A hero came to a heart-tree for the first time.
#[derive(Message, Clone, Copy, Debug)]
pub struct Reached {
    pub by: Entity,
    pub region: RegionId,
}

/// Runs first, so that everyone has ground under their feet.
pub fn follow(mut place: ResMut<Place>, bodies: Query<&Body>) {
    let points: Vec<Vec2> = bodies.iter().map(|body| body.at.xz()).collect();
    if place.0.lacks(&points) {
        place.0.follow(&points);
    }
}

pub fn populate(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    mut beaten: ResMut<Beaten>,
    heroes: Query<&Body, With<Player>>,
    foes: Query<(Entity, &Lair, &Body, Option<&Brain>, &Vitals)>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.4;
    beaten.0.retain(|_, left| {
        *left -= 0.4;
        *left > 0.0
    });
    let near = |p: Vec2, reach: f32| heroes.iter().any(|hero| hero.at.xz().distance(p) < reach);
    let mut here = Vec::new();
    for (entity, lair, body, brain, vitals) in &foes {
        if brain.is_none_or(|brain| brain.mood == Mood::Rest) && !near(body.at.xz(), LEAVES) {
            if vitals.is_down() {
                beaten.0.insert(*lair, vitals.returns_in());
            }
            commands.entity(entity).despawn();
        } else {
            here.push(*lair);
        }
    }
    for site in place.0.sites() {
        let far = place.0.terrain.far(site.id);
        for (which, (kind, home)) in site.lairs.iter().enumerate() {
            let lair = Lair { region: site.id, which };
            if !near(home.xz(), WAKES) || here.contains(&lair) || beaten.0.contains_key(&lair) {
                continue;
            }
            let dice = 7919 * (which as u32 + 1) + (site.id.x * 31 + site.id.y * 1009).unsigned_abs();
            let mut foe = commands.spawn((foe(*kind, *home, dice), lair));
            foe.insert(Body { yaw: heading((site.spawn - *home).xz()), ..Body::new(*home) });
            strengthen(&mut foe, *kind, *home, far);
        }
    }
}

/// Chests come with their region.
pub fn furnish(mut commands: Commands, place: Res<Place>, regions: Res<Regions>, mut luck: ResMut<Luck>, heroes: Query<&Arms, With<Player>>, chests: Query<(Entity, &Lair), With<Chest>>) {
    if !place.is_changed() || heroes.is_empty() {
        return;
    }
    for (entity, lair) in &chests {
        if place.0.site(lair.region).is_none() {
            commands.entity(entity).despawn();
        }
    }
    for site in place.0.sites() {
        for (which, (at, yaw)) in site.chests.iter().enumerate() {
            let lair = Lair { region: site.id, which };
            if chests.iter().any(|(_, other)| *other == lair) {
                continue;
            }
            let mut chest = Chest::new(*at, *yaw, fill(site, which, place.0.terrain.far(site.id), &mut luck));
            if regions.opened.contains(&lair) {
                chest.was_opened(&heroes);
            }
            commands.spawn((chest, lair));
        }
    }
}

/// Whoever reaches a heart-tree comes back to it after a fall, and can travel there.
pub fn reach(place: Res<Place>, mut regions: ResMut<Regions>, mut heroes: Query<(Entity, &Body, &mut Vitals), With<Player>>, mut news: MessageWriter<Reached>) {
    for (by, body, mut vitals) in &mut heroes {
        let site = place.0.around(body.at);
        if vitals.is_down() || site.heart_tree.xz().distance(body.at.xz()) > GLADE {
            continue;
        }
        if vitals.returns_to() != site.spawn {
            vitals.return_to(site.spawn);
        }
        if !regions.reached.contains(&site.id) {
            regions.reached.insert(site.id);
            news.write(Reached { by, region: site.id });
        }
    }
}
