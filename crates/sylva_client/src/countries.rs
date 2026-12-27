//! The views of `--capture` that show what each region is like, and how one passes into the next:
//! `c-<name>-road`, `-high` and `-landmark`, then `c-border-*`.

use crate::capture::View;
use bevy::prelude::*;
use sylva_worldgen::{Character, HOME, RegionId, Terrain};

macro_rules! views {
    ($($name:literal),*) => {
        pub const VIEWS: &[View] = &[$(
            View { name: concat!("c-", $name, "-road"), at: Vec2::ZERO, yaw: 0.0, pitch: -0.08, distance: 6.5, walk: Vec2::ZERO },
            View { name: concat!("c-", $name, "-high"), at: Vec2::ZERO, yaw: 0.0, pitch: -0.5, distance: 48.0, walk: Vec2::ZERO },
            View { name: concat!("c-", $name, "-landmark"), at: Vec2::ZERO, yaw: 0.0, pitch: 0.12, distance: 7.0, walk: Vec2::ZERO },
        )*];
    };
}

views!("old_wood", "bamboo", "lakes", "roots", "marsh", "ruins", "isles", "arches", "temple", "fields", "mesas", "gorge", "salt", "pillars", "oasis", "border-clouds", "border-canyon", "border-characters");

const NAMES: [(&str, Character); 15] = {
    use Character::*;
    [("old_wood", OldWood), ("bamboo", BambooValley), ("lakes", Lakes), ("roots", GiantRoots), ("marsh", Marsh), ("ruins", Ruins), ("isles", WindyIsles), ("arches", StoneArches), ("temple", DrownedTemple), ("fields", WhiteFields), ("mesas", Mesas), ("gorge", DeepGorge), ("salt", SaltFlats), ("pillars", Pillars), ("oasis", Oasis)]
};

/// To look along a way.
fn facing(way: Vec2) -> f32 {
    (-way.x).atan2(-way.y)
}

/// A place on a road of a region of this character, `walked` metres or so from its heart-tree, and
/// the way the road goes on from there.
fn road(land: &Terrain, id: RegionId, walked: f32) -> (Vec2, Vec2) {
    let points = land.along_roads(id, 4.0);
    let here = |p: Vec2| land.region(p) == id && land.shape(p.x, p.y).height > 0.0;
    let fit = points.windows(2).filter(|pair| pair[0].1 < pair[1].1 && here(pair[0].0));
    fit.min_by(|a, b| (a[0].1 - walked).abs().total_cmp(&(b[0].1 - walked).abs())).map_or((land.heart(id), Vec2::NEG_Y), |pair| (pair[0].0, (pair[1].0 - pair[0].0).normalize_or(Vec2::NEG_Y)))
}

/// Where a view of this module stands, and which way it looks.
pub fn spot(land: &Terrain, name: &str) -> Option<(Vec3, f32)> {
    let rest = name.strip_prefix("c-")?;
    let (of, kind) = rest.rsplit_once('-')?;
    let at = |p: Vec2, yaw: f32| Some((Vec3::new(p.x, land.surface(p.x, p.y), p.y), yaw));
    if let Some(border) = of.strip_prefix("border-") {
        // Between the start and one of its neighbours, or two neighbours of the forest.
        let (a, b) = match border {
            "clouds" => (HOME, RegionId::new(0, -1)),
            "canyon" => (HOME, land.first_canyon()),
            _ => {
                let forest = |id: RegionId| land.biome(id) == sylva_worldgen::Biome::OldForest && id != land.first_tree();
                let near = (1..6).flat_map(|r| (-r..=r).flat_map(move |x| (-r..=r).map(move |y| RegionId::new(x, y))));
                let pairs = near.flat_map(|id| [(id, id + RegionId::X), (id, id + RegionId::Y)]);
                pairs.filter(|(a, b)| forest(*a) && forest(*b) && *a != HOME && *b != HOME).find(|(a, b)| [*a, *b].iter().any(|id| matches!(land.character(*id), Some(Character::BambooValley | Character::Lakes))))?
            }
        };
        let (from, to) = (land.heart(a), land.heart(b));
        // On the road that joins them, or close to it: the point of it nearest the middle.
        let middle = land.along_roads(a, 4.0).into_iter().map(|(p, _)| p).min_by(|p, q| p.distance((from + to) / 2.0).total_cmp(&q.distance((from + to) / 2.0)))?;
        let way = (to - from).normalize();
        return at(if kind == "road" { middle - way * 45.0 } else { middle }, facing(way));
    }
    let character = NAMES.iter().find(|(name, _)| *name == of)?.1;
    let id = land.first_of(character)?;
    match kind {
        // From a road or the open ground, far enough to see it whole.
        "landmark" => {
            let mark = land.landmark(id).map_or(land.heart(id), |mark| mark.at.xz());
            let heart = land.heart(id);
            let p = mark + (heart - mark).normalize_or(Vec2::Y) * 75.0;
            let near = land.along_roads(id, 4.0).into_iter().map(|(q, _)| q).filter(|q| (55.0..110.0).contains(&q.distance(mark)));
            let p = near.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap_or(p);
            at(p, facing((mark - p).normalize_or(Vec2::NEG_Y)))
        }
        "high" => {
            let (p, way) = road(land, id, 110.0);
            at(p, facing(way))
        }
        _ => {
            let (p, way) = road(land, id, 90.0);
            at(p, facing(way))
        }
    }
}
