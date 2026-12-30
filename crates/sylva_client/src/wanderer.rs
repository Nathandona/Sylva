//! The wanderer's body, limb by limb. Only shapes: `hero.rs` moves them.
//!
//! Limbs face -z and hang from their joint, which is their origin. Joints are placed in
//! units of `UNIT`, voxels are finer.

use crate::clothes;
use bevy::prelude::*;
use sylva_sim::{arms::{Gear, Knack, Rank, Weapon}, wear::Piece};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel, noise::hash};

/// The length poses are measured in.
pub const UNIT: f32 = 0.06;
pub const VOXEL: f32 = 0.04;

pub fn solid(x: i32, y: i32, z: i32, f: impl FnMut(IVec3) -> Option<Mat>) -> VoxelModel {
    VoxelModel::from_fn(IVec3::new(x, y, z), f)
}

/// Puts the voxel `pivot` of a model at `at`, in units.
pub fn part(model: VoxelModel, pivot: [f32; 3], at: [f32; 3], rotation: Quat) -> Part {
    Part::new(model, pivot.into(), Vec3::from(at) * UNIT, rotation, VOXEL)
}

/// Distance from the middle in a shape between a ball and a box.
pub fn rounded(p: Vec3, half: Vec3) -> f32 {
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

/// Voxel y of the hat's rim, counted from the chin.
pub const RIM: f32 = 8.0;

/// Height of the hat's top, `r` voxels from its middle.
pub fn hat_height(r: f32) -> f32 {
    if r < 10.5 { 8.6 - r * 0.5 } else { 3.35 - (r - 10.5) * 0.2 }
}

/// Face and hair, under a hat.
pub fn head(hat: Option<Piece>) -> Assembly {
    let mut out = Assembly::default();
    let rim = RIM;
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

    out.parts.extend(clothes::hat(hat).parts);
    out
}

/// The light in a weapon: a rare one shows what it does.
fn heart(gear: &Gear) -> Mat {
    match gear.knack {
        Some(Knack::Winter) => Mat::Ice,
        Some(Knack::Reaper) => Mat::Petal,
        Some(Knack::Spring) => Mat::Sprout,
        Some(Knack::Harvest) => Mat::Flame,
        Some(Knack::Breath) => Mat::Flower,
        Some(Knack::Rime) => Mat::Ice,
        Some(Knack::Barbed) => Mat::LeafDark,
        Some(Knack::Nectar) => Mat::Petal,
        Some(Knack::Sunder) => Mat::Ember,
        Some(Knack::Squall) => Mat::Gale,
        Some(Knack::LateSting) => Mat::Flame,
        Some(Knack::RamsFall) => Mat::Path,
        Some(Knack::Wandering) => Mat::Glow,
        None => Mat::Glow,
    }
}

/// What a named weapon carries where its light sits, so that it is known at a glance: a wasp's
/// barbed tail, two curled horns, or a light that hangs free inside a broken ring.
fn mark(out: &mut Assembly, gear: &Gear, at: [f32; 3], turn: Quat) {
    let model = match gear.knack {
        Some(Knack::LateSting) => solid(3, 15, 11, |p| {
            let (x, y, z) = ((p.x - 1) as f32, p.y as f32, (p.z - 5) as f32);
            // Swells, then curves out to a point, striped as a wasp is.
            let t = y / 14.0;
            let middle = (t * t) * 5.0 - 1.0;
            let half = if t < 0.6 { 1.0 + (t * 5.2).sin() * 1.2 } else { (1.0 - t) * 2.4 + 0.4 };
            let barb = p.y == 8 && (z - middle) < -half && (z - middle) > -half - 2.0 && x == 0.0;
            (barb || (z - middle).hypot(x * 1.4) <= half).then_some(if t > 0.82 || (p.y / 3) % 2 == 1 { Mat::Ink } else { Mat::Ochre })
        }),
        Some(Knack::RamsFall) => solid(3, 13, 21, |p| {
            let (y, z) = ((p.y - 6) as f32, (p.z - 10) as f32);
            // Each horn rises from the middle, turns over and curls back in.
            let from = Vec2::new(z.abs() - 5.0, y);
            let turn = from.y.atan2(from.x);
            let gone = (std::f32::consts::PI - turn).rem_euclid(std::f32::consts::TAU);
            let wide = 4.6 - gone * 0.45;
            let thick = 1.7 - gone * 0.18;
            let horn = gone < 5.6 && (from.length() - wide).abs() < thick && (p.x - 1).abs() as f32 <= (thick - 0.4).max(0.0);
            horn.then_some(if (gone * 4.0) as i32 % 2 == 0 { Mat::Path } else { Mat::Earth })
        }),
        Some(Knack::Wandering) => solid(3, 15, 13, |p| {
            let (x, y) = ((p.z - 6) as f32, (p.y - 7) as f32);
            let far = x.hypot(y);
            // The light, then a gap of air, then the ring, open at its top.
            if far < 2.4 {
                return Some(Mat::Glow);
            }
            let open = y > 0.0 && x.abs() < 2.5;
            (p.x == 1 && (far - 5.8).abs() < 0.75 && !open).then_some(if y.abs() < 1.0 { Mat::Glow } else { Mat::Flower })
        }),
        _ => return,
    };
    let middle = model.size.as_vec3() / 2.0;
    out.push(part(model, middle.into(), at, turn));
}

/// Pale driftwood, to stand out against trunks. Held at its origin. The crook grew around a glowing seed.
/// A worn one is dark, cracked and has lost half its crook. A rare one has a thread of light wound up
/// to a wider crook, and it is in leaf.
pub fn staff(gear: &Gear) -> Assembly {
    let (worn, rare) = (gear.rank == Rank::Worn, gear.rank == Rank::Rare);
    let light = heart(gear);
    // Voxel y of the hand.
    let hand = 18.0;
    let centre = Vec2::new(9.0, 48.0);
    let rod = solid(18, 58, 5, |p| {
        let at = Vec2::new(p.x as f32, p.y as f32);
        let z = p.z as f32 - 2.0;
        let bend = 5.0 + (at.y * 0.15).sin() * 0.9;
        let knot = if p.y % 13 == 6 { 0.5 } else { 0.0 };
        let off = Vec2::new(at.x - bend, z);
        let crack = worn && (30..34).contains(&p.y) && off.x > 0.3;
        let straight = at.y < 48.0 && off.length() < 0.9 + knot && !crack;
        let from = at - centre;
        let around = from.y.atan2(-from.x);
        let (opens, wide) = if worn { (1.1, 3.9) } else if rare { (-0.9, 4.5) } else { (-0.3, 3.9) };
        let hook = around > opens && (from.length() - wide).hypot(z) < 1.1 - around.max(0.0) * 0.12 + if rare { 0.25 } else { 0.0 };
        if !straight && !hook {
            // The thread goes round the rod, up from the hand.
            let turn = at.y * 0.55;
            let thread = rare && (24.0..47.0).contains(&at.y) && off.distance(Vec2::from_angle(turn) * 1.7) < 0.75;
            return thread.then_some(light);
        }
        Some(if straight && (at.y - hand).abs() < 4.0 {
            match () {
                _ if worn => if p.y % 3 == 0 { Mat::Bark } else { Mat::Earth },
                _ if rare => if p.y % 3 == 0 { Mat::Ochre } else { Mat::Cloth },
                _ => if p.y % 3 == 0 { Mat::ClothLight } else { Mat::Cloth },
            }
        } else if worn {
            if hash(p.x, p.y / 4, p.z) > 0.55 { Mat::BarkDark } else { Mat::Bark }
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
    out.push(part(rod, [5.5, hand, 2.5], [0.0; 3], Quat::IDENTITY));
    let seed = if rare {
        solid(5, 6, 5, |p| (Vec3::new(p.x as f32 - 2.0, (p.y as f32 - 2.5) * 0.8, p.z as f32 - 2.0).length() < 2.3).then_some(light))
    } else {
        solid(3, 4, 3, |p| {
            let corner = p.x != 1 && p.z != 1;
            (!corner || (1..3).contains(&p.y)).then_some(if worn && p.y < 2 { Mat::Ochre } else { light })
        })
    };
    let middle = seed.size.as_vec3() / 2.0;
    let seed_at = [(centre.x + 0.5 - 5.5) / 1.5, (centre.y - hand) / 1.5, 0.0];
    out.push(part(seed, middle.into(), seed_at, Quat::from_rotation_z(0.3)));
    // Above the crook, and across it.
    mark(&mut out, gear, [seed_at[0], seed_at[1] + 4.6, 0.0], Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    if rare {
        for (x, y, turn, lean) in [(2.4, 22.6, 0.6f32, 0.9f32), (-0.3, 18.6, 3.4, 1.0), (-0.3, 15.0, 1.9, 0.8)] {
            let leaf = solid(5, 10, 1, |p| {
                let t = p.y as f32 / 9.0;
                ((p.x as f32 - 2.0).abs() < (t.powf(0.7) * std::f32::consts::PI).sin() * 2.2 + 0.3).then_some(if p.x == 2 { Mat::LeafMid } else { Mat::LeafLight })
            });
            out.push(part(leaf, [2.5, 0.0, 0.5], [x, y, 0.0], Quat::from_rotation_y(turn) * Quat::from_rotation_x(lean)));
        }
    }
    out
}

/// A blade shaped like a bamboo leaf, with a pale edge. The seed sits where the leaf meets the stem.
/// Held at its origin, it points up and its edge looks ahead. A worn one is dull and chipped, and a
/// rare one carries its light all along the spine.
pub fn dagger(gear: &Gear) -> Assembly {
    let (worn, rare) = (gear.rank == Rank::Worn, gear.rank == Rank::Rare);
    let light = heart(gear);
    let (hand, neck, tip) = (4.0, 8.0, if worn { 18.0 } else { 20.0 });
    let blade = solid(3, 21, 9, |p| {
        let (x, y, z) = (p.x as f32 - 1.0, p.y as f32, p.z as f32 - 4.0);
        if y < neck {
            // Wrapped in cord, with a knot of wood at the end.
            let thick = if y < 1.0 { 1.5 } else { 1.05 };
            let cord = if worn { [Mat::BarkDark, Mat::Earth] } else { [Mat::CinnabarDark, Mat::Cinnabar] };
            return (x.hypot(z) < thick).then_some(match p.y {
                0 => if rare { Mat::Ochre } else { Mat::Path },
                y => cord[(y % 3 != 0) as usize],
            });
        }
        let t = (y - neck) / (tip - neck);
        // Widest a third of the way up, and swept back towards the tip.
        let middle = t * t * 1.6;
        let half = (t.powf(0.7) * std::f32::consts::PI).sin().max(0.0) * if rare { 2.7 } else { 2.1 } + 0.55 * (1.0 - t);
        let across = z - middle;
        let chipped = worn && across < -half + 1.0 && matches!(p.y, 11 | 15);
        if t > 1.0 || chipped || across.abs() > half || x.abs() > if t < 0.45 && across.abs() < 0.8 { 1.0 } else { 0.0 } {
            return None;
        }
        Some(match () {
            // Pale, to stand out against leaves.
            _ if across.abs() < 0.6 => if worn { Mat::RockDark } else if rare { light } else { Mat::LeafMid },
            _ if worn => Mat::Rock,
            _ => Mat::Flower,
        })
    });
    let guard = solid(3, 2, if rare { 9 } else { 7 }, |p| {
        let z = p.z as f32 - if rare { 4.0 } else { 3.0 };
        let end = z.abs() > if rare { 3.5 } else { 2.5 };
        let mat = if worn { Mat::Bark } else if end { if rare { light } else { Mat::Sprout } } else { Mat::Ochre };
        (z.abs() + (p.x as f32 - 1.0).abs() < if rare { 4.6 } else { 3.6 }).then_some(mat)
    });
    let mut out = Assembly::default();
    out.push(part(blade, [1.5, hand, 4.5], [0.0; 3], Quat::IDENTITY));
    let middle = guard.size.as_vec3() / 2.0;
    out.push(part(guard, middle.into(), [0.0, (neck - hand) / 1.5, 0.0], Quat::IDENTITY));
    if !worn {
        let seed = solid(5, 3, 3, |p| (Vec3::new((p.x - 2) as f32 * 0.7, (p.y - 1) as f32, (p.z - 1) as f32).length() < 1.5).then_some(light));
        out.push(part(seed, [2.5, 1.5, 1.5], [0.0, (neck - hand) / 1.5 + 0.2, 0.0], Quat::IDENTITY));
    }
    mark(&mut out, gear, [0.0, (neck - hand) / 1.5 + 0.2, 0.0], Quat::IDENTITY);
    out
}

/// Voxels from the grip of the sword to its tip, and its hand.
const SWORD_HAND: f32 = 5.0;
const SWORD_TIP: i32 = 32;

/// A jian: straight and double-edged, with a pale ridge, a winged guard and a tassel at the
/// pommel. Held at its origin, it points up and its edge looks ahead, like a dagger. A worn one is
/// dull, chipped and has no tassel, and a rare one carries its light along the ridge.
pub fn sword(gear: &Gear) -> Assembly {
    let (worn, rare) = (gear.rank == Rank::Worn, gear.rank == Rank::Rare);
    let light = heart(gear);
    let guard = 9;
    let blade = solid(3, SWORD_TIP + 1, 7, |p| {
        let (x, y, z) = (p.x - 1, p.y, p.z - 3);
        if y < 2 {
            return (x.abs() + z.abs() <= 1).then_some(if worn { Mat::Bark } else { Mat::Ochre });
        }
        if y < guard {
            let cord = if worn { [Mat::BarkDark, Mat::Earth] } else { [Mat::CinnabarDark, Mat::Cinnabar] };
            return (x == 0 && z.abs() <= 1).then_some(cord[(y % 3 != 0) as usize]);
        }
        if y < guard + 2 {
            // The guard spreads and turns down at its ends.
            let wide = if y == guard { 3 } else { 2 };
            let mat = if worn { Mat::Bark } else if z.abs() == wide && rare { light } else { Mat::Ochre };
            return (z.abs() <= wide).then_some(mat);
        }
        let left = SWORD_TIP - y;
        let half = if left < 3 { left.max(0) / 2 } else { 1 } + (left > 18) as i32;
        let chipped = worn && z > 0 && matches!(y, 17 | 23);
        if x != 0 || z.abs() > half || chipped {
            return None;
        }
        Some(match () {
            _ if z == 0 => if worn { Mat::RockDark } else if rare { light } else { Mat::LeafMid },
            _ if worn => Mat::Rock,
            _ => Mat::Flower,
        })
    });
    let mut out = Assembly::default();
    out.push(part(blade, [1.5, SWORD_HAND, 3.5], [0.0; 3], Quat::IDENTITY));
    if !worn {
        // A tassel that hangs beside the grip.
        let tassel = solid(1, 7, 3, |p| {
            let mat = if p.y > 4 { Mat::Ochre } else { Mat::Cinnabar };
            (p.z == 1 || p.y < 3).then_some(mat)
        });
        out.push(part(tassel, [0.5, 6.5, 1.5], [0.0, -SWORD_HAND / 1.5, 1.3], Quat::from_rotation_x(0.35)));
    }
    mark(&mut out, gear, [0.0, (guard as f32 + 1.0 - SWORD_HAND) / 1.5, 0.0], Quat::IDENTITY);
    out
}

/// A round shield of lacquered wood, its face domed, with a rim, a ring and a boss. Held at its
/// back, it looks towards -z. A worn one is bare wood with a crack, and a rare one has its light
/// in the ring and the boss.
pub fn shield(gear: &Gear) -> Assembly {
    let (worn, rare) = (gear.rank == Rank::Worn, gear.rank == Rank::Rare);
    let light = heart(gear);
    let disc = solid(19, 19, 4, |p| {
        let (x, y) = (p.x as f32 - 9.0, p.y as f32 - 9.0);
        let far = x.hypot(y);
        // Layers from the face to the back: the boss, the dome, the face and its rim, the wood.
        let reaches = [2.4, 5.6, 9.3, 8.6][p.z as usize];
        if far > reaches {
            return None;
        }
        if worn {
            let crack = (p.x + p.y / 3 == 11) && y < 2.0;
            return Some(match () {
                _ if far > 7.8 => Mat::BarkDark,
                _ if crack => Mat::Ink,
                _ if far < 2.4 => Mat::RockDark,
                _ => if p.x % 4 == 0 { Mat::Earth } else { Mat::Bark },
            });
        }
        Some(match () {
            _ if p.z == 3 => Mat::BarkDark,
            _ if far > 7.9 => Mat::Ochre,
            _ if p.z == 0 => if rare { light } else { Mat::Ochre },
            _ if (3.9..5.0).contains(&far) => if rare { light } else { Mat::Path },
            _ => if y < -x * 0.35 { Mat::CinnabarDark } else { Mat::Cinnabar },
        })
    });
    let mut out = Assembly::default();
    out.push(part(disc, [9.5, 9.5, 4.0], [0.0; 3], Quat::IDENTITY));
    out
}

/// A weapon by itself, around its middle: a staff upright, or both daggers crossed, points down.
pub fn shown(gear: &Gear) -> Assembly {
    let mut out = Assembly::default();
    let mut put = |shape: Assembly, place: Transform| {
        for mut part in shape.parts {
            part.transform = place.compute_affine() * part.transform;
            out.push(part);
        }
    };
    if gear.kind == Weapon::Daggers {
        for side in [-1.0, 1.0] {
            let turn = Quat::from_rotation_z(std::f32::consts::PI + side * 0.5) * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            put(dagger(gear), Transform::from_xyz(side * 0.2, 0.18, side * 0.06).with_rotation(turn).with_scale(Vec3::splat(1.25)));
        }
    } else if gear.kind == Weapon::Sword {
        // The sword stands behind the shield, hilt up and to the right.
        let turn = Quat::from_rotation_z(2.5) * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        put(sword(gear), Transform::from_xyz(0.26, 0.34, 0.05).with_rotation(turn).with_scale(Vec3::splat(1.05)));
        put(shield(gear), Transform::from_xyz(-0.04, -0.08, 0.0).with_scale(Vec3::splat(0.95)));
    } else {
        put(staff(gear), Transform::from_xyz(-0.05, -0.45, 0.0));
    }
    out
}
