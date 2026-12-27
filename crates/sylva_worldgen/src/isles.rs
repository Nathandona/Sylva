//! Islands above the sea of clouds that one can stand on: flat crowns of grass, rock that narrows
//! downwards, and here and there an arch of stone between two. They go in chains that step down, so
//! that a glide from one reaches the next. What one stands on and what is drawn both come from
//! `column`, so they cannot disagree.

use crate::flora::{curve, limb};
use crate::noise::{Rng, fbm, hash};
use crate::terrain::{Biome, RegionId, Terrain};
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use crate::woods::{Kind, Placement};
use glam::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// The voxel one stands on, which is also the finest that is drawn.
pub const STEP: f32 = 0.5;
/// How many there are in a region above the clouds, twins at the end of an arch included.
const COUNT: (usize, usize) = (5, 9);
/// Their height above the land around the heart-tree, in metres: the highest of the first chain and
/// of the second, then the lowest of each.
const HIGHEST: (f32, f32) = (52.0, 70.0);
const SECOND: (f32, f32) = (36.0, 54.0);
const LOWEST: (f32, f32) = (12.0, 18.0);
/// Radius of the highest, then of the others: 15 to 45 m across.
const CROWN: (f32, f32) = (13.0, 21.0);
const SMALL: (f32, f32) = (8.0, 16.0);
/// How far from the heart-tree a chain goes round.
const RING: (f32, f32) = (92.0, 128.0);
/// Metres of void between the edges of two that follow each other, at most.
const GAP: (f32, f32) = (12.0, 34.0);
/// A glide gets this far for each metre it falls, with room to spare.
pub const REACH: f32 = 3.2;
/// Room under each above the ground, so that nobody walks or jumps into one.
const CLEAR: f32 = 6.0;
/// Half the width of an arch, and how much its deck humps.
const ARCH_HALF: f32 = 1.6;
const ARCH_HUMP: f32 = 1.0;
/// What stands on a crown and stops whoever walks into it: radius and height.
const TRUNK: (f32, f32) = (0.5, 3.0);
const LAMP: (f32, f32) = (0.35, 1.4);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Isle {
    /// The middle of its crown, or where an arch begins.
    pub at: Vec2,
    pub top: f32,
    /// Of the crown, or half the width of an arch.
    pub radius: f32,
    /// How far down its rock goes.
    pub deep: f32,
    pub seed: u32,
    /// Where an arch ends. `None` for an island.
    pub span: Option<Vec2>,
    /// The chain it belongs to and its place in it, the highest first.
    pub chain: (u8, u8),
    /// Where its pine grows, and where a gourd light stands.
    pub pine: Option<Vec2>,
    pub lamp: Option<Vec2>,
}

impl Isle {
    /// The middle of what it covers, and how far it reaches from there.
    pub fn bounds(&self) -> (Vec2, f32) {
        match self.span {
            Some(end) => ((self.at + end) / 2.0, self.at.distance(end) / 2.0 + self.radius),
            None => (self.at, self.radius * 1.08),
        }
    }

    /// How far the crown reaches in this direction.
    pub fn edge(&self, angle: f32) -> f32 {
        let phase = self.seed as f32 * 1.7;
        self.radius * (0.88 + 0.12 * (angle * 3.0 + phase).sin() + 0.06 * (angle * 7.0 + phase * 2.0).sin())
    }

    /// Bottom and top of the rock under a point, if there is any.
    pub fn column(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let snap = |v: f32| ((v / STEP).floor() + 0.5) * STEP;
        let p = vec2(snap(x), snap(z));
        let (middle, reach) = self.bounds();
        if p.distance_squared(middle) > reach * reach {
            return None;
        }
        let Some(end) = self.span else {
            let gap = p - self.at;
            let q = gap.length() / self.edge(gap.y.atan2(gap.x));
            if q >= 1.0 {
                return None;
            }
            // Rock hangs in tall blocks, so it narrows by steps.
            let block = hash((p.x / 2.0).floor() as i32, self.seed as i32, (p.y / 2.0).floor() as i32);
            let deep = (self.deep * (1.0 - q.powf(1.6)) * (0.65 + 0.35 * block)).max(1.5);
            return Some((self.top - deep, self.top));
        };
        let along = end - self.at;
        let s = (p - self.at).dot(along) / along.length_squared();
        let aside = (p - self.at).perp_dot(along.normalize()).abs();
        if !(0.0..=1.0).contains(&s) || aside > self.radius {
            return None;
        }
        let deck = self.top + ((s * std::f32::consts::PI).sin() * ARCH_HUMP / STEP).round() * STEP;
        Some((deck - 1.0 - 3.0 * (2.0 * s - 1.0).powi(4), deck))
    }

    /// The same with what stands on it.
    pub fn stands(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let (bottom, top) = self.column(x, z)?;
        let here = vec2(x, z);
        let on = |at: Option<Vec2>, (wide, high): (f32, f32)| at.filter(|at| at.distance(here) < wide).map_or(0.0, |_| high);
        Some((bottom, top + on(self.pine, TRUNK).max(on(self.lamp, LAMP))))
    }

    /// Its rock and what hangs from it, in voxels of `voxel` metres.
    pub fn assembly(&self, voxel: f32) -> Assembly {
        let (middle, reach) = self.bounds();
        let corner = ((middle - reach) / voxel).floor() * voxel;
        let side = (reach * 2.0 / voxel).ceil() as i32 + 2;
        let high = self.top + if self.span.is_some() { ARCH_HUMP } else { 0.0 };
        let tall = ((high - self.top + self.deep.max(4.0) + 1.0) / voxel).ceil() as i32;
        let floor = high - tall as f32 * voxel;
        let columns: Vec<Option<(f32, f32)>> = (0..side * side)
            .map(|i| {
                let p = corner + (vec2((i % side) as f32, (i / side) as f32) + 0.5) * voxel;
                self.column(p.x, p.y)
            })
            .collect();
        let salt = self.seed as i32;
        let model = VoxelModel::from_fn(IVec3::new(side, tall, side), |p| {
            let (bottom, top) = columns[(p.z * side + p.x) as usize]?;
            let y = floor + (p.y as f32 + 0.5) * voxel;
            if y > top || y < bottom {
                return None;
            }
            let at = corner + (vec2(p.x as f32, p.z as f32) + 0.5) * voxel;
            let down = top - y;
            let block = hash((at.x * 0.7).floor() as i32, (y * 0.3).floor() as i32 + salt, (at.y * 0.7).floor() as i32);
            Some(match () {
                _ if down < voxel && self.span.is_some() => if block > 0.6 { Mat::RockDark } else { Mat::Rock },
                _ if down < voxel && fbm(at.x * 0.12, at.y * 0.12, salt + 30) > 0.52 => Mat::MossDark,
                _ if down < voxel && fbm(at.x * 0.075, at.y * 0.075, salt + 31) > 0.62 => Mat::Rock,
                _ if down < voxel => Mat::Moss,
                _ if down < 1.2 && block > 0.5 => Mat::MossDark,
                _ if block > 0.62 => Mat::RockDark,
                // Pale bands run through the rock.
                _ if (down * 0.45) as i32 % 4 == 1 => Mat::Path,
                _ => Mat::Rock,
            })
        });
        let mut isle = Assembly::default();
        isle.push(Part::new(model, Vec3::ZERO, vec3(corner.x, floor, corner.y), Quat::IDENTITY, voxel));
        if self.span.is_none() && voxel < 1.5 {
            // Roots hang from the rim and below.
            let mut rng = Rng::new(self.seed + 5300);
            for _ in 0..(self.radius * 1.2) as i32 {
                let angle = rng.angle();
                let way = Vec2::from_angle(angle);
                let from = self.at + way * self.edge(angle) * rng.range(0.45, 0.96);
                let Some((bottom, top)) = self.column(from.x, from.y) else { continue };
                let start = vec3(from.x, (bottom + rng.range(0.3, 1.4)).min(top - 0.6), from.y);
                let end = start + vec3(way.x * rng.range(0.2, 1.4), -rng.range(2.0, 7.0), way.y * rng.range(0.2, 1.4));
                let bend = vec3(way.x, 0.0, way.y) * rng.range(0.4, 1.2);
                limb(&mut isle, &curve(start, end, bend, 4), |t| 0.26 - t * 0.2, voxel * 0.5, 0.0);
            }
        }
        isle
    }

    /// Grass, flowers and the pine that grow on it.
    pub fn plants(&self) -> Vec<Placement> {
        if self.span.is_some() {
            return Vec::new();
        }
        let mut rng = Rng::new(self.seed + 5400);
        let stand = |rng: &mut Rng, kind: Kind, p: Vec2, scale: f32| Placement { kind, variant: rng.index(kind.variants() as usize) as u32, at: vec3(p.x, self.top, p.y), yaw: rng.angle(), scale };
        let mut plants = Vec::new();
        for i in 0..(self.radius * self.radius * 2.2) as i32 {
            let angle = rng.angle();
            let p = self.at + Vec2::from_angle(angle) * self.edge(angle) * 0.95 * rng.unit().sqrt();
            if fbm(p.x * 0.22, p.y * 0.22, 91) > 0.44 {
                let scale = rng.range(0.7, 1.3);
                plants.push(stand(&mut rng, if i % 23 == 0 { Kind::Cloudbloom } else { Kind::Tuft }, p, scale));
            }
        }
        if let Some(at) = self.pine {
            let scale = rng.range(0.9, 1.25);
            plants.push(stand(&mut rng, Kind::Pine, at, scale));
        }
        if let Some(at) = self.lamp {
            plants.push(stand(&mut rng, Kind::Wayside, at, 1.0));
        }
        // A stream leaves some of the wider ones.
        if self.seed % 3 == 0 {
            let angle = rng.angle();
            let way = Vec2::from_angle(angle);
            let at = self.at + way * (self.edge(angle) - 0.6);
            let mut fall = stand(&mut rng, Kind::Fall, at, 1.0);
            fall.yaw = (-way.y).atan2(way.x);
            plants.push(fall);
        }
        plants
    }
}

impl Terrain {
    /// The islands of a region, the highest chain first.
    pub fn isles(&self, id: RegionId) -> Vec<Isle> {
        if self.biome(id) != Biome::CloudSea || id == self.first_tree() {
            return Vec::new();
        }
        let mut rng = Rng::new((hash(id.x, self.seed + 620, id.y) * 16_000_000.0) as u32 + 1);
        let heart = self.heart(id);
        let level = self.swell(heart) + 24.0 + 1.5;
        let ground = |at: Vec2, radius: f32| {
            (0..9).map(|i| if i == 8 { at } else { at + Vec2::from_angle(i as f32 * 0.7854) * radius }).map(|p| self.height(p.x, p.y)).fold(f32::MIN, f32::max)
        };
        // One of them is the twin at the end of the arch.
        let count = COUNT.0 + rng.index(COUNT.1 - COUNT.0 + 1) - 1;
        let chains = if count >= 6 { vec![count.div_ceil(2), count / 2] } else { vec![count] };
        let mut isles: Vec<Isle> = Vec::new();
        let start = rng.angle();
        for (chain, long) in chains.into_iter().enumerate() {
            let mut links: Vec<(Vec2, f32)> = Vec::new();
            let mut gaps: Vec<f32> = Vec::new();
            let highest = if chain == 0 { rng.range(HIGHEST.0, HIGHEST.1) } else { rng.range(SECOND.0, SECOND.1) };
            let lowest = rng.range(LOWEST.0, LOWEST.1);
            let fall = (highest - lowest) / (long - 1) as f32;
            // Looked for again from elsewhere until nothing is in the way.
            for attempt in 0..24 {
                links.clear();
                gaps.clear();
                let ring = rng.range(RING.0, RING.1);
                let turn = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                let mut angle = start + chain as f32 * TAU / 2.0 + attempt as f32 * 0.55;
                for i in 0..long {
                    let radius = if i == 0 { rng.range(CROWN.0, CROWN.1) } else { rng.range(SMALL.0, SMALL.1) };
                    let gap = rng.range(GAP.0, GAP.1).min(fall * 2.6).max(7.0);
                    if let Some((_, last)) = links.last() {
                        angle += turn * (last + radius + gap) / ring;
                        gaps.push(gap);
                    }
                    links.push((heart + Vec2::from_angle(angle) * (ring + rng.range(-3.0, 3.0)), radius));
                }
                let free = links.iter().all(|(at, radius)| isles.iter().all(|other| other.span.is_some() || other.at.distance(*at) > other.radius + radius + 8.0));
                if free {
                    break;
                }
            }
            let mut tops: Vec<f32> = links.iter().enumerate().map(|(i, (at, radius))| (level + highest - fall * i as f32).max(ground(*at, *radius) + CLEAR + 4.0)).map(|top| (top / STEP).ceil() * STEP).collect();
            for i in (0..long - 1).rev() {
                let apart = links[i].0.distance(links[i + 1].0) - links[i].1 - links[i + 1].1;
                tops[i] = tops[i].max(tops[i + 1] + ((apart / REACH).max(5.0) / STEP).ceil() * STEP);
            }
            for (i, ((at, radius), top)) in links.into_iter().zip(tops).enumerate() {
                let deep = (radius * 1.3).min(top - ground(at, radius) - CLEAR).max(2.5);
                let seed = (rng.unit() * 99_999.0) as u32;
                let off = |angle: f32, far: f32| at + Vec2::from_angle(angle) * radius * far;
                let way = rng.angle();
                let pine = (radius > 9.0).then(|| off(way, 0.45));
                let lamp = (chain == 0 && i == 0).then(|| off(way + 2.4, 0.66));
                isles.push(Isle { at, top, radius, deep, seed, span: None, chain: (chain as u8, i as u8), pine, lamp });
            }
        }
        // A twin beside the highest, on the outer side, and the arch between them.
        let first = isles[0];
        let out = (first.at - heart).normalize();
        let radius = rng.range(SMALL.0, SMALL.0 + 3.0);
        for turn in [0.0, 0.7, -0.7, 1.4, -1.4, 2.1, -2.1] {
            let way = Vec2::from_angle(turn).rotate(out);
            let at = first.at + way * (first.radius + radius + rng.range(12.0, 17.0));
            if isles.iter().any(|other| other.at != first.at && other.at.distance(at) < other.radius + radius + 6.0) {
                continue;
            }
            let deep = (radius * 1.3).min(first.top - ground(at, radius) - CLEAR).max(2.5);
            let seed = (rng.unit() * 99_999.0) as u32;
            isles.push(Isle { at, top: first.top, radius, deep, seed, span: None, chain: (2, 0), pine: Some(at + way * radius * 0.4), lamp: None });
            let (from, to) = (first.at + way * first.radius * 0.7, at - way * radius * 0.7);
            isles.push(Isle { at: from, top: first.top, radius: ARCH_HALF, deep: 4.0, seed, span: Some(to), chain: (2, 1), pine: None, lamp: None });
            break;
        }
        isles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regions() -> impl Iterator<Item = (Terrain, RegionId)> {
        (0..20).flat_map(|seed| {
            let land = Terrain { seed };
            [RegionId::new(0, -1), RegionId::new(2, -1), RegionId::new(-2, -2)].into_iter().filter(move |id| land.biome(*id) == Biome::CloudSea).map(move |id| (land, id))
        })
    }

    #[test]
    fn chains_step_down_within_a_glide() {
        for (land, id) in regions() {
            let isles = land.isles(id);
            let ground: Vec<&Isle> = isles.iter().filter(|isle| isle.span.is_none()).collect();
            assert!((COUNT.0..=COUNT.1).contains(&ground.len()), "seed {}, {id}: {}", land.seed, ground.len());
            for pair in isles.windows(2).filter(|pair| pair[0].chain.0 == pair[1].chain.0 && pair[0].chain.0 < 2) {
                let (high, low) = (pair[0], pair[1]);
                let apart = high.at.distance(low.at) - high.radius - low.radius;
                assert!(apart > 0.0 && apart <= (high.top - low.top) * REACH + 0.5, "seed {}, {id}: {apart} m for {} m down", land.seed, high.top - low.top);
            }
        }
    }

    #[test]
    fn nothing_on_the_ground_touches_them() {
        for (land, id) in regions() {
            for isle in land.isles(id) {
                let (middle, reach) = isle.bounds();
                for i in 0..200 {
                    let p = middle + Vec2::from_angle(i as f32 * 2.4) * reach * (i as f32 / 200.0).sqrt();
                    if let Some((bottom, top)) = isle.column(p.x, p.y) {
                        assert!(top > bottom && bottom > land.height(p.x, p.y) + 2.5, "seed {}, {id}: {bottom} over {}", land.seed, land.height(p.x, p.y));
                    }
                }
            }
        }
    }
}
