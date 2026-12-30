//! What grows and stands above the clouds: pines that the wind holds out over the void, dead wood
//! turned silver, stacks of flat stones, ribbons on poles, cloud flowers and streams that fall off
//! the edge.

use crate::flora::{Detail, around, cloud, curve, limb, place};
use crate::noise::{Rng, hash};
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use glam::{Affine3A, IVec3, Quat, Vec3, ivec3, vec3};

/// Height of a fall, in metres: enough to reach under the clouds from the highest land.
pub const FALL: f32 = 34.0;

/// A pine that clings to a knot of rock and was blown almost flat. It leans towards +x.
pub fn cliffpine(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 5100);
    let mut tree = Assembly::default();
    let side = Vec3::Z * rng.range(-0.7, 0.7);
    let height = rng.range(2.4, 3.6);
    let knee = vec3(rng.range(0.3, 0.9), height, 0.0) - side;
    let top = vec3(rng.range(4.0, 5.6), height + rng.range(-0.4, 0.5), 0.0) + side;
    let mut spine = curve(vec3(-0.3, -0.5, 0.0), knee, vec3(-0.9, 0.0, 0.0), 5);
    spine.extend(curve(knee, top, Vec3::Y * 0.7, 6).into_iter().skip(1));
    limb(&mut tree, &spine, |t| 0.4 - t * 0.3, detail.bark, 0.0);
    // Roots that hold on to the stone.
    for i in 0..3 {
        let out = around(i as f32 * 2.2 + seed as f32);
        limb(&mut tree, &curve(Vec3::Y * 0.5, out * 1.3 - Vec3::Y * 0.4, Vec3::Y * 0.3, 3), |t| 0.2 - t * 0.12, detail.bark, 0.0);
    }
    for i in 0..5 {
        let from = spine[5 + i];
        let to = from + vec3(rng.range(0.4, 1.3), rng.range(0.1, 0.7), if i % 2 == 0 { 0.9 } else { -0.9 });
        limb(&mut tree, &curve(from, to, Vec3::Y * -0.15, 2), |_| 0.1, detail.bark, 0.0);
        let mut pad = cloud(&mut rng, 1.3 - i as f32 * 0.08, detail, 0.0);
        pad.transform *= Affine3A::from_scale(vec3(1.2, 0.55, 1.0));
        tree.push(place(pad, to, &mut rng, 0.06));
    }
    let mut crown = cloud(&mut rng, 1.25, detail, 0.0);
    crown.transform *= Affine3A::from_scale(vec3(1.3, 0.55, 1.0));
    tree.push(place(crown, top, &mut rng, 0.06));
    // The rock it grows from.
    let knot = VoxelModel::from_fn(ivec3(18, 12, 16), |p| {
        let q = (p.as_vec3() + 0.5 - vec3(9.0, 3.0, 8.0)) / vec3(8.5, 8.0, 7.0);
        (q.length() + hash(p.x / 3, p.y / 2, p.z / 3 + seed as i32) * 0.35 < 1.0).then_some(if p.y > 7 { Mat::Rock } else if hash(p.x / 4, p.y / 3, p.z / 4) > 0.55 { Mat::RockDark } else { Mat::Rock })
    });
    tree.push(Part::new(knot, vec3(9.0, 4.0, 8.0), Vec3::ZERO, Quat::from_rotation_y(seed as f32), 0.12));
    tree
}

/// Bare wood turned silver by the wind: a trunk and limbs that end in points, all blown one way.
pub fn deadwood(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 5200);
    let mut tree = Assembly::default();
    let height = rng.range(2.6, 4.6);
    let spine: Vec<Vec3> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            vec3(t * t * 1.6 + (t * 7.0).sin() * 0.22, t * height - 0.3, (t * 6.0 + seed as f32).sin() * 0.28)
        })
        .collect();
    let silver = |tree: &mut Assembly, from: usize| {
        for part in &mut tree.parts[from..] {
            let model = &part.model;
            part.model = VoxelModel::from_fn(model.size, |p| match model.get(p) {
                0 => None,
                m if m == Mat::BarkDark as u8 => Some(Mat::RockDark),
                _ => Some(Mat::Rock),
            });
        }
    };
    limb(&mut tree, &spine, |t| 0.3 - t * 0.2, detail.bark, 0.0);
    for i in 0..5 {
        let from = spine[3 + i];
        let out = vec3(rng.range(0.2, 1.0), 0.0, rng.range(-0.9, 0.9));
        let elbow = from + out * rng.range(0.6, 1.2) + Vec3::Y * rng.range(0.0, 0.5);
        let tip = elbow + out * rng.range(0.4, 1.0) + Vec3::Y * rng.range(0.1, 0.9);
        limb(&mut tree, &[from, elbow, tip], |t| 0.12 - t * 0.06, detail.bark, 0.0);
    }
    silver(&mut tree, 0);
    tree
}

/// Flat stones set one on another, each a little off the one below. On some, a strip of cloth.
pub fn cairn(variant: u32) -> Assembly {
    let mut rng = Rng::new(variant * 91 + 5);
    let mut out = Assembly::default();
    let stones = 4 + variant % 3;
    let mut y = 0.0;
    for i in 0..stones {
        let wide = (rng.range(7.0, 8.5) - i as f32 * 0.9) as i32;
        let high = rng.range(2.5, 4.0) as i32;
        let model = VoxelModel::from_fn(ivec3(wide * 2 + 1, high, wide * 2 + 1), |p| {
            let q = vec3((p.x - wide) as f32, 0.0, (p.z - wide) as f32);
            let rim = if p.y == 0 || p.y == high - 1 { 0.8 } else { 0.0 };
            (q.length() < wide as f32 - rim + hash(p.x / 2, i as i32, p.z / 2)).then_some(if (i + variant) % 3 == 0 { Mat::RockDark } else { Mat::Rock })
        });
        let shift = vec3(rng.range(-0.06, 0.06), y, rng.range(-0.06, 0.06));
        out.push(Part::new(model, vec3(wide as f32 + 0.5, 0.5, wide as f32 + 0.5), shift, Quat::from_rotation_y(rng.angle()) * Quat::from_rotation_z(rng.range(-0.08, 0.08)), 0.065));
        y += (high as f32 - 0.3) * 0.065;
    }
    if variant % 2 == 0 {
        let cloth = VoxelModel::from_fn(ivec3(12, 3, 1), |p| (p.y >= (p.x > 6) as i32).then_some(if variant % 4 == 0 { Mat::ClothLight } else { Mat::Ochre }));
        out.push(Part::new(cloth, vec3(0.0, 1.5, 0.5), Vec3::Y * (y - 0.3), Quat::from_rotation_y(0.4) * Quat::from_rotation_z(-0.35), 0.06).swaying(0.09));
    }
    out
}

/// Two leaning poles and a sagging cord between them, hung with strips of pale cloth that the wind
/// carries all one way.
pub fn ribbons(variant: u32) -> Assembly {
    let mut rng = Rng::new(variant * 57 + 8);
    let mut out = Assembly::default();
    let span = rng.range(3.2, 4.4);
    let ends = [vec3(-span / 2.0, rng.range(2.2, 3.0), 0.0), vec3(span / 2.0, rng.range(1.7, 2.6), 0.0)];
    for (i, end) in ends.iter().enumerate() {
        let tall = (end.y / 0.1) as i32 + 4;
        let pole = VoxelModel::from_fn(ivec3(1, tall, 1), |p| Some(if p.y > tall - 3 { Mat::RockDark } else { Mat::Bark }));
        let lean = Quat::from_rotation_z(if i == 0 { 0.09 } else { -0.09 });
        out.push(Part::new(pole, vec3(0.5, tall as f32 - 2.0, 0.5), *end, lean, 0.1));
    }
    let on = |t: f32| ends[0].lerp(ends[1], t) - Vec3::Y * (t * (1.0 - t) * 1.6);
    for i in 0..12 {
        let (a, b) = (on(i as f32 / 12.0), on((i + 1) as f32 / 12.0));
        let long = (a.distance(b) / 0.05).ceil() as i32;
        let cord = VoxelModel::from_fn(ivec3(long, 1, 1), |_| Some(Mat::BarkDark));
        out.push(Part::new(cord, vec3(0.0, 0.5, 0.5), a, Quat::from_rotation_arc(Vec3::X, (b - a).normalize()), 0.05));
    }
    for i in 0..11 {
        let tall = rng.range(7.0, 15.0) as i32;
        let mat = [Mat::Flower, Mat::ClothLight, Mat::Flower, Mat::Ochre, Mat::Cloth][(i + variant as usize) % 5];
        let strip = VoxelModel::from_fn(ivec3(7, tall, 1), |p| {
            // It flaps out to the side and wears to a point.
            let out = (tall - 1 - p.y) / 3;
            (p.x >= out && p.x < out + 3 - (p.y < 2) as i32).then_some(mat)
        });
        out.push(Part::new(strip, vec3(1.5, tall as f32, 0.5), on((i as f32 + 0.7) / 12.0), Quat::from_rotation_y(rng.range(-0.5, 0.5)), 0.055).swaying(0.1));
    }
    out
}

/// A cushion of silver leaves with small white clouds of flowers above it. From `afar` each flower
/// is one voxel.
pub fn cloudbloom(variant: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(variant * 67 + 2);
    let mut out = Assembly::default();
    let heart = [Mat::Ochre, Mat::ClothLight, Mat::Petal][variant as usize % 3];
    for _ in 0..6 {
        let at = around(rng.angle()) * rng.range(0.05, 0.45);
        let tall = rng.range(3.0, 8.0) as i32;
        let lean = Quat::from_rotation_z(rng.range(-0.25, 0.25)) * Quat::from_rotation_y(rng.angle());
        let stem = VoxelModel::from_fn(ivec3(1, tall, 1), |_| Some(Mat::Grass));
        out.push(Part::new(stem, vec3(0.5, 0.0, 0.5), at, lean, 0.05));
        let head = at + lean * Vec3::Y * tall as f32 * 0.05;
        if afar {
            let puff = VoxelModel::from_fn(ivec3(1, 1, 1), |_| Some(Mat::Flower));
            out.push(Part::new(puff, vec3(0.5, 0.0, 0.5), head, lean, 0.15));
            continue;
        }
        let puff = VoxelModel::from_fn(ivec3(4, 3, 4), |p| {
            let edge = (p.x % 3 == 0) as i32 + (p.z % 3 == 0) as i32 + (p.y != 1) as i32;
            (edge < 3).then_some(if p.y == 2 && p.x == 1 && p.z == 1 { heart } else { Mat::Flower })
        });
        out.push(Part::new(puff, vec3(2.0, 0.5, 2.0), head, lean, 0.045).swaying(0.02));
    }
    out
}

/// A stream that leaves the land and falls into the clouds. It flows towards +x over the edge: a
/// short run of water on the ground, then the fall, that wears out as it goes.
pub fn fall(variant: u32) -> Assembly {
    let salt = variant as i32 * 23 + 3;
    let voxel = 0.25;
    let run = VoxelModel::from_fn(ivec3(14, 1, 7), |p| {
        let far = (p.z - 3).abs();
        (far <= 1 + (p.x > 7) as i32 && !(p.x < 3 && far > 0)).then_some(if hash(p.x / 3, salt, p.z) > 0.75 { Mat::Flower } else { Mat::ClothLight })
    });
    let mut out = Assembly::default();
    out.push(Part::new(run, vec3(12.0, 0.6, 3.5), Vec3::ZERO, Quat::IDENTITY, voxel));
    let long = (FALL / voxel) as i32;
    let sheet = VoxelModel::from_fn(ivec3(8, long, 8), |p| {
        // It leaves the edge in a curve, and breaks into threads further down.
        let down = (long - 1 - p.y) as f32;
        let out = (down.sqrt() * 0.55).min(4.0) as i32;
        let threads = hash(p.z, salt, p.x) > (down / long as f32) * 0.75;
        let thin = down > 30.0;
        (p.x >= out && p.x < out + 2 && (p.z - 3).abs() <= 2 - thin as i32 && threads).then_some(match hash(p.z, p.y / 9, salt) {
            v if v > 0.62 => Mat::Flower,
            v if v > 0.28 => Mat::ClothLight,
            _ => Mat::Ice,
        })
    });
    out.push(Part::new(sheet, IVec3::new(0, long - 1, 3).as_vec3() + vec3(0.0, 0.5, 0.5), vec3(0.5, 0.0, 0.0), Quat::IDENTITY, voxel));
    out
}

#[cfg(test)]
mod tests {
    use crate::{Biome, RegionId, Site, Terrain, terrain::CLOUD_LEVEL};

    /// The land that fell away beside a heart-tree took nothing with it that one looks for.
    #[test]
    fn nothing_worth_reaching_stands_over_the_void() {
        let mut seen = 0;
        for seed in [7, 48213, 90001, 12345] {
            let terrain = Terrain { seed };
            for id in (-4..=4).flat_map(|x| (-4..=4).map(move |y| RegionId::new(x, y))).filter(|id| terrain.biome(*id) == Biome::CloudSea) {
                seen += 1;
                let site = Site::new(terrain, id);
                let all = [("spawn", site.spawn), ("rest", site.rest), ("tree", site.heart_tree)].into_iter()
                    .chain(site.chests.iter().map(|(at, _)| ("chest", *at)))
                    .chain(site.lairs.iter().enumerate().filter(|(i, _)| !site.great.as_ref().is_some_and(|great| great.aloft(*i))).map(|(_, (_, at))| ("lair", *at)))
                    .chain(site.lotuses.iter().map(|at| ("lotus", *at)))
                    .chain(site.sprouts.iter().map(|at| ("sprout", *at)))
                    .chain(site.crystals.iter().map(|(at, _)| ("crystal", *at)))
                    .chain(site.finds.iter().flat_map(|find| find.marks.iter().copied().chain([find.at])).map(|at| ("find", at)));
                for (what, at) in all {
                    let ground = terrain.surface(at.x, at.z);
// Down the far side, another land has begun.
                    assert!(ground > CLOUD_LEVEL || terrain.shape(at.x, at.z).clouds <= 0.5, "seed {seed}, {id}: {what} at {at}, over ground at {ground}");
                }
            }
        }
        assert!(seen > 10, "{seen} regions above the clouds");
    }
}
