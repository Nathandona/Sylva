//! The views of `--capture` that show what each region is like, and how one passes into the next:
//! `c-<name>-road`, `-high` and `-landmark`, then `c-border-*`.

use crate::capture::View;
use bevy::prelude::*;
use sylva_worldgen::{Character, HOME, RegionId, Terrain};

macro_rules! views {
    ($(($name:literal, $down:literal, $back:literal)),*) => {
        pub const VIEWS: &[View] = &[$(
            View { name: concat!("c-", $name, "-road"), at: Vec2::ZERO, yaw: 0.0, pitch: -0.08, distance: 6.5, walk: Vec2::ZERO },
            View { name: concat!("c-", $name, "-high"), at: Vec2::ZERO, yaw: 0.0, pitch: -0.62, distance: 56.0, walk: Vec2::ZERO },
            View { name: concat!("c-", $name, "-landmark"), at: Vec2::ZERO, yaw: 0.0, pitch: $down, distance: $back, walk: Vec2::ZERO },
        )*];
    };
}

// The last two numbers are how the landmark is looked at: where trees stand thick the camera stays
// close, and looks up.
views!(("old_wood", 0.06, 9.0), ("bamboo", 0.06, 9.0), ("lakes", -0.08, 30.0), ("roots", -0.08, 30.0), ("marsh", -0.08, 30.0), ("ruins", 0.06, 9.0), ("isles", -0.08, 30.0), ("arches", -0.08, 30.0), ("temple", -0.08, 30.0), ("fields", -0.08, 30.0), ("mesas", -0.08, 30.0), ("gorge", -0.08, 30.0), ("salt", -0.08, 30.0), ("pillars", -0.08, 30.0), ("oasis", 0.06, 9.0), ("caps", -0.02, 30.0), ("pools", -0.08, 30.0), ("coral", -0.02, 30.0), ("border-clouds", -0.08, 30.0), ("border-canyon", -0.08, 30.0), ("border-characters", -0.08, 30.0));

const NAMES: [(&str, Character); 18] = {
    use Character::*;
    [("old_wood", OldWood), ("bamboo", BambooValley), ("lakes", Lakes), ("roots", GiantRoots), ("marsh", Marsh), ("ruins", Ruins), ("isles", WindyIsles), ("arches", StoneArches), ("temple", DrownedTemple), ("fields", WhiteFields), ("mesas", Mesas), ("gorge", DeepGorge), ("salt", SaltFlats), ("pillars", Pillars), ("oasis", Oasis), ("caps", Caps), ("pools", Pools), ("coral", Coral)]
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
            // A forest and red mesas side by side: what most canyons look like.
            "canyon" => {
                let near = (-8..=8).flat_map(|x| (-8..=8).map(move |y| RegionId::new(x, y)));
                let pairs = near.flat_map(|id| [(id, id + RegionId::X), (id, id + RegionId::Y), (id + RegionId::X, id), (id + RegionId::Y, id)]);
                let pairs = pairs.filter(|(a, b)| land.biome(*a) == sylva_worldgen::Biome::OldForest && land.character(*b) == Some(Character::Mesas));
                pairs.min_by_key(|(a, _)| (a.x.abs() + a.y.abs(), a.x, a.y))?
            }
            _ => {
                let forest = |id: RegionId| land.biome(id) == sylva_worldgen::Biome::OldForest && id != land.first_tree();
                let near = (1..6).flat_map(|r| (-r..=r).flat_map(move |x| (-r..=r).map(move |y| RegionId::new(x, y))));
                let pairs = near.flat_map(|id| [(id, id + RegionId::X), (id, id + RegionId::Y)]);
                // Lakes beside roots, marsh or ruins: shapes that cannot be taken for one another.
                let of = |id: &RegionId| land.character(*id);
                pairs.filter(|(a, b)| forest(*a) && forest(*b) && *a != HOME && *b != HOME).find(|(a, b)| of(a) == Some(Character::Lakes) && matches!(of(b), Some(Character::GiantRoots | Character::Marsh | Character::Ruins)) || of(b) == Some(Character::Lakes) && matches!(of(a), Some(Character::GiantRoots | Character::Marsh | Character::Ruins)))?
            }
        };
        let (from, to) = (land.heart(a), land.heart(b));
        // On the road that joins them, or close to it: the point of it nearest the middle.
        let middle = land.along_roads(a, 4.0).into_iter().map(|(p, _)| p).min_by(|p, q| p.distance((from + to) / 2.0).total_cmp(&q.distance((from + to) / 2.0)))?;
        let way = (to - from).normalize();
        if kind == "road" {
            // A little before it, still on a road.
            let before = land.along_roads(a, 4.0).into_iter().map(|(p, _)| p).min_by(|p, q| p.distance(middle - way * 45.0).total_cmp(&q.distance(middle - way * 45.0)))?;
            return at(before, facing(way));
        }
        return at(middle, facing(way));
    }
    let character = NAMES.iter().find(|(name, _)| *name == of)?.1;
    let id = land.first_of(character)?;
    match kind {
        // From a road or the open ground, far enough to see it whole.
        "landmark" => {
            let mark = land.landmark(id).map_or(land.heart(id), |mark| mark.at.xz());
            let ground = |p: Vec2| land.height(p.x, p.y);
            // From open ground around it with no hill in between, and from the side where the
            // heart-tree hides nothing.
            let clear = |p: &Vec2| ground(*p) > 0.0 && (ground(*p) - ground(mark)).abs() < 7.0 && (1..12).all(|i| ground(p.lerp(mark, i as f32 / 12.0)) < ground(*p).max(ground(mark)) + 5.0);
            let around = (0..16).map(|i| mark + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0) * 65.0);
            let far = |a: &Vec2, b: &Vec2| a.distance(land.heart(id)).total_cmp(&b.distance(land.heart(id)));
            let open = around.clone().filter(clear).max_by(far).or_else(|| around.filter(|p| ground(*p) > 0.0).max_by(far));
            // Under thick trees only a road is open enough to see along.
            let wooded = matches!(character, Character::OldWood | Character::BambooValley | Character::Oasis | Character::Ruins);
            let along = land.along_roads(id, 4.0).into_iter().map(|(q, _)| q).filter(|q| (35.0..110.0).contains(&q.distance(mark)) && clear(q));
            let along = along.min_by(|a, b| a.distance(mark).total_cmp(&b.distance(mark))).filter(|_| wooded);
            let p = along.or(open);
            let p = p.unwrap_or(land.heart(id));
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
