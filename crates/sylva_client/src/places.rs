//! Looking at the great places: `--try fort` puts the hero at its gate, and the views `fort-*` of
//! `--capture` stand where one does on the way through.

use crate::{camera::Orbit, capture::View, endtry};
use bevy::prelude::*;
use std::sync::Arc;
use sylva_sim::{Body, Place, Player, arms::Arms, fight::Vitals, region::Regions};
use sylva_worldgen::{Character, Great, RegionId, Terrain};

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

/// `--try fort`: an armed hero at the gate of the first fort.
pub fn try_out(mut regions: ResMut<Regions>, mut place: ResMut<Place>, mut orbit: ResMut<Orbit>, mut heroes: Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    let land = place.0.terrain;
    let Some((id, great)) = first(&land, Character::Mesas) else {
        warn!("no fort in this world");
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
