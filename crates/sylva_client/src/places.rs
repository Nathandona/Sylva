//! The great places on screen: what moves in a temple (`places/temple.rs`), and looking at both.
//! `--try fort` and `--try temple` put the hero at the gate, and the views `fort-*` and `temple-*`
//! of `--capture` stand where one does on the way through.

mod temple;

use crate::{camera::Orbit, capture::View, endtry};
use bevy::prelude::*;
use std::sync::Arc;
use sylva_sim::{
    Body, Place, Player, SimSystems,
    arms::Arms,
    fight::Vitals,
    places::temple::{Flow, Sluice},
    region::Regions,
};
use sylva_worldgen::{Character, Great, RegionId, Terrain, temple::UPPER};

pub struct PlacesPlugin;

impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (pose, temple::show, temple::follow).chain().after(SimSystems));
    }
}

/// The view of `--capture` that asks the water of a temple to be a certain way.
#[derive(Resource)]
pub struct Posed(pub &'static str);

/// Sets the water and the pads for the view that is being drawn.
fn pose(mut commands: Commands, posed: Option<Res<Posed>>, mut temples: Query<(Entity, &mut Sluice)>) {
    let Some(posed) = posed else { return };
    for (entity, mut sluice) in &mut temples {
        let (high, pads) = match posed.0 {
            "temple-first-high" => ([true, false], [1, 0]),
            "temple-second-high" | "temple-trap" => ([true, true], [1, 0]),
            "temple-gate-clear" => ([true, false], [1, 1]),
            "temple-balcony" => ([true, true], [1, 2]),
            _ => ([true, false], [1, 0]),
        };
        let high = if matches!(posed.0, "temple-first-low") { [false, false] } else { high };
        if (sluice.high, sluice.pads) != (high, pads) {
            (sluice.high, sluice.pads) = (high, pads);
            // Come upon as it is, without waiting for the water.
            commands.entity(entity).remove::<Flow>();
        }
    }
    commands.remove_resource::<Posed>();
}

macro_rules! view {
    ($name:literal, $pitch:literal, $distance:literal) => {
        View { name: $name, at: Vec2::ZERO, yaw: 0.0, pitch: $pitch, distance: $distance, walk: Vec2::ZERO }
    };
}

pub const VIEWS: &[View] = &[
    view!("fort-road", -0.08, 7.0),
    view!("fort-gate", -0.02, 8.0),
    view!("fort-court", -0.3, 7.0),
    view!("fort-walk", -0.35, 8.0),
    view!("fort-keep", -0.35, 9.0),
    view!("fort-hidden", -0.1, 8.0),
    view!("fort-high", -0.72, 58.0),
    view!("fort-night", -0.1, 8.0),
    view!("temple-road", -0.1, 7.0),
    view!("temple-gate", -0.12, 8.0),
    view!("temple-first-low", -0.68, 9.0),
    view!("temple-first-high", -0.68, 9.0),
    view!("temple-second-low", -0.68, 10.0),
    view!("temple-second-high", -0.68, 10.0),
    view!("temple-trap", -0.68, 10.0),
    view!("temple-gate-clear", -0.62, 10.0),
    view!("temple-balcony", -0.8, 10.0),
    view!("temple-high", -0.85, 52.0),
    view!("temple-night", -0.45, 9.0),
];

/// The first region of this character, and its place.
fn first(land: &Terrain, character: Character) -> Option<(RegionId, Arc<Great>)> {
    let near = (-8..=8).flat_map(|x| (-8..=8).map(move |y| RegionId::new(x, y)));
    let mut of: Vec<RegionId> = near.filter(|id| land.character(*id) == Some(character)).collect();
    of.sort_by_key(|id| (id.x.abs() + id.y.abs(), id.x, id.y));
    of.into_iter().find_map(|id| land.great(id).map(|great| (id, great)))
}

/// To look from one point to another.
fn toward(from: Vec3, to: Vec3) -> f32 {
    (from.x - to.x).atan2(from.z - to.z)
}

/// A road point some `away` metres from the place.
fn road(land: &Terrain, id: RegionId, great: &Great, away: f32) -> Vec3 {
    let points = land.along_roads(id, 4.0).into_iter().map(|(p, _)| p);
    let p = points.min_by(|a, b| (a.distance(great.at.xz()) - away).abs().total_cmp(&(b.distance(great.at.xz()) - away).abs())).unwrap_or(great.at.xz());
    Vec3::new(p.x, land.surface(p.x, p.y), p.y)
}

/// Where a view of this module stands, and which way it looks.
pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    if let Some(kind) = name.strip_prefix("temple-") {
        return temple_spot(land, kind);
    }
    let kind = name.strip_prefix("fort-")?;
    let (id, great) = first(land, Character::Mesas)?;
    let (way, keep) = (&great.way, great.keep);
    let middle = great.at;
    Some(match kind {
        "road" => {
            let p = road(land, id, &great, 65.0);
            (p, toward(p, middle))
        }
        "gate" | "night" => {
            let out = way[0] + (way[0] - way[1]).with_y(0.0).normalize_or_zero() * 3.0;
            let p = Vec3::new(out.x, land.surface(out.x, out.z), out.z);
            (p, toward(p, way[2]))
        }
        // In the middle of the court, far enough from the wall behind for the camera.
        "court" => {
            let p = Vec3::new((way[2].x + keep.x) * 0.5, way[2].y, (way[2].z + keep.z) * 0.5);
            let p = way[2].lerp(p, 0.55);
            (p, toward(p, keep))
        }
        "walk" => (way[6], toward(way[6], middle)),
        "keep" => (way[10], toward(way[10], way[1])),
        "hidden" => {
            let from = great.hidden[0] + (great.hidden[0] - great.hidden[1]).with_y(0.0).normalize_or_zero() * 4.0;
            let p = Vec3::new(from.x, land.surface(from.x, from.z), from.z);
            (p, toward(p, great.hidden[2]))
        }
        _ => {
            let out = way[0];
            (out, toward(out, middle))
        }
    })
}

/// Where a view of a temple stands: most of them inside, on a floor the water never reaches.
fn temple_spot(land: &Terrain, kind: &str) -> Option<(Vec3, f32)> {
    let (id, great) = first(land, Character::Lakes)?;
    let (way, keep, middle) = (&great.way, great.keep, great.at);
    let upper = great.at.y + UPPER;
    let on = |u: f32, v: f32, y: f32| {
        let p = great.world(Vec2::new(u, v));
        Vec3::new(p.x, y, p.y)
    };
    let (from, to) = match kind {
        "road" => {
            let p = road(land, id, &great, 60.0);
            (p, middle)
        }
        "gate" => {
            let out = way[0] + (way[0] - way[1]).with_y(0.0).normalize_or_zero() * 3.0;
            (Vec3::new(out.x, land.surface(out.x, out.z), out.z), way[2])
        }
        "first-low" | "first-high" | "night" => (on(0.0, -12.0, upper), on(0.0, -5.0, upper)),
        "second-low" | "second-high" => (on(0.0, -2.0, upper), on(0.0, 5.0, upper)),
        "trap" => (on(1.0, -2.0, upper), on(-1.0, 5.0, upper)),
        "gate-clear" => (on(-1.0, -2.0, upper), on(1.0, 5.0, upper)),
        "balcony" => (keep, on(0.0, 0.0, upper)),
        _ => (way[0], middle),
    };
    Some((from, toward(from, to)))
}

/// `--try temple`: an armed hero at the gate of the first temple.
pub fn try_temple(regions: ResMut<Regions>, place: ResMut<Place>, orbit: ResMut<Orbit>, heroes: Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    put(Character::Lakes, regions, place, orbit, heroes);
}

/// `--try fort`: an armed hero at the gate of the first fort.
pub fn try_out(regions: ResMut<Regions>, place: ResMut<Place>, orbit: ResMut<Orbit>, heroes: Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    put(Character::Mesas, regions, place, orbit, heroes);
}

fn put(character: Character, mut regions: ResMut<Regions>, mut place: ResMut<Place>, mut orbit: ResMut<Orbit>, mut heroes: Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    let land = place.0.terrain;
    let Some((id, great)) = first(&land, character) else {
        warn!("no such place in this world");
        return;
    };
    let from = great.way[0] + (great.way[0] - great.way[1]).with_y(0.0).normalize_or_zero() * 6.0;
    let at = Vec3::new(from.x, land.surface(from.x, from.z), from.z);
    let yaw = toward(at, great.way[1]);
    regions.reached.insert(id);
    for (mut body, mut arms, mut vitals) in &mut heroes {
        endtry::arm(&mut arms, &mut vitals);
        *body = Body::new(at);
        body.yaw = yaw;
        orbit.yaw = yaw;
    }
    place.set_changed();
}
