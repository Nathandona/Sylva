//! What grows in the mushroom hollow: great caps wide as a house that can be climbed and stood on,
//! parasols with glowing gills, coral terraces of shelf fungus, dead roots that hang and small lights
//! on the ground. Also where the great ones stand, and the landmarks of its three kinds of region.
//! What glows is made of the materials that shine by themselves: no light is lit for any of it.

use crate::character::Character;
use crate::flora::{Detail, curve, limb};
use crate::noise::{Rng, hash, value};
use crate::terrain::{Shape, Terrain, VOXEL, WATER_LEVEL};
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use crate::woods::{Kind, Placement, Solid, TILE, cells};
use glam::{IVec2, IVec3, Quat, Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// The great caps, by variant: radius, height of the top, height of the underside and radius of the
/// stem, in metres. Variants 4 and 5 are steps that lead up to the others: each is climbed from the
/// one below it, and the lowest from the ground.
const CAPS: [(f32, f32, f32, f32); 6] = [
    (6.2, 8.25, 6.5, 1.1),
    (5.4, 8.25, 6.5, 0.95),
    (7.0, 8.25, 6.5, 1.25),
    (5.8, 8.0, 6.25, 1.0),
    (3.4, 5.5, 3.7, 0.7),
    (2.8, 2.75, 0.8, 0.9),
];
/// The first of the caps that are steps.
const MIDDLE_STEP: u32 = 4;
const LOW_STEP: u32 = 5;
/// How far the rim of a cap lies under its middle, in voxels of the ground, and how much two caps
/// that follow each other overlap.
const DOME: f32 = 3.0;
const OVERLAP: f32 = 1.2;
/// Side of the grid of great caps, and the share of its squares that hold one, by character.
const SPACING: f32 = TILE;
const SHARE: (f32, f32, f32) = (0.92, 0.3, 0.16);

/// A great cap that stands somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cap {
    pub at: Vec2,
    pub ground: f32,
    pub variant: u32,
}

impl Cap {
    pub fn of(plant: &Placement) -> Option<Self> {
        (plant.kind == Kind::Shroom).then(|| Self { at: plant.at.xz(), ground: plant.at.y, variant: plant.variant })
    }

    pub fn radius(&self) -> f32 {
        CAPS[self.variant as usize].0
    }

    /// The top of its middle.
    pub fn top(&self) -> f32 {
        self.ground + CAPS[self.variant as usize].1
    }

    /// Bottom and top of the cap over a point, if it is over it. The drawing asks the same.
    pub fn column(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let snap = |v: f32| ((v / VOXEL).floor() + 0.5) * VOXEL;
        let (top, under) = dome(self.variant, vec2(snap(x), snap(z)) - self.at)?;
        Some((self.ground + under, self.ground + top))
    }

    /// The stem stops what walks on the ground, but not what stands on the cap.
    pub fn stem(&self) -> Solid {
        let (_, _, under, stem) = CAPS[self.variant as usize];
        Solid { top: self.ground + under, ..Solid::round(self.at, stem) }
    }
}

/// Top and underside of a cap over a point, from its middle, above its foot.
fn dome(variant: u32, p: Vec2) -> Option<(f32, f32)> {
    let (radius, top, under, _) = CAPS[variant as usize];
    let angle = p.y.atan2(p.x);
    let q = p.length() / (radius * (0.95 + 0.05 * (angle * 5.0 + variant as f32).sin()));
    (q < 1.0).then(|| (top - (q * q * DOME).floor() * VOXEL, under))
}

/// How much larger the voxels are at this detail.
fn coarse(detail: Detail) -> f32 {
    detail.bark / 0.14
}

/// One colour of gill light for each variant.
fn shine(variant: u32) -> Mat {
    [Mat::Ice, Mat::Sprout, Mat::Ice, Mat::Gale][variant as usize % 4]
}

/// A box of voxels around a middle line, asked in metres from the middle of its foot.
fn block(at: Vec3, size: Vec3, voxel: f32, f: impl Fn(Vec3) -> Option<Mat>) -> Part {
    let count = (size / voxel).ceil().as_ivec3().max(IVec3::ONE);
    let pivot = vec3(count.x as f32 / 2.0, 0.0, count.z as f32 / 2.0);
    let model = VoxelModel::from_fn(count, |p| f((p.as_vec3() + 0.5 - pivot) * voxel));
    Part::new(model, pivot, at, Quat::IDENTITY, voxel)
}

/// A thick pale stem, fluted, with a skirt of moss at its foot.
fn stem(out: &mut Assembly, radius: f32, high: f32, voxel: f32, salt: i32) {
    out.push(block(Vec3::Y * -1.0, vec3(radius * 3.0, high + 1.0, radius * 3.0), voxel, |p| {
        let t = ((p.y - 1.0) / high).clamp(0.0, 1.0);
        let flute = 1.0 + 0.1 * (p.z.atan2(p.x) * 7.0 + p.y * 0.3).sin();
        let r = radius * (1.0 + (1.0 - t * 5.0).max(0.0) * 0.4 - (t * PI).sin() * 0.16) * flute;
        (p.x.hypot(p.z) < r).then(|| match () {
            _ if t < 0.16 && hash((p.x * 3.0) as i32, (p.y * 3.0) as i32 + salt, (p.z * 3.0) as i32) > t * 5.0 => Mat::Moss,
            _ if (p.z.atan2(p.x) * 7.0 + p.y * 0.3).sin() < -0.6 => Mat::Rock,
            _ => Mat::Bark,
        })
    }));
}

/// A great cap: dark teal above with pale scales, and under it gills that shine in rays.
fn great_cap(variant: u32, detail: Detail) -> Assembly {
    let (radius, top, under, thick) = CAPS[variant as usize];
    let voxel = VOXEL * coarse(detail).clamp(1.0, 6.0);
    let mut out = Assembly::default();
    stem(&mut out, thick, under + 0.5, (voxel * 0.8).max(0.2), variant as i32);
    let salt = variant as i32 * 31;
    let light = shine(variant);
    out.push(block(Vec3::Y * under, vec3(radius * 2.2, top - under, radius * 2.2), voxel, |p| {
        let (high, _) = dome(variant, p.xz())?;
        let y = under + p.y;
        if y > high {
            return None;
        }
        let q = p.xz().length() / radius;
        if y < under + voxel {
            // The gills, in rays from the stem.
            let ray = (p.z.atan2(p.x) * 26.0 / TAU * 2.0).floor() as i32;
            return Some(if q > 0.9 { Mat::LeafDark } else if ray % 3 == 0 && q > 0.2 { light } else if ray % 3 == 1 { Mat::Flower } else { Mat::Rock });
        }
        let scale = hash((p.x * 1.6).floor() as i32 + salt, 2, (p.z * 1.6).floor() as i32);
        Some(match () {
            _ if y > high - voxel && scale > 0.86 && q < 0.82 => if scale > 0.93 { Mat::Flower } else { light },
            _ if q > 0.9 => Mat::LeafLight,
            _ if y > high - voxel && hash((p.x * 0.7).floor() as i32, salt, (p.z * 0.7).floor() as i32) > 0.55 => Mat::LeafDark,
            _ => Mat::LeafMid,
        })
    }));
    // Drops of light that hang from the rim.
    if coarse(detail) < 3.0 && under > 2.0 {
        let mut rng = Rng::new(variant + 5100);
        for i in 0..18 {
            let way = Vec2::from_angle(i as f32 / 18.0 * TAU + rng.range(-0.1, 0.1));
            let at = way * radius * rng.range(0.8, 0.9);
            let long = rng.range(0.6, 2.2);
            let tip = i % 3 != 2;
            out.push(block(vec3(at.x, under - long, at.y), vec3(0.22, long, 0.22), 0.11 * coarse(detail).min(2.0), |q| {
                if q.y < 0.24 && tip {
                    Some(light)
                } else {
                    (q.x.abs() < 0.06 && q.z.abs() < 0.06).then_some(Mat::LeafLight)
                }
            }).swaying(0.05));
        }
    }
    out
}

/// A tall parasol on a bent stem, its gills glowing from below.
fn parasol(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 5200);
    let mut out = Assembly::default();
    let count = 1 + (seed % 3 == 0) as u32;
    for i in 0..=count {
        let height = rng.range(4.5, 8.5) * (1.0 - i as f32 * 0.28);
        let lean = Vec2::from_angle(rng.angle()) * rng.range(0.4, 1.6);
        let foot = Vec2::from_angle(i as f32 * 2.4) * (i as f32 * 0.55);
        let base = vec3(foot.x, -0.4, foot.y);
        let top = vec3(foot.x + lean.x, height, foot.y + lean.y);
        limb(&mut out, &curve(base, top, vec3(-lean.x, 0.0, -lean.y) * 0.5, 7), |t| 0.3 - t * 0.14, detail.bark, 0.12);
        let radius = rng.range(1.5, 2.6) * (1.0 - i as f32 * 0.22);
        let voxel = detail.leaf.max(0.17);
        let light = shine(seed + i);
        let salt = seed as i32 + i as i32 * 7;
        out.push(block(top - Vec3::Y * radius * 0.2, vec3(radius * 2.0 + voxel, radius * 0.75, radius * 2.0 + voxel), voxel, |p| {
            let q = p.xz().length() / radius;
            // A shallow bell: higher in the middle, the rim hanging.
            let high = radius * 0.72 * (1.0 - q * q);
            let low = (radius * 0.2 * (1.0 - q * 1.4)).max(0.0);
            if q >= 1.0 || p.y > high + voxel || p.y < low {
                return None;
            }
            let ray = (p.z.atan2(p.x) * 14.0 / PI).floor() as i32;
            Some(if p.y < low + voxel {
                if ray % 2 == 0 { light } else { Mat::Flower }
            } else if p.y > high - voxel * 0.5 && hash((p.x * 3.0) as i32 + salt, 4, (p.z * 3.0) as i32) > 0.9 {
                Mat::Flower
            } else if q > 0.82 {
                Mat::LeafLight
            } else if p.y > high * 0.6 {
                Mat::LeafDark
            } else {
                Mat::LeafMid
            })
        }).swaying(0.03));
    }
    out
}

/// A half disc of shelf fungus that sticks out of a trunk, towards `way`.
fn shelf_disc(out: &mut Assembly, at: Vec3, way: Vec2, radius: f32, voxel: f32, light: Mat, salt: i32) {
    out.push(block(at, vec3(radius * 2.2, voxel * 3.0, radius * 2.2), voxel, |p| {
        let flat = p.xz();
        let wavy = 1.0 + 0.1 * (flat.to_angle() * 6.0 + salt as f32).sin();
        let q = flat.length() / (radius * wavy);
        if q >= 1.0 || flat.dot(way) < -radius * 0.2 || p.y > voxel * (3.0 - q * 2.0) || p.y < voxel * q {
            return None;
        }
        let ring = (q * 5.0) as i32;
        Some(match () {
            _ if q > 0.86 => light,
            _ if p.y < voxel * 1.2 => Mat::Flower,
            _ if ring % 2 == 0 => Mat::Ochre,
            _ => Mat::Path,
        })
    }));
}

/// Coral of shelf fungus: a broken trunk and the terraces that grow out of it.
fn shelf(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 5300);
    let mut out = Assembly::default();
    let voxel = (0.14 * coarse(detail)).min(1.2);
    let light = [Mat::Gale, Mat::Petal, Mat::Ice][seed as usize % 3];
    for trunk in 0..3 {
        let foot = Vec2::from_angle(trunk as f32 * 2.1 + rng.range(-0.3, 0.3)) * (trunk as f32 * 0.7);
        let height = rng.range(2.4, 4.6) * (1.0 - trunk as f32 * 0.22);
        let top = vec3(foot.x + rng.range(-0.6, 0.6), height, foot.y + rng.range(-0.6, 0.6));
        limb(&mut out, &curve(vec3(foot.x, -0.3, foot.y), top, Vec3::X * rng.range(-0.4, 0.4), 5), |t| 0.34 - t * 0.2, detail.bark, 0.0);
        for i in 0..3 {
            let t = 0.35 + i as f32 * 0.32;
            let way = Vec2::from_angle(rng.angle());
            let at = vec3(foot.x, -0.3, foot.y).lerp(top, t);
            shelf_disc(&mut out, at, way, rng.range(0.7, 1.35) * (1.15 - t * 0.4), voxel, light, seed as i32 + i);
        }
    }
    out
}

/// A dead leaning trunk, with roots that hang from it in strands and hold drops of light.
fn tangle(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 5400);
    let mut out = Assembly::default();
    let lean = Vec2::from_angle(rng.angle()) * rng.range(2.0, 4.0);
    let height = rng.range(5.5, 8.0);
    let top = vec3(lean.x, height, lean.y);
    let spine = curve(Vec3::Y * -0.5, top, Vec3::Y * 1.2 - vec3(lean.x, 0.0, lean.y) * 0.3, 10);
    limb(&mut out, &spine, |t| 0.55 - t * 0.4, detail.bark, 0.25);
    for i in 0..3 {
        let from = spine[5 + i * 2];
        let side = Vec2::from_angle(rng.angle()) * rng.range(1.0, 2.2);
        let tip = from + vec3(side.x, rng.range(0.4, 1.4), side.y);
        limb(&mut out, &curve(from, tip, Vec3::Y * 0.5, 4), |t| 0.2 - t * 0.12, detail.bark, 0.0);
        for j in 0..3 {
            let hang = from.lerp(tip, 0.4 + j as f32 * 0.28);
            let long = rng.range(1.2, hang.y.max(1.4) * 0.6);
            let voxel = (0.09 * coarse(detail)).min(0.5);
            let lit = (i + j) % 3 == 0;
            out.push(block(hang - Vec3::Y * long, vec3(voxel * 2.0, long, voxel * 2.0), voxel, |p| {
                if lit && p.y < voxel * 2.0 {
                    Some(Mat::Ice)
                } else {
                    (p.x > 0.0 && p.z > 0.0).then_some(if p.y < long * 0.5 { Mat::LeafDark } else { Mat::BarkDark })
                }
            }).swaying(0.08));
        }
    }
    out
}

/// A clump of small glowing mushrooms. From `afar` only their caps.
fn glowcaps(variant: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(variant + 5500);
    let mut out = Assembly::default();
    let light = shine(variant);
    let voxel = if afar { 0.1 } else { 0.05 };
    for i in 0..if afar { 4 } else { 9 } {
        let at = Vec2::from_angle(i as f32 * 2.4) * (i as f32).sqrt() * 0.2;
        let tall = rng.range(0.1, 0.55) * if i == 0 { 1.3 } else { 1.0 };
        let wide = tall * rng.range(0.35, 0.55) + 0.05;
        if !afar {
            out.push(block(vec3(at.x, -0.05, at.y), vec3(voxel, tall + 0.05, voxel), voxel, |_| Some(Mat::Flower)));
        }
        out.push(block(vec3(at.x, tall - wide * 0.4, at.y), vec3(wide * 2.0, wide, wide * 2.0), voxel, |p| {
            let q = p.xz().length() / wide;
            (q < 1.0 - (p.y / wide) * 0.7).then_some(if p.y > wide * 0.6 { Mat::LeafMid } else { light })
        }));
    }
    out
}

/// The shape of a kind that grows in the hollow.
pub fn shape(kind: Kind, variant: u32, detail: Detail) -> Assembly {
    let seed = variant * 13 + 3;
    match kind {
        Kind::Shroom => great_cap(variant, detail),
        Kind::Parasol => parasol(seed, detail),
        Kind::Shelf => shelf(seed, detail),
        Kind::Tangle => tangle(seed, detail),
        Kind::Glowcaps => glowcaps(variant, coarse(detail) > 1.5),
        _ => Assembly::default(),
    }
}

/// How wide the foot of what stands in the hollow is, for those that walk into it.
pub(crate) fn foot(plant: &Placement) -> Option<Solid> {
    let radius = match plant.kind {
        Kind::Shroom => return Cap::of(plant).map(|cap| cap.stem()),
        Kind::Parasol => 0.36,
        Kind::Shelf => 0.8,
        Kind::Tangle => 0.5,
        _ => return None,
    };
    Some(Solid::round(plant.at.xz(), radius * plant.scale))
}

impl Terrain {
    /// What one place of the grid of bushes holds in the hollow. `None` leaves it to the rules of the
    /// land, which only happens where the hollow mingles with another biome.
    pub(crate) fn damp_grove(&self, character: Character, dice: &mut Rng, chance: f32, p: Vec2, shape: &Shape) -> Option<Placement> {
        let scale = dice.range(0.85, 1.25);
        let (kind, scale) = match character {
            Character::Pools => match () {
                _ if chance < 0.045 => (Kind::Tangle, scale),
                _ if chance < 0.09 => (Kind::Parasol, scale),
                _ if chance < 0.11 => (Kind::ScholarRock, scale * 0.9),
                _ => return None,
            },
            Character::Coral => match () {
                _ if chance < 0.36 && value(p.x * 0.03, p.y * 0.03, self.seed + 143) > 0.36 => (Kind::Shelf, scale * dice.range(1.0, 2.0)),
                _ if chance < 0.39 => (Kind::Parasol, scale * 0.8),
                _ if chance < 0.42 => (Kind::Boulder, scale),
                _ => return None,
            },
            _ => match () {
                _ if chance < 0.1 => (Kind::Parasol, scale * dice.range(0.8, 1.35)),
                _ if chance < 0.13 => (Kind::Tangle, scale),
                _ if chance < 0.15 => (Kind::Boulder, scale * 1.3),
                _ => return None,
            },
        };
        // Or it would sweep before the eyes of whoever walks the road.
        if shape.road < 4.5 {
            return None;
        }
        Some(self.stood(dice, kind, p, scale))
    }

    fn stood(&self, dice: &mut Rng, kind: Kind, p: Vec2, scale: f32) -> Placement {
        Placement { kind, variant: dice.index(kind.variants() as usize) as u32, at: vec3(p.x, self.surface(p.x, p.y), p.y), yaw: dice.angle(), scale }
    }

    /// The great caps of one square, often with the two steps that lead up to them.
    pub(crate) fn caps(&self, tile: IVec2, found: &mut Vec<Placement>) {
        for cell in cells(tile, TILE, SPACING) {
            let mut dice = self.dice(cell, 41);
            let p = (cell.as_vec2() + vec2(dice.range(0.2, 0.8), dice.range(0.2, 0.8))) * SPACING;
            let character = self.character_at(p);
            if character.biome() != crate::terrain::Biome::Hollow {
                continue;
            }
            let share = match character {
                Character::Caps => SHARE.0,
                Character::Pools => SHARE.1,
                _ => SHARE.2,
            };
            let variant = dice.index(MIDDLE_STEP as usize) as u32;
            let wide = CAPS[variant as usize].0;
            if dice.unit() > share || self.roots(p, wide + 2.5, wide + 24.0).is_none_or(|shape| shape.hollow < 0.9) {
                continue;
            }
            let ground = self.surface(p.x, p.y);
            let cap = |at: Vec2, variant: u32| Placement { kind: Kind::Shroom, variant, at: vec3(at.x, ground, at.y), yaw: 0.0, scale: 1.0 };
            found.push(cap(p, variant));
            // The steps go down to one side, where the ground is level enough and no road is near.
            let level = |at: Vec2, room: f32| self.roots(at, room + 2.0, room + 20.0).is_some() && (0..6).all(|i| (self.surface(at.x + (i as f32).cos() * room, at.y + (i as f32).sin() * room) - ground).abs() <= 1.0);
            let turn = dice.angle();
            let stairs = (0..6).find_map(|i| {
                let middle = p + Vec2::from_angle(turn + i as f32 * 1.047) * (wide + CAPS[MIDDLE_STEP as usize].0 - OVERLAP);
                let low = middle + Vec2::from_angle(turn + i as f32 * 1.047 + 0.9) * (CAPS[MIDDLE_STEP as usize].0 + CAPS[LOW_STEP as usize].0 - OVERLAP);
                (level(middle, 3.0) && level(low, 2.5)).then_some((middle, low))
            });
            if let Some((middle, low)) = stairs {
                found.push(cap(middle, MIDDLE_STEP));
                found.push(cap(low, LOW_STEP));
            }
        }
    }

    /// Small lights on the ground of the hollow, in clumps, and what floats on its pools.
    pub(crate) fn damp_litter(&self, dice: &mut Rng, p: Vec2, character: Character, luck: f32, scale: f32) -> Option<Placement> {
        let shape = self.shape(p.x, p.y);
        let ground = self.surface(p.x, p.y);
        if shape.road < 1.9 || shape.bare > 0.3 || ground < WATER_LEVEL - 0.1 {
            return None;
        }
        let patch = value(p.x * 0.085, p.y * 0.085, self.seed + 144);
        let kind = match () {
            _ if shape.pool => return (character == Character::Pools && luck < 0.12).then(|| {
                let mut pad = self.stood(dice, Kind::Pads, p, scale);
                pad.at.y += 0.02;
                pad
            }),
            _ if patch > 0.62 && luck < 0.3 => Kind::Glowcaps,
            // A few beside the road, to show the way.
            _ if shape.road < 3.4 && luck > 0.93 => Kind::Glowcaps,
            _ => return None,
        };
        let size = if shape.road < 3.4 { scale * 0.7 } else { scale * dice.range(0.8, 1.6) };
        Some(self.stood(dice, kind, p, size))
    }
}

/// The landmark of one of the three kinds of hollow, seen from afar by its lights.
pub(crate) fn landmark(character: Character, detail: Detail) -> Assembly {
    let afar = detail.bark > 0.2;
    let voxel = if afar { 0.8 } else { 0.3 };
    let fine = if afar { 0.9 } else { 0.24 };
    let mut out = Assembly::default();
    match character {
        // Caps on caps, on one stem as thick as a tower.
        Character::Caps => {
            stem(&mut out, 2.4, 30.0, voxel, 9);
            for (i, (y, radius)) in [(11.0, 9.0), (18.5, 7.0), (25.0, 5.4), (30.0, 3.8)].into_iter().enumerate() {
                out.push(bell(vec3((i as f32 * 2.3).sin() * 0.8, y, (i as f32 * 1.7).cos() * 0.8), radius, radius * 0.4, voxel, shine(i as u32), i as i32));
            }
        }
        // A bent stalk as tall as five houses, and the lamp it holds over its own pool.
        Character::Pools => {
            let spine = curve(Vec3::Y * -1.0, vec3(7.0, 17.0, 0.0), vec3(-6.0, 9.0, 0.0), 14);
            limb(&mut out, &spine, |t| 1.6 - t * 1.2, voxel * 0.8, 0.3);
            out.push(block(vec3(7.0, 9.0, 0.0), vec3(6.4, 7.0, 6.4), voxel, |p| {
                let q = vec3(p.x / 3.0, (p.y - 3.4) / 3.4, p.z / 3.0);
                let rib = (p.z.atan2(p.x) * 6.0 / PI * 1.5).floor() as i32 % 3 == 0;
                (q.length() < 1.0 && q.length() > 0.62).then_some(if rib || p.y > 5.6 { Mat::LeafDark } else if p.y < 2.4 { Mat::Ice } else { Mat::Sprout })
            }));
            out.push(block(vec3(7.0, 4.5, 0.0), vec3(0.5, 4.6, 0.5), fine, |p| (p.x.abs() < 0.15 && p.z.abs() < 0.15).then_some(if p.y < 0.9 { Mat::Ice } else { Mat::LeafDark })));
            // A round of stones and still water under it.
            out.push(block(vec3(7.0, -0.4, 0.0), vec3(9.0, 0.8, 9.0), voxel, |p| {
                let q = p.xz().length();
                (q < 4.4).then_some(if q > 3.4 && p.y > 0.3 { Mat::Rock } else if p.y < 0.55 { Mat::Water } else { return None })
            }));
        }
        // A coral of terraces, taller than the rest.
        _ => {
            let mut rng = Rng::new(77);
            for (foot, height) in [(Vec2::ZERO, 24.0), (vec2(2.8, 1.6), 15.0), (vec2(-2.4, -1.8), 18.0)] {
                let top = vec3(foot.x * 1.6, height, foot.y * 1.6);
                limb(&mut out, &curve(vec3(foot.x, -1.0, foot.y), top, Vec3::X * 1.2, 10), |t| 1.7 - t * 1.3, voxel * 0.8, 0.1);
                for i in 0..(height / 2.6) as i32 {
                    let t = 0.2 + i as f32 * 2.6 / height * 0.85;
                    let at = vec3(foot.x, -1.0, foot.y).lerp(top, t);
                    shelf_disc(&mut out, at, Vec2::from_angle(i as f32 * 2.4), rng.range(2.6, 4.4) * (1.2 - t * 0.7), voxel, [Mat::Gale, Mat::Petal, Mat::Ice][i as usize % 3], i);
                }
            }
        }
    }
    out
}

/// A cap that is only seen, with its gills shining under it.
fn bell(at: Vec3, radius: f32, high: f32, voxel: f32, light: Mat, salt: i32) -> Part {
    block(at, vec3(radius * 2.0 + voxel, high + voxel, radius * 2.0 + voxel), voxel, |p| {
        let q = p.xz().length() / radius;
        let top = high * (1.0 - q * q * 0.8);
        let low = high * 0.3 * (1.0 - q).max(0.0);
        if q >= 1.0 || p.y > top || p.y < low {
            return None;
        }
        let ray = (p.z.atan2(p.x) * 24.0 / PI).floor() as i32;
        let spot = hash((p.x * 0.8) as i32 + salt, 6, (p.z * 0.8) as i32) > 0.86;
        Some(if p.y < low + voxel {
            if ray % 3 == 0 { light } else { Mat::Flower }
        } else if q > 0.9 {
            Mat::LeafLight
        } else if spot && p.y > top - voxel {
            light
        } else {
            Mat::LeafMid
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each step is high enough to be climbed, and the next one is a wall from its top.
    #[test]
    fn the_steps_lead_up_to_the_great_caps() {
        const HERO: f32 = 1.8;
        let rim = |variant: u32| CAPS[variant as usize].1 - DOME * VOXEL;
        // From the ground, then from one top to the next: more than a step, and no way under it.
        assert!(rim(LOW_STEP) > 1.2 && CAPS[LOW_STEP as usize].2 < HERO);
        for variant in 0..MIDDLE_STEP {
            for (from, to) in [(LOW_STEP, MIDDLE_STEP), (MIDDLE_STEP, variant)] {
                let stood = CAPS[from as usize].1;
                assert!(rim(to) - stood > 1.2 && CAPS[to as usize].2 < stood - DOME * VOXEL + HERO, "{from} to {to}");
            }
            // One walks under the great ones.
            assert!(CAPS[variant as usize].2 > HERO + 1.0);
        }
    }

    #[test]
    fn a_hollow_has_caps_to_climb() {
        for seed in [3, 7] {
            let land = Terrain { seed };
            let id = land.first_of(Character::Caps).expect("great caps somewhere");
            let middle = (land.heart(id) / TILE).floor().as_ivec2();
            let mut found = Vec::new();
            for z in -5..=5 {
                for x in -5..=5 {
                    land.caps(middle + glam::ivec2(x, z), &mut found);
                }
            }
            let steps = found.iter().filter(|plant| plant.variant == LOW_STEP).count();
            println!("{} caps in 121 squares, {steps} stairs", found.len());
            assert!(found.len() > 20 && steps > 3, "seed {seed}: {} caps, {steps} stairs", found.len());
        }
    }
}
