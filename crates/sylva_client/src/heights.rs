//! Views of the high places for `--capture`: a massif from below and from its crown, the islands
//! above the clouds, and a red one of the canyon. Where each stands is found from the world.

use crate::{camera::AWAY, capture::View};
use bevy::prelude::*;
use sylva_worldgen::{Biome, HOME, Massif, RegionId, Terrain};

pub const VIEWS: &[View] = &[
    View::high("h1-massif", -0.04),
    View::high("h2-valley", 0.12),
    View::high("h3-cliff-top", -0.2),
    View::high("h4-isles-below", 0.24),
    View::high("h5-isle-top", -0.24),
    View::high("h6-canyon-high", -0.02),
];

impl View {
    const fn high(name: &'static str, pitch: f32) -> Self {
        Self { name, at: Vec2::ZERO, yaw: 0.0, pitch, distance: AWAY, walk: Vec2::ZERO }
    }
}

/// The closest massif with a crown, of the biome asked for.
fn massif(land: &Terrain, biome: Biome) -> Option<(Massif, Vec2)> {
    let mut found: Vec<Massif> = (-5..=5).flat_map(|x| (-5..=5).map(move |y| RegionId::new(x, y))).filter(|id| land.biome(*id) == biome).filter_map(|id| land.massif(id)).collect();
    found.sort_by(|a, b| a.at.length().total_cmp(&b.at.length()));
    // All of it in that country, not only the region that owns it.
    let red = biome == Biome::RedCanyon;
    let whole = |massif: &Massif| (0..16).all(|i| {
        let p = massif.at + Vec2::from_angle(i as f32 * 0.3927) * massif.radius * (1.0 + (i % 2) as f32);
        let shape = land.shape(p.x, p.y);
        (shape.canyon > 0.5) == red && shape.clouds < 0.05
    });
    let all: Vec<_> = found.into_iter().filter_map(|massif| Some((massif, land.summit(&massif)?))).collect();
    all.iter().find(|(massif, _)| whole(massif)).or(all.first()).copied()
}

/// How many trees stand in the way of the first steps of a sight.
fn hidden(land: &Terrain, from: Vec2, to: Vec2) -> usize {
    let way = (to - from).normalize_or(Vec2::Y);
    let tiles = (0..7).map(|i| ((from + way * i as f32 * 16.0) / sylva_worldgen::woods::TILE).floor().as_ivec2());
    let mut seen: Vec<IVec2> = tiles.flat_map(|tile| (-1..=1).map(move |side| tile + way.perp().round().as_ivec2() * side)).collect();
    seen.sort_by_key(|tile| (tile.x, tile.y));
    seen.dedup();
    let near = |at: Vec2| {
        let along = (at - from).dot(way);
        (-14.0..100.0).contains(&along) && (at - from).perp_dot(way).abs() < 4.0 + along * 0.25
    };
    seen.into_iter().flat_map(|tile| land.trees(tile)).filter(|tree| tree.solid().is_some() && near(tree.at.xz())).count()
}

/// Where the hero stands for a view, and which way the camera turns.
pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    if !name.starts_with('h') {
        return None;
    }
    let ground = |p: Vec2| Vec3::new(p.x, land.surface(p.x, p.y), p.y);
    let look = |from: Vec3, to: Vec2| (from, (from.x - to.x).atan2(from.z - to.y));
    // Open ground around this far from a point, from which the most of it stands against the sky:
    // few trees in the way, and a little higher up.
    // Nothing behind that the camera would run into, and nothing high just ahead.
    let level = |p: Vec2, middle: Vec2| {
        let way = (middle - p).normalize_or(Vec2::Y);
        let here = land.height(p.x, p.y);
        [-10.0, -6.0, -3.0, 6.0, 14.0, 24.0].into_iter().all(|far| land.height(p.x + way.x * far, p.y + way.y * far) < here + if far < 0.0 { 1.5 } else { 4.0 })
    };
    let before = |middle: Vec2, far: f32| {
        (0..288)
            .map(|i| middle + Vec2::from_angle((i % 48) as f32 * 0.1309) * (far + (i / 48) as f32 * 9.0))
            .filter(|p| {
                let shape = land.shape(p.x, p.y);
                shape.clouds < 0.5 && shape.crag < 2.0 && level(*p, middle)
            })
            // A river is a way open through the woods.
            .min_by_key(|p| hidden(land, *p, middle) as i32 * 30 - land.height(p.x, p.y) as i32 * if land.shape(p.x, p.y).canyon > 0.5 { -1 } else { 1 } + p.distance(middle) as i32 / 12)
            .unwrap_or(middle + Vec2::Y * far)
    };
    let canyon = name == "h6-canyon-high";
    // The thickest wood is no place to look from.
    Some(match name {
        "h4-isles-below" | "h5-isle-top" => {
            let isles = land.isles(RegionId::new(0, -1));
            let first = isles.first()?;
            if name == "h5-isle-top" {
                let next = isles.get(1)?;
                let on = (next.at - first.at).normalize_or(Vec2::Y);
                let at = first.at + on * (first.edge(on.y.atan2(on.x)) - 2.0);
                look(Vec3::new(at.x, first.top, at.y), next.at)
            } else {
                let middle = isles.iter().filter(|isle| isle.chain.0 == 0).map(|isle| isle.at).sum::<Vec2>() / isles.iter().filter(|isle| isle.chain.0 == 0).count() as f32;
                let heart = land.heart(RegionId::new(0, -1));
                let at = (0..192)
                    .map(|i| middle + Vec2::from_angle((i % 48) as f32 * 0.1309) * (75.0 + (i / 48) as f32 * 15.0))
                    .filter(|p| land.height(p.x, p.y) > 20.0 && p.distance(heart) > 45.0 && level(*p, middle) && isles.iter().all(|isle| isle.at.distance(*p) > isle.radius + 20.0))
                    .min_by_key(|p| hidden(land, *p, middle) as i32 * 10 + hidden(land, *p + (*p - middle).normalize() * 14.0, *p) as i32)
                    .unwrap_or(heart);
                look(ground(at), middle)
            }
        }
        // One massif seen across the woods from the crown of another: from the ground, the giants of
        // the forest stand before it.
        "h1-massif" => {
            let all: Vec<(Massif, Vec2)> = (-5..=5).flat_map(|x| (-5..=5).map(move |y| RegionId::new(x, y))).filter(|id| land.biome(*id) == Biome::OldForest).filter_map(|id| land.massif(id)).filter_map(|massif| Some((massif, land.summit(&massif)?))).collect();
            let pairs = all.iter().flat_map(|a| all.iter().map(move |b| (a, b))).filter(|(a, b)| a.0 != b.0 && a.0.at.distance(b.0.at) < 520.0 && land.shape(b.1.x, b.1.y).canyon < 0.1);
            let views = pairs.flat_map(|((_, from), (to, _))| {
                let top = land.surface(from.x, from.y);
                let way = (to.at - *from).normalize_or(Vec2::Y);
                [-0.5f32, -0.25, 0.0, 0.25, 0.5].map(|turn| {
                    let way = Vec2::from_angle(turn).rotate(way);
                    let out = (1..140).map(|i| *from + way * i as f32).take_while(|p| land.surface(p.x, p.y) > top - 6.0).last().unwrap_or(*from) - way * 1.5;
                    (out, to.at)
                })
            });
            let (at, to) = views.filter(|(at, to)| level(*at, *to)).min_by_key(|(at, to)| hidden(land, *at - (*to - *at).normalize() * 10.0, *to) as i32 * 20 - land.height(at.x, at.y) as i32)?;
            look(ground(at), to)
        }
        _ => {
            let (massif, summit) = massif(land, if canyon { Biome::RedCanyon } else { Biome::OldForest })?;
            match name {
                "h3-cliff-top" => {
                    // At the edge of the crown, over the drop, where nothing stands before the eye.
                    let top = land.surface(summit.x, summit.y);
                    let edge = |way: Vec2| (1..140).map(|i| summit + way * i as f32).take_while(|p| land.surface(p.x, p.y) > top - 6.0).last().unwrap_or(summit) - way * 1.5;
                    let (out, way) = (0..32)
                        .map(|i| Vec2::from_angle(i as f32 * 0.196))
                        .map(|way| (edge(way), way))
                        .filter(|(out, way)| land.surface(out.x, out.y) > top - 5.0 && out.distance(summit) > 6.0 && level(*out, *out + *way))
                        .min_by_key(|(out, way)| (hidden(land, *out - *way * 10.0, *out + *way * 40.0), (way.dot((land.heart(HOME) - summit).normalize_or(Vec2::Y)) * -10.0) as i32))
                        .unwrap_or((edge(Vec2::Y), Vec2::Y));
                    look(ground(out), out + way * 100.0)
                }
                "h2-valley" => {
                    // On a road that passes it, where the view is clearest.
                    let roads = (-1..=1).flat_map(|x| (-1..=1).map(move |y| massif.owner + IVec2::new(x, y))).flat_map(|id| land.along_roads(id, 6.0));
                    let at = roads.map(|(p, _)| p).filter(|p| (massif.radius * 0.8..massif.radius + 30.0).contains(&p.distance(massif.at))).filter(|p| level(*p, massif.at)).min_by_key(|p| hidden(land, *p, massif.at))?;
                    look(ground(at), massif.at)
                }
                _ => look(ground(before(massif.at, massif.radius * 0.9)), massif.at),
            }
        }
    })
}
