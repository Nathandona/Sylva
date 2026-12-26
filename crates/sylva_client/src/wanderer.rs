//! The wanderer's body, limb by limb. Only shapes: `hero.rs` moves them.
//!
//! Limbs face -z and hang from their joint, which is their origin. Joints are placed in
//! units of `UNIT`, voxels are finer.

use bevy::prelude::*;
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

/// The length poses are measured in.
pub const UNIT: f32 = 0.06;
const VOXEL: f32 = 0.04;

fn solid(x: i32, y: i32, z: i32, f: impl FnMut(IVec3) -> Option<Mat>) -> VoxelModel {
    VoxelModel::from_fn(IVec3::new(x, y, z), f)
}

/// Puts the voxel `pivot` of a model at `at`, in units.
fn part(model: VoxelModel, pivot: [f32; 3], at: [f32; 3], rotation: Quat) -> Part {
    Part::new(model, pivot.into(), Vec3::from(at) * UNIT, rotation, VOXEL)
}

/// Distance from the middle in a shape between a ball and a box.
fn rounded(p: Vec3, half: Vec3) -> f32 {
    let q = (p / half).abs();
    (q.x.powi(4) + q.y.powi(4) + q.z.powi(4)).powf(0.25)
}

/// Robe with a crossed collar, sash, short skirt, satchel and gourd flask.
pub fn torso() -> Assembly {
    let mut body = Assembly::default();
    let robe = solid(15, 17, 11, |p| {
        let (x, z) = (p.x as f32 - 7.0, p.z as f32 - 5.0);
        let y = p.y as f32;
        let sash = (2..6).contains(&p.y);
        // Narrow at the waist, broad at the shoulders.
        let wide = if sash { 5.6 } else { 5.0 + (y - 5.0).max(0.0) * 0.16 };
        if rounded(Vec3::new(x, 0.0, z), Vec3::new(wide, 1.0, 4.1)) > 1.0 {
            return None;
        }
        if sash {
            return Some(if p.y == 4 { Mat::Ochre } else { Mat::BarkDark });
        }
        // The left side closes over the right one.
        let over = -4.0 + (16.0 - y) * 0.85;
        let under = 4.0 - (16.0 - y) * 0.85;
        let front = z < 0.0 && y > 5.0;
        Some(if front && (x - over).abs() < 1.0 {
            Mat::Flower
        } else if front && x > over && (x - under).abs() < 1.0 {
            Mat::ClothLight
        } else {
            Mat::Cloth
        })
    });
    body.push(part(robe, [7.5, 0.0, 5.5], [0.0; 3], Quat::IDENTITY));

    // Split at the front and sides, so the legs can move.
    let skirt = solid(19, 9, 16, |p| {
        let (x, z) = (p.x as f32 - 9.0, p.z as f32 - 7.5);
        let flare = (8 - p.y) as f32 * 0.24;
        let r = rounded(Vec3::new(x, 0.0, z), Vec3::new(5.7 + flare, 1.0, 4.4 + flare));
        // Trousers fill the top of it.
        if r < 0.8 && p.y > 4 {
            return Some(Mat::Ink);
        }
        let split = p.y < 7 && (x.abs() < 1.0 && z < 0.0 || z.abs() < 0.6);
        (r < 1.0 && r > 0.72 && !split).then_some(if p.y == 0 { Mat::ClothLight } else { Mat::Cloth })
    });
    body.push(part(skirt, [9.5, 8.0, 8.0], [0.0, 1.8, 0.0], Quat::IDENTITY));

    let mut knot = VoxelModel::new(5, 9, 2);
    knot.fill([1, 6, 0], [4, 9, 2], Mat::Ochre);
    knot.fill([0, 1, 1], [2, 7, 2], Mat::Ochre);
    knot.fill([3, 0, 1], [5, 6, 2], Mat::Ochre);
    knot.fill([0, 1, 1], [2, 2, 2], Mat::Bark);
    knot.fill([3, 0, 1], [5, 1, 2], Mat::Bark);
    body.push(part(knot, [2.5, 7.0, 2.0], [-1.8, 2.4, -2.9], Quat::from_rotation_z(0.1)).swaying(0.006));

    let satchel = solid(5, 7, 8, |p| {
        let flap = p.y > 2 && p.x >= 3;
        let corner = p.y == 0 && (p.z == 0 || p.z == 7);
        (!corner).then_some(match () {
            _ if p.x == 4 && p.y == 3 && (3..5).contains(&p.z) => Mat::Ochre,
            _ if flap => Mat::Bark,
            _ => Mat::BarkDark,
        })
    });
    body.push(part(satchel, [0.0, 5.0, 4.0], [3.6, 1.6, 0.8], Quat::from_rotation_z(-0.12)));

    let flask = solid(5, 10, 5, |p| {
        let flat = Vec2::new(p.x as f32 - 2.0, p.z as f32 - 2.0).length();
        let radius = [1.6, 2.5, 2.6, 2.3, 1.2, 1.7, 1.7, 1.0, 0.5, 0.5][p.y as usize];
        (flat <= radius).then_some(match p.y {
            4 => Mat::Cinnabar,
            8.. => Mat::BarkDark,
            _ => Mat::Ochre,
        })
    });
    body.push(part(flask, [2.5, 9.0, 2.5], [-4.6, 2.4, -1.2], Quat::from_rotation_z(-0.18)));
    body
}

/// Loose trousers, down to the knee.
pub fn thigh() -> Assembly {
    let model = solid(7, 9, 7, |p| {
        let q = Vec2::new(p.x as f32 - 3.0, p.z as f32 - 3.0).abs();
        let half = if p.y < 2 { 2.2 } else { 2.7 };
        (q.x.max(q.y) <= half && q.x + q.y <= half * 1.6).then_some(Mat::Ink)
    });
    let mut out = Assembly::default();
    out.push(part(model, [3.5, 8.0, 3.5], [0.0; 3], Quat::IDENTITY));
    out
}

/// Cloth wraps around the shin, and a boot.
pub fn shin() -> Assembly {
    let model = solid(5, 9, 8, |p| {
        let side = p.x == 0 || p.x == 4;
        let inside = match p.y {
            0 | 1 => !(side && (p.z == 0 || p.z == 7)),
            2 | 3 => p.z > 2 && !(side && p.z == 7),
            _ => p.z > 2 && p.z < 7 && !(side && (p.z == 3 || p.z == 6)),
        };
        inside.then_some(match p.y {
            0 => Mat::BarkDark,
            1 | 2 => Mat::Bark,
            3 => Mat::BarkDark,
            5 | 7 => Mat::Path,
            _ => Mat::Earth,
        })
    });
    let mut out = Assembly::default();
    out.push(part(model, [2.5, 7.5, 5.0], [0.0; 3], Quat::IDENTITY));
    out
}

/// Length of a thigh, and of a shin with its boot, in units.
pub const THIGH: f32 = 5.0;
pub const SHIN: f32 = 5.0;

/// Sleeve, wrapped wrist and hand. The elbow is bent by `bend`.
pub fn arm(bend: f32) -> Assembly {
    let square = |p: IVec3, half: f32| {
        let q = Vec2::new(p.x as f32 - 3.0, p.z as f32 - 3.0).abs();
        q.x.max(q.y) <= half && q.x + q.y <= half * 1.6
    };
    let upper = solid(7, 9, 7, |p| square(p, if p.y < 2 { 1.8 } else { 2.2 }).then_some(Mat::Cloth));
    let fore = solid(7, 9, 7, |p| {
        let half = [1.0, 1.2, 1.2, 1.4, 1.4, 2.6, 2.4, 2.0, 1.8][p.y as usize];
        square(p, half).then_some(match p.y {
            0..=2 => Mat::Skin,
            3 | 4 => Mat::Earth,
            5 => Mat::ClothLight,
            _ => Mat::Cloth,
        })
    });
    let mut out = Assembly::default();
    out.push(part(upper, [3.5, 8.0, 3.5], [0.0; 3], Quat::IDENTITY));
    out.push(part(fore, [3.5, 8.0, 3.5], [0.0, -4.4, 0.0], Quat::from_rotation_x(bend)));
    out
}

/// Length of the cloak, in its own voxels.
pub const CLOAK_LENGTH: f32 = 26.0;

/// How many voxels below the top of the cloak a height is, in metres.
pub fn cloak_down(y: f32) -> f32 {
    0.5 - y / VOXEL
}

/// A point of the cloak without its folds, `turn` around it and `down` from its top.
pub fn cloak_surface(turn: f32, down: f32) -> Vec3 {
    let (sin, cos) = turn.sin_cos();
    Vec3::new(cos * (7.0 + down * 0.15), 0.5 - down, sin * (5.4 + down * 0.2)) * VOXEL
}

/// A long worn cloak under a darker cape cut like leaves. `cloth.rs` makes them flow.
pub fn cloak() -> Assembly {
    let mut out = Assembly::default();
    let cloth = |length: i32, extra: f32, cape: bool| {
        solid(33, length, 31, move |p| {
            let down = (length - 1 - p.y) as f32;
            let (x, z) = (p.x as f32 - 16.0, p.z as f32 - 13.0);
            let angle = z.atan2(x);
            let fold = (angle * 7.0 + (down * 0.1).sin()).cos();
            // Rounds over the shoulders, then falls.
            let shoulder = 1.0 - 0.4 * (1.0 - (down / 4.0).min(1.0)).powi(2);
            let deep = 1.0 + fold * 0.0032 * down;
            let wide = (7.6 + extra + down * 0.15) * shoulder * deep;
            let long = (6.0 + extra + down * 0.2) * shoulder * deep;
            let r = (x / wide).hypot(z / long);
            let thick = if down < 2.0 { 0.6 } else { 1.7 / wide };
            let open = z < -1.0 && x.abs() < if cape { 0.5 + down * 0.4 } else { 4.6 + down * 0.1 };
            if r > 1.0 || r < 1.0 - thick || (open && down > 1.0) {
                return None;
            }
            // The cape ends in pointed leaves, the cloak is torn by brambles.
            let hem = if cape {
                (angle * 4.0).cos().abs() * 5.0
            } else {
                let strip = hash((angle * 4.0 + 20.0) as i32, 5, 0);
                strip * strip * 6.0
            };
            if (p.y as f32) < hem {
                return None;
            }
            let outside = r > 1.0 - thick * 0.55;
            Some(if cape || !outside || fold < -0.75 { Mat::CinnabarDark } else { Mat::Cinnabar })
        })
    };
    out.push(part(cloth(27, 0.0, false), [16.5, 26.0, 13.5], [0.0; 3], Quat::IDENTITY));
    out.push(part(cloth(12, 1.2, true), [16.5, 11.0, 13.5], [0.0, 0.4, 0.0], Quat::IDENTITY));
    out
}

/// Wound up to the nose and pinned.
pub fn scarf() -> Assembly {
    let mut out = Assembly::default();
    let scarf = solid(17, 6, 17, |p| {
        let (x, z) = (p.x as f32 - 8.0, p.z as f32 - 8.0);
        let ring = ((x / 6.4).hypot(z / 6.2) - 0.86) * 6.0;
        let turn = (z.atan2(x) * 3.0 + p.y as f32 * 1.4).sin();
        (ring.hypot((p.y as f32 - 2.5) * 0.8) < 2.0)
            .then_some(if turn > 0.7 { Mat::CinnabarDark } else { Mat::Cinnabar })
    });
    out.push(part(scarf, [8.5, 2.5, 8.5], [0.0, 0.9, -0.3], Quat::from_rotation_x(-0.12)));

    let clasp = solid(5, 4, 1, |p| {
        let half = [0, 1, 1, 0][p.y as usize];
        ((p.x - 2).abs() <= half).then_some(if p.x == 2 { Mat::Ochre } else { Mat::LeafMid })
    });
    out.push(part(clasp, [2.5, 2.0, 0.5], [0.0, -1.2, -4.9], Quat::from_rotation_z(0.35)));
    out
}

const HAT_RADIUS: f32 = 16.0;

/// Height of the hat's top, `r` voxels from its middle.
fn hat_height(r: f32) -> f32 {
    if r < 10.5 { 8.6 - r * 0.5 } else { 3.35 - (r - 10.5) * 0.2 }
}

/// Face, hair, hat and the sapling that lives on it.
pub fn head() -> Assembly {
    let mut out = Assembly::default();
    // Voxel y of the hat's rim, counted from the chin.
    let rim = 8.0;
    let skull = solid(13, 13, 13, |p| {
        let (x, y, z) = (p.x as f32 - 6.0, p.y as f32, p.z as f32 - 6.0);
        let under_hat = y < rim + hat_height(x.hypot(z)) - 2.5;
        let hair = rounded(Vec3::new(x, y - 5.5, z), Vec3::new(5.9, 7.5, 6.2)) < 1.0;
        let jaw = 4.4 + y.min(3.0) * 0.25;
        let face = rounded(Vec3::new(x, y - 5.0, z), Vec3::new(jaw, 6.0, 5.4)) < 1.0;
        if !under_hat || !hair {
            return None;
        }
        // Uneven fringe, and locks in front of the ears.
        let strand = [2, 2, 1, 0, 1, 1, 0, 0, 0, 1, 1, 2, 2][p.x as usize];
        let fringe = z < -3.0 && p.y >= 7 - strand;
        let lock = z >= -3.0 && x.abs() > 4.0 && p.y >= 1 + (p.z % 3);
        let behind = z > 0.0;
        if fringe || lock || behind {
            return Some(if hash(p.x, 3, p.z / 2) > 0.7 { Mat::Ink } else { Mat::Hair });
        }
        if !face {
            return None;
        }
        // Narrow eyes, just above the scarf.
        let eye = z < -4.0 && (p.y == 5 || p.y == 4) && (1.5..3.5).contains(&x.abs());
        Some(if eye { Mat::Ink } else { Mat::Skin })
    });
    out.push(part(skull, [6.5, 0.0, 6.5], [0.0; 3], Quat::IDENTITY));

    let tilt = Quat::from_rotation_x(-0.03) * Quat::from_rotation_z(-0.06);
    let hat = solid(37, 11, 37, |p| {
        let (x, z) = (p.x as f32 - 18.0, p.z as f32 - 18.0);
        let r = x.hypot(z);
        let angle = z.atan2(x) + std::f32::consts::PI;
        // Rings of bark plates, each sliding over the next.
        let ring = (r / 3.4) as i32;
        let slide = (r / 3.4).fract();
        let turn = angle * (3 + ring * 2) as f32 / std::f32::consts::TAU + ring as f32 * 0.37;
        // Leaves around the rim, every other one longer and higher.
        let leaf = angle * 18.0 / std::f32::consts::TAU;
        let (which, across) = (leaf as i32, (leaf.fract() - 0.5).abs() * 2.0);
        let long = which % 2 == 0;
        let is_leaf = r > 9.6;
        let tip = if long { HAT_RADIUS } else { HAT_RADIUS - 2.2 };
        if is_leaf && (r - 9.6) / (tip - 9.6) > 1.0 - across.powi(2) * 0.7 {
            return None;
        }
        let top = hat_height(r) + if is_leaf { if long { 0.9 } else { 0.0 } } else { slide * 0.9 };
        let y = p.y as f32 - 0.5;
        if y > top || y < top - 1.9 {
            return None;
        }
        Some(if is_leaf {
            if long { Mat::LeafMid } else { Mat::LeafDark }
        } else if slide > 0.82 || turn.fract() < 0.1 {
            Mat::BarkDark
        } else if hash(ring, turn as i32, 4) > 0.75 {
            Mat::Earth
        } else {
            Mat::Bark
        })
    });
    let rim_at = [0.0, rim / 1.5, 0.0];
    out.push(part(hat, [18.5, 2.0, 18.5], rim_at, tilt));

    // The sapling: a bent trunk that forks, under flat clouds of leaves.
    let trunk = solid(12, 12, 5, |p| {
        let y = p.y as f32;
        let at = Vec2::new(p.x as f32 - 4.0, p.z as f32 - 2.0);
        let main = (at - Vec2::new(y * 0.32 + (y * 0.6).sin() * 0.7, 0.0)).length() < 1.2 - y * 0.04;
        let low = y > 4.0 && y < 9.0 && (at - Vec2::new(2.0 - (y - 4.0) * 0.8, 0.3)).length() < 0.8;
        (main || low).then_some(if hash(p.x, p.y / 2, p.z) > 0.6 { Mat::BarkDark } else { Mat::Bark })
    });
    let foot = 7.6 + rim / 1.5 - 5.3;
    out.push(part(trunk, [4.5, 0.0, 2.5], [0.0, foot, 0.0], tilt));
    // Bent by the wind, like a pine on a cliff.
    for (x, y, z, size, salt) in [(2.6, 7.6, 0.0, 5, 1), (-1.8, 5.6, 0.4, 3, 2), (4.6, 6.4, -0.6, 3, 3)] {
        let n = size * 2 + 1;
        let cloud = solid(n, 3, n, |p| {
            let r = Vec2::new((p.x - size) as f32, (p.z - size) as f32 * 1.25).length();
            let edge = size as f32 + 0.4 - (p.y as f32 - 0.5).abs() * 1.1 - hash(p.x + salt, p.y, p.z) * 1.1;
            (r < edge).then_some([Mat::LeafDark, Mat::LeafMid, Mat::LeafLight][p.y as usize])
        });
        let middle = size as f32 + 0.5;
        out.push(part(cloud, [middle, 1.0, middle], [x, foot + y, z], tilt).swaying(0.008));
    }
    out
}

/// Pale driftwood, to stand out against trunks. Held at its origin. The crook grew around a glowing seed.
pub fn staff() -> Assembly {
    // Voxel y of the hand.
    let hand = 18.0;
    let centre = Vec2::new(9.0, 48.0);
    let rod = solid(15, 54, 3, |p| {
        let at = Vec2::new(p.x as f32, p.y as f32);
        let z = p.z as f32 - 1.0;
        let bend = 5.0 + (at.y * 0.15).sin() * 0.9;
        let knot = if p.y % 13 == 6 { 0.5 } else { 0.0 };
        let straight = at.y < 48.0 && Vec2::new(at.x - bend, z).length() < 0.9 + knot;
        let from = at - centre;
        let around = from.y.atan2(-from.x);
        let hook = around > -0.3 && (from.length() - 3.9).hypot(z) < 1.1 - around.max(0.0) * 0.12;
        if !straight && !hook {
            return None;
        }
        Some(if straight && (at.y - hand).abs() < 4.0 {
            if p.y % 3 == 0 { Mat::ClothLight } else { Mat::Cloth }
        } else if p.y > 41 {
            // The seed's light has soaked into the wood around it.
            Mat::Ochre
        } else if hash(p.x, p.y / 4, p.z) > 0.62 {
            Mat::Earth
        } else {
            Mat::Path
        })
    });
    let mut out = Assembly::default();
    out.push(part(rod, [5.5, hand, 1.5], [0.0; 3], Quat::IDENTITY));
    let seed = solid(3, 4, 3, |p| {
        let corner = p.x != 1 && p.z != 1;
        (!corner || (1..3).contains(&p.y)).then_some(Mat::Glow)
    });
    let seed_at = [(centre.x + 0.5 - 5.5) / 1.5, (centre.y - hand) / 1.5, 0.0];
    out.push(part(seed, [1.5, 2.0, 1.5], seed_at, Quat::from_rotation_z(0.3)));
    out
}

/// A blade shaped like a bamboo leaf, with a pale edge. The seed sits where the leaf meets the stem.
/// Held at its origin, it points up and its edge looks ahead.
pub fn dagger() -> Assembly {
    let (hand, neck, tip) = (4.0, 8.0, 20.0);
    let blade = solid(3, 21, 7, |p| {
        let (x, y, z) = (p.x as f32 - 1.0, p.y as f32, p.z as f32 - 3.0);
        if y < neck {
            // Wrapped in red cord, with a knot of wood at the end.
            let thick = if y < 1.0 { 1.5 } else { 1.05 };
            return (x.hypot(z) < thick).then_some(match p.y {
                0 => Mat::Path,
                y if y % 3 == 0 => Mat::CinnabarDark,
                _ => Mat::Cinnabar,
            });
        }
        let t = (y - neck) / (tip - neck);
        // Widest a third of the way up, and swept back towards the tip.
        let middle = t * t * 1.6;
        let half = (t.powf(0.7) * std::f32::consts::PI).sin().max(0.0) * 2.1 + 0.55 * (1.0 - t);
        let across = z - middle;
        if across.abs() > half || x.abs() > if t < 0.45 && across.abs() < 0.8 { 1.0 } else { 0.0 } {
            return None;
        }
        Some(match () {
            // Pale, to stand out against leaves.
            _ if across.abs() < 0.6 => Mat::LeafMid,
            _ => Mat::Flower,
        })
    });
    let guard = solid(3, 2, 7, |p| {
        let z = p.z as f32 - 3.0;
        (z.abs() + (p.x as f32 - 1.0).abs() < 3.6).then_some(if p.z % 6 == 0 { Mat::Sprout } else { Mat::Ochre })
    });
    let seed = solid(5, 3, 3, |p| (Vec3::new((p.x - 2) as f32 * 0.7, (p.y - 1) as f32, (p.z - 1) as f32).length() < 1.5).then_some(Mat::Glow));
    let mut out = Assembly::default();
    out.push(part(blade, [1.5, hand, 3.5], [0.0; 3], Quat::IDENTITY));
    out.push(part(guard, [1.5, 1.0, 3.5], [0.0, (neck - hand) / 1.5, 0.0], Quat::IDENTITY));
    out.push(part(seed, [2.5, 1.5, 1.5], [0.0, (neck - hand) / 1.5 + 0.2, 0.0], Quat::IDENTITY));
    out
}
