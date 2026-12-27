use crate::noise::{Rng, fbm, hash, smoothstep};
use crate::terrain::stratum;
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use crate::woods::Solid;
use glam::{Affine3A, IVec3, Quat, Vec2, Vec3, ivec3, vec2, vec3};

/// Mossy boulder.
pub fn boulder(seed: u32) -> Assembly {
    let mut rng = Rng::new(seed);
    let r = vec3(rng.range(4.0, 8.0), rng.range(3.0, 5.0), rng.range(4.0, 7.0));
    let size = (r * 2.0).ceil().as_ivec3() + 2;
    let s = seed as i32;
    let model = VoxelModel::from_fn(size, |p| {
        let q = (p.as_vec3() + 0.5 - size.as_vec3() / 2.0) / r;
        // A high power norm keeps the sides flat, like split stone.
        let d = (q.x.abs().powf(3.0) + q.y.abs().powf(3.0) + q.z.abs().powf(3.0)).cbrt();
        if d + hash(p.x / 3 + s, p.y / 3, p.z / 3) * 0.2 > 1.0 {
            return None;
        }
        let mossy = q.y > 0.45 && hash(p.x / 2, s, p.z / 2) > 0.3;
        Some(if mossy {
            Mat::Moss
        } else if hash(p.x / 4, p.y / 2, p.z / 4 + s) > 0.6 {
            Mat::RockDark
        } else {
            Mat::Rock
        })
    });
    let tilt = Quat::from_euler(glam::EulerRot::XYZ, rng.range(-0.25, 0.25), rng.angle(), rng.range(-0.25, 0.25));
    let mut rock = Assembly::default();
    rock.push(Part::new(model, size.as_vec3() * vec3(0.5, 0.35, 0.5), Vec3::ZERO, tilt, 0.15));
    rock
}

/// Splinters of ice that lean apart, the longest in the middle.
pub fn crystals(seed: u32) -> Assembly {
    let mut rng = Rng::new(seed);
    let mut out = Assembly::default();
    for i in 0..8 {
        let far = if i == 0 { 0.0 } else { rng.range(0.15, 0.5) };
        let high = if i == 0 { 26.0 } else { rng.range(9.0, 20.0) * (1.2 - far) };
        let wide = 1.6 + high * 0.09;
        let size = ivec3(9, high as i32, 9);
        let model = VoxelModel::from_fn(size, |p| {
            let t = p.y as f32 / high;
            let at = vec3(p.x as f32 - 4.0, 0.0, p.z as f32 - 4.0).abs();
            // Six flat sides, then a point.
            let r = (at.x + at.z * 0.5).max(at.z);
            let edge = wide * ((1.0 - t) * 3.2).min(1.0);
            (r < edge + 0.3).then(|| match hash(p.x, p.y / 7, p.z + i) {
                v if v > 0.88 => Mat::Flower,
                v if v < 0.34 && t < 0.86 => Mat::ClothLight,
                _ => Mat::Ice,
            })
        });
        let angle = i as f32 * 2.4 + rng.range(-0.3, 0.3);
        let around = vec3(angle.cos(), 0.0, angle.sin());
        let lean = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + around * far * 1.5).normalize());
        out.push(Part::new(model, vec3(4.5, 1.0, 4.5), around * far, lean * Quat::from_rotation_y(angle), 0.085));
    }
    out
}

/// A lotus large enough to stand in: three rows of petals around a heart of light, on its leaves.
pub fn lotus() -> Assembly {
    let mut out = Assembly::default();
    for (row, (count, long, lean)) in [(8, 15, 1.22f32), (7, 13, 0.8), (5, 10, 0.36)].into_iter().enumerate() {
        for i in 0..count {
            let model = VoxelModel::from_fn(ivec3(9, long, 4), |p| {
                let t = (p.y as f32 + 0.5) / long as f32;
                let half = (t.powf(0.75) * std::f32::consts::PI).sin().max(0.0).powf(0.7) * 4.0 + 0.4;
                let x = (p.x as f32 - 4.0).abs();
                // Hollow like a spoon.
                let deep = 2.4 - (1.0 - (x / 4.5).powi(2)) * (t * std::f32::consts::PI).sin() * 1.8;
                (x < half && (p.z as f32 - deep).abs() < 0.8).then_some(if t > 0.66 || half - x < 1.1 { Mat::Petal } else { Mat::Flower })
            });
            let turn = Quat::from_rotation_y((i as f32 + row as f32 * 0.5) / count as f32 * std::f32::consts::TAU);
            let foot = turn * vec3(0.0, 0.1 + row as f32 * 0.05, 0.3 - row as f32 * 0.07);
            out.push(Part::new(model, vec3(4.5, 0.0, 2.0), foot, turn * Quat::from_rotation_x(lean), 0.075));
        }
    }
    let heart = VoxelModel::from_fn(ivec3(7, 4, 7), |p| {
        let r = (p.x as f32 - 3.0).hypot(p.z as f32 - 3.0);
        (r < 3.4).then_some(if p.y == 3 && (p.x + p.z) % 2 == 0 { Mat::Ochre } else { Mat::Glow })
    });
    out.push(Part::new(heart, vec3(3.5, 0.0, 3.5), Vec3::Y * 0.08, Quat::IDENTITY, 0.075));
    out
}

/// Canes that arch over each other, all thorns. Thorns shine a little: they are a warning.
pub fn brambles(seed: u32) -> Assembly {
    let mut rng = Rng::new(seed);
    let size = ivec3(44, 24, 44);
    let mut cells = std::collections::HashMap::new();
    for cane in 0..17 {
        // From the ground to the ground, over the middle or beside it.
        let turn = rng.angle();
        let from = Vec2::from_angle(turn) * rng.range(3.0, 17.0);
        let to = Vec2::from_angle(turn + rng.range(1.6, 4.2)) * rng.range(7.0, 19.0);
        let high = rng.range(7.0, 19.0) * (1.0 - from.length() * 0.018);
        for i in 0..=70 {
            let t = i as f32 / 70.0;
            let at = from.lerp(to, t);
            let y = (t * std::f32::consts::PI).sin().powf(0.75) * high;
            let p = ivec3((at.x + 22.0) as i32, y as i32, (at.y + 22.0) as i32);
            let mat = if hash(i / 9, cane, seed as i32) > 0.5 { Mat::BarkDark } else { Mat::Bark };
            cells.insert(p, mat);
            // Thicker near its root.
            if t < 0.55 {
                cells.insert(p + IVec3::X, mat);
                cells.insert(p + IVec3::Y, mat);
            }
            let side = [IVec3::X, IVec3::Z, IVec3::NEG_X, IVec3::NEG_Z, IVec3::Y][(i / 5) as usize % 5];
            if i % 5 == 0 {
                cells.entry(p + side * if t < 0.55 { 2 } else { 1 }).or_insert(Mat::Sprout);
            } else if i % 11 == 3 {
                for leaf in [IVec3::ZERO, IVec3::X, IVec3::Z, IVec3::ONE] {
                    cells.entry(p + side + leaf).or_insert(if cane % 2 == 0 { Mat::LeafDark } else { Mat::LeafMid });
                }
            } else if i % 31 == 17 && cane % 2 == 0 {
                // A wild rose.
                for petal in [IVec3::ZERO, IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                    cells.insert(p + IVec3::Y * 2 + petal, if petal == IVec3::ZERO { Mat::Ochre } else { Mat::Flower });
                }
            }
        }
    }
    let model = VoxelModel::from_fn(size, |p| cells.get(&p).copied());
    let mut out = Assembly::default();
    out.push(Part::new(model, vec3(22.0, 1.0, 22.0), Vec3::ZERO, Quat::IDENTITY, 0.082));
    out
}

/// A husk as large as a lantern, split by the fire inside, on a crown of dry leaves.
pub fn fire_pod() -> Assembly {
    let mut out = Assembly::default();
    let husk = VoxelModel::from_fn(ivec3(19, 19, 19), |p| {
        let q = p.as_vec3() - 9.0;
        let turn = q.z.atan2(q.x) + q.y * 0.06;
        let rib = (turn * 3.5).cos().abs();
        let r = vec3(q.x, q.y * 0.94, q.z).length() + if q.y > 5.0 { (q.y - 5.0) * 0.5 } else { 0.0 };
        let edge = 8.0 + rib * 0.9;
        (r < edge).then(|| match () {
            _ if r < edge - 1.5 => Mat::Flame,
            // Open along its ribs, more so at the top.
            _ if rib < 0.12 + (q.y + 9.0) * 0.022 => if hash(p.x, p.y, p.z) > 0.6 { Mat::Glow } else { Mat::Flame },
            _ if hash(p.x / 2, p.y / 3, p.z / 2) > 0.6 => Mat::Bark,
            _ => Mat::BarkDark,
        })
    });
    out.push(Part::new(husk, vec3(9.5, 1.5, 9.5), Vec3::Y * 0.02, Quat::from_rotation_z(0.1), 0.062));
    let tip = VoxelModel::from_fn(ivec3(3, 7, 3), |p| (p.y < 5 || p.x == 1).then_some(if p.y > 4 { Mat::Glow } else { Mat::BarkDark }));
    out.push(Part::new(tip, vec3(1.5, 0.0, 1.5), Vec3::new(-0.09, 0.95, 0.0), Quat::from_rotation_z(0.35), 0.062));
    for i in 0..8 {
        let leaf = VoxelModel::from_fn(ivec3(7, 13, 2), |p| {
            let t = p.y as f32 / 12.0;
            let half = (t.powf(0.7) * std::f32::consts::PI).sin().max(0.0) * 3.4 + 0.3;
            ((p.x as f32 - 3.0).abs() < half && p.z == (t > 0.7) as i32).then_some(if p.x == 3 { Mat::BarkDark } else if i % 2 == 0 { Mat::Ochre } else { Mat::Earth })
        });
        let turn = Quat::from_rotation_y(i as f32 * 0.785 + hash(i, 2, 6) * 0.4);
        out.push(Part::new(leaf, vec3(3.5, 0.0, 1.0), turn * vec3(0.0, 0.05, 0.22), turn * Quat::from_rotation_x(1.25), 0.065));
    }
    out
}

/// The foot of a column of wind: three arms that turn around each other.
pub fn whorl() -> Assembly {
    let model = VoxelModel::from_fn(ivec3(49, 2, 49), |p| {
        let at = vec2(p.x as f32 - 24.0, p.z as f32 - 24.0);
        let r = at.length();
        let arm = (at.to_angle() * 3.0 / std::f32::consts::TAU + r * 0.045).rem_euclid(1.0);
        let wide = 0.36 * smoothstep(24.0, 5.0, r) + 0.05;
        (p.y == 1 && (4.0..24.0).contains(&r) && arm < wide).then_some(if arm < wide * 0.4 { Mat::Flower } else { Mat::Gale })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, vec3(24.5, 0.0, 24.5), Vec3::ZERO, Quat::IDENTITY, 0.06));
    out
}

/// Scholar's rock: tall, twisted, eaten through by water, as kept in Chinese gardens.
pub fn scholar_rock(seed: u32) -> Assembly {
    let s = seed as i32 * 17;
    let size = ivec3(22, 40, 18);
    let model = VoxelModel::from_fn(size, |p| {
        let t = p.y as f32 / size.y as f32;
        let q = vec3(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5);
        let axis = vec3(11.0 + (t * 5.0 + s as f32).sin() * 3.0, 0.0, 9.0 + (t * 4.0).cos() * 1.5);
        let flare = 0.62 + 0.38 * (t * 9.0 + s as f32).sin().abs();
        let r = 8.5 * flare * (1.0 - t * 0.35) * smoothstep(1.02, 0.86, t);
        let d = (q.x - axis.x).hypot((q.z - axis.z) * 1.25);
        let hole = fbm(q.x * 0.17 + q.z * 0.1, q.y * 0.15, s) > 0.64 && t > 0.12;
        if d > r || hole {
            return None;
        }
        Some(if hash(p.x / 3, p.y / 4, p.z / 3 + s) > 0.55 { Mat::RockDark } else { Mat::Rock })
    });
    let mut rock = Assembly::default();
    let tilt = Quat::from_rotation_z(0.08) * Quat::from_rotation_y(seed as f32);
    rock.push(Part::new(model, vec3(11.0, 2.0, 9.0), Vec3::ZERO, tilt, 0.1));
    rock
}

pub const BRIDGE_HALF_LENGTH: f32 = 5.0;
pub const BRIDGE_HALF_WIDTH: f32 = 1.3;

/// Height of the bridge deck above its base, `z` metres from the middle.
pub fn bridge_deck(z: f32) -> f32 {
    let t = (z / BRIDGE_HALF_LENGTH).clamp(-1.0, 1.0);
    1.75 * (1.0 - t * t).powf(0.8)
}

/// Stone bridge with a single round arch.
pub fn bridge() -> Assembly {
    let voxel = 0.125;
    let below = 12;
    let size = ivec3(24, 36, (BRIDGE_HALF_LENGTH * 2.0 / voxel) as i32);
    let model = VoxelModel::from_fn(size, |p| {
        let z = (p.z as f32 + 0.5) * voxel - BRIDGE_HALF_LENGTH;
        let y = (p.y - below) as f32 * voxel;
        let deck = bridge_deck(z);
        let edge = p.x < 2 || p.x >= size.x - 2;
        let post = edge && p.z.rem_euclid(10) < 2;
        let top = deck + if post { 0.62 } else if edge { 0.36 } else { 0.0 };
        if y >= top || z.hypot(y + 0.55) < 1.85 {
            return None;
        }
        let worn = hash(p.x / 3, p.y / 2, p.z / 4);
        Some(if !edge && y > deck - 0.2 && worn > 0.72 {
            Mat::Moss
        } else if z.hypot(y + 0.55) < 2.15 || worn > 0.62 {
            Mat::RockDark
        } else {
            Mat::Rock
        })
    });
    let mut bridge = Assembly::default();
    let pivot = vec3(size.x as f32 / 2.0, below as f32, size.z as f32 / 2.0);
    bridge.push(Part::new(model, pivot, Vec3::ZERO, Quat::IDENTITY, voxel));
    bridge
}

/// What a peak is made from. The rules ask where its foot is, without building all of it.
pub(crate) struct Pillar {
    height: i32,
    width: i32,
    phase: f32,
    salt: i32,
}

/// Size of a peak's voxels in metres, seen from afar.
const PEAK_VOXEL: f32 = 2.0;

pub(crate) fn pillar(seed: u32) -> Pillar {
    let mut rng = Rng::new(seed);
    let height = rng.range(34.0, 62.0) as i32;
    let width = rng.range(16.0, 26.0) as i32;
    Pillar { height, width, phase: rng.angle(), salt: seed as i32 * 7 }
}

impl Pillar {
    fn ledge(&self, layer: i32) -> f32 {
        hash(3, layer, self.salt) * 0.2
    }

    pub(crate) fn foot(&self, at: Vec2, yaw: f32, scale: f32) -> Solid {
        let half = self.width as f32 / 2.0 * PEAK_VOXEL * scale;
        let drift = Quat::from_rotation_y(yaw) * Vec3::X * self.phase.sin() * half * 0.14;
        Solid { at: at + vec2(drift.x, drift.z), radius: half * (0.86 + self.ledge(0)), lobes: (0.14, self.phase + yaw * 3.0) }
    }
}

/// Limestone pillar, with trees holding on to its ledges. `fine` cuts each of its voxels in as
/// many pieces, for those that stand close.
pub fn peak(seed: u32, fine: i32) -> Assembly {
    let pillar = pillar(seed);
    let (height, s, phase, half) = (pillar.height, pillar.salt, pillar.phase, pillar.width as f32 / 2.0);
    let size = IVec3::new(pillar.width, height + 5, pillar.width) * fine;
    let model = VoxelModel::from_fn(size, |small| {
        let p = small / fine;
        let at = (small.as_vec3() + 0.5) / fine as f32;
        let t = (at.y - 0.5).max(0.0) / height as f32;
        let (x, z) = (at.x - half, at.z - half);
        let drift = (t * 3.0 + phase).sin() * half * 0.14;
        let profile = 0.86 - 0.3 * t - 0.45 * smoothstep(0.72, 1.0, t) + pillar.ledge(p.y / 6);
        // Seen from close by, the rock is split in tall blocks.
        let split = if fine > 1 { 0.93 + 0.1 * hash(small.x / 5 + small.z / 7, small.y / 9, s) + 0.03 * hash(small.x / 2, small.y / 4, small.z / 2) } else { 1.0 };
        let lobes = 0.86 + 0.14 * (z.atan2(x) * 3.0 + phase + t * 2.0).sin();
        let r = half * profile * lobes * split;
        let d = (x - drift).hypot(z);
        let bush = hash(p.x / 3, p.y / 4 + s, p.z / 3);
        let leaves = || if fine > 1 && hash(small.x / 2, small.y / 2, small.z / 2) > 0.55 { Mat::LeafLight } else { Mat::LeafMid };
        if t < 1.0 && d < r {
            let top = d > r * 0.55 && (p.y % 6) >= 4 && bush > 0.45 || t > 0.9;
            Some(if top {
                leaves()
            } else if hash(p.x / 2, p.y / 5, p.z / 2 + s) > 0.6 {
                Mat::RockDark
            } else {
                Mat::Rock
            })
        } else if d < r + 1.6 && bush > 0.62 && t > 0.25 && t < 1.05 && (fine == 1 || hash(small.x / 2 + 9, small.y / 2, small.z / 2) > 0.2) {
            Some(leaves())
        } else {
            None
        }
    });
    let mut peak = Assembly::default();
    let half = half * fine as f32;
    peak.push(Part::new(model, vec3(half, 0.0, half), Vec3::ZERO, Quat::IDENTITY, PEAK_VOXEL / fine as f32));
    peak
}

/// A piece of land that floats: grass and a pine on top, rock that ends in a point below, and on some
/// a stream that falls into the clouds.
pub fn isle(seed: u32) -> Assembly {
    let mut rng = Rng::new(seed + 4000);
    let salt = seed as i32 * 17;
    let (half, deep) = (rng.range(8.0, 11.0), rng.range(13.0, 18.0));
    let voxel = 0.7;
    let size = IVec3::new((half * 2.0) as i32 + 4, deep as i32 + 3, (half * 2.0) as i32 + 4);
    let centre = size.x as f32 / 2.0;
    let model = VoxelModel::from_fn(size, |p| {
        let (x, z) = (p.x as f32 + 0.5 - centre, p.z as f32 + 0.5 - centre);
        let t = p.y as f32 / deep;
        // Rock hangs in tall blocks, so it narrows by steps.
        let block = hash(p.x / 2, salt, p.z / 2);
        let wide = half * (0.12 + 0.88 * t.clamp(0.0, 1.0).powf(0.7)) * (0.86 + 0.14 * (z.atan2(x) * 3.0 + seed as f32).sin()) - block * 1.6;
        if x.hypot(z) > wide || p.y as f32 > deep + (hash(p.x / 4, salt, p.z / 4) * 1.6).floor() {
            return None;
        }
        Some(match p.y as f32 {
            y if y >= deep - 0.5 => Mat::Moss,
            y if y > deep - 2.5 && hash(p.x, p.y, p.z + salt) > 0.35 => Mat::MossDark,
            _ if hash(p.x / 2, p.y / 4, p.z / 2 + salt) > 0.6 => Mat::RockDark,
            _ => Mat::Rock,
        })
    });
    let mut isle = Assembly::default();
    isle.push(Part::new(model, vec3(centre, deep, centre), Vec3::ZERO, Quat::IDENTITY, voxel));
    for i in 0..2 {
        let at = Quat::from_rotation_y(rng.angle()) * vec3(half * voxel * 0.35 * i as f32, 0.6, 0.0);
        let grown = Affine3A::from_scale_rotation_translation(Vec3::splat(1.5 - i as f32 * 0.6), Quat::from_rotation_y(rng.angle()), at);
        crate::flora::pine(seed + i * 3, crate::flora::FAR).transformed(grown).for_each(|part| isle.push(part));
    }
    if seed % 2 == 1 {
        let fall = VoxelModel::from_fn(IVec3::new(4, 90, 2), |p| {
            // Wears out as it falls.
            (p.y as f32 > 88.0 * hash(p.x, salt, p.z) - 30.0).then_some(if hash(p.x, p.y / 6, salt) > 0.7 { Mat::Ice } else { Mat::Water })
        });
        let edge = half * voxel * 0.74;
        isle.push(Part::new(fall, vec3(2.0, 89.0, 1.0), vec3(0.0, 0.4, edge), Quat::IDENTITY, 0.45));
    }
    isle
}

/// What is left of a giant: a stump with its rings, or a piece of the trunk that lies beside it.
pub fn stump(variant: u32) -> Assembly {
    let salt = variant as i32 * 31 + 7;
    let mut out = Assembly::default();
    let bark = move |p: IVec3| match hash(p.x + p.z * 2, p.y / 5, salt) {
        v if v > 0.7 => Mat::Moss,
        v if v > 0.4 => Mat::BarkDark,
        _ => Mat::Bark,
    };
    let rings = |r: f32| if (r * 0.8).sin() > 0.35 { Mat::Earth } else { Mat::Path };
    if variant % 5 < 3 {
        let tall = 7 + (hash(salt, 1, 2) * 6.0) as i32;
        out.push(Part::new(VoxelModel::from_fn(ivec3(18, tall + 4, 18), |p| {
            let (x, z) = (p.x as f32 - 8.5, p.z as f32 - 8.5);
            let (r, turn) = (x.hypot(z), z.atan2(x));
            // Roots spread at its foot, and one side was torn higher than the other.
            let foot = (1.0 - p.y as f32 / 5.0).max(0.0) * (1.3 + (turn * 5.0 + salt as f32).sin() * 1.9);
            let top = tall as f32 + (turn + salt as f32).sin() * 1.6 + hash(p.x / 2, salt, p.z / 2) * 1.4;
            if r > 5.6 + foot || p.y as f32 > top {
                return None;
            }
            Some(if r < 4.6 && p.y as f32 > top - 1.2 { rings(r) } else { bark(p) })
        }), vec3(9.0, 1.0, 9.0), Vec3::ZERO, Quat::from_rotation_z(0.05), 0.1));
    } else {
        let long = 20 + (hash(salt, 1, 2) * 8.0) as i32;
        out.push(Part::new(VoxelModel::from_fn(ivec3(11, 11, long), |p| {
            let r = (p.x as f32 - 5.0).hypot(p.y as f32 - 5.0) + (hash(p.x / 2, p.y / 2, p.z / 6 + salt) - 0.5) * 0.8;
            let end = p.z == 0 || p.z == long - 1;
            // Hollow, as old wood is.
            (r < 5.0 && r > if end { 1.9 } else { 2.6 }).then(|| if end && r < 4.2 { rings(r) } else if p.y > 8 && hash(p.x, salt, p.z / 3) > 0.35 { Mat::Moss } else { bark(p) })
        }), vec3(5.5, 1.6, long as f32 / 2.0), Vec3::ZERO, Quat::from_rotation_x(0.04), 0.1));
    }
    // Mushrooms on its side, like steps.
    for i in 0..4 {
        let turn = Quat::from_rotation_y(i as f32 * 0.55 + salt as f32);
        let reach = if variant % 5 < 3 { 0.6 } else { 0.45 };
        out.push(Part::new(VoxelModel::from_fn(ivec3(6, 2, 4), |p| {
            let r = (p.x as f32 - 2.5).hypot(p.z as f32 * 0.9);
            (r < 3.0).then_some(if p.y == 1 { Mat::Ochre } else { Mat::Flower })
        }), vec3(3.0, 0.0, 0.0), turn * Vec3::Z * reach + Vec3::Y * (0.2 + i as f32 * 0.12), turn, 0.06));
    }
    out
}

/// A handful of flowers of one colour on thin stems. From `afar` each is one voxel of colour.
pub fn flowers(variant: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(variant * 71 + 9);
    let (petal, heart) = [(Mat::Flower, Mat::Ochre), (Mat::ClothLight, Mat::Flower), (Mat::Ochre, Mat::Earth), (Mat::Flower, Mat::Ochre), (Mat::Cloth, Mat::ClothLight), (Mat::Petal, Mat::Flower)][variant as usize % 6];
    let mut out = Assembly::default();
    for _ in 0..7 {
        let at = Quat::from_rotation_y(rng.angle()) * Vec3::Z * rng.range(0.05, 0.5);
        let tall = rng.range(4.0, 8.0) as i32;
        let lean = Quat::from_euler(glam::EulerRot::XYZ, rng.range(-0.3, 0.3), rng.angle(), rng.range(-0.3, 0.3));
        if afar {
            let bloom = VoxelModel::from_fn(ivec3(1, 1, 1), |_| Some(petal));
            let stem = VoxelModel::from_fn(ivec3(1, tall - 1, 1), |_| Some(Mat::LeafMid));
            out.push(Part::new(stem, vec3(0.5, 0.0, 0.5), at, lean, 0.055));
            out.push(Part::new(bloom, vec3(0.5, 0.0, 0.5), at + lean * Vec3::Y * (tall - 1) as f32 * 0.055, lean, 0.13));
            continue;
        }
        out.push(Part::new(VoxelModel::from_fn(ivec3(3, tall + 1, 3), |p| match p {
            _ if p.y < tall - 1 => (p.x == 1 && p.z == 1).then_some(Mat::LeafMid),
            // Four petals around a heart that stands out.
            _ if p.x == 1 && p.z == 1 => Some(if p.y == tall { heart } else { petal }),
            _ => (p.y == tall - 1 && (p.x == 1 || p.z == 1)).then_some(petal),
        }), vec3(1.5, 0.0, 1.5), at, lean, 0.055));
    }
    out
}

/// A ring of mushrooms. Those of the last kind shine a little where the forest is darkest.
/// From `afar` a cap is a single block.
pub fn mushrooms(variant: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(variant * 53 + 4);
    let cap = [Mat::Ochre, Mat::Path, Mat::Sprout][variant as usize % 3];
    let mut out = Assembly::default();
    for i in 0..5 {
        let at = Quat::from_rotation_y(i as f32 * 1.26 + rng.range(-0.4, 0.4)) * Vec3::Z * rng.range(0.12, 0.42);
        let (tall, wide) = (rng.range(2.0, 5.0) as i32, rng.range(1.6, 3.1));
        if afar {
            let foot = VoxelModel::from_fn(ivec3(1, 1, 1), |_| Some(Mat::Flower));
            let top = VoxelModel::from_fn(ivec3(1, 1, 1), |_| Some(cap));
            let wide = Affine3A::from_scale(vec3(wide * 0.1, 0.09, wide * 0.1));
            out.push(Part::new(foot, vec3(0.5, 0.0, 0.5), at, Quat::IDENTITY, tall as f32 * 0.06));
            let mut top = Part::new(top, vec3(0.5, 0.0, 0.5), Vec3::ZERO, Quat::IDENTITY, 1.0);
            top.transform = Affine3A::from_translation(at + Vec3::Y * tall as f32 * 0.06) * wide * top.transform;
            out.push(top);
            rng.range(0.0, 1.0);
            continue;
        }
        out.push(Part::new(VoxelModel::from_fn(ivec3(7, tall + 3, 7), |p| {
            let r = (p.x as f32 - 3.0).hypot(p.z as f32 - 3.0);
            let up = p.y - tall;
            match up {
                ..0 => (r < 0.8).then_some(Mat::Flower),
                _ => (r < wide - up as f32 * 0.9).then(|| if cap == Mat::Ochre && hash(p.x, i, p.z) > 0.75 { Mat::Flower } else { cap }),
            }
        }), vec3(3.5, 0.0, 3.5), at, Quat::from_rotation_z(rng.range(-0.2, 0.2)), 0.06));
    }
    out
}

/// A gourd light on a post of stone, for whoever walks at night.
pub fn wayside() -> Assembly {
    let mut out = Assembly::default();
    out.push(Part::new(VoxelModel::from_fn(ivec3(8, 17, 8), |p| {
        let q = vec2(p.x as f32 - 3.5, p.z as f32 - 3.5).abs();
        let wide = if p.y < 3 { 3.9 } else if p.y > 14 { 3.3 } else { 1.9 };
        (q.max_element() < wide && q.element_sum() < wide * 1.7).then(|| if p.y == 2 && q.max_element() > 2.0 { Mat::Moss } else if hash(p.x / 2, p.y / 3, p.z / 2) > 0.6 { Mat::RockDark } else { Mat::Rock })
    }), vec3(4.0, 2.0, 4.0), Vec3::ZERO, Quat::from_rotation_z(0.04), 0.06));
    out.push(Part::new(VoxelModel::from_fn(ivec3(9, 12, 9), |p| {
        let (r, y) = ((p.x as f32 - 4.0).hypot(p.z as f32 - 4.0), p.y as f32);
        let round = |middle: f32, wide: f32| (wide * wide - (y - middle).powi(2)).max(0.0).sqrt();
        let rib = ((p.z as f32 - 4.0).atan2(p.x as f32 - 4.0) * 3.0).cos() > 0.6;
        (r < round(3.4, 3.9).max(round(8.4, 2.5)).max(if y > 9.0 { 0.8 } else { 0.0 })).then_some(match () {
            _ if y > 10.0 => Mat::BarkDark,
            _ if (6.0..7.0).contains(&y) => Mat::CinnabarDark,
            _ if rib => Mat::Cinnabar,
            _ => Mat::Glow,
        })
    }), vec3(4.5, 0.0, 4.5), Vec3::Y * 0.9, Quat::IDENTITY, 0.06));
    out
}

/// Radius of the foot of a tower of the canyon, half the span of an arch and half the width of its
/// legs, in metres.
pub(crate) const BUTTE: f32 = 6.0;
pub(crate) const SPAN: f32 = 7.5;
pub(crate) const LEG: f32 = 2.0;

/// The layer of the canyon's rock at this height.
fn banded(y: f32) -> Mat {
    stratum(y, Vec2::ZERO).1
}

/// A tower left standing when the gorge was cut: layer upon layer, hard ones jutting out, with a
/// flat top that grows a little grass. `fine` cuts each voxel in as many pieces.
pub fn butte(seed: u32, fine: i32) -> Assembly {
    let mut rng = Rng::new(seed + 70);
    let s = seed as i32 * 11;
    let voxel = 0.9 / fine as f32;
    let high = rng.range(15.0, 27.0);
    let (turn, lean) = (rng.angle(), rng.range(0.0, 0.8));
    let wide = (BUTTE * 2.4 / voxel) as i32;
    let size = ivec3(wide, ((high + 3.0) / voxel) as i32, wide);
    let half = wide as f32 / 2.0;
    let model = VoxelModel::from_fn(size, |p| {
        let at = (p.as_vec3() + 0.5 - vec3(half, 0.0, half)) * voxel;
        let y = at.y - 2.0;
        let t = (y / high).clamp(0.0, 1.0);
        let mat = banded(y * 1.4 + seed as f32 * 3.0);
        // It narrows in three steps, and the soft layers are worn deeper.
        let step = if t < 0.42 { 1.0 } else if t < 0.72 { 0.8 } else if t < 0.93 { 0.58 } else { 0.7 };
        let worn = match mat {
            Mat::Earth | Mat::RockDark => 0.9,
            Mat::Path => 1.07,
            _ => 1.0,
        };
        let drift = Vec2::from_angle(turn) * lean * t * t * 2.0;
        let q = vec2(at.x, at.z) - drift;
        let lobes = 0.84 + 0.12 * (q.to_angle() * 3.0 + turn + y * 0.05).sin() + 0.08 * hash(p.x / fine / 2 + s, p.y / fine / 3, p.z / fine / 2);
        let r = BUTTE * step * worn * lobes * (1.0 + (1.0 - t * 6.0).max(0.0) * 0.25);
        let grass = y > high && y < high + 0.9 && q.length() < r * 0.75 && hash(p.x, s, p.z) > 0.72;
        if y > high {
            return grass.then_some(Mat::Grass);
        }
        (q.length() < r).then_some(if y > high - 0.9 { Mat::Moss } else { mat })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, vec3(half, 2.0 / voxel, half), Vec3::ZERO, Quat::IDENTITY, voxel));
    out
}

/// An arch that water and wind cut through a wall of rock. It stands across the x axis.
pub fn arch(seed: u32, fine: i32) -> Assembly {
    let mut rng = Rng::new(seed + 80);
    let s = seed as i32 * 13;
    let voxel = 0.62 / fine as f32;
    let (rise, deep) = (rng.range(7.6, 9.6), rng.range(1.5, 2.1));
    let size = ivec3(((SPAN + 4.0) * 2.0 / voxel) as i32, ((rise + 9.0) / voxel) as i32, (7.0 / voxel) as i32);
    let middle = vec3(size.x as f32 / 2.0, 3.0 / voxel, size.z as f32 / 2.0);
    let model = VoxelModel::from_fn(size, |p| {
        let at = (p.as_vec3() + 0.5 - middle) * voxel;
        let rough = hash(p.x / fine / 2 + s, p.y / fine / 2, p.z / fine / 2);
        let layer = banded(at.y * 1.3 + seed as f32 * 2.0);
        let worn = if matches!(layer, Mat::Earth | Mat::RockDark) { 0.8 } else { 1.0 };
        // Warmer and paler than the cliffs, to stand out in front of them.
        let mat = match layer {
            Mat::RockDark => Mat::Earth,
            Mat::Earth => Mat::Rock,
            Mat::Rock => Mat::Ochre,
            other => other,
        };
        // Thick at the feet, thin where it leaps.
        let up = (at.y / rise).clamp(0.0, 1.0);
        let thick = (LEG - up * 0.55 + rough * 0.6) * worn;
        let across = if at.y <= 0.0 { (at.x.abs() - SPAN).abs() } else { ((at.x / SPAN).hypot(at.y / rise) - 1.0).abs() * SPAN.min(rise) };
        let bow = (at.x * 0.3 + seed as f32).sin() * 0.5;
        let ring = across < thick && (at.z - bow).abs() < (deep + 0.9 * (1.0 - up)) * worn + rough * 0.5;
        // What is left of the wall on top of it.
        let cap = at.y > rise - 0.4 && at.y < rise + 1.2 + (at.x * 0.45 + seed as f32).sin() * 0.7 + rough && at.x.abs() < SPAN * 0.55 - (at.y - rise) * 1.6 && (at.z - bow).abs() < deep * worn + rough * 0.5;
        if !(ring || cap) {
            return None;
        }
        let top = at.y > rise + 0.8 && rough > 0.55;
        Some(if top { Mat::Moss } else { mat })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, middle, Vec3::ZERO, Quat::IDENTITY, voxel));
    out
}

/// A stack of striped stones, narrow at the neck and wide above, as the wind carves them.
pub fn hoodoo(seed: u32) -> Assembly {
    let mut rng = Rng::new(seed + 90);
    let s = seed as i32 * 19;
    let high = rng.range(17.0, 30.0);
    let (turn, lean) = (rng.angle(), rng.range(0.5, 2.0));
    let size = ivec3(18, high as i32 + 2, 18);
    let model = VoxelModel::from_fn(size, |p| {
        let t = p.y as f32 / high;
        let at = vec2(p.x as f32 - 8.5, p.z as f32 - 8.5) - Vec2::from_angle(turn) * lean * (t * 4.0).sin();
        let neck = 0.62 + 0.38 * ((p.y as f32 * 0.55 + seed as f32).sin()).abs();
        // A wide hat of harder stone on top.
        let r = if t > 0.84 { 6.0 } else { 7.0 * (1.0 - t * 0.45) * neck };
        let rough = hash(p.x / 2 + s, p.y / 3, p.z / 2) * 1.2;
        (at.length() + rough < r && t <= 1.0).then(|| if t > 0.84 { Mat::RockDark } else { banded(p.y as f32 * 0.16 + seed as f32) })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, vec3(9.0, 1.5, 9.0), Vec3::ZERO, Quat::from_rotation_z(0.04), 0.16));
    out
}

/// A slab that fell from a cliff, its layers still to be seen.
pub fn slab(seed: u32) -> Assembly {
    let mut rng = Rng::new(seed + 95);
    let r = vec3(rng.range(5.0, 9.0), rng.range(2.0, 4.0), rng.range(4.0, 7.0));
    let size = (r * 2.0).ceil().as_ivec3() + 2;
    let s = seed as i32;
    let model = VoxelModel::from_fn(size, |p| {
        let q = (p.as_vec3() + 0.5 - size.as_vec3() / 2.0) / r;
        let d = q.x.abs().powf(4.0) + q.y.abs().powf(4.0) + q.z.abs().powf(4.0);
        if d.powf(0.25) + hash(p.x / 3 + s, p.y / 2, p.z / 3) * 0.22 > 1.0 {
            return None;
        }
        Some(banded(p.y as f32 * 0.22 + seed as f32))
    });
    let tilt = Quat::from_euler(glam::EulerRot::XYZ, rng.range(-0.35, 0.35), rng.angle(), rng.range(-0.35, 0.35));
    let mut out = Assembly::default();
    out.push(Part::new(model, size.as_vec3() * vec3(0.5, 0.35, 0.5), Vec3::ZERO, tilt, 0.15));
    out
}

/// A dry bush: a low dome of small leaves and straw on bare twigs. From `afar` its voxels are twice
/// as large.
pub fn sage(seed: u32, afar: bool) -> Assembly {
    let salt = seed as i32 * 41;
    let (cells, voxel) = if afar { (8, 0.16) } else { (16, 0.08) };
    let half = cells as f32 / 2.0;
    let model = VoxelModel::from_fn(ivec3(cells, cells * 5 / 8, cells), |p| {
        let q = vec3(p.x as f32 + 0.5 - half, p.y as f32 * 1.35, p.z as f32 + 0.5 - half) / half;
        let lumps = 0.78 + hash(p.x / 3 + salt, p.y / 3, p.z / 3) * 0.3;
        let d = q.length();
        if d > lumps || d < lumps - 0.38 && p.y > 1 || hash(p.x, p.y + salt, p.z) > 0.62 {
            return None;
        }
        Some(match hash(p.x / 2, salt, p.z / 2) {
            _ if p.y < 2 => Mat::Bark,
            v if v > 0.62 => Mat::Grass,
            v if v > 0.3 => Mat::LeafMid,
            _ => Mat::LeafLight,
        })
    });
    let mut out = Assembly::default();
    out.push(Part::new(model, vec3(half, 0.5, half), Vec3::ZERO, Quat::IDENTITY, voxel).swaying(0.02));
    out
}
