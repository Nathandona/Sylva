//! The great places on screen: what moves in a temple (`places/temple.rs`), and looking at each.
//! `--try <short>` puts the hero at the gate of one, and the views of `--capture` its plan names
//! stand where one does on the way through.

mod bridge;
pub mod mine;
mod mushroom;
mod nest;
mod temple;

use crate::{camera::Orbit, capture::View, endtry};
use bevy::prelude::*;
use std::sync::{Arc, LazyLock};
use sylva_sim::{
    Body, Place, Player, SimSystems,
    arms::Arms,
    fight::Vitals,
    region::Regions,
};
use sylva_worldgen::{Great, GreatKind, RegionId, Terrain};

pub struct PlacesPlugin;

impl Plugin for PlacesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (mine::pose, temple::pose, temple::show, temple::follow).chain().after(SimSystems))
            .init_resource::<mine::Burning>()
            .add_systems(Startup, (nest::carve, mine::carve))
            .add_systems(Update, (mine::hang, mine::cover, mine::stir, mine::burst).chain().after(SimSystems))
            .add_systems(Update, (bridge::pose, bridge::hang).chain().after(SimSystems))
            .add_systems(Startup, mushroom::carve)
            .add_systems(Update, (mushroom::hang, mushroom::pose, mushroom::give, mushroom::shine, mushroom::dress).chain().after(SimSystems))
            .add_systems(Update, (nest::dress, nest::breathe, nest::grow, nest::hatch, nest::rattle).chain().after(SimSystems));
    }
}

/// The view of `--capture` that asks the water of a temple to be a certain way.
#[derive(Resource)]
pub struct Posed(pub &'static str);

/// Every view of every place, in the order of the table.
pub static VIEWS: LazyLock<Vec<View>> = LazyLock::new(|| {
    let views = GreatKind::ALL.iter().flat_map(|kind| kind.design().views);
    views.map(|&(name, pitch, distance)| View { name, at: Vec2::ZERO, yaw: 0.0, pitch, distance, walk: Vec2::ZERO }).collect()
});

/// Whether this view of `--capture` is one of a great place.
pub fn is_view(name: &str) -> bool {
    VIEWS.iter().any(|view| view.name == name)
}

/// The kind of place `--try` and the views call this.
pub fn named(short: &str) -> Option<GreatKind> {
    GreatKind::ALL.iter().copied().find(|kind| kind.design().short == short)
}

/// The first region with a place of this kind, and the place.
fn first(land: &Terrain, kind: GreatKind) -> Option<(RegionId, Arc<Great>)> {
    let character = kind.design().character;
    let near = (-8..=8).flat_map(|x| (-8..=8).map(move |y| RegionId::new(x, y)));
    let mut of: Vec<RegionId> = near.filter(|id| land.character(*id) == Some(character)).collect();
    of.sort_by_key(|id| (id.x.abs() + id.y.abs(), id.x, id.y));
    let shows = |id: RegionId, great: &Great| great.kind.design().mouth.is_none_or(|high| land.along_roads(id, 4.0).iter().any(|(p, _)| great.shows_mouth(land, *p, high)));
    let mut all = of.iter().filter_map(|id| land.great(*id).map(|great| (*id, great)));
    // One whose way in shows, where that tells the place, so that its views have something to see.
    all.clone().find(|(id, great)| shows(*id, great)).or_else(|| all.next())
}

/// To look from one point to another.
fn toward(from: Vec3, to: Vec3) -> f32 {
    (from.x - to.x).atan2(from.z - to.z)
}

/// A road point some `away` metres from the place.
fn road(land: &Terrain, id: RegionId, great: &Great, away: f32) -> Vec3 {
    let head = great.at.y + great.kind.design().crown.unwrap_or(0.0) - 4.0;
    let in_sight = |p: &Vec2| {
        let eye = land.surface(p.x, p.y) + 2.5;
        let far = p.distance(great.at.xz());
        great.kind.design().crown.is_none()
            || (1..((far - great.half.x) / 3.0).floor() as i32).all(|i| {
                let share = i as f32 * 3.0 / far;
                let q = p.lerp(great.at.xz(), share);
                land.surface(q.x, q.y) < eye + (head - eye) * share
            })
    };
    // Where the way in must show, it is looked at from there, if the land allows it.
    let shows = |p: &Vec2| great.kind.design().mouth.is_some_and(|high| great.shows_mouth(land, *p, high));
    let off = |p: Vec2| (p.distance(great.at.xz()) - away).abs() + if shows(&p) { 0.0 } else { 1000.0 };
    let points = land.along_roads(id, 4.0).into_iter().map(|(p, _)| p).filter(|p| shows(p) || in_sight(p));
    let p = points.min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap_or(great.at.xz());
    Vec3::new(p.x, land.surface(p.x, p.y), p.y)
}

/// A point some `metres` further out than the start of a way, on the ground.
fn before(land: &Terrain, way: &[Vec3], metres: f32) -> Vec3 {
    let out = way[0] + (way[0] - way[1]).with_y(0.0).normalize_or_zero() * metres;
    Vec3::new(out.x, land.surface(out.x, out.z), out.z)
}

/// Where a view of this module stands, and which way it looks.
pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    let (short, what) = name.split_once('-')?;
    let kind = named(short)?;
    let design = kind.design();
    let (id, great) = first(land, kind)?;
    let (from, to) = (design.spot)(&great, what).unwrap_or_else(|| match what {
        "road" => (road(land, id, &great, design.seen_from), great.at),
        "gate" | "night" => (before(land, &great.way, 3.0), great.way[2]),
        "hidden" => (before(land, &great.hidden, 4.0), great.hidden[2]),
        _ => (great.way[0], great.at),
    });
    Some((from, toward(from, to)))
}

/// `--try fort` and the like: an armed hero at the gate of the first such place.
pub fn try_out(kind: GreatKind) -> impl Fn(ResMut<Regions>, ResMut<Place>, ResMut<Orbit>, Query<(&mut Body, &mut Arms, &mut Vitals), With<Player>>) {
    move |mut regions, mut place, mut orbit, mut heroes| {
        let land = place.0.terrain;
        let Some((id, great)) = first(&land, kind) else {
            warn!("no such place in this world");
            return;
        };
        let at = before(&land, &great.way, 6.0);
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
}
