//! What the hero can wear: hats, cloaks and boots, each with a shape of its own. The sapling grows
//! on every hat, and the scarf stays red, so that the hero is always the same traveller.

use crate::wanderer::{CLOAK_LENGTH, RIM, hat_height, part, solid};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use sylva_sim::wear::{Charm, Piece, Spot, Wear};
use sylva_worldgen::{Assembly, Mat, VoxelModel, noise::hash};

/// How far below the rim the model of a hat begins, in voxels.
const BELOW: f32 = 12.0;

/// The hat itself, from its middle: `r` and `angle` around it, `y` from its rim.
fn weave(wear: Option<Wear>, r: f32, angle: f32, y: f32, p: IVec3) -> Option<Mat> {
    let turn = angle / TAU;
    // Rings of bark plates, each sliding over the next.
    let (ring, slide) = ((r / 3.4) as i32, (r / 3.4).fract());
    match wear {
        // Woven pale, with a veil that hangs all around but in front of the face.
        Some(Wear::SilkHat) => {
            let top = hat_height(r) + 0.6;
            if r < 14.0 && y <= top && y > top - 1.9 {
                return Some(if r > 13.0 { Mat::Ochre } else if ring % 2 == 0 && slide > 0.7 { Mat::Path } else { Mat::Flower });
            }
            let front = (turn - 0.25).abs();
            let fold = (angle * 14.0).cos();
            // Short, so that the cloak is still seen from behind, and longer at the sides.
            let hem = -1.8 - (angle * 2.0).cos().max(0.0) * 3.4 + (angle * 7.0).cos() * 0.6;
            let veil = front > 0.12 && (r - 12.4 - fold * 0.4).abs() < 0.75 && y < 2.8 && y > hem;
            veil.then_some(if fold < -0.85 { Mat::Path } else { Mat::Flower })
        }
        // Narrow, both sides turned up, with a band and a long feather.
        Some(Wear::LeatherHat) => {
            let side = angle.cos().abs();
            let tip = 12.6 - side * 1.6;
            let top = hat_height(r) + if r > 7.0 { (r - 7.0) * side.powi(2) * 1.15 } else { 0.7 };
            let band = (6.2..8.0).contains(&r);
            let feather = Vec2::new((turn - 0.93).abs() * TAU * r, (y - 4.0 - (r - 6.0) * 1.15).abs());
            if (6.0..16.5).contains(&r) && feather.x < 1.6 - (r - 11.0).abs() * 0.2 && feather.y < 1.0 {
                return Some(if feather.x < 0.5 { Mat::Ochre } else { Mat::Flower });
            }
            (r < tip && y <= top && y > top - 1.9).then_some(match () {
                _ if band => Mat::Cinnabar,
                _ if r > tip - 1.2 => Mat::Path,
                _ if hash(p.x / 3, 2, p.z / 3) > 0.7 => Mat::Earth,
                _ => Mat::Bark,
            })
        }
        // A helmet of thick plates that comes down behind and over the ears, with moss on it.
        Some(Wear::BarkHat) => {
            let behind = (0.5 - angle.sin() * 0.5).clamp(0.0, 1.0);
            let step = 2.6;
            let level = (r / step) as i32;
            let which = (turn * (6 + level) as f32 + level as f32 * 0.5) as i32;
            let gap = (turn * (6 + level) as f32 + level as f32 * 0.5).fract() < 0.09 && level > 1;
            let top = 9.8 - level as f32 * 1.5 - (r - 9.0).max(0.0) * 0.9 * behind + hash(level, which, 9) * 0.8;
            let tip = 12.4 + (which % 2) as f32 * 1.3;
            (r < tip && !gap && y <= top && y > top - 3.0).then_some(match hash(p.x / 3, level + p.y / 2, p.z / 3) {
                v if v > 0.72 && y > top - 1.2 => Mat::MossDark,
                _ if (r / step).fract() > 0.7 => Mat::BarkDark,
                v if v > 0.45 => Mat::Bark,
                _ => Mat::BarkDark,
            })
        }
        // A lotus leaf with a wavy rim, and petals open around the sapling.
        Some(Wear::LotusHat) => {
            let wave = (angle * 5.0).sin();
            let petal = (turn * 9.0).fract() - 0.5;
            let wide = (1.0 - ((r - 7.4) / 4.6).powi(2)).max(0.0) * 0.46;
            let up = hat_height(6.0) + 0.6 + (r - 4.0) * 0.95;
            if (3.4..12.0).contains(&r) && petal.abs() < wide && (y - up).abs() < 0.8 {
                return Some(if r > 9.4 { Mat::Petal } else { Mat::Flower });
            }
            let top = hat_height(r) + (r / 16.0).powi(3) * wave * 2.6;
            let vein = ((turn * 14.0).fract() - 0.5).abs() > 0.44 && r > 4.0;
            (r < 15.6 + wave * 0.6 && y <= top && y > top - 1.7).then_some(if vein { Mat::LeafLight } else if r > 14.2 { Mat::LeafDark } else { Mat::LeafMid })
        }
        // White feathers around a paper crown, their tips dipped in ink.
        Some(Wear::CraneHat) => {
            let feather = angle * 16.0 / TAU;
            let (which, across) = (feather as i32, (feather.fract() - 0.5).abs() * 2.0);
            let tip = if which % 2 == 0 { 16.4 } else { 13.6 };
            let far = ((r - 7.4) / (tip - 7.4)).clamp(0.0, 1.0);
            if r > tip || across > 1.0 - far.powi(4) * 0.9 {
                return None;
            }
            // They turn up, as in the wind.
            let top = hat_height(r) + 0.7 + far * far * if which % 2 == 0 { 4.4 } else { 2.2 };
            (y <= top && y > top - 1.8).then_some(match () {
                _ if (6.0..7.6).contains(&r) => Mat::Ochre,
                _ if r < 6.0 => if ring % 2 == 0 && slide > 0.6 { Mat::ClothLight } else { Mat::Flower },
                _ if far > 0.72 => Mat::Ink,
                _ if across < 0.14 => Mat::ClothLight,
                _ => Mat::Flower,
            })
        }
        // A miner's round cap of dark leather, with a band, a narrow brim and a lamp in front.
        Some(Wear::LampHat) => {
            let front = (turn - 0.25).abs() * TAU * r;
            let lamp = Vec3::new(front, y - 3.6, r - 11.4);
            if lamp.truncate().length() < 3.4 && (-1.4..2.6).contains(&lamp.z) {
                return Some(if lamp.truncate().length() > 2.2 { Mat::Ochre } else if lamp.z > 0.8 { Mat::Glow } else { Mat::Flame });
            }
            let top = if r < 11.0 { hat_height(r) + 1.8 } else { 2.0 - (r - 11.0) * 0.4 };
            (r < 14.0 && y <= top && y > top - 2.0).then_some(match () {
                _ if (9.4..11.2).contains(&r) => Mat::Ochre,
                _ if front < 1.2 && r < 9.4 => Mat::Path,
                _ if r > 12.8 => Mat::BarkDark,
                _ if hash(p.x / 3, 5, p.z / 3) > 0.7 => Mat::Bark,
                _ => Mat::Earth,
            })
        }
        _ => {
            let turn = angle * (3 + ring * 2) as f32 / TAU + ring as f32 * 0.37;
            // Leaves around the rim, every other one longer and higher.
            let leaf = angle * 18.0 / TAU;
            let (which, across) = (leaf as i32, (leaf.fract() - 0.5).abs() * 2.0);
            let long = which % 2 == 0;
            let is_leaf = r > 9.6;
            let tip = if long { 16.0 } else { 13.8 };
            if is_leaf && (r - 9.6) / (tip - 9.6) > 1.0 - across.powi(2) * 0.7 {
                return None;
            }
            let top = hat_height(r) + if is_leaf { if long { 0.9 } else { 0.0 } } else { slide * 0.9 };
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
        }
    }
}

/// The light in a rare piece shows what its charm does.
fn light(charm: Charm) -> Mat {
    match charm {
        Charm::Bramble => Mat::Sprout,
        Charm::Dew => Mat::Ice,
        Charm::Wind => Mat::Glow,
        Charm::Warmth => Mat::Flame,
        Charm::Shell => Mat::Petal,
        Charm::Moon => Mat::Flower,
    }
}

/// Light has soaked into the trim of a rare piece.
fn charmed(mut shape: Assembly, piece: Option<Piece>) -> Assembly {
    let Some((wear, charm)) = piece.and_then(|piece| Some((piece.wear, piece.charm?))) else { return shape };
    let trim = match wear {
        Wear::BarkHat | Wear::BarkCloak | Wear::BarkBoots => Mat::MossDark,
        Wear::LotusHat => Mat::Petal,
        Wear::RimeCloak => Mat::ClothLight,
        Wear::BriarBoots => Mat::MossDark,
        _ => Mat::Ochre,
    };
    for part in &mut shape.parts {
        let model = &part.model;
        part.model = VoxelModel::from_fn(model.size, |p| {
            let mat = *Mat::ALL.get((model.get(p) as usize).checked_sub(1)?)?;
            Some(if mat == trim { light(charm) } else { mat })
        });
    }
    shape
}

/// A hat, where it sits on the head, and the sapling that lives on it.
pub fn hat(piece: Option<Piece>) -> Assembly {
    let wear = piece.map(|piece| piece.wear);
    let mut out = Assembly::default();
    let tilt = Quat::from_rotation_x(-0.03) * Quat::from_rotation_z(-0.06);
    let hat = solid(37, 28, 37, |p| {
        let (x, z) = (p.x as f32 - 18.0, p.z as f32 - 18.0);
        weave(wear, x.hypot(z), z.atan2(x) + PI, p.y as f32 - BELOW - 0.5, p)
    });
    out.push(part(hat, [18.5, 2.0 + BELOW, 18.5], [0.0, RIM / 1.5, 0.0], tilt));

    // The sapling: a bent trunk that forks, under flat clouds of leaves.
    let trunk = solid(12, 12, 5, |p| {
        let y = p.y as f32;
        let at = Vec2::new(p.x as f32 - 4.0, p.z as f32 - 2.0);
        let main = (at - Vec2::new(y * 0.32 + (y * 0.6).sin() * 0.7, 0.0)).length() < 1.2 - y * 0.04;
        let low = y > 4.0 && y < 9.0 && (at - Vec2::new(2.0 - (y - 4.0) * 0.8, 0.3)).length() < 0.8;
        (main || low).then_some(if hash(p.x, p.y / 2, p.z) > 0.6 { Mat::BarkDark } else { Mat::Bark })
    });
    let foot = 7.6 + RIM / 1.5 - 5.3;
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
    charmed(out, piece)
}

/// A long cloak under a cape. `cloth.rs` makes them flow. They are cut around the same surface,
/// whatever they are made of (`wanderer::cloak_surface`). The lining is always red.
pub fn cloak(piece: Option<Piece>) -> Assembly {
    let wear = piece.map(|piece| piece.wear);
    let mut out = Assembly::default();
    let cloth = |length: i32, extra: f32, cape: bool| {
        solid(33, length, 31, move |p| {
            let down = (length - 1 - p.y) as f32;
            let (x, z) = (p.x as f32 - 16.0, p.z as f32 - 13.0);
            let angle = z.atan2(x);
            let fold = (angle * 7.0 + (down * 0.1).sin()).cos();
            // Plates of bark overlap like scales.
            let scaly = wear == Some(Wear::BarkCloak);
            let row = (down / 4.5) as i32;
            let scale = angle * 2.6 + (row % 2) as f32 * 0.5 + 20.0;
            let lip = if scaly { (down / 4.5).fract() * 1.3 } else { 0.0 };
            // Rounds over the shoulders, then falls.
            let shoulder = 1.0 - 0.4 * (1.0 - (down / 4.0).min(1.0)).powi(2);
            let deep = 1.0 + if scaly { 0.0 } else { fold * 0.0032 * down };
            let wide = (7.6 + extra + lip + down * 0.15) * shoulder * deep;
            let long = (6.0 + extra + lip + down * 0.2) * shoulder * deep;
            let r = (x / wide).hypot(z / long);
            let thick = if down < 2.0 { 0.6 } else { (if wear.is_some() { 2.5 } else { 1.7 } + lip) / wide };
            let open = z < -1.0 && x.abs() < if cape { 0.5 + down * 0.4 } else { 4.6 + down * 0.1 };
            if r > 1.0 || r < 1.0 - thick || (open && down > 1.0) {
                return None;
            }
            let strip = hash((angle * 4.0 + 20.0) as i32, 5, 0);
            let hem = match wear {
                Some(Wear::SilkCloak) => (fold + 1.0) * 0.6,
                Some(Wear::LeatherCloak) => if cape { 0.0 } else { 2.5 + ((angle * 6.0).cos() > 0.0) as i32 as f32 * 1.6 },
                Some(Wear::BarkCloak) => ((scale.fract() - 0.5).abs() * 5.0).max(1.0),
                // Icicles.
                Some(Wear::RimeCloak) => {
                    let ice = angle * 5.0 + 20.0;
                    (ice.fract() - 0.5).abs() * 2.0 * (5.0 + hash(ice as i32, 7, 1) * 5.0)
                }
                // Eaten by the fire.
                Some(Wear::CinderCloak) => {
                    let tongue = angle * 4.0 + 20.0;
                    1.0 + (tongue.fract() - 0.5).abs() * (4.0 + hash(tongue as i32, 9, 2) * 9.0)
                }
                // Broken off like the edge of a shell.
                Some(Wear::EggshellCloak) => {
                    let tooth = angle * 5.0 + 20.0;
                    (tooth.fract() - 0.5).abs() * 8.0 + hash(tooth as i32, 3, 3) * 2.0
                }
                // The cape ends in pointed leaves, the cloak is torn by brambles.
                _ if cape => (angle * 4.0).cos().abs() * 5.0,
                _ => strip * strip * 6.0,
            };
            let y = p.y as f32;
            if y < hem {
                return None;
            }
            if r < 1.0 - thick * if wear.is_some() { 0.75 } else { 0.55 } {
                return Some(Mat::CinnabarDark);
            }
            Some(match wear {
                Some(Wear::SilkCloak) if y < hem + 1.5 => Mat::Ochre,
                Some(Wear::SilkCloak) if cape => if fold < -0.75 { Mat::CinnabarDark } else { Mat::Cinnabar },
                Some(Wear::SilkCloak) => if fold < -0.6 { Mat::ClothLight } else { Mat::Flower },
                // Fur around the shoulders, stitches along the seams.
                Some(Wear::LeatherCloak) if cape => if hash(p.x, p.y / 2, p.z) > 0.55 { Mat::Path } else { Mat::Earth },
                Some(Wear::LeatherCloak) => match () {
                    _ if y < hem + 1.0 => Mat::Cinnabar,
                    _ if (angle * 3.0).cos().abs() < 0.1 && p.y % 3 != 0 => Mat::Ochre,
                    _ if fold < -0.7 => Mat::BarkDark,
                    _ => Mat::Bark,
                },
                // Tied with red cord, under the cape and at the hem.
                Some(Wear::BarkCloak) if y < hem + 1.3 => Mat::Cinnabar,
                Some(Wear::BarkCloak) => match hash(scale as i32, row, cape as i32) {
                    _ if (scale.fract() - 0.5).abs() > 0.42 || (down / 4.5).fract() < 0.2 => Mat::BarkDark,
                    v if v > 0.7 => Mat::MossDark,
                    v if v > 0.35 => Mat::Bark,
                    _ => Mat::Earth,
                },
                Some(Wear::RimeCloak) => match () {
                    _ if y < hem + if cape { 2.0 } else { 3.5 } => Mat::Ice,
                    _ if cape => if fold < -0.4 { Mat::ClothLight } else { Mat::Flower },
                    _ if hash(p.x / 2, p.y / 2, p.z / 2) > 0.93 - down * 0.006 => Mat::Ice,
                    _ if fold < -0.6 => Mat::Cinnabar,
                    _ => Mat::Cloth,
                },
                Some(Wear::CinderCloak) => match () {
                    _ if y < hem + 1.2 => Mat::Flame,
                    _ if y < hem + 2.6 => Mat::Cinnabar,
                    _ if cape && down < 2.5 => Mat::Ochre,
                    // Sparks still run through it, more so near the hem.
                    _ if hash(p.x / 2, p.y / 2, p.z / 2) > 0.985 - down * 0.0035 => Mat::Flame,
                    _ if fold < -0.55 => Mat::Ink,
                    _ => Mat::BarkDark,
                },
                Some(Wear::EggshellCloak) => {
                    // Cracks that wander down it, and speckles.
                    let crack = angle * 2.2 + (down * 0.55).sin() * 0.22 + (down * 1.3).sin() * 0.08 + 20.0;
                    match () {
                        _ if (crack.fract() - 0.5).abs() < 0.07 && down > 3.0 => Mat::BarkDark,
                        _ if y < hem + 1.2 => Mat::Path,
                        _ if hash(p.x, p.y, p.z) > 0.93 => Mat::Ochre,
                        _ if fold < -0.6 => Mat::ClothLight,
                        _ => Mat::Flower,
                    }
                }
                _ if cape || fold < -0.75 => Mat::CinnabarDark,
                _ => Mat::Cinnabar,
            })
        })
    };
    let (long, short, extra) = match wear {
        Some(Wear::LeatherCloak) => (21, 7, 1.6),
        Some(Wear::BarkCloak) => (26, 11, 1.4),
        Some(Wear::RimeCloak) => (27, 13, 1.2),
        Some(Wear::SilkCloak) => (27, 9, 1.0),
        Some(Wear::CinderCloak) => (27, 12, 1.3),
        Some(Wear::EggshellCloak) => (24, 14, 1.8),
        _ => (27, 12, 1.2),
    };
    out.push(part(cloth(long, 0.0, false), [16.5, long as f32 - 1.0, 13.5], [0.0; 3], Quat::IDENTITY));
    out.push(part(cloth(short, extra, true), [16.5, short as f32 - 1.0, 13.5], [0.0, 0.4, 0.0], Quat::IDENTITY));
    charmed(out, piece)
}

/// The shin and its boot.
pub fn shin(piece: Option<Piece>) -> Assembly {
    let wear = piece.map(|piece| piece.wear);
    let model = solid(9, 11, 11, |p| {
        // From the middle of the leg, and from the toes.
        let (x, y, z) = ((p.x - 4).abs(), p.y - 1, p.z - 1);
        let sole = |half: i32, long: i32| x <= half && (0..=long).contains(&z) && !(x == half && (z == 0 || z == long));
        let leg = |half: i32| x <= half && (3 - (half - 2)..=6 + (half - 2)).contains(&z) && !(x == half && (z == 3 - (half - 2) || z == 6 + (half - 2)));
        // Cloth wraps around the shin, down to where the boot begins.
        let wraps = |from: i32| (y >= from && y < 9 && leg(2)).then_some(if y == 5 || y == 7 { Mat::Path } else { Mat::Earth });
        match wear {
            // Slippers, with a toe that curls up.
            Some(Wear::SilkBoots) => match y {
                2 | 3 if x == 0 && z == -1 => Some(Mat::Ochre),
                1 if x <= 1 && z == -1 => Some(Mat::Flower),
                0 => sole(2, 7).then_some(Mat::Ink),
                1 => sole(2, 7).then_some(Mat::Flower),
                2 => (sole(2, 7) && z > 2).then_some(Mat::Ochre),
                _ => (y >= 0 && y < 9 && leg(2)).then_some(if y == 6 { Mat::Ochre } else { Mat::Flower }),
            },
            // Up to the knee, folded over, with two straps.
            Some(Wear::LeatherBoots) => match y {
                0 => sole(2, 7).then_some(Mat::BarkDark),
                1 | 2 => (sole(2, 7) && (y == 1 || z > 0)).then_some(Mat::Bark),
                6 | 7 => leg(3).then_some(if y == 6 { Mat::Earth } else { Mat::Path }),
                3 | 5 => leg(2).then_some(Mat::Ochre),
                _ => (y >= 0 && y < 9 && leg(2)).then_some(Mat::Bark),
            },
            // Roots grown around the foot, with a mossy plate on the shin.
            Some(Wear::BarkBoots) => match y {
                0 | 1 => sole(3, 8).then_some(if x == 3 && z % 3 == 0 { Mat::MossDark } else { Mat::BarkDark }),
                2 | 3 => (sole(3, 8) && z > y - 2).then_some(if hash(p.x, y, p.z / 2) > 0.6 { Mat::Earth } else { Mat::Bark }),
                4..=8 => leg(if y == 8 { 2 } else { 3 }).then_some(match () {
                    _ if z <= 3 && y > 6 => Mat::MossDark,
                    _ if z <= 3 => Mat::Bark,
                    _ => Mat::BarkDark,
                }),
                _ => None,
            },
            // Canes wound around the leg, thorns out.
            Some(Wear::BriarBoots) => match y {
                0 => sole(2, 7).then_some(Mat::BarkDark),
                1..=8 => {
                    let foot = y < 3;
                    let inside = if foot { sole(2, 7) } else { leg(2) };
                    let thorn = if foot { x == 3 && (z == 2 || z == 5) && y == 2 } else { (x == 3 && z == 5 - y % 3 || x == 0 && z == 2) && y % 2 == 0 };
                    match () {
                        _ if inside && (y + z + p.x / 2) % 4 == 0 => Some(Mat::MossDark),
                        _ if inside => Some(if hash(p.x, y, z) > 0.5 { Mat::Bark } else { Mat::BarkDark }),
                        _ => thorn.then_some(Mat::Sprout),
                    }
                }
                _ => None,
            },
            // A round lily pad under each foot, green stalks up the leg and a flower at the ankle.
            Some(Wear::LilyBoots) => {
                let pad = Vec2::new(x as f32, z as f32 - 3.6);
                match y {
                    0 => (pad.length() < 4.7 && !(x == 0 && z < 2)).then_some(if pad.length() > 3.6 { Mat::LeafDark } else { Mat::LeafMid }),
                    1 => sole(2, 7).then_some(Mat::LeafLight),
                    2 => (sole(2, 7) && z > 2).then_some(Mat::LeafMid),
                    3 | 4 if x >= 3 && (3..=6).contains(&z) => Some(if y == 3 { Mat::Petal } else { Mat::Flower }),
                    _ => (y >= 0 && y < 9 && leg(2)).then_some(if (p.x + p.z + p.y / 3) % 3 == 0 { Mat::LeafDark } else { Mat::LeafLight }),
                }
            }
            _ => match y {
                0 | 1 => sole(2, 7).then_some(if y == 0 { Mat::BarkDark } else { Mat::Bark }),
                2 | 3 => (x <= 2 && z > 2 && z < 8 && !(x == 2 && z == 7)).then_some(if y == 2 { Mat::Bark } else { Mat::BarkDark }),
                _ => wraps(4),
            },
        }
    });
    let mut out = Assembly::default();
    out.push(part(model, [4.5, 8.5, 6.0], [0.0; 3], Quat::IDENTITY));
    charmed(out, piece)
}

/// A piece by itself, around its middle, about a metre large.
pub fn shown(piece: Piece) -> Assembly {
    let (pieces, size): (Vec<(Assembly, Transform)>, f32) = match piece.wear.spot() {
        Spot::Hat => (vec![(hat(Some(piece)), Transform::from_xyz(0.0, -0.45, 0.0))], 0.72),
        Spot::Cloak => (vec![(cloak(Some(piece)), Transform::from_xyz(0.0, CLOAK_LENGTH * 0.02, 0.0))], 0.85),
        Spot::Boots => {
            let boot = |x: f32, turn: f32| (shin(Some(piece)), Transform::from_xyz(x, 0.16, 0.0).with_rotation(Quat::from_rotation_y(turn)));
            (vec![boot(-0.16, 2.2), boot(0.16, 2.5)], 1.45)
        }
    };
    let mut out = Assembly::default();
    for (shape, place) in pieces {
        let place = Transform::from_scale(Vec3::splat(size)).compute_affine() * place.compute_affine();
        for mut part in shape.parts {
            part.transform = place * part.transform;
            out.push(part);
        }
    }
    out
}
