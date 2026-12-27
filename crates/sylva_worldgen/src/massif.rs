//! Great masses of rock between the roads: cliffs that rise in bands, ledges to rest on and a flat
//! crown. One may stand where four heart-trees meet, far from the roads and the glades, and roads
//! and rivers cut their own valleys through it.

use crate::noise::{fbm, hash, smoothstep, value};
use crate::terrain::{Biome, CENTRE, RegionId, Terrain, VOXEL, WATER_LEVEL};
use glam::{IVec2, Vec2, ivec2, vec2};
use std::{cell::RefCell, collections::HashMap};

/// Share of the places where four regions meet that have one.
const SHARE: f32 = 0.85;
/// Its radius and the height of its crown above the land around, in metres.
const RADIUS: (f32, f32) = (125.0, 175.0);
const HIGH: (f32, f32) = (56.0, 82.0);
/// From this height on, one more cliff, so that none is higher than about 14 m.
const FIVE: f32 = 66.0;
/// What the gentle foot, each ledge and the crown rise, in metres.
const FOOT: f32 = 4.0;
const LEDGE: f32 = 1.6;
const CROWN: f32 = 4.0;
/// Where the first cliff stands, and how much of the way to the middle the cliffs share.
const FIRST: f32 = 0.12;
const BANDS: f32 = 0.66;
/// Half the width of a cliff face, in the same measure: under a metre on the ground.
const SHEER: f32 = 0.0035;
/// Nothing rises this close to a road, a river (which keeps the low ground) or a heart-tree.
const ROAD: f32 = 9.0;
const RIVER: f32 = 12.0;
const HEART: f32 = 60.0;
/// From there, this many metres lead up to the middle of the crown: the bands of cliff keep their
/// ledges along a valley as they do around the massif.
pub(crate) const CLIMB: f32 = 115.0;
/// The first glade, and the view from it, stay as they were laid.
const FROM_START: f32 = 265.0;
/// How far from its middle the First Tree keeps the ground to itself.
const HALLOWED: f32 = 270.0;
/// The crown is looked for this far apart, and counts from this much rock.
const LOOK: f32 = 7.0;
const WORTH: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Massif {
    /// The region it belongs to: the one towards -x and -z.
    pub owner: RegionId,
    pub at: Vec2,
    pub radius: f32,
    pub high: f32,
}

/// What it adds at a point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rise {
    pub height: f32,
    /// 1 on the lip of a cliff, where rock shows.
    pub bare: f32,
}

impl Massif {
    pub(crate) fn rise(&self, seed: i32, p: Vec2, road: f32, river: f32, from_heart: f32) -> Rise {
        let gap = p.distance(self.at);
        if gap > self.radius * 1.5 {
            return Rise::default();
        }
        // Spurs and hollows: the outline is torn, the bands wander.
        let torn = 1.0 + (fbm(p.x * 0.0115, p.y * 0.0115, seed + 90) - 0.5) * 0.7;
        let round = (1.0 - gap * torn / self.radius) * 1.2;
        let held = (road - ROAD).min(river - RIVER).min(from_heart - HEART) / CLIMB;
        let mut e = round.min(held).clamp(0.0, 1.0);
        e += (value(p.x * 0.028, p.y * 0.028, seed + 91) - 0.5) * 0.08 * smoothstep(0.0, 0.2, e);
        if e <= 0.0 {
            return Rise::default();
        }
        let count = if self.high < FIVE { 4 } else { 5 };
        let cliff = (self.high - FOOT - LEDGE * count as f32 - CROWN) / count as f32;
        let wide = BANDS / count as f32;
        let mut rise = Rise { height: smoothstep(0.0, FIRST, e) * FOOT, bare: 0.0 };
        for i in 0..count {
            let at = FIRST + i as f32 * wide;
            rise.height += smoothstep(at - SHEER, at + SHEER, e) * cliff + ((e - at) / wide).clamp(0.0, 1.0) * LEDGE;
            if (at - SHEER..at + 0.016).contains(&e) {
                rise.bare = 1.0;
            }
        }
        rise.height += smoothstep(FIRST + BANDS, 1.0, e) * CROWN;
        rise
    }
}

thread_local! {
    /// Crowns that were looked for already. It only saves time.
    static SUMMITS: RefCell<HashMap<(i32, IVec2), Option<Vec2>>> = RefCell::default();
    static MASSIFS: RefCell<HashMap<(i32, IVec2), Option<Massif>>> = RefCell::default();
}

impl Terrain {
    /// The massif where a region meets the next ones towards +x and +z, if there is one.
    pub fn massif(&self, owner: RegionId) -> Option<Massif> {
        let key = (self.seed, owner);
        if let Some(known) = MASSIFS.with_borrow(|known| known.get(&key).copied()) {
            return known;
        }
        let found = self.seek_massif(owner);
        MASSIFS.with_borrow_mut(|known| known.insert(key, found));
        found
    }

    fn seek_massif(&self, owner: RegionId) -> Option<Massif> {
        let dice = |salt: i32| hash(owner.x, self.seed + salt, owner.y);
        if dice(92) > SHARE {
            return None;
        }
        let corners = [owner, owner + IVec2::X, owner + IVec2::Y, owner + IVec2::ONE];
        let middle = corners.iter().map(|id| self.heart(*id)).sum::<Vec2>() / 4.0;
        let at = middle + (vec2(dice(93), dice(94)) - 0.5) * 50.0;
        let radius = RADIUS.0 + (RADIUS.1 - RADIUS.0) * dice(95);
        let high = HIGH.0 + (HIGH.1 - HIGH.0) * dice(96);
        let in_view = at.y < CENTRE.y && at.y > -560.0 && (at.x + 90.0).abs() < 200.0;
        let clouds = corners.iter().filter(|id| self.biome(**id) == Biome::CloudSea).count();
        if at.distance(CENTRE) < FROM_START || in_view || clouds > 2 || self.last().tree.distance(at) < HALLOWED + radius * 0.7 {
            return None;
        }
        Some(Massif { owner, at, radius, high })
    }

    /// Whether something this wide would stand on a massif, or against it.
    pub(crate) fn on_massif(&self, p: Vec2, wide: f32) -> bool {
        let cell = ((p - CENTRE) / crate::terrain::SPREAD - 0.5).round().as_ivec2();
        (-1..=1).any(|z| (-1..=1).any(|x| self.massif(cell + ivec2(x, z)).is_some_and(|massif| massif.at.distance(p) < massif.radius * 1.1 + wide)))
    }

    /// The highest flat ground of a massif, if it kept enough of its rock between roads and rivers.
    pub fn summit(&self, massif: &Massif) -> Option<Vec2> {
        let key = (self.seed, massif.owner);
        if let Some(known) = SUMMITS.with_borrow(|known| known.get(&key).copied()) {
            return known;
        }
        let reach = (massif.radius * 0.7 / LOOK) as i32;
        let mut spots: Vec<(f32, Vec2)> = (-reach..=reach)
            .flat_map(|z| (-reach..=reach).map(move |x| massif.at + ivec2(x, z).as_vec2() * LOOK))
            .filter_map(|p| {
                let shape = self.shape(p.x, p.y);
                (shape.crag > WORTH && shape.road > ROAD && shape.river > RIVER && shape.height > WATER_LEVEL).then_some((shape.height, p))
            })
            .collect();
        spots.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.x.total_cmp(&b.1.x)));
        let flat = |p: Vec2| {
            let here = self.surface(p.x, p.y);
            (0..8).all(|i| {
                let q = p + Vec2::from_angle(i as f32 * 0.7854) * 2.5;
                (self.surface(q.x, q.y) - here).abs() < 2.0 * VOXEL + 0.2
            })
        };
        let found = spots.into_iter().map(|(_, p)| p).find(|p| flat(*p));
        SUMMITS.with_borrow_mut(|known| known.insert(key, found));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn massifs_are_high_and_most_regions_have_one() {
        let (mut seen, mut crowned, mut regions) = (0, 0, 0);
        for seed in [3, 7, 48213] {
            let land = Terrain { seed };
            for id in (-2..=2).flat_map(|x| (-2..=2).map(move |y| ivec2(x, y))) {
                regions += 1;
                let Some(massif) = land.massif(id) else { continue };
                seen += 1;
                let Some(top) = land.summit(&massif) else { continue };
                crowned += 1;
                let low = (0..16).map(|i| massif.at + Vec2::from_angle(i as f32 * 0.3927) * massif.radius * 1.5).map(|p| land.height(p.x, p.y)).fold(f32::MAX, f32::min);
                assert!(land.height(top.x, top.y) - low > 25.0, "seed {seed}, {id}: the crown is low");
            }
        }
        assert!(seen > regions / 2 && crowned > seen / 2, "{seen} massifs, {crowned} with a crown, in {regions} regions");
    }

    /// Stamina lasts for some 20 m of climbing: no face is higher than that without a ledge.
    #[test]
    fn every_face_has_a_ledge_to_rest_on() {
        for seed in [3, 7, 48213] {
            let land = Terrain { seed };
            for id in (-2..=2).flat_map(|x| (-2..=2).map(move |y| ivec2(x, y))) {
                let Some(massif) = land.massif(id) else { continue };
                for way in 0..16 {
                    let way = Vec2::from_angle(way as f32 * 0.3927);
                    let line: Vec<(f32, f32)> = (0..(massif.radius * 1.3) as i32).map(|i| massif.at + way * i as f32).map(|p| (land.height(p.x, p.y), land.shape(p.x, p.y).crag)).collect();
                    for three in line.windows(3).filter(|three| three[0].1 > 5.0) {
                        assert!((three[0].0 - three[2].0).abs() <= 21.0, "seed {seed}, {id}: a face of {} m", (three[0].0 - three[2].0).abs());
                    }
                }
            }
        }
    }
}
