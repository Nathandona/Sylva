//! The lamps of the abandoned mine (`sylva_worldgen/src/mine.rs`). Anyone lights one by hand and it
//! stays lit. The lizards of the mine sleep in the ground, and none comes out of lit ground. The
//! great lizard that keeps the mine goes under like any other, but it is strong enough to put a
//! lamp out by coming out beside it.

use crate::{
    Body, Intent, Place, Player,
    fight::{Fighter, Struck, Vitals},
    foe::{Brain, Mood},
    places::{Dormant, Keeper, Shape},
};
use bevy_ecs::{entity::EntityHashSet, prelude::*};
use bevy_math::{Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::TAU;
use sylva_worldgen::{Dweller, Great, GreatKind, RegionId, World};

/// How close one stands to light a lamp.
pub const LAMP_REACH: f32 = 2.2;
/// How far the light of a lamp holds the lizards under.
pub const LIT: f32 = 4.5;
/// The great lizard puts out a lamp when it comes out this close to it.
pub const SNUFF: f32 = 5.5;
/// A sleeping lizard comes out this close to a hero, on unlit ground.
const STIRS: f32 = 3.5;
/// The lamps are there this close to a hero, and forgotten beyond the second.
const WAKES: f32 = 88.0;
const FORGOTTEN: f32 = 100.0;
/// A lamp hangs this far over the floor it lights.
const HANGS: f32 = 1.6;

/// The lamps of one mine, as the host decides them: a bit for each that is lit.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Lamps {
    pub region: RegionId,
    pub lit: u32,
}

impl Lamps {
    pub fn is_lit(&self, lamp: usize) -> bool {
        self.lit & (1 << lamp) != 0
    }

    /// How far it is from the closest lit lamp of its level, and which one that is.
    fn closest(&self, great: &Great, at: Vec3) -> Option<(usize, f32)> {
        let same = |lamp: &Vec3| (at.y + HANGS - lamp.y).abs() < 2.5;
        great
            .lamps
            .iter()
            .enumerate()
            .filter(|(i, lamp)| self.is_lit(*i) && same(lamp))
            .map(|(i, lamp)| (i, lamp.xz().distance(at.xz())))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Whether this ground is held by the light.
    pub fn lights(&self, great: &Great, at: Vec3) -> bool {
        self.closest(great, at).is_some_and(|(_, far)| far < LIT)
    }
}

/// The unlit lamp someone here could light. The client asks the same, to show the key.
pub fn lamp_in_reach(great: &Great, lamps: &Lamps, at: Vec3) -> Option<usize> {
    great
        .lamps
        .iter()
        .enumerate()
        .filter(|(i, lamp)| !lamps.is_lit(*i) && (at.y + HANGS - lamp.y).abs() < 1.5 && lamp.xz().distance(at.xz()) < LAMP_REACH)
        .min_by(|a, b| a.1.xz().distance(at.xz()).total_cmp(&b.1.xz().distance(at.xz())))
        .map(|(i, _)| i)
}

fn great_of(place: &Place, region: RegionId) -> Option<&Great> {
    place.0.site(region).and_then(|site| site.great.as_deref()).filter(|great| great.kind == GreatKind::Mine)
}

/// There while somebody is at the mine, all dark when come upon.
pub(crate) fn wake(mut commands: Commands, place: Res<Place>, heroes: Query<&Body, With<Player>>, there: Query<(Entity, &Lamps)>) {
    let far = |at: Vec3| heroes.iter().map(|hero| hero.at.xz().distance(at.xz())).fold(f32::MAX, f32::min);
    for (entity, lamps) in &there {
        if great_of(&place, lamps.region).is_none_or(|great| far(great.at) > FORGOTTEN) {
            commands.entity(entity).despawn();
        }
    }
    for site in place.0.sites() {
        let Some(great) = site.great.as_ref().filter(|great| great.kind == GreatKind::Mine) else { continue };
        if far(great.at) < WAKES && !there.iter().any(|(_, lamps)| lamps.region == site.id) {
            commands.spawn(Lamps { region: site.id, lit: 0 });
        }
    }
}

/// A lamp in reach is lit by the key that opens things, before anything else takes it.
pub(crate) fn light(place: Res<Place>, mut mines: Query<&mut Lamps>, mut heroes: Query<(&Body, &mut Intent, &Vitals), With<Player>>) {
    for mut lamps in &mut mines {
        let Some(great) = great_of(&place, lamps.region) else { continue };
        for (body, mut intent, vitals) in &mut heroes {
            if !intent.reach_out || vitals.is_down() {
                continue;
            }
            if let Some(lamp) = lamp_in_reach(great, &lamps, body.at) {
                intent.reach_out = false;
                lamps.lit |= 1 << lamp;
            }
        }
    }
}

/// A sleeping lizard comes out for a hero who is close, or who strikes it, unless a lamp holds
/// its ground: there it is wholly under, and nothing reaches it.
pub(crate) fn rouse(
    mut commands: Commands,
    place: Res<Place>,
    mines: Query<&Lamps>,
    heroes: Query<(&Body, &Vitals), With<Player>>,
    mut asleep: Query<(Entity, &Body, &Dormant, &mut Brain, &mut Fighter)>,
    mut news: MessageReader<Struck>,
) {
    let struck: EntityHashSet = news.read().map(|hit| hit.victim).collect();
    for (entity, body, dormant, mut brain, mut fighter) in &mut asleep {
        if dormant.0 != Shape::Rubble {
            continue;
        }
        let lit = mines.iter().any(|lamps| great_of(&place, lamps.region).is_some_and(|great| lamps.lights(great, body.at)));
        let near = heroes.iter().any(|(hero, vitals)| !vitals.is_down() && (hero.at.y - body.at.y).abs() < 2.0 && hero.at.xz().distance(body.at.xz()) < STIRS);
        if fighter.buried != lit {
            fighter.buried = lit;
        }
        if !lit && (near || struck.contains(&entity)) {
            commands.entity(entity).remove::<Dormant>();
            brain.mood = Mood::Hunt;
        }
    }
}

/// Whether one who is under the ground can go from there to there and come out: the same floor
/// all the way, and nothing in the way.
fn open(world: &World, from: Vec3, to: Vec2) -> bool {
    let steps = (from.xz().distance(to) / 0.4).ceil().max(1.0) as i32;
    (1..=steps).all(|i| {
        let p = from.xz().lerp(to, i as f32 / steps as f32);
        (world.floor(p.x, p.y, from.y) - from.y).abs() < 0.6 && !world.blocked(p, 0.3)
    })
}

/// The points around one, closest first.
fn around(at: Vec2) -> impl Iterator<Item = Vec2> {
    std::iter::once(at).chain((1..=16).flat_map(move |ring| {
        let far = ring as f32 * 0.75;
        (0..16).map(move |i| at + Vec2::from_angle(i as f32 / 16.0 * TAU) * far)
    }))
}

/// Where the keeper can come out: all over the floor of its hall.
fn floor_of_the_hall(great: &Great, y: f32) -> impl Iterator<Item = Vec3> + '_ {
    let (min, max) = sylva_worldgen::mine::hall(great);
    let count = ((max - min) / 1.0).floor().as_ivec2();
    (1..count.y).flat_map(move |j| (1..count.x).map(move |i| great.world(min + Vec2::new(i as f32, j as f32)))).map(move |p| Vec3::new(p.x, y, p.y))
}

/// A lizard under the ground of a mine does not come out where a lamp holds it: it is turned to
/// the closest dark spot. The keeper, with no dark spot left, takes the darkest one and puts out
/// the lamp beside it.
#[allow(clippy::type_complexity)]
pub(crate) fn burrows(
    place: Res<Place>,
    mut mines: Query<&mut Lamps>,
    mut lizards: Query<(Entity, &crate::foe::Foe, &mut Fighter, &mut Body, Has<Keeper>)>,
    mut were_under: Local<EntityHashSet>,
) {
    for (entity, foe, mut fighter, mut body, keeper) in &mut lizards {
        if foe.0 != Dweller::Lizard {
            continue;
        }
        let Some((mut lamps, great)) = mines.iter_mut().find_map(|lamps| {
            let great = great_of(&place, lamps.region)?;
            great.covers(body.at.xz(), 0.0).then_some((lamps, great))
        }) else {
            continue;
        };
        let under = fighter.under();
        if !under {
            // It has just come out.
            if were_under.remove(&entity) && keeper {
                let mut out = 0;
                for (i, lamp) in great.lamps.iter().enumerate() {
                    if (body.at.y + HANGS - lamp.y).abs() < 2.5 && lamp.xz().distance(body.at.xz()) < SNUFF {
                        out |= 1 << i;
                    }
                }
                if lamps.lit & out != 0 {
                    lamps.lit &= !out;
                }
            }
            continue;
        }
        were_under.insert(entity);
        let Some((to, _)) = fighter.lands(&body) else { continue };
        let to = Vec3::new(to.x, body.at.y, to.z);
        if !lamps.lights(great, to) {
            continue;
        }
        let dark = |p: Vec2| !lamps.lights(great, Vec3::new(p.x, body.at.y, p.y)) && open(&place.0, body.at, p);
        let spot = if keeper {
            let spots = || floor_of_the_hall(great, body.at.y).filter(|p| open(&place.0, body.at, p.xz()));
            let near = |a: &Vec3, b: &Vec3| a.xz().distance(to.xz()).total_cmp(&b.xz().distance(to.xz()));
            spots().filter(|p| !lamps.lights(great, *p)).min_by(near).or_else(|| {
                let glow = |p: &Vec3| lamps.closest(great, *p).map_or(f32::MAX, |(_, far)| far);
                let darkest = spots().max_by(|a, b| glow(a).total_cmp(&glow(b)))?;
                if let Some((lamp, _)) = lamps.closest(great, darkest) {
                    lamps.lit &= !(1 << lamp);
                }
                Some(darkest)
            })
            .map(|p| p.xz())
        } else {
            around(to.xz()).find(|p| dark(*p))
        };
        match spot {
            Some(spot) => fighter.redirect(&mut body, spot),
            None if !keeper => {
                fighter.swing = None;
            }
            None => {}
        }
    }
}

