use crate::noise::{Rng, fbm, hash, smoothstep};
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use glam::{IVec3, Quat, Vec3, ivec3, vec3};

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

/// Limestone pillar for the horizon, with trees holding on to its ledges.
pub fn peak(seed: u32) -> Assembly {
    let mut rng = Rng::new(seed);
    let s = seed as i32 * 7;
    let height = rng.range(34.0, 62.0) as i32;
    let width = rng.range(16.0, 26.0) as i32;
    let size = IVec3::new(width, height + 5, width);
    let (phase, half) = (rng.angle(), width as f32 / 2.0);
    let model = VoxelModel::from_fn(size, |p| {
        let t = p.y as f32 / height as f32;
        let (x, z) = (p.x as f32 + 0.5 - half, p.z as f32 + 0.5 - half);
        let drift = (t * 3.0 + phase).sin() * half * 0.14;
        let angle = z.atan2(x);
        let ledge = hash(3, p.y / 6, s) * 0.2;
        let profile = 0.86 - 0.3 * t - 0.45 * smoothstep(0.72, 1.0, t) + ledge;
        let r = half * profile * (0.86 + 0.14 * (angle * 3.0 + phase + t * 2.0).sin());
        let d = (x - drift).hypot(z);
        let bush = hash(p.x / 3, p.y / 4 + s, p.z / 3);
        if t < 1.0 && d < r {
            let top = d > r * 0.55 && (p.y % 6) >= 4 && bush > 0.45 || t > 0.9;
            Some(if top {
                Mat::LeafMid
            } else if hash(p.x / 2, p.y / 5, p.z / 2 + s) > 0.6 {
                Mat::RockDark
            } else {
                Mat::Rock
            })
        } else if d < r + 1.6 && bush > 0.62 && t > 0.25 && t < 1.05 {
            Some(Mat::LeafMid)
        } else {
            None
        }
    });
    let mut peak = Assembly::default();
    peak.push(Part::new(model, vec3(half, 0.0, half), Vec3::ZERO, Quat::IDENTITY, 2.0));
    peak
}
