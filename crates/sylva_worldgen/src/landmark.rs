//! One thing in each region that shows from afar and draws one off the road, with a chest beside
//! it: where it stands, what of it stops a body, and its shape.

use crate::character::Character;
use crate::flora::{self, Detail, around, cloud, curve, limb, place};
use crate::groves::{column, lump, solid};
use crate::noise::{Rng, hash};
use crate::terrain::{CLOUD_LEVEL, RegionId, Terrain, WATER_LEVEL};
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use crate::woods::Solid;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::{cell::RefCell, collections::HashMap, f32::consts::{PI, TAU}};

#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub at: Vec3,
    pub yaw: f32,
    pub character: Character,
}

/// How far from its heart-tree one stands, and from the road, in metres: seen from it, but off it.
const FROM_HEART: (f32, f32) = (80.0, 170.0);
const FROM_ROAD: (f32, f32) = (20.0, 48.0);
/// Nothing grows and nobody waits this close to one.
pub(crate) const CLEAR: f32 = 16.0;

thread_local! {
    /// What was found last. It only saves time: the answer is always the same.
    static KNOWN: RefCell<HashMap<(i32, RegionId), Option<Sight>>> = RefCell::default();
}

impl Sight {
    /// Where each part of it that stops a body stands, seen from above, and how wide.
    pub fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        use Character::*;
        let feet: &[(f32, f32, f32)] = match self.character {
            OldWood => &[(0.0, 0.0, 4.6)],
            BambooValley => &[(0.0, 0.0, 2.6)],
            Lakes => &[(0.0, 0.0, 1.4)],
            GiantRoots => &[(0.0, 0.0, 5.0)],
            Marsh => &[(0.0, 0.0, 2.0), (6.0, 2.5, 0.8)],
            Ruins => &[(0.0, 0.0, 4.6)],
            WindyIsles => &[(0.0, 0.0, 2.0)],
            StoneArches => &[(-11.0, 0.0, 2.2), (11.0, 0.0, 2.2), (-3.0, 0.0, 1.8)],
            DrownedTemple => &[(-4.0, -4.0, 1.0), (4.0, -4.0, 1.0), (-4.0, 4.0, 1.0), (4.0, 4.0, 1.0)],
            WhiteFields => &[(0.0, 0.0, 1.8)],
            Mesas => &[(0.0, 0.0, 4.2)],
            DeepGorge => &[(0.0, 0.0, 5.0)],
            SaltFlats => &[(-6.5, 0.0, 2.2), (6.5, 0.0, 2.2), (-3.5, 0.0, 1.8), (3.5, 0.0, 1.8)],
            Pillars => &[(0.0, 0.0, 3.4)],
            Oasis => &[(0.0, 0.0, 3.6)],
            Caps => &[(0.0, 0.0, 2.6)],
            Pools => &[(0.0, 0.0, 1.8), (7.0, 0.0, 1.0)],
            Coral => &[(0.0, 0.0, 3.6)],
        };
        let turn = Vec2::new(self.yaw.cos(), -self.yaw.sin());
        let at = self.at.xz();
        feet.iter().map(move |(x, z, wide)| Solid::round(at + turn * *x - turn.perp() * *z, *wide))
    }
}

impl Terrain {
    /// The landmark of a region. None in that of the First Tree, which is one.
    pub fn landmark(&self, id: RegionId) -> Option<Sight> {
        let key = (self.seed, id);
        if let Some(known) = KNOWN.with_borrow(|known| known.get(&key).copied()) {
            return known;
        }
        let found = self.character(id).and_then(|character| self.look_for(id, character));
        KNOWN.with_borrow_mut(|known| {
            if known.len() > 4096 {
                known.clear();
            }
            known.insert(key, found);
        });
        found
    }

    fn look_for(&self, id: RegionId, character: Character) -> Option<Sight> {
        let heart = self.heart(id);
        let mut rng = Rng::new((hash(id.x, self.seed + 920, id.y) * 16_000_000.0) as u32 + 1);
        // Roads, to stand beside.
        let roads = self.along_roads(id, 8.0);
        for attempt in 0..600 {
            let p = if attempt < 400 && !roads.is_empty() {
                roads[rng.index(roads.len())].0 + around(rng.angle()).xz() * rng.range(FROM_ROAD.0, FROM_ROAD.1)
            } else {
                heart + around(rng.angle()).xz() * rng.range(FROM_HEART.0, FROM_HEART.1)
            };
            let from_heart = p.distance(heart);
            if !(FROM_HEART.0..FROM_HEART.1).contains(&from_heart) || self.region(p) != id || p.distance(crate::terrain::CENTRE) < 130.0 {
                continue;
            }
            // In a deep gorge it stands where the walls open, or nobody would get to it.
            if character == Character::DeepGorge && attempt < 500 && self.pass(p) < 0.9 {
                continue;
            }
            let shape = self.shape(p.x, p.y);
            let high = shape.clouds < 0.5 || shape.height > CLOUD_LEVEL + 1.0;
            if shape.road < FROM_ROAD.0 || shape.road > FROM_ROAD.1 + 15.0 && attempt < 400 || shape.river < 9.0 || shape.crag > 0.5 || !high || shape.height < WATER_LEVEL - 0.4 || self.on_massif(p, 10.0) {
                continue;
            }
            // Flat enough around for it, and for the way to it.
            let level = (0..16).all(|i| {
                let q = p + Vec2::from_angle(i as f32 * TAU / 8.0) * if i < 8 { 5.0 } else { 9.0 };
                let other = self.height(q.x, q.y);
                (other - shape.height).abs() < if attempt < 500 { 2.0 } else { 5.0 } && (shape.clouds < 0.5 || other > CLOUD_LEVEL)
            });
            // And the way to it from the closest road is a walk.
            if level && (attempt >= 550 || self.walks_to(&roads, p)) {
                let back = heart - p;
                return Some(Sight { at: vec3(p.x, self.surface(p.x, p.y), p.y), yaw: back.x.atan2(back.y) + rng.range(-0.5, 0.5), character });
            }
        }
        None
    }

    /// Whether one walks straight from the closest of these places to a point.
    fn walks_to(&self, roads: &[(Vec2, f32)], to: Vec2) -> bool {
        let Some((from, _)) = roads.iter().min_by(|a, b| a.0.distance_squared(to).total_cmp(&b.0.distance_squared(to))) else { return false };
        let steps = (from.distance(to) / 0.75).ceil() as i32;
        let mut feet = self.surface(from.x, from.y);
        (1..=steps).all(|i| {
            let p = from.lerp(to, i as f32 / steps as f32);
            let ground = self.surface(p.x, p.y);
            let fits = (ground - feet).abs() <= 1.0 && ground > WATER_LEVEL - 1.0;
            feet = ground;
            fits
        })
    }

    /// Whether this is within so many metres of the landmark of its region.
    pub(crate) fn near_landmark(&self, p: Vec2, wide: f32) -> bool {
        self.landmark(self.region(p)).is_some_and(|sight| sight.at.xz().distance(p) < wide)
    }
}

/// A round of stone or leaves: everything inside `keep`, which answers for places given from the
/// middle of its foot.
fn round(at: Vec3, wide: f32, tall: f32, voxel: f32, keep: impl Fn(Vec3) -> Option<Mat>) -> Part {
    solid(at, vec3(wide * 2.0, tall, wide * 2.0), voxel, Quat::IDENTITY, keep)
}

/// A roof of tiles, with eaves that turn up, `wide` metres each way from the middle.
fn eaves(at: Vec3, wide: f32, rise: f32, voxel: f32, tiles: Mat, edge: Mat) -> Part {
    round(at, wide, rise + 1.2, voxel, move |p| {
        let (u, v) = (p.x.abs() / wide, p.z.abs() / wide);
        let out = u.max(v);
        let slope = (1.0 - out).max(0.0).powf(1.5) * rise + (u * v).powi(3) * 1.0;
        (out <= 1.0 && p.y < slope + voxel && p.y > slope - voxel.max(0.45)).then_some(if out > 0.86 { edge } else { tiles })
    })
}

/// The shape of the landmark of a character. `detail` as for trees: near, or far away.
pub fn shape(character: Character, detail: Detail) -> Assembly {
    use Character::*;
    let afar = detail.bark > 0.2;
    // Voxels of stone, up close and from far.
    let v = if afar { 0.9 } else { 0.3 };
    let fine = if afar { 0.8 } else { 0.22 };
    let mut out = Assembly::default();
    let mut rng = Rng::new(character as u32 * 977 + 5);
    let leaf = Detail { leaf: if afar { 1.2 } else { 0.42 }, ..detail };
    let crown = |out: &mut Assembly, rng: &mut Rng, at: Vec3, wide: f32| {
        let pad = cloud(rng, wide, leaf, 0.1);
        out.push(place(pad, at, rng, 0.1));
    };
    match character {
        // A tower of karst with old pines on its head.
        OldWood => {
            out.push(column(Vec3::Y * -1.0, 34.0, v * 1.4, 1, 0.02, |t| 4.6 - t * 2.0 + (t * 9.0).sin() * 0.7));
            out.push(column(vec3(3.8, -1.0, 1.5), 16.0, v * 1.4, 2, -0.08, |t| 2.4 - t * 1.2));
            for (at, wide) in [(vec3(0.0, 32.6, 0.0), 5.0), (vec3(3.5, 26.0, -1.0), 3.0), (vec3(-3.0, 19.0, 2.0), 2.6), (vec3(5.0, 15.0, 1.8), 2.2)] {
                crown(&mut out, &mut rng, at, wide);
            }
        }
        // A stone lantern as tall as the bamboo and half again.
        BambooValley => {
            out.push(column(Vec3::Y * -1.0, 15.0, v, 3, 0.0, |t| if t < 0.12 { 2.8 } else { 1.4 - t * 0.3 }));
            out.push(round(Vec3::Y * 14.0, 3.4, 1.2, v, |p| (p.x.abs().max(p.z.abs()) < 3.2 - (0.6 - p.y).abs()).then_some(if p.y > 0.8 { Mat::Moss } else { Mat::RockDark })));
            out.push(round(Vec3::Y * 15.2, 2.4, 3.4, fine * 1.3, |p| {
                let q = vec2(p.x, p.z).abs();
                if q.max_element() > 2.1 {
                    return None;
                }
                let post = q.min_element() > 1.35;
                let shell = q.max_element() > 1.55;
                (shell || p.y < 0.4).then_some(if post || p.y < 0.5 || p.y > 2.8 { Mat::Rock } else { Mat::Glow })
            }));
            out.push(eaves(Vec3::Y * 18.6, 4.8, 3.4, v, Mat::RockDark, Mat::Moss));
            out.push(round(Vec3::Y * 21.6, 0.9, 2.4, fine, |p| (vec3(p.x, p.y - 1.0 - (p.y - 1.0).max(0.0) * 0.4, p.z).length() < 0.8 || p.x.hypot(p.z) < 0.22).then_some(Mat::Rock)));
        }
        // One lotus as high as a tree over the water, and two of its leaves.
        Lakes => {
            let top = vec3(1.6, 15.0, 0.0);
            limb(&mut out, &curve(Vec3::Y * -1.5, top, vec3(-2.2, 0.0, 0.0), 10), |t| 0.95 - t * 0.35, v * 0.8, 0.0);
            for (i, part) in out.parts.iter_mut().enumerate() {
                // A green stem, not wood.
                part.model = VoxelModel::from_fn(part.model.size, |p| (part.model.get(p) != 0).then_some(if (i + p.x as usize) % 3 == 0 { Mat::LeafMid } else { Mat::Bamboo }));
            }
            for (ring, (count, long, lift)) in [(9, 8.5, 0.3), (8, 7.4, 0.68), (6, 6.2, 1.05)].into_iter().enumerate() {
                for i in 0..count {
                    let turn = i as f32 / count as f32 * TAU + ring as f32 * 0.4;
                    let across = long * 0.3;
                    let petal = solid(Vec3::ZERO, vec3(long, 0.8 + long * 0.22, across * 2.0), v * 0.8, Quat::IDENTITY, |p| {
                        let t = (p.x + long / 2.0) / long;
                        let half = (t * PI).sin().max(0.0).powf(0.7) * across * (1.0 - t * 0.35);
                        let curl = t * t * long * 0.22 + (p.z / across).powi(2) * 0.8;
                        (p.z.abs() <= half + 0.1 && (p.y - curl).abs() < v * 0.75).then_some(if t > 0.72 { Mat::Petal } else if t > 0.3 && p.z.abs() > half * 0.45 { Mat::Petal } else { Mat::Flower })
                    });
                    let mut petal = petal;
                    let rotation = Quat::from_rotation_y(turn) * Quat::from_rotation_z(lift);
                    petal.transform = glam::Affine3A::from_rotation_translation(rotation, top) * glam::Affine3A::from_translation(vec3(long / 2.0, 0.0, 0.0)) * petal.transform;
                    out.push(petal.swaying(0.04));
                }
            }
            out.push(round(top, 2.0, 2.2, v * 0.8, |p| (p.x.hypot(p.z) < 1.0 + p.y * 0.4).then_some(if p.y > 1.7 && lump(p, 0.5, 8) > 0.5 { Mat::Ochre } else { Mat::Sprout })));
            for (at, wide, high) in [(vec3(-6.5, 0.0, 3.0), 4.2, 5.0), (vec3(5.0, 0.0, -6.0), 3.4, 3.2)] {
                limb(&mut out, &curve(Vec3::Y * -1.0, at + Vec3::Y * high, Vec3::ZERO, 4), |_| 0.22, v * 0.7, 0.0);
                out.push(round(at + Vec3::Y * high, wide, wide * 0.45, v, |p| {
                    let r = p.x.hypot(p.z) / wide;
                    let cup = r * r * wide * 0.34;
                    (r < 1.0 && (p.y - cup).abs() < v * 0.8).then_some(if r > 0.85 { Mat::LeafLight } else if (p.z.atan2(p.x) * 7.0).sin() > 0.9 { Mat::Moss } else { Mat::LeafMid })
                }));
            }
        }
        // What is left of the oldest tree of all: a broken trunk with a hole through it.
        GiantRoots => {
            let tall = 38.0;
            out.push(round(Vec3::Y * -1.0, 7.0, tall, v * 1.3, |p| {
                let angle = p.z.atan2(p.x);
                let t = p.y / tall;
                let r = 5.2 * (1.0 - t * 0.35) + (1.0 - (p.y / 6.0).min(1.0)) * 1.6 + (angle * 7.0 + t * 3.0).sin() * 0.45;
                let top = tall - 9.0 + (angle * 3.0).sin() * 5.0 + (angle * 7.0 + 1.0).sin() * 2.6;
                let hole = vec2(p.x, p.y - 20.0).length() < 3.0;
                let out = p.x.hypot(p.z);
                if out > r || out < r - 1.8 && p.y > 4.0 || p.y > top || hole {
                    return None;
                }
                Some(if lump(p, 1.3, 4) > 0.74 || p.y > top - 0.8 { Mat::Moss } else if (angle * 16.0).sin() > 0.55 { Mat::BarkDark } else { Mat::Bark })
            }));
            for i in 0..6 {
                let way = around(i as f32 * 1.1);
                limb(&mut out, &curve(way * 4.0 + Vec3::Y * 6.0, way * 12.0 - Vec3::Y, Vec3::Y * 1.5, 7), |t| 1.3 - t * 0.7, v, 0.8);
            }
            for (at, wide) in [(vec3(-6.0, 27.0, 2.0), 4.0), (vec3(4.0, 33.0, -3.0), 3.6), (vec3(6.0, 17.0, 4.0), 2.6)] {
                limb(&mut out, &curve(at * vec3(0.4, 0.85, 0.4), at, Vec3::Y * 1.0, 4), |_| 0.5, v, 0.3);
                crown(&mut out, &mut rng, at, wide);
            }
        }
        // A mushroom taller than the dead trees, with smaller ones at its foot.
        Marsh => {
            for (foot, tall, wide, lean) in [(Vec3::ZERO, 20.0, 9.0, 0.05), (vec3(6.0, 0.0, 2.5), 9.0, 4.0, -0.18), (vec3(-4.5, 0.0, -3.5), 5.0, 2.4, 0.2)] {
                out.push(column(foot - Vec3::Y, tall + 1.0, fine * 1.4, 5, lean, |t| wide * (0.2 - t * 0.08)));
                let at = foot + vec3(-lean * tall, tall - 0.6, 0.0);
                out.push(round(at, wide, wide * 0.62, v, |p| {
                    let q = vec3(p.x / wide, p.y / (wide * 0.58), p.z / wide);
                    let under = p.y < v * 1.5;
                    let gill = under && (p.z.atan2(p.x) * 18.0).sin() > 0.0;
                    (q.length() < 1.0).then_some(if gill { Mat::Rock } else if under { Mat::Flower } else if lump(p, wide * 0.17, 11) > 0.8 { Mat::Flower } else { Mat::Petal })
                }));
            }
        }
        // The stump of a tower: storeys of stone, their eaves half gone, a tree come up through.
        Ruins => {
            let mut y = -1.0;
            for (floor, (wide, high)) in [(4.4, 8.0), (3.7, 6.5), (3.0, 5.5), (2.4, 4.0)].into_iter().enumerate() {
                out.push(round(Vec3::Y * y, wide, high, v, |p| {
                    let q = vec2(p.x, p.z).abs();
                    let door = q.min_element() < wide * 0.24 && p.y > high * 0.18 && p.y < high * 0.68 - (q.min_element() / wide * 4.0).powi(2);
                    let broken = floor == 3 && p.y > 1.0 + (p.x * 0.9).sin() + p.z * 0.6;
                    let out = q.max_element();
                    if out > wide || out < wide - 0.9 || door || broken {
                        return None;
                    }
                    Some(if lump(p, 1.1, 12) > 0.82 { Mat::MossDark } else if p.y % 1.2 < v * 0.6 || out > wide - 0.3 && q.min_element() > wide - 0.55 { Mat::RockDark } else { Mat::Rock })
                }));
                y += high;
                if floor < 3 {
                    let mut roof = eaves(Vec3::Y * (y - 0.4), wide + 1.6, 1.4, v, Mat::LeafDark, Mat::Moss);
                    // A corner of it fell.
                    roof.model = VoxelModel::from_fn(roof.model.size, |p| {
                        let corner = if floor % 2 == 0 { (p.x + p.z) as f32 } else { (roof.model.size.x - p.x + p.z) as f32 };
                        let gone = corner < roof.model.size.x as f32 * 0.55 || hash(p.x / 3, floor as i32, p.z / 3) > 0.86;
                        let mat = roof.model.get(p);
                        (mat != 0 && !gone).then(|| Mat::ALL[mat as usize - 1])
                    });
                    out.push(roof);
                }
            }
            limb(&mut out, &curve(vec3(0.5, y - 9.0, 0.0), vec3(-1.5, y + 5.0, 1.0), vec3(1.5, 0.0, 0.0), 6), |t| 0.8 - t * 0.5, v, 0.2);
            for (at, wide) in [(vec3(-1.5, y + 5.0, 1.0), 4.4), (vec3(2.6, y + 1.0, -1.0), 2.6)] {
                crown(&mut out, &mut rng, at, wide);
            }
        }
        // A mast with long banners that the wind takes all one way.
        WindyIsles => {
            out.push(column(Vec3::Y * -1.0, 5.0, v, 13, 0.0, |t| 2.4 - t * 1.4));
            out.push(column(Vec3::ZERO, 32.0, fine, 14, 0.0, |t| 0.5 - t * 0.2));
            for (i, (y, long, mat)) in [(30.5, 13.0, Mat::ClothLight), (25.0, 10.0, Mat::Flower), (19.5, 11.0, Mat::Ochre), (14.5, 7.5, Mat::ClothLight)].into_iter().enumerate() {
                out.push(solid(vec3(long / 2.0 + 0.2, y - 3.4, 0.0), vec3(long, 4.4, 0.4), fine * 1.2, Quat::IDENTITY, |p| {
                    let t = (p.x + long / 2.0) / long;
                    let wave = (t * 8.0 + i as f32 * 2.0).sin() * 0.45 * t;
                    let from = 2.6 - t * 2.0 + wave;
                    let wide = 1.7 * (1.0 - t * 0.55);
                    (p.y > from && p.y < from + wide).then_some(if (p.y - from) < 0.35 { Mat::CinnabarDark } else { mat })
                }).swaying(0.3));
            }
            out.push(round(Vec3::Y * 31.6, 0.9, 1.8, fine, |p| (vec3(p.x, p.y - 0.9, p.z).length() < 0.85).then_some(Mat::Ochre)));
        }
        // Two arches, one inside the reach of the other.
        StoneArches => {
            for (middle, span, high, deep) in [(0.0, 11.0, 28.0, 1.8), (4.0, 7.0, 15.0, 1.2)] {
                out.push(solid(vec3(middle, -1.0, 0.0), vec3(span * 2.0 + 6.0, high + 5.0, deep * 2.0 + 1.0), v * 1.3, Quat::IDENTITY, |p| {
                    let y = p.y - 1.0;
                    let off = (vec2(p.x / span, y / high).length() - 1.0) * span.min(high);
                    let low = 1.0 - (y / high).clamp(0.0, 1.0);
                    let thick = 1.3 + low * 1.4 + (lump(p, 1.6, 15) - 0.5) * 1.1;
                    (off.abs() < thick && p.z.abs() < deep * (0.7 + low * 0.5)).then_some(if off > thick - v * 1.6 && y > high * 0.55 { Mat::Moss } else if lump(p * vec3(1.0, 2.6, 1.0), 1.2, 16) > 0.68 { Mat::RockDark } else { Mat::Rock })
                }));
            }
            crown(&mut out, &mut rng, vec3(0.0, 29.5, 0.0), 3.2);
        }
        // Three roofs, one over the other, on pillars that stand out of everything.
        DrownedTemple => {
            for x in [-4.0, 4.0] {
                for z in [-4.0, 4.0] {
                    out.push(column(vec3(x, -1.0, z), 9.0, v, 17, 0.0, |_| 0.75));
                }
            }
            out.push(eaves(Vec3::Y * 7.4, 8.5, 3.8, v, Mat::LeafDark, Mat::Ochre));
            out.push(round(Vec3::Y * 9.0, 3.2, 8.0, v, |p| (p.x.abs().max(p.z.abs()) < 3.0 && p.x.abs().max(p.z.abs()) > 2.2 || p.y < 0.5).then_some(if p.x.abs().min(p.z.abs()) < 0.7 && p.y > 3.0 && p.y < 6.0 { Mat::Ink } else { Mat::Rock })));
            out.push(eaves(Vec3::Y * 16.0, 6.4, 3.2, v, Mat::LeafMid, Mat::Ochre));
            out.push(round(Vec3::Y * 18.0, 2.2, 6.0, v, |p| (p.x.abs().max(p.z.abs()) < 2.0).then_some(Mat::Rock)));
            out.push(eaves(Vec3::Y * 23.4, 4.8, 3.6, v, Mat::LeafDark, Mat::Ochre));
            out.push(column(Vec3::Y * 26.0, 5.0, fine, 18, 0.0, |t| 0.6 - t * 0.45));
        }
        // One tree alone in the fields, white all over.
        WhiteFields => {
            let lean = Vec3::X * 2.0;
            limb(&mut out, &curve(Vec3::Y * -0.8, Vec3::Y * 17.0 + lean, -lean * 0.8, 9), |t| 1.7 - t * 1.1, v * 0.8, 0.15);
            let mut blossom = |out: &mut Assembly, at: Vec3, wide: f32| {
                let mut pad = cloud(&mut rng, wide, leaf, 0.0);
                pad.model = VoxelModel::from_fn(pad.model.size, |p| (pad.model.get(p) != 0).then_some(if p.y * 3 < pad.model.size.y { Mat::Petal } else { Mat::Flower }));
                out.push(place(pad, at, &mut rng, 0.1));
            };
            for i in 0..8 {
                let way = around(i as f32 * 2.4);
                let from = Vec3::Y * (8.0 + i as f32);
                let to = from + way * (10.0 - i as f32 * 0.6) + Vec3::Y * 3.5;
                limb(&mut out, &curve(from, to, Vec3::Y * 1.0, 4), |t| 0.55 - t * 0.35, v * 0.8, 0.0);
                blossom(&mut out, to, 4.4 - i as f32 * 0.2);
            }
            blossom(&mut out, Vec3::Y * 18.5 + lean, 5.0);
        }
        // Stones that balance on one another, higher than sense.
        Mesas => {
            let mut y = -1.0;
            for (i, (wide, high)) in [(4.4, 9.0), (2.6, 5.0), (4.8, 4.5), (2.0, 5.5), (3.8, 3.5), (1.6, 3.0), (2.6, 2.6)].into_iter().enumerate() {
                let off = vec3((i as f32 * 2.2).sin() * 0.9, y, (i as f32 * 1.4).cos() * 0.6);
                out.push(column(off, high + 0.2, v * 1.3, i as i32 + 20, 0.0, |t| wide * (0.82 + (t * PI).sin() * 0.22)));
                y += high;
            }
        }
        // A cliff of its own, with water that falls from its head.
        DeepGorge => {
            out.push(column(Vec3::Y * -1.0, 30.0, v * 1.4, 30, 0.0, |t| 5.0 - t * 1.0 + (t * 14.0).sin() * 0.4));
            out.push(column(vec3(-4.5, -1.0, -1.5), 19.0, v * 1.4, 31, 0.03, |t| 3.0 - t * 1.2));
            out.push(solid(vec3(0.0, 0.0, 4.6), vec3(2.6, 29.0, 1.2), fine * 1.5, Quat::from_rotation_x(-0.035), |p| {
                let wide = 1.25 - p.y / 29.0 * 0.6;
                (p.x.abs() < wide && (p.z + (p.y * 0.7).sin() * 0.2).abs() < 0.4).then_some(if lump(p * vec3(2.0, 0.25, 1.0), 0.7, 32) > 0.55 { Mat::Flower } else { Mat::Water })
            }));
            out.push(round(vec3(0.0, -0.4, 5.6), 4.0, 0.8, v, |p| (p.x.hypot(p.z) < 3.8).then_some(if p.x.hypot(p.z) > 3.1 { Mat::Rock } else { Mat::Water })));
            crown(&mut out, &mut rng, vec3(0.5, 30.5, -0.5), 3.6);
        }
        // A wall of pale stone with a round eye through it, cut by the wind.
        SaltFlats => {
            out.push(solid(Vec3::Y * -1.0, vec3(19.0, 27.0, 4.6), v * 1.2, Quat::IDENTITY, |p| {
                let y = p.y - 1.0;
                let top = 25.0 - (p.x / 9.0).powi(4) * 11.0 + (p.x * 0.7).sin() * 1.3;
                let eye = vec2(p.x, (y - 14.0) * 0.95).length() < 5.4;
                let thin = 2.2 - (y / 27.0) * 1.2 + (lump(p, 1.5, 40) - 0.5) * 0.9;
                let waist = 8.6 + ((y * 0.33).cos()) * 0.9;
                (y < top && !eye && p.x.abs() < waist && p.z.abs() < thin).then_some(if (y * 0.8) as i32 % 4 == 0 { Mat::Ochre } else if lump(p * vec3(1.0, 3.0, 1.0), 1.3, 41) > 0.7 { Mat::RockDark } else { Mat::Rock })
            }));
        }
        // The king of the pillars, with a great stone on its head.
        Pillars => {
            let bands = |p: Vec3, salt: i32| [Mat::Rock, Mat::Rock, Mat::Path, Mat::RockDark, Mat::Ochre, Mat::Earth][(hash((p.y / 1.8) as i32, salt, 2) * 6.0) as usize % 6];
            out.push(round(Vec3::Y * -1.0, 4.2, 38.0, v * 1.4, |p| {
                let r = (3.6 - p.y / 38.0 * 1.9) * (0.85 + hash((p.y / 1.8) as i32, 50, 1) * 0.35);
                (p.x.hypot(p.z) < r * (0.9 + lump(p, 1.5, 51) * 0.2)).then_some(bands(p, 52))
            }));
            out.push(round(Vec3::Y * 36.0, 5.6, 7.0, v * 1.4, |p| (vec3(p.x / 5.2, (p.y - 3.3) / 3.4, p.z / 4.4).length() < 1.0 + (lump(p, 1.4, 53) - 0.5) * 0.2).then_some(if p.y > 5.4 { Mat::RockDark } else { bands(p, 54) })));
            for (x, z, high) in [(5.5, 2.0, 17.0), (-5.0, -3.0, 23.0)] {
                out.push(round(vec3(x, -1.0, z), 2.2, high, v * 1.4, |p| (p.x.hypot(p.z) < 2.0 - p.y / high * 0.9).then_some(bands(p, 55))));
            }
        }
        // Great palms on a mound of stone, far above the green.
        Oasis => {
            out.push(column(Vec3::Y * -1.0, 6.0, v, 60, 0.0, |t| 4.4 - t * 2.6));
            for (i, (at, high)) in [(vec3(0.0, 4.0, 0.0), 2.6), (vec3(2.2, 2.0, 1.2), 1.8), (vec3(-2.0, 2.5, -1.0), 2.1)].into_iter().enumerate() {
                let palm = crate::groves::shape(crate::Kind::Palm, i as u32, if afar { flora::DISTANT } else { flora::MIDDLE });
                out.parts.extend(palm.transformed(glam::Affine3A::from_scale_rotation_translation(Vec3::splat(high), Quat::from_rotation_y(i as f32 * 2.1), at)));
            }
        }
        Caps | Pools | Coral => out = crate::fungi::landmark(character, detail),
    }
    out
}
