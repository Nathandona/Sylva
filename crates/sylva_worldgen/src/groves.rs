//! What grows and stands in the regions that have a character of their own: their shapes, each at
//! any detail, and where they stand (see `character.rs`).

use crate::character::Character;
use crate::flora::{Detail, around, cloud, curve, limb, place};
use crate::noise::{Rng, hash, value};
use crate::terrain::{CLOUD_LEVEL, Shape, Terrain, WATER_LEVEL};
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use crate::woods::{BUSHES, Kind, Placement, TILE, cells};
use glam::{IVec2, IVec3, Quat, Vec2, Vec3, ivec2, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// How much larger the voxels of stone are at this detail.
fn coarse(detail: Detail) -> f32 {
    detail.bark / 0.14
}

/// A box of voxels standing on `at`, `size` metres wide, filled by asking about each voxel, given
/// in metres from the middle of its foot.
pub(crate) fn solid(at: Vec3, size: Vec3, voxel: f32, turn: Quat, f: impl Fn(Vec3) -> Option<Mat>) -> Part {
    let count = (size / voxel).ceil().as_ivec3().max(IVec3::ONE);
    let pivot = vec3(count.x as f32 / 2.0, 0.0, count.z as f32 / 2.0);
    let model = VoxelModel::from_fn(count, |p| f((p.as_vec3() + 0.5 - pivot) * voxel));
    Part::new(model, pivot, at, turn, voxel)
}

/// A number for a lump of this size, the same for all who ask.
pub(crate) fn lump(p: Vec3, size: f32, salt: i32) -> f32 {
    let c = (p / size).floor().as_ivec3();
    hash(c.x + salt, c.y, c.z)
}

/// A column of stone: `radius` at each share of its height, rough, with mossy ledges.
pub(crate) fn column(at: Vec3, height: f32, voxel: f32, salt: i32, lean: f32, radius: impl Fn(f32) -> f32) -> Part {
    let wide = (0..=12).map(|i| radius(i as f32 / 12.0)).fold(0.0, f32::max) * 1.3;
    solid(at, vec3(wide * 2.0, height, wide * 2.0), voxel, Quat::from_rotation_z(lean), |p| {
        let t = p.y / height;
        let r = radius(t) * (0.86 + lump(p, 0.9, salt) * 0.28);
        let out = p.x.hypot(p.z);
        if out > r {
            return None;
        }
        let top = out > radius(t + voxel / height + 0.03) || t > 0.97;
        Some(if top && lump(p, 0.5, salt + 7) > 0.45 {
            Mat::Moss
        } else if lump(p * vec3(1.0, 0.35, 1.0), 0.6, salt + 3) > 0.66 {
            Mat::RockDark
        } else {
            Mat::Rock
        })
    })
}

/// A patch of tall bamboo, some five metres across: one mesh for all its culms.
fn culms(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 2100);
    let mut patch = Assembly::default();
    let level = coarse(detail);
    let (count, thick) = match () {
        _ if level < 1.5 => (13, 0.13),
        _ if level < 2.5 => (11, 0.17),
        _ if level < 4.0 => (7, 0.3),
        _ => (5, 0.55),
    };
    for i in 0..count {
        let foot = around(i as f32 * 2.4 + rng.range(-0.3, 0.3)) * ((i as f32 + 0.4) / count as f32).sqrt() * 2.7;
        let lean = (foot * 0.028 + around(rng.angle()) * 0.05 + Vec3::Y).normalize();
        let tall = rng.range(8.0, 13.0);
        let turn = Quat::from_rotation_arc(Vec3::Y, lean);
        let culm = VoxelModel::from_fn(IVec3::new(1, (tall / thick) as i32, 1), |p| {
            Some(if level < 1.5 && p.y % 6 == 0 { Mat::LeafDark } else { Mat::Bamboo })
        });
        patch.push(Part::new(culm, vec3(0.5, 1.0, 0.5), foot, turn, thick).rooted(0.14));
        let sprays = if level < 1.5 { 4 } else if level < 4.0 { 3 } else { 1 };
        for j in 0..sprays {
            let t = if sprays == 1 { 0.82 } else { 0.55 + j as f32 * 0.45 / (sprays - 1) as f32 };
            let at = foot + lean * tall * t;
            let part = if level < 1.5 {
                // A fan of long leaves that droop at their ends.
                let spray = VoxelModel::from_fn(IVec3::new(11, 4, 7), |p| {
                    let x = (p.x - 5).abs();
                    let across = (p.z - 3).abs();
                    let keep = across <= 3 - x / 2 && p.y == 3 - x * x / 9;
                    (keep && hash(p.x, i + j * 31, p.z) > 0.3).then_some(if x > 2 { Mat::LeafLight } else if hash(p.z, j, p.x) > 0.5 { Mat::LeafMid } else { Mat::Bamboo })
                });
                Part::new(spray, vec3(5.5, 2.0, 3.5), Vec3::ZERO, Quat::IDENTITY, 0.14)
            } else {
                let (wide, voxel) = if level < 2.5 { (5, 0.32) } else if level < 4.0 { (4, 0.55) } else { (3, 1.1) };
                let spray = VoxelModel::from_fn(IVec3::new(wide, 2, wide - 1), |p| {
                    (hash(p.x, i + j * 31 + p.y * 7, p.z) > 0.42).then_some(if p.y == 1 { Mat::LeafLight } else { Mat::LeafMid })
                });
                Part::new(spray, vec3(wide as f32 / 2.0, 1.0, (wide - 1) as f32 / 2.0), Vec3::ZERO, Quat::IDENTITY, voxel)
            };
            patch.push(place(part, at, &mut rng, 0.3).swaying(0.12));
        }
    }
    patch
}

/// A stone lantern, no taller than a child, with a small light in its box.
fn lantern(detail: Detail) -> Assembly {
    let mut out = Assembly::default();
    let voxel = 0.07 * coarse(detail).min(3.0);
    out.push(solid(Vec3::ZERO, vec3(0.9, 1.5, 0.9), voxel, Quat::IDENTITY, |p| {
        let q = vec2(p.x, p.z).abs();
        let wide = match p.y {
            y if y < 0.14 => 0.34,
            y if y < 0.7 => 0.14,
            y if y < 0.82 => 0.3,
            y if y < 1.12 => 0.24,
            y if y < 1.24 => 0.45,
            y if y < 1.34 => 0.26,
            _ => 0.09,
        };
        if q.max_element() > wide {
            return None;
        }
        let window = (0.84..1.1).contains(&p.y) && q.min_element() < 0.09;
        Some(if window { Mat::Glow } else if p.y > 1.12 && lump(p, 0.15, 4) > 0.6 { Mat::Moss } else if lump(p, 0.22, 2) > 0.6 { Mat::RockDark } else { Mat::Rock })
    }));
    out
}

/// A willow: a short bent trunk, a wide head, and long curtains of leaves that nearly touch the
/// water.
fn willow(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 2300);
    let mut tree = Assembly::default();
    let lean = around(rng.angle());
    let height = rng.range(5.5, 7.5);
    let top = Vec3::Y * height + lean * rng.range(0.8, 1.8);
    limb(&mut tree, &curve(Vec3::Y * -0.5, top, -lean * 0.8, 6), |t| 0.5 - t * 0.3, detail.bark, 0.3);
    let turn = rng.angle();
    let level = coarse(detail);
    for i in 0..7 {
        let way = around(turn + i as f32 * TAU / 7.0 + rng.range(-0.2, 0.2));
        let reach = rng.range(2.0, 3.4);
        let tip = top + way * reach + Vec3::Y * rng.range(-0.4, 0.5);
        limb(&mut tree, &curve(top, tip, Vec3::Y * 1.0, 4), |t| 0.17 - t * 0.1, detail.bark, 0.0);
        let pad = cloud(&mut rng, 1.35, detail, 0.0);
        tree.push(place(pad, tip + Vec3::Y * 0.1, &mut rng, 0.1));
        // Curtains that hang from the end of the bough and along it.
        for j in 0..3 {
            let from = top.lerp(tip, 1.0 - j as f32 * 0.22) + way.cross(Vec3::Y) * rng.range(-0.7, 0.7) + Vec3::Y * 0.2;
            let fall = from.y - rng.range(0.5, 1.8);
            let voxel = (detail.leaf * 0.8).max(0.13);
            let long = (fall / voxel) as i32;
            let curtain = VoxelModel::from_fn(IVec3::new(3, long.max(2), 3), |p| {
                let middle = p.x == 1 && p.z == 1;
                let keep = hash(p.x * 3 + p.z + i * 17 + j, p.y / 3, seed as i32) > if middle { 0.22 } else { 0.72 };
                keep.then_some(if p.y < long / 3 { Mat::LeafLight } else if p.y % 5 < 3 { Mat::Grass } else { Mat::LeafMid })
            });
            let part = Part::new(curtain, vec3(1.5, long.max(2) as f32, 1.5), from, Quat::from_rotation_y(rng.angle()), voxel);
            if level < 5.0 || j == 0 {
                tree.push(part.swaying(0.16));
            }
        }
    }
    let crown = cloud(&mut rng, 2.0, detail, 0.0);
    tree.push(place(crown, top + Vec3::Y * 0.5, &mut rng, 0.1));
    tree
}

/// Reeds with brown heads.
fn reeds(seed: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(seed + 2400);
    let mut out = Assembly::default();
    for i in 0..if afar { 5 } else { 11 } {
        let tall = rng.range(9.0, 19.0) as i32;
        let head = i % 3 == 0;
        let model = VoxelModel::from_fn(IVec3::new(1, tall, 1), |p| Some(if head && p.y > tall - 4 { Mat::Ochre } else if p.y > tall / 2 { Mat::Grass } else { Mat::Bamboo }));
        let foot = around(rng.angle()) * rng.range(0.0, 0.55);
        let lean = (Vec3::Y + around(rng.angle()) * 0.2).normalize();
        out.push(Part::new(model, vec3(0.5, 1.0, 0.5), foot, Quat::from_rotation_arc(Vec3::Y, lean), if afar { 0.1 } else { 0.07 }).rooted(0.1));
    }
    out
}

/// Leaves of lotus that lie on the water, some with a bud or a flower.
fn pads(variant: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(variant + 2500);
    let mut out = Assembly::default();
    for i in 0..5 {
        let r = rng.range(0.32, 0.78);
        let at = around(i as f32 * 2.4) * (0.35 + i as f32 * 0.36) + Vec3::Y * (0.01 * i as f32);
        let notch = rng.angle();
        let voxel = if afar { 0.2 } else { 0.1 };
        out.push(solid(at, vec3(r * 2.0, voxel * 0.9, r * 2.0), voxel, Quat::IDENTITY, |p| {
            let out = p.x.hypot(p.z);
            let cut = (p.z.atan2(p.x) - notch).rem_euclid(TAU) < 0.55 && out > r * 0.15;
            (out < r && !cut).then_some(if out > r - voxel * 1.2 { Mat::LeafLight } else if lump(p, 0.3, i) > 0.5 { Mat::LeafMid } else { Mat::Moss })
        }));
        if (variant + i as u32) % 4 == 0 && !afar {
            out.push(solid(at + Vec3::Y * 0.08, vec3(0.42, 0.36, 0.42), 0.07, Quat::IDENTITY, |p| {
                let out = p.x.hypot(p.z);
                let cup = 0.07 + p.y * 0.5;
                ((out < cup && out > cup - 0.11) || (p.y < 0.08 && out < 0.1)).then_some(if p.y > 0.22 { Mat::Petal } else { Mat::Flower })
            }));
        }
    }
    out
}

/// Flat stones to step on across water.
fn stepping(variant: u32) -> Assembly {
    let mut rng = Rng::new(variant + 2600);
    let mut out = Assembly::default();
    for i in 0..4 {
        let r = rng.range(0.36, 0.56);
        let at = vec3(i as f32 * 1.25 - 1.9, -0.45, rng.range(-0.25, 0.25));
        out.push(column(at, 0.62, 0.13, variant as i32 * 9 + i, 0.0, |_| r));
    }
    out
}

/// A tree older than memory: a trunk as wide as a house, on roots that stand like walls.
fn colossus(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 2700);
    let mut tree = Assembly::default();
    let height = rng.range(27.0, 34.0);
    let lean = around(rng.angle());
    let top = Vec3::Y * height + lean * rng.range(2.0, 4.0);
    let bend = lean * -rng.range(1.5, 3.0);
    let spine = curve(Vec3::Y * -0.8, top, bend, 14);
    let voxel = detail.bark * 1.5;
    limb(&mut tree, &spine, |t| detail.girth * 2.6 * (1.0 - t * 0.68), voxel, 0.6);
    let turn = rng.angle();
    for i in 0..8 {
        let way = around(turn + i as f32 / 8.0 * TAU + rng.range(-0.2, 0.2));
        let reach = rng.range(6.0, 10.0);
        // Up out of the trunk, over, and down into the ground: one can see under it.
        let points = curve(Vec3::Y * rng.range(3.5, 6.0) + way * 1.4, way * reach - Vec3::Y * 0.8, Vec3::Y * rng.range(0.4, 1.6), 8);
        limb(&mut tree, &points, |t| 0.95 - t * 0.5, voxel, 0.8);
    }
    let turn = rng.angle();
    for i in 0..8 {
        let t = 0.6 + i as f32 / 8.0 * 0.38;
        let from = spine[(t * 14.0) as usize];
        let reach = rng.range(6.0, 9.5) * (1.3 - t * 0.5);
        let to = from + around(turn + i as f32 * 2.4) * reach + Vec3::Y * rng.range(1.0, 3.0);
        limb(&mut tree, &curve(from, to, Vec3::Y * -0.8, 4), |t| 0.7 - t * 0.45, voxel, 0.2);
        let pad = cloud(&mut rng, 4.4 * (1.3 - t * 0.35), Detail { leaf: detail.leaf * 1.7, ..detail }, 0.1);
        tree.push(place(pad, to, &mut rng, 0.12));
    }
    let crown = cloud(&mut rng, 4.5, Detail { leaf: detail.leaf * 1.7, ..detail }, 0.1);
    tree.push(place(crown, top, &mut rng, 0.1));
    tree
}

/// Half the span of an arch of roots, and the width of its feet, in metres.
pub(crate) const ROOT_SPAN: f32 = 6.0;
pub(crate) const ROOT_FOOT: f32 = 1.0;

/// Roots thick as trunks that cross the road, high enough to walk under.
fn root_arch(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 2800);
    let mut out = Assembly::default();
    let voxel = detail.bark * 1.4;
    for i in 0..3 {
        let z = (i - 1) as f32 * 1.1 + rng.range(-0.4, 0.4);
        let rise = rng.range(5.2, 7.2) - (i - 1i32).abs() as f32 * 0.7;
        let from = vec3(-ROOT_SPAN - rng.range(0.0, 1.2), -1.0, z * 1.8);
        let to = vec3(ROOT_SPAN + rng.range(0.0, 1.2), -1.0, -z * 0.6);
        let points: Vec<Vec3> = (0..=16)
            .map(|k| {
                let t = k as f32 / 16.0;
                // Steep feet and a flat back.
                let up = (t * PI).sin().powf(0.45);
                from.lerp(to, t) + Vec3::Y * up * (rise + 1.0) + Vec3::Z * (t * 9.0 + i as f32).sin() * 0.45
            })
            .collect();
        limb(&mut out, &points, |t| 0.75 - (t * PI).sin() * 0.3 + (i == 1) as i32 as f32 * 0.15, voxel, 0.75);
        if i != 0 {
            let at = points[5 + i as usize * 3];
            let fern = cloud(&mut rng, 0.8, detail, 0.0);
            out.push(place(fern, at + Vec3::Y * 0.3, &mut rng, 0.2));
        }
    }
    out
}

/// A tree that died standing in the water: pale, bare, with moss hanging from its arms.
fn dead_tree(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 2900);
    let mut tree = Assembly::default();
    let lean = around(rng.angle());
    let height = rng.range(5.0, 9.5);
    let spine: Vec<Vec3> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            Vec3::Y * (t * height - 0.6) + lean * (t * t * 1.3 + (t * 9.0).sin() * 0.22)
        })
        .collect();
    limb(&mut tree, &spine, |t| 0.42 - t * 0.3, detail.bark, 0.15);
    for i in 0..4 {
        let from = spine[4 + i.min(3)];
        let way = around(i as f32 * 2.4 + seed as f32);
        let elbow = from + way * rng.range(0.8, 1.6) + Vec3::Y * rng.range(-0.2, 0.5);
        let tip = elbow + way * rng.range(0.3, 0.9) + Vec3::Y * rng.range(0.4, 1.4);
        limb(&mut tree, &[from, elbow, tip], |t| 0.16 - t * 0.09, detail.bark, 0.0);
        if coarse(detail) < 4.0 {
            let voxel = detail.leaf * 0.7;
            let long = rng.range(0.6, 1.9);
            let moss = VoxelModel::from_fn(IVec3::new(5, (long / voxel) as i32, 1), |p| (hash(p.x, p.y / 2 + i as i32, seed as i32) > 0.25 + p.x as f32 % 2.0 * 0.35).then_some(Mat::MossDark));
            tree.push(Part::new(moss, vec3(2.5, (long / voxel) as i32 as f32, 0.5), elbow, Quat::from_rotation_y(rng.angle()), voxel).swaying(0.12));
        }
    }
    tree
}

/// Mushrooms as tall as a person and more, with pale undersides.
fn toadstool(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 3000);
    let mut out = Assembly::default();
    let voxel = 0.13 * coarse(detail).min(6.0);
    for i in 0..3 {
        let tall = rng.range(0.7, 1.4) * if i == 0 { 2.2 } else { 1.0 };
        let wide = tall * rng.range(0.55, 0.75);
        let at = around(i as f32 * 2.2) * if i == 0 { 0.0 } else { wide + 0.5 };
        out.push(column(at, tall, voxel, i, rng.range(-0.1, 0.1), |t| tall * 0.11 * (1.25 - t * 0.5)));
        out.push(solid(at + Vec3::Y * (tall - 0.05), vec3(wide * 2.0, wide * 0.8, wide * 2.0), voxel, Quat::from_rotation_z(rng.range(-0.15, 0.15)), |p| {
            let q = vec3(p.x / wide, p.y / (wide * 0.75), p.z / wide);
            (q.length() < 1.0).then_some(if p.y < voxel * 1.5 {
                Mat::Flower
            } else if lump(p, wide * 0.24, seed as i32) > 0.78 {
                Mat::Flower
            } else {
                Mat::Petal
            })
        }));
    }
    out
}

/// A stretch of planks on posts, a metre and a half long.
fn planks(variant: u32) -> Assembly {
    let mut rng = Rng::new(variant + 3100);
    let mut out = Assembly::default();
    for i in 0..5 {
        let x = i as f32 * 0.33 - 0.66;
        let wide = rng.range(1.7, 2.3);
        out.push(solid(vec3(x, rng.range(0.0, 0.05), rng.range(-0.15, 0.15)), vec3(0.28, 0.08, wide), 0.07, Quat::from_rotation_y(rng.range(-0.07, 0.07)), |p| {
            Some(if lump(p, 0.3, i) > 0.62 { Mat::BarkDark } else { Mat::Bark })
        }));
    }
    for z in [-1.05, 1.05] {
        out.push(column(vec3(rng.range(-0.3, 0.3), -0.6, z), rng.range(0.85, 1.2), 0.09, variant as i32, 0.04, |_| 0.11));
    }
    out
}

/// What is left of a wall of dressed stone, higher at one end, sometimes with a round window.
fn wall(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 3200);
    let mut out = Assembly::default();
    let voxel = (0.2 * coarse(detail)).min(0.9);
    let (long, high) = (rng.range(4.0, 6.5), rng.range(2.0, 4.0));
    let window = seed % 2 == 0;
    let slope = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
    out.push(solid(Vec3::ZERO, vec3(long, high + 0.4, voxel.max(0.55)), voxel, Quat::IDENTITY, |p| {
        let t = p.x / long * slope + 0.5;
        let ruin = high * (0.45 + 0.55 * t) + (lump(p * vec3(1.0, 0.0, 1.0), 0.6, seed as i32) - 0.5) * 1.1;
        if p.y > ruin || window && vec2(p.x - slope * long * 0.14, p.y - high * 0.42).length() < 0.85 {
            return None;
        }
        let course = (p.y / 0.45) as i32;
        let joint = (p.y % 0.45) < voxel * 0.7 || ((p.x + course as f32 * 0.55) % 1.1).abs() < voxel * 0.7;
        let top = p.y > ruin - voxel * 1.6;
        Some(if top && lump(p, 0.4, 9) > 0.25 { Mat::Moss } else if lump(p, 0.7, 5) > 0.8 { Mat::MossDark } else if joint && voxel < 0.3 { Mat::RockDark } else { Mat::Rock })
    }));
    out
}

/// A round column of dressed stone: standing and broken, or fallen in pieces.
fn pillar(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 3300);
    let mut out = Assembly::default();
    let voxel = (0.14 * coarse(detail)).min(0.6);
    let r = 0.5;
    let drum = |at: Vec3, tall: f32, turn: Quat, salt: i32| {
        solid(at, vec3(r * 2.4, tall, r * 2.4), voxel, turn, |p| {
            let cap = p.y < 0.25 || p.y > tall - 0.22;
            let flute = (p.z.atan2(p.x) * 8.0).sin() > 0.4;
            let wide = if cap { r * 1.18 } else if flute { r * 0.88 } else { r };
            (p.x.hypot(p.z) < wide).then_some(if lump(p, 0.5, salt) > 0.78 { Mat::Moss } else if cap || lump(p, 0.8, salt + 1) > 0.7 { Mat::RockDark } else { Mat::Rock })
        })
    };
    if seed % 3 == 2 {
        // Fallen: drums that rolled apart.
        for i in 0..3 {
            let at = vec3(i as f32 * 1.5 - 1.5, 0.3, rng.range(-0.3, 0.3));
            out.push(drum(at, 1.25, Quat::from_rotation_y(rng.range(-0.35, 0.35)) * Quat::from_rotation_z(PI / 2.0 + rng.range(-0.08, 0.08)), i));
        }
    } else {
        out.push(drum(Vec3::Y * -0.2, rng.range(2.2, 5.2), Quat::from_rotation_z(rng.range(-0.05, 0.05)), seed as i32));
    }
    out
}

/// Half the span of the gate over a road of the ruins, and the width of its posts.
pub(crate) const GATE_SPAN: f32 = 3.2;
pub(crate) const GATE_FOOT: f32 = 0.7;

/// A round gate, the kind one walks through into a garden, with a lintel of moss.
fn gate(seed: u32, detail: Detail) -> Assembly {
    let mut out = Assembly::default();
    let voxel = (0.2 * coarse(detail)).min(0.8);
    let broken = seed % 2 == 1;
    out.push(solid(Vec3::Y * -0.5, vec3(8.0, 7.2, 0.8), voxel, Quat::IDENTITY, |p| {
        let y = p.y - 0.5;
        let hole = vec2(p.x, y - 2.0).length() < 2.55;
        let outline = y < 4.9 + (p.x.abs() < 3.0) as i32 as f32 * 0.7 && p.x.abs() < 3.9;
        let fallen = broken && p.x > 1.0 && y > 3.0 + lump(p, 0.8, 3) * 1.6;
        if hole || !outline || fallen {
            return None;
        }
        let rim = vec2(p.x, y - 2.0).length() < 2.95;
        let top = y > 4.55 + (p.x.abs() < 3.0) as i32 as f32 * 0.7;
        Some(if top { if lump(p, 0.4, 2) > 0.4 { Mat::Moss } else { Mat::BarkDark } } else if rim { Mat::RockDark } else if lump(p, 0.7, 6) > 0.82 { Mat::MossDark } else { Mat::Rock })
    }));
    out
}

/// A needle of rock that stands alone above the clouds, or in a forest of them.
fn needle(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 3400);
    let mut out = Assembly::default();
    let voxel = (0.3 * coarse(detail)).min(1.4);
    let (tall, wide) = (rng.range(9.0, 17.0), rng.range(1.1, 1.7));
    let waist = rng.range(0.3, 0.7);
    out.push(column(Vec3::Y * -0.8, tall, voxel, seed as i32, rng.range(-0.05, 0.05), |t| wide * (1.0 - t * 0.55) * (1.0 - 0.3 * (-((t - waist) * 7.0).powi(2)).exp())));
    if coarse(detail) < 4.0 {
        let crown = cloud(&mut rng, wide * 1.2, detail, 0.0);
        out.push(place(crown, Vec3::Y * (tall - 1.3), &mut rng, 0.1));
    }
    out
}

/// Half the span of an arch of stone above the clouds, and the width of its legs.
pub(crate) const SKY_SPAN: f32 = 7.0;
pub(crate) const SKY_FOOT: f32 = 1.6;

/// A thin arch of pale rock that the wind has cut.
fn sky_arch(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 3500);
    let mut out = Assembly::default();
    let voxel = (0.3 * coarse(detail)).min(1.4);
    let high = rng.range(9.0, 14.0);
    let salt = seed as i32;
    out.push(solid(Vec3::Y * -1.0, vec3(SKY_SPAN * 2.0 + 5.0, high + 4.0, 3.6), voxel, Quat::IDENTITY, |p| {
        let y = p.y - 1.0;
        let t = p.x / SKY_SPAN;
        // The middle line of the ring, and how thick the rock is around it.
        let ring = vec2(t, y / high);
        let off = (ring.length() - 1.0) * high.min(SKY_SPAN);
        let thick = 1.05 + (1.0 - (y / high).clamp(0.0, 1.0)) * 0.9 + (lump(p, 1.2, salt) - 0.5) * 0.9;
        let deep = 1.0 + (1.0 - (y / high).clamp(0.0, 1.0)) * 0.6;
        if off.abs() > thick || p.z.abs() > deep {
            return None;
        }
        Some(if off > thick - voxel * 1.3 && y > high * 0.6 && lump(p, 0.7, salt + 1) > 0.4 { Mat::Moss } else if lump(p * vec3(1.0, 2.5, 1.0), 0.9, salt + 2) > 0.68 { Mat::RockDark } else { Mat::Rock })
    }));
    out
}

/// The top of a hall that the clouds have swallowed: a wide roof with turned up corners, on the
/// heads of its pillars.
pub(crate) fn roof(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 3600);
    let mut out = Assembly::default();
    let voxel = (0.25 * coarse(detail)).min(1.2);
    let (long, wide) = (rng.range(10.0, 15.0), rng.range(7.0, 9.0));
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            out.push(column(vec3(x * long * 0.36, -18.0, z * wide * 0.32), 20.0, voxel.max(0.35), seed as i32, 0.0, |_| 0.7));
        }
    }
    let salt = seed as i32;
    // One roof, or a second over it, as on a great hall.
    let tiers: &[(f32, f32)] = if seed % 2 == 0 { &[(1.6, 1.0), (5.4, 0.6)] } else { &[(1.6, 1.0)] };
    for &(rise, share) in tiers {
        let (long, wide) = (long * share, wide * share);
        out.push(solid(Vec3::Y * rise, vec3(long + 1.0, 4.2, wide + 1.0), voxel, Quat::from_rotation_z(rng.range(-0.08, 0.08)), |p| {
            let (u, v) = (p.x.abs() / (long * 0.5), p.z.abs() / (wide * 0.5));
            if u > 1.0 || v > 1.0 {
                return None;
            }
            // Two slopes that meet in a ridge, lifted at the four corners.
            let slope = (1.0 - v).powf(1.4) * 2.4 + (u * v).powi(4) * 1.4;
            let y = p.y - 0.3;
            let ridge = v < 0.12 && y < slope + 0.35 && y > slope - 0.3;
            if !ridge && (y > slope || y < slope - 0.5) || lump(p, 1.1, salt) > 0.9 {
                return None;
            }
            Some(if ridge { Mat::RockDark } else if u * v > 0.6 { Mat::Ochre } else if ((p.x / 0.6).floor() as i32) % 2 == 0 { Mat::LeafDark } else { Mat::LeafMid })
        }));
    }
    out
}

/// A drift of white flowers on long stems.
fn drift(variant: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(variant + 3700);
    let mut out = Assembly::default();
    for i in 0..if afar { 5 } else { 11 } {
        let tall = rng.range(4.0, 9.0) as i32;
        let (voxel, head) = if afar { (0.12, 2) } else { (0.055, 3) };
        let at = around(i as f32 * 2.4) * (i as f32 / 16.0).sqrt() * 1.3;
        let stem = VoxelModel::from_fn(IVec3::new(1, tall, 1), |_| Some(Mat::Grass));
        out.push(Part::new(stem, vec3(0.5, 0.5, 0.5), at, Quat::IDENTITY, voxel).rooted(0.08));
        let flower = VoxelModel::from_fn(IVec3::new(head, 2, head), |p| {
            let middle = p.x == 1 && p.z == 1;
            (p.y == 0 || middle).then_some(if middle && p.y == 1 && !afar { Mat::Ochre } else { Mat::Flower })
        });
        out.push(Part::new(flower, vec3(head as f32 / 2.0, 0.0, head as f32 / 2.0), at + Vec3::Y * tall as f32 * voxel, Quat::from_rotation_y(rng.angle()), voxel * 1.2).swaying(0.08));
    }
    out
}

/// A stone that the wind has cut: a wide head on a thin neck, or a blade that leans.
fn ventifact(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 3800);
    let mut out = Assembly::default();
    let voxel = (0.18 * coarse(detail)).min(0.9);
    if seed % 2 == 0 {
        let tall = rng.range(2.2, 4.0);
        let wide = rng.range(1.0, 1.7);
        out.push(column(Vec3::Y * -0.4, tall, voxel, seed as i32, 0.0, |t| if t > 0.66 { wide * (1.0 - ((t - 0.83) * 5.0).powi(2) * 0.4) } else { wide * (0.62 - t * 0.55) }));
    } else {
        for i in 0..3 {
            let tall = rng.range(1.4, 3.6);
            let at = vec3(i as f32 * 1.1 - 1.1, -0.4, rng.range(-0.3, 0.3));
            out.push(solid(at, vec3(1.3, tall, 0.5), voxel, Quat::from_rotation_z(-0.45), |p| {
                let t = p.y / tall;
                (p.x.abs() < 0.62 * (1.0 - t * t * 0.85)).then_some(if (p.y * 3.0) as i32 % 3 == 0 { Mat::Ochre } else { Mat::Rock })
            }));
        }
    }
    out
}

/// A pillar of the canyon: tall, striped, with a harder cap.
fn spire(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 3900);
    let mut out = Assembly::default();
    let voxel = (0.34 * coarse(detail)).min(1.6);
    let (tall, wide) = (rng.range(8.0, 19.0), rng.range(1.0, 1.8));
    let salt = seed as i32;
    out.push(solid(Vec3::Y * -1.0, vec3(wide * 3.4, tall, wide * 3.4), voxel, Quat::from_rotation_z(rng.range(-0.04, 0.04)), |p| {
        let t = p.y / tall;
        let band = (p.y / 1.3).floor() as i32;
        let cap = t > 0.9;
        let r = if cap { wide * 1.25 } else { wide * (1.15 - t * 0.5) * (0.8 + hash(band, salt, 1) * 0.4) };
        (p.x.hypot(p.z) < r * (0.88 + lump(p, 1.0, salt) * 0.24)).then_some(if cap {
            Mat::RockDark
        } else {
            [Mat::Rock, Mat::Rock, Mat::Path, Mat::RockDark, Mat::Ochre, Mat::Earth][(hash(band, salt, 2) * 6.0) as usize % 6]
        })
    }));
    out
}

/// A date palm: a ringed trunk that curves, and a burst of long fronds.
fn palm(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 4000);
    let mut tree = Assembly::default();
    let lean = around(rng.angle());
    let height = rng.range(5.0, 9.0);
    let top = Vec3::Y * height + lean * rng.range(1.0, 2.6);
    limb(&mut tree, &curve(Vec3::Y * -0.4, top, -lean * 0.7, 8), |t| 0.34 - t * 0.12, detail.bark, 0.0);
    let voxel = (detail.leaf * 1.1).min(1.0);
    for i in 0..9 {
        let long = (rng.range(2.6, 3.8) / voxel).ceil() as i32;
        let lift = rng.range(0.1, 0.9);
        let frond = VoxelModel::from_fn(IVec3::new(long, long + 2, 7), |p| {
            let t = (p.x as f32 + 0.5) / long as f32;
            let arc = ((t * lift - t * t * 0.8) * long as f32 + long as f32 * 0.8) as i32;
            let half = if p.x % 2 == 0 { ((1.0 - t * 0.8) * 3.4) as i32 } else { 1 };
            (p.y == arc && (p.z - 3).abs() <= half).then_some(if (p.z - 3).abs() == 0 { Mat::Grass } else if t > 0.6 { Mat::LeafLight } else { Mat::LeafMid })
        });
        tree.push(Part::new(frond, vec3(0.0, long as f32 * 0.8, 3.5), top, Quat::from_rotation_y(i as f32 * 0.7 + rng.range(-0.2, 0.2)), voxel).swaying(0.1));
    }
    tree.push(solid(top - Vec3::Y * 0.55, vec3(0.7, 0.55, 0.7), 0.14 * coarse(detail).min(4.0), Quat::IDENTITY, |p| (p.x.hypot(p.z) < 0.34).then_some(Mat::Ochre)));
    tree
}

/// The shape of a kind that grows in a region with a character.
pub fn shape(kind: Kind, variant: u32, detail: Detail) -> Assembly {
    let seed = variant * 13 + 3;
    let afar = coarse(detail) > 1.5;
    match kind {
        Kind::Culms => culms(seed, detail),
        Kind::Lantern => lantern(detail),
        Kind::Willow => willow(seed, detail),
        Kind::Reeds => reeds(seed, afar),
        Kind::Pads => pads(variant, afar),
        Kind::Stepping => stepping(variant),
        Kind::Colossus => colossus(seed, detail),
        Kind::RootArch => root_arch(seed, detail),
        Kind::DeadTree => dead_tree(seed, detail),
        Kind::Toadstool => toadstool(seed, detail),
        Kind::Planks => planks(variant),
        Kind::Wall => wall(variant, detail),
        Kind::Column => pillar(variant, detail),
        Kind::Gate => gate(variant, detail),
        Kind::Needle => needle(seed, detail),
        Kind::SkyArch => sky_arch(seed, detail),
        Kind::Roof => roof(seed, detail),
        Kind::Drift => drift(variant, afar),
        Kind::Ventifact => ventifact(variant, detail),
        Kind::Spire => spire(seed, detail),
        Kind::Palm => palm(seed, detail),
        Kind::Shroom | Kind::Parasol | Kind::Shelf | Kind::Tangle | Kind::Glowcaps => crate::fungi::shape(kind, variant, detail),
        _ => Assembly::default(),
    }
}

/// Grids of the things that stand across or beside a road, in metres along it.
const ROOTS_EVERY: f32 = 34.0;
/// Metres of road that what is wide and tall leaves free on each side.
const WIDE_ROOM: f32 = 6.5;
const GATES_EVERY: f32 = 30.0;
/// The columns that line the roads of the drowned temple, and how far from their middle.
const COLONNADE_EVERY: f32 = 8.0;
const COLONNADE_SIDE: f32 = 3.3;
const ARCHES_EVERY: f32 = 62.0;
const LANTERNS_EVERY: f32 = 13.0;
/// Side of the grids of patches of bamboo and of colossi.
const PATCHES: f32 = TILE / 6.0;
const COLOSSI: f32 = TILE;

impl Terrain {
    fn stands(&self, dice: &mut Rng, kind: Kind, p: Vec2, scale: f32) -> Placement {
        Placement { kind, variant: dice.index(kind.variants() as usize) as u32, at: vec3(p.x, self.surface(p.x, p.y), p.y), yaw: dice.angle(), scale }
    }

    /// What one place of the grid of bushes holds in a region with a character. `None` leaves it to
    /// the old rules of the biome.
    pub(crate) fn grove(&self, character: Character, dice: &mut Rng, chance: f32, p: Vec2, shape: &Shape) -> Option<Option<Placement>> {
        use Character::*;
        let patchy = value(p.x * 0.03 + 7.0, p.y * 0.03, self.seed + 90);
        let scale = dice.range(0.85, 1.2);
        let (kind, scale) = match character {
            // The hollow has its own (see `fungi.rs`).
            OldWood | WindyIsles | Mesas | Caps | Pools | Coral => return None,
            // The patches have a grid of their own.
            BambooValley => match () {
                _ if chance < 0.02 => (Kind::Boulder, scale * 0.8),
                _ => return Some(None),
            },
            Lakes => match () {
                _ if chance < 0.19 && shape.height > WATER_LEVEL + 0.3 => (Kind::Willow, scale),
                _ if chance < 0.13 => (Kind::ScholarRock, scale * 0.9),
                _ => return Some(None),
            },
            GiantRoots => match () {
                _ if chance < 0.07 => (Kind::Stump, scale * 1.9),
                _ if chance < 0.12 => (Kind::Boulder, scale * 1.6),
                _ => return Some(None),
            },
            Marsh => match () {
                _ if chance < 0.17 => (Kind::DeadTree, scale),
                _ if chance < 0.22 => (Kind::Toadstool, scale * dice.range(0.6, 1.3)),
                _ if chance < 0.24 => (Kind::Stump, scale),
                _ => return Some(None),
            },
            Ruins => match () {
                _ if chance < 0.2 && patchy > 0.34 => {
                    let mut wall = self.stands(dice, Kind::Wall, p, scale * 1.35);
                    // Walls run one way or the other, as those of a town that was.
                    wall.yaw = (dice.index(4) as f32) * PI / 2.0 + value(p.x * 0.004, p.y * 0.004, self.seed + 91) * 2.0;
                    return Some(Some(wall));
                }
                _ if chance < 0.27 && patchy > 0.34 => (Kind::Column, scale * 1.3),
                _ if chance < 0.32 => (Kind::Crooked, scale),
                _ if chance < 0.34 => (Kind::Boulder, scale),
                _ => return Some(None),
            },
            StoneArches => match () {
                _ if chance < 0.13 => (Kind::Needle, scale * dice.range(0.55, 1.0)),
                _ if chance < 0.21 => (Kind::Boulder, scale * 1.4),
                _ if chance < 0.25 => (Kind::Pine, scale * 0.8),
                _ => return Some(None),
            },
            DrownedTemple => match () {
                _ if chance < 0.12 && patchy > 0.45 => (Kind::Column, scale * 1.4),
                _ if chance < 0.16 => (Kind::Wall, scale),
                _ if chance < 0.19 => (Kind::Deadwood, scale),
                _ => return Some(None),
            },
            WhiteFields => match () {
                _ if chance < 0.018 => (Kind::Pine, scale * 1.15),
                _ if chance < 0.05 => (Kind::Cairn, scale),
                _ => return Some(None),
            },
            DeepGorge => match () {
                _ if chance < 0.1 => (Kind::Snag, scale * 1.1),
                _ if chance < 0.2 => (Kind::Slab, dice.range(0.8, 1.8)),
                _ => return Some(None),
            },
            SaltFlats => match () {
                _ if chance < 0.045 => (Kind::Ventifact, scale * dice.range(0.8, 1.9)),
                _ => return Some(None),
            },
            Pillars => match () {
                _ if chance < 0.3 && patchy > 0.33 => (Kind::Spire, scale * dice.range(0.7, 1.15)),
                _ if chance < 0.34 => (Kind::Slab, dice.range(0.5, 1.1)),
                _ if chance < 0.36 => (Kind::Snag, scale),
                _ => return Some(None),
            },
            Oasis => {
                let wet = value(p.x * 0.028, p.y * 0.028, self.seed + 92) > 0.5;
                match () {
                    _ if chance < if wet { 0.3 } else { 0.05 } => (Kind::Palm, scale),
                    _ if chance > 0.64 && wet => (Kind::Reeds, scale * 1.3),
                    _ => return Some(None),
                }
            }
        };
        // Or it would sweep before the eyes of whoever walks the road.
        if matches!(kind, Kind::Willow | Kind::Ventifact | Kind::Spire | Kind::Needle) && shape.road < WIDE_ROOM {
            return Some(None);
        }
        Some(Some(self.stands(dice, kind, p, scale)))
    }

    /// The things of a character that have their own places: patches of bamboo, colossi, what
    /// stands over or along the roads, what floats and what the clouds have swallowed.
    pub(crate) fn features(&self, tile: IVec2, found: &mut Vec<Placement>) {
        use Character::*;
        let corner = tile.as_vec2() * TILE;
        let middle = corner + TILE / 2.0;
        let region = self.region(middle);
        // All that are near: a tile may lie between several.
        let near: Vec<Character> = self.regions_near(middle, 420.0).into_iter().filter_map(|id| self.character(id)).collect();
        if near.contains(&BambooValley) {
            for cell in cells(tile, TILE, PATCHES) {
                let mut dice = self.dice(cell, 31);
                let p = (cell.as_vec2() + vec2(dice.range(0.2, 0.8), dice.range(0.2, 0.8))) * PATCHES;
                // Paths wind through, where nothing grows.
                let way = (value(p.x * 0.034, p.y * 0.034, self.seed + 93) - 0.5).abs() < 0.055;
                if way || self.character_at(p) != BambooValley {
                    continue;
                }
                let Some(shape) = self.roots(p, 4.6, 24.0) else { continue };
                if shape.clouds < 0.45 && shape.canyon < 0.4 && dice.unit() < 0.7 {
                    let scale = dice.range(0.8, 1.15);
                    found.push(self.stands(&mut dice, Kind::Culms, p, scale));
                }
            }
        }
        if near.contains(&GiantRoots) {
            for cell in cells(tile, TILE, COLOSSI) {
                let mut dice = self.dice(cell, 32);
                let p = (cell.as_vec2() + vec2(dice.range(0.15, 0.85), dice.range(0.15, 0.85))) * COLOSSI;
                if dice.unit() < 0.55 && self.character_at(p) == GiantRoots && self.roots(p, 11.0, 34.0).is_some() {
                    let scale = dice.range(0.8, 1.15);
                    found.push(self.stands(&mut dice, Kind::Colossus, p, scale));
                }
            }
        }
        // What stands over the roads, and beside them.
        for (character, kind, every) in [(GiantRoots, Kind::RootArch, ROOTS_EVERY), (Ruins, Kind::Gate, GATES_EVERY), (StoneArches, Kind::SkyArch, ARCHES_EVERY), (BambooValley, Kind::Lantern, LANTERNS_EVERY), (Marsh, Kind::Planks, 1.6), (DrownedTemple, Kind::Column, COLONNADE_EVERY)] {
            if !near.contains(&character) {
                continue;
            }
            let points = self.along_roads(region, every);
            for (i, (p, walked)) in points.iter().enumerate() {
                let mut dice = self.dice(ivec2((p.x * 3.0) as i32, (p.y * 3.0) as i32), 33);
                let inside = (*p - corner).min_element() >= 0.0 && (*p - corner).max_element() < TILE;
                if !inside || *walked < 24.0 || self.last().hallowed(*p) > 0.0 || self.character_at(*p) != character || self.heart(self.region(*p)).distance(*p) < 26.0 {
                    continue;
                }
                let next = points.get(i + 1).filter(|next| next.0.distance(*p) < every * 1.5).map_or(Vec2::Y, |next| (next.0 - *p).normalize_or(Vec2::Y));
                let shape = self.shape(p.x, p.y);
                if shape.clouds > 0.5 && shape.height < CLOUD_LEVEL + 1.0 {
                    continue;
                }
                let across = next.perp();
                let mut thing = self.stands(&mut dice, kind, *p, 1.0);
                match kind {
                    // Across the road, both feet on ground that will hold them.
                    Kind::RootArch | Kind::Gate | Kind::SkyArch => {
                        thing.yaw = (-across.y).atan2(across.x);
                        if kind != Kind::Gate {
                            thing.scale = dice.range(0.9, 1.15);
                        }
                        thing.at.y = self.footing(*p, 3.0) + 1.0;
                        if shape.river < 9.0 && kind != Kind::RootArch {
                            continue;
                        }
                    }
                    Kind::Lantern => {
                        let side = if i % 2 == 0 { 2.7 } else { -2.7 };
                        let at = *p + across * side;
                        thing.at = vec3(at.x, self.surface(at.x, at.y), at.y);
                        thing.yaw = (-across.y).atan2(across.x);
                        if thing.at.y < WATER_LEVEL {
                            continue;
                        }
                    }
                    Kind::Column => {
                        for side in [-COLONNADE_SIDE, COLONNADE_SIDE] {
                            let at = *p + across * side;
                            let ground = self.surface(at.x, at.y);
                            // Some have fallen since.
                            if ground > CLOUD_LEVEL + 1.0 && dice.unit() < 0.8 {
                                let scale = dice.range(1.4, 1.7);
                                let mut column = self.stands(&mut dice, Kind::Column, at, scale);
                                column.at.y = ground;
                                column.variant -= (column.variant % 3 == 2) as u32;
                                found.push(column);
                            }
                        }
                        continue;
                    }
                    _ => {
                        // Planks over the wet parts of the road, and here and there besides.
                        thing.yaw = (-next.y).atan2(next.x);
                        thing.at.y = self.surface(p.x, p.y).max(WATER_LEVEL) + 0.02;
                    }
                }
                found.push(thing);
            }
        }
        if near.contains(&DrownedTemple) {
            for cell in cells(tile, TILE, BUSHES * 2.0) {
                let mut dice = self.dice(cell, 34);
                let p = (cell.as_vec2() + vec2(dice.range(0.2, 0.8), dice.range(0.2, 0.8))) * BUSHES * 2.0;
                if dice.unit() > 0.22 || self.character_at(p) != DrownedTemple {
                    continue;
                }
                // Only where all of it has room over the void.
                let void = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].into_iter().all(|way| self.height(p.x + way.x * 8.0, p.y + way.y * 8.0) < 0.0);
                if void {
                    let scale = dice.range(1.0, 1.4);
                    let mut hall = self.stands(&mut dice, Kind::Roof, p, scale);
                    // From barely out of the clouds to as high as the roads.
                    hall.at.y = CLOUD_LEVEL + dice.range(1.0, 11.0);
                    found.push(hall);
                }
            }
        }
    }

    /// The same for what is small: what floats on water, grows at its edge or covers a field.
    pub fn litter(&self, tile: IVec2) -> Vec<Placement> {
        (0..4).flat_map(|i| self.litter_of(tile * 2 + ivec2(i % 2, i / 2))).collect()
    }

    fn litter_of(&self, patch: IVec2) -> Vec<Placement> {
        use Character::*;
        let (side, mut found) = (TILE / 2.0, Vec::new());
        let corner = patch.as_vec2() * side;
        let near: Vec<Character> = self.regions_near(corner + side / 2.0, 420.0).into_iter().filter_map(|id| self.character(id)).collect();
        if !near.iter().any(|c| matches!(c, Lakes | Marsh | Oasis | WhiteFields | BambooValley | Caps | Pools | Coral)) {
            return found;
        }
        let mut dice = self.dice(patch, 35);
        for _ in 0..64 {
            let p = corner + vec2(dice.unit(), dice.unit()) * side;
            let (luck, scale) = (dice.unit(), dice.range(0.75, 1.3));
            let character = self.character_at(p);
            if matches!(character, Caps | Pools | Coral) {
                found.extend(self.damp_litter(&mut dice, p, character, luck, scale));
                continue;
            }
            if !matches!(character, Lakes | Marsh | Oasis | WhiteFields | BambooValley) {
                continue;
            }
            let shape = self.shape(p.x, p.y);
            let ground = self.surface(p.x, p.y);
            let water = ground < WATER_LEVEL && ground > WATER_LEVEL - 1.0;
            let shore = !water && ground < WATER_LEVEL + 0.4;
            let kind = match character {
                Lakes | Oasis | Marsh if water && shape.road > 2.0 => {
                    let often = if character == Lakes { 0.32 } else { 0.13 };
                    match () {
                        _ if luck < often && value(p.x * 0.09, p.y * 0.09, self.seed + 94) > 0.4 => Kind::Pads,
                        _ if luck > 0.97 && character == Lakes => Kind::Stepping,
                        _ => continue,
                    }
                }
                Lakes | Oasis | Marsh | BambooValley if shore && shape.road > 2.4 && luck < 0.5 => Kind::Reeds,
                WhiteFields if shape.clouds > 0.6 && shape.height > CLOUD_LEVEL + 1.0 && shape.road > 2.2 && shape.bare < 0.3 && value(p.x * 0.07, p.y * 0.07, self.seed + 95) > 0.36 => Kind::Drift,
                _ => continue,
            };
            let mut plant = self.stands(&mut dice, kind, p, scale);
            if water {
                plant.at.y = WATER_LEVEL + 0.02;
            }
            found.push(plant);
        }
        found
    }
}
