use crate::noise::{Rng, hash};
use crate::terrain::{Biome, RegionId};
use crate::voxel::{Assembly, Mat, Part, VoxelModel};
use glam::{IVec3, Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};

/// Voxel sizes in metres. Trees far from the player are grown again with bigger voxels.
#[derive(Clone, Copy)]
pub struct Detail {
    pub bark: f32,
    pub leaf: f32,
    /// Below 1, everything is a little thinner than it looks. Used by shadow stand-ins, so
    /// that they stay inside the tree they replace.
    pub girth: f32,
}

// Each is used from where its voxels look no larger than those of the one before it did.
pub const NEAR: Detail = Detail { bark: 0.14, leaf: 0.17, girth: 1.0 };
pub const MIDDLE: Detail = Detail { bark: 0.24, leaf: 0.31, girth: 1.0 };
pub const FAR: Detail = Detail { bark: 0.45, leaf: 0.55, girth: 1.0 };
/// Giants up close: nobody comes near their leaves.
pub const NEAR_GIANT: Detail = Detail { bark: 0.14, leaf: 0.25, girth: 1.0 };
/// Heart-trees, which are larger, then from further and further away.
pub const HEART: Detail = Detail { bark: 0.18, leaf: 0.24, girth: 1.0 };
pub const HEART_MIDDLE: Detail = Detail { bark: 0.32, leaf: 0.45, girth: 1.0 };
pub const HEART_FAR: Detail = Detail { bark: 0.6, leaf: 0.8, girth: 1.0 };
/// Where a tree is a shape in the mist.
pub const DISTANT: Detail = Detail { bark: 0.9, leaf: 1.15, girth: 1.0 };
pub const HAZY: Detail = Detail { bark: 1.6, leaf: 1.9, girth: 1.0 };
/// The same for smaller trees.
pub const DISTANT_SMALL: Detail = Detail { bark: 0.6, leaf: 0.7, girth: 1.0 };
pub const HAZY_SMALL: Detail = Detail { bark: 1.0, leaf: 1.1, girth: 1.0 };
/// Never seen, only casts shadows.
pub const SHADOW: Detail = Detail { bark: 0.5, leaf: 0.6, girth: 0.8 };
pub const HEART_SHADOW: Detail = Detail { bark: 0.3, leaf: 0.6, girth: 0.8 };

pub(crate) fn around(angle: f32) -> Vec3 {
    vec3(angle.cos(), 0.0, angle.sin())
}

/// Grows a branch along `points`, one leaning trunk section per step.
pub(crate) fn limb(tree: &mut Assembly, points: &[Vec3], radius: impl Fn(f32) -> f32, voxel: f32, moss: f32) {
    let steps = points.len() - 1;
    for i in 0..steps {
        let (a, b) = (points[i], points[i + 1]);
        let t = i as f32 / steps as f32;
        // Thinner than a voxel: one voxel, or nothing at all when it is a twig.
        let r = radius(t) / voxel;
        if r < 0.3 {
            continue;
        }
        let thin = r < 0.75;
        let r = r.max(0.6);
        let length = ((a.distance(b) * 1.2) / voxel).ceil() as i32 + 1;
        let width = if thin { 1 } else { (r * 2.0).ceil() as i32 + 2 };
        let centre = width as f32 / 2.0;
        let seed = i as i32 * 31 + (a.x * 13.0) as i32;
        // Segments overlap. Each is turned a little around its own axis, because two faces at
        // the same depth flicker as the camera moves.
        let twist = (i % 4) as f32 * 0.39 + if a.x > 0.0 { 0.2 } else { 0.0 };
        let model = VoxelModel::from_fn(IVec3::new(width, length, width), |p| {
            let (x, z) = (p.x as f32 + 0.5 - centre, p.z as f32 + 0.5 - centre);
            // Bark and ridges carry on from one segment to the next.
            let angle = (z.atan2(x) - twist + PI).rem_euclid(2.0 * PI) - PI;
            let ridge = 1.0 + 0.1 * (angle * 5.0 + t * 6.0).sin();
            if x.hypot(z) > r * ridge {
                return None;
            }
            let groove = hash((angle * 3.0) as i32, seed / 2, p.y / 5);
            // Moss climbs from the foot in long patches, and stops well below the branches.
            let patch = hash((angle * 1.6 + 9.0) as i32, seed, (p.y as f32 * voxel) as i32);
            let mossy = patch < moss * (1.15 - t * 5.0);
            Some(if mossy {
                Mat::Moss
            } else if groove > 0.68 {
                Mat::BarkDark
            } else {
                Mat::Bark
            })
        });
        let rotation = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::Y)) * Quat::from_rotation_y(twist);
        tree.push(Part::new(model, vec3(centre, 0.5, centre), a, rotation, voxel));
    }
}

pub(crate) fn curve(a: Vec3, b: Vec3, bend: Vec3, steps: usize) -> Vec<Vec3> {
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            a.lerp(b, t) + bend * (4.0 * t * (1.0 - t))
        })
        .collect()
}

/// Foliage shaped like the scrolling clouds of old Chinese paintings: rounded lobes
/// on a flat base, light on top and dark underneath.
pub(crate) fn cloud(rng: &mut Rng, radius: f32, detail: Detail, warm: f32) -> Part {
    let voxel = detail.leaf;
    let r = radius * detail.girth / voxel;
    let lobes: Vec<(Vec3, f32)> = (0..6)
        .map(|i| {
            if i == 0 {
                return (Vec3::ZERO, r * 0.62);
            }
            let size = r * rng.range(0.32, 0.5);
            let angle = i as f32 * 1.3 + rng.range(-0.3, 0.3);
            (around(angle) * (r - size) * vec3(1.0, 0.0, 0.8), size)
        })
        .collect();
    let height = (r * 0.62 * 0.72).ceil() as i32 + 2;
    let width = (r * 2.0).ceil() as i32 + 2;
    let (centre, seed) = (width as f32 / 2.0, (rng.unit() * 9999.0) as i32);
    let ochre = rng.unit() < warm;
    let model = VoxelModel::from_fn(IVec3::new(width, height, width), |p| {
        let q = vec3(
            p.x as f32 + 0.5 - centre,
            (p.y as f32 - 0.5) / 0.72,
            p.z as f32 + 0.5 - centre,
        );
        let edge = hash(p.x / 2 + seed, p.y / 2, p.z / 2) * 0.16;
        let inside = lobes.iter().any(|(c, s)| q.distance(*c) / s + edge < 1.0);
        if !inside || (p.y == 0 && hash(p.x, seed, p.z) > 0.55) {
            return None;
        }
        let light = p.y as f32 / height as f32 + (hash(p.x / 2, p.y + seed, p.z / 2) - 0.5) * 0.35;
        Some(match light {
            l if l > 0.5 && ochre => Mat::Ochre,
            l if l > 0.5 => Mat::LeafLight,
            l if l > 0.2 => Mat::LeafMid,
            _ => Mat::LeafDark,
        })
    });
    Part::new(model, vec3(centre, 1.0, centre), Vec3::ZERO, Quat::IDENTITY, voxel).swaying(0.05)
}

pub(crate) fn place(mut part: Part, at: Vec3, rng: &mut Rng, tilt: f32) -> Part {
    let rotation = Quat::from_rotation_x(rng.range(-tilt, tilt))
        * Quat::from_rotation_z(rng.range(-tilt, tilt))
        * Quat::from_rotation_y(rng.angle());
    part.transform = glam::Affine3A::from_rotation_translation(rotation, at) * part.transform;
    part
}

/// The giants of the old forest: thick leaning trunks, and a canopy high above the player.
pub fn giant(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed);
    let mut tree = Assembly::default();
    let height = rng.range(17.0, 23.0);
    let base = rng.range(0.85, 1.25);
    let lean = around(rng.angle());
    let top = Vec3::Y * height + lean * rng.range(2.0, 4.5);
    let bend = lean * -rng.range(1.2, 2.4);
    let spine = curve(Vec3::Y * -0.6, top, bend, 11);
    limb(&mut tree, &spine, |t| detail.girth * base * (1.0 - t * 0.68), detail.bark, 0.55);

    let roots = 6;
    let turn = rng.angle();
    for i in 0..roots {
        let out = around(turn + i as f32 / roots as f32 * TAU + rng.range(-0.25, 0.25));
        let reach = base * rng.range(2.4, 3.6);
        let points = curve(Vec3::Y * base * 2.2, out * reach - Vec3::Y * 0.5, out * base * 0.35, 5);
        limb(&mut tree, &points, |t| base * (0.48 - t * 0.3), detail.bark, 0.7);
    }

    let turn = rng.angle();
    for i in 0..9 {
        let t = 0.52 + i as f32 / 9.0 * 0.45;
        let from = spine[(t * 11.0) as usize];
        let reach = rng.range(3.2, 5.8) * (1.25 - t * 0.5);
        let to = from + around(turn + i as f32 * 2.4) * reach + Vec3::Y * rng.range(0.6, 2.0);
        limb(&mut tree, &curve(from, to, Vec3::Y * -0.4, 3), |t| 0.3 - t * 0.17, detail.bark, 0.1);
        let pad = cloud(&mut rng, 2.9 * (1.3 - t * 0.35), detail, 0.12);
        tree.push(place(pad, to, &mut rng, 0.12));
    }
    let crown = cloud(&mut rng, 3.0, detail, 0.12);
    tree.push(place(crown, top, &mut rng, 0.1));
    tree
}

/// Smaller crooked trees that fill the space under the giants.
pub fn crooked(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed);
    let mut tree = Assembly::default();
    let lean = around(rng.angle());
    let height = rng.range(4.8, 7.5);
    let mid = Vec3::Y * height * 0.5 + lean * rng.range(1.0, 1.9);
    let top = Vec3::Y * height - lean * rng.range(0.4, 1.6);
    let mut spine = curve(Vec3::Y * -0.4, mid, lean * 0.4, 4);
    spine.extend(curve(mid, top, lean * 0.3, 4).into_iter().skip(1));
    limb(&mut tree, &spine, |t| 0.34 - t * 0.2, detail.bark, 0.3);
    let turn = rng.angle();
    for i in 0..5 {
        let from = spine[3 + i];
        let to = from + around(turn + i as f32 * 2.5) * rng.range(1.2, 2.3) + Vec3::Y * 0.4;
        limb(&mut tree, &curve(from, to, Vec3::Y * -0.15, 2), |_| 0.11, detail.bark, 0.0);
        let pad = cloud(&mut rng, rng_size(i), detail, 0.45);
        tree.push(place(pad, to, &mut rng, 0.15));
    }
    let crown = cloud(&mut rng, 1.5, detail, 0.45);
    tree.push(place(crown, top, &mut rng, 0.15));
    tree
}

/// A pine that grew on a cliff, bent by the wind, with flat pads of needles that reach out to one
/// side.
pub fn pine(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 900);
    let mut tree = Assembly::default();
    let lean = around(rng.angle());
    let height = rng.range(4.2, 6.8);
    let knee = Vec3::Y * height * 0.45 - lean * rng.range(0.5, 1.1);
    let top = Vec3::Y * height + lean * rng.range(1.8, 3.2);
    let mut spine = curve(Vec3::Y * -0.6, knee, -lean * 0.35, 4);
    spine.extend(curve(knee, top, Vec3::Y * 0.5, 5).into_iter().skip(1));
    limb(&mut tree, &spine, |t| 0.42 - t * 0.26, detail.bark, 0.25);
    for i in 0..6 {
        let from = spine[3 + i];
        let side = around(i as f32 * 2.4 + seed as f32) * 0.7 + lean * 0.9;
        let to = from + side * rng.range(1.2, 2.3) * (1.2 - i as f32 * 0.08) + Vec3::Y * 0.25;
        limb(&mut tree, &curve(from, to, Vec3::Y * -0.25, 2), |_| 0.12, detail.bark, 0.0);
        let mut pad = cloud(&mut rng, 1.7 - i as f32 * 0.1, detail, 0.0);
        pad.transform = pad.transform * glam::Affine3A::from_scale(vec3(1.0, 0.72, 1.0));
        tree.push(place(pad, to, &mut rng, 0.08));
    }
    let crown = cloud(&mut rng, 1.5, detail, 0.0);
    tree.push(place(crown, top, &mut rng, 0.08));
    tree
}

/// A pine of the canyon: a trunk wrung by the wind, bare limbs that end in points, and a few flat
/// pads of needles. Some have none left.
pub fn snag(seed: u32, detail: Detail) -> Assembly {
    let mut rng = Rng::new(seed + 1700);
    let mut tree = Assembly::default();
    let lean = around(rng.angle());
    let side = lean.cross(Vec3::Y);
    let height = rng.range(3.2, 5.4);
    let spine: Vec<Vec3> = (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            Vec3::Y * (t * height - 0.4) + lean * (t * t * 1.8 + (t * 7.0).sin() * 0.35) + side * (t * 8.0 + 1.0).sin() * 0.3
        })
        .collect();
    limb(&mut tree, &spine, |t| 0.4 - t * 0.27, detail.bark, 0.0);
    let leaved = if seed % 5 == 3 { 0 } else { 3 };
    // High enough to walk under.
    for i in 0..5 {
        let from = spine[6 + i.min(3)];
        let out = around(i as f32 * 2.4 + seed as f32) * 0.8 + lean * 0.5;
        let elbow = from + out * rng.range(0.7, 1.3) + Vec3::Y * rng.range(-0.1, 0.4);
        let tip = elbow + out * rng.range(0.4, 1.0) + Vec3::Y * rng.range(0.3, 1.1) + side * rng.range(-0.5, 0.5);
        limb(&mut tree, &[from, elbow, tip], |t| 0.14 - t * 0.07, detail.bark, 0.0);
        if i < leaved {
            let mut pad = cloud(&mut rng, 1.25 - i as f32 * 0.12, detail, 0.0);
            pad.transform = pad.transform * glam::Affine3A::from_scale(vec3(1.0, 0.6, 1.0));
            tree.push(place(pad, tip, &mut rng, 0.1));
        }
    }
    if leaved > 0 {
        let mut crown = cloud(&mut rng, 1.4, detail, 0.0);
        crown.transform = crown.transform * glam::Affine3A::from_scale(vec3(1.0, 0.65, 1.0));
        tree.push(place(crown, spine[10], &mut rng, 0.08));
    }
    tree
}

fn rng_size(i: usize) -> f32 {
    1.85 - i as f32 * 0.14
}

/// A clump of bamboo: ringed culms leaning apart, with thin sprays of leaves. From `afar` the rings
/// are gone and the leaves are larger voxels.
pub fn bamboo(seed: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(seed);
    let mut clump = Assembly::default();
    for _ in 0..9 {
        let foot = around(rng.angle()) * rng.range(0.1, 1.1);
        let lean = (foot * 0.12 + around(rng.angle()) * 0.06 + Vec3::Y).normalize();
        let culm = (rng.range(5.0, 9.5) / 0.11) as i32;
        let model = VoxelModel::from_fn(IVec3::new(1, culm, 1), |p| {
            Some(if p.y % 9 == 0 && !afar { Mat::LeafDark } else { Mat::Bamboo })
        });
        let rotation = Quat::from_rotation_arc(Vec3::Y, lean);
        clump.push(Part::new(model, vec3(0.5, 2.0, 0.5), foot, rotation, 0.11).rooted(0.16));
        for j in 0..5 {
            let t = 0.5 + j as f32 * 0.115;
            let at = foot + lean * (culm as f32 * 0.11 * t);
            let spray = VoxelModel::from_fn(IVec3::new(9, 3, 5), |p| {
                let across = (p.z - 2).abs();
                let keep = across <= 2 - (p.x - 4).abs() / 2 && p.y == 2 - (p.x - 4).abs() / 2;
                (keep && hash(p.x, j, p.z + seed as i32) > 0.25).then_some(if p.x > 4 {
                    Mat::LeafLight
                } else {
                    Mat::LeafMid
                })
            });
            let part = if afar {
                let spray = VoxelModel::from_fn(IVec3::new(4, 2, 2), |p| (p.y == (p.x % 3 != 0) as i32).then_some(if p.x > 1 { Mat::LeafLight } else { Mat::LeafMid }));
                Part::new(spray, vec3(0.5, 0.5, 1.0), Vec3::ZERO, Quat::IDENTITY, 0.25)
            } else {
                Part::new(spray, vec3(1.0, 1.0, 2.5), Vec3::ZERO, Quat::IDENTITY, 0.12)
            };
            clump.push(place(part, at, &mut rng, 0.35).swaying(0.14));
        }
    }
    clump
}

/// Arching fronds around a centre. From `afar` they are whole, of voxels twice as large.
pub fn fern(seed: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(seed);
    let mut plant = Assembly::default();
    let fronds = 7;
    for i in 0..fronds {
        let length = rng.range(8.0, 12.0) as i32;
        let model = VoxelModel::from_fn(IVec3::new(length, 7, 5), |p| {
            let t = p.x as f32 / length as f32;
            let arc = ((t * PI * 0.8).sin() * 5.5) as i32;
            let half = if p.x % 2 == 0 { ((1.0 - t) * 2.6) as i32 } else { 0 };
            (p.y == arc && (p.z - 2).abs() <= half).then_some(if t > 0.55 {
                Mat::LeafLight
            } else {
                Mat::LeafMid
            })
        });
        let turn = i as f32 / fronds as f32 * TAU + rng.range(-0.3, 0.3);
        let rotation = Quat::from_rotation_y(turn);
        if afar {
            let model = VoxelModel::from_fn(IVec3::new(length / 2, 4, 2), |p| {
                let t = (p.x as f32 + 0.5) * 2.0 / length as f32;
                let arc = ((t * PI * 0.8).sin() * 2.75) as i32;
                (p.y == arc && (p.z == 0 || t < 0.7)).then_some(if t > 0.55 { Mat::LeafLight } else { Mat::LeafMid })
            });
            plant.push(Part::new(model, vec3(0.0, 0.25, 1.0), Vec3::ZERO, rotation, 0.18).rooted(0.05));
            continue;
        }
        plant.push(Part::new(model, vec3(0.0, 0.5, 2.5), Vec3::ZERO, rotation, 0.09).rooted(0.05));
    }
    plant
}

/// A tuft of grass, sometimes with flowers. From `afar` it has half as many blades, twice as wide.
pub fn tuft(seed: u32, afar: bool) -> Assembly {
    let mut rng = Rng::new(seed);
    let mut tuft = Assembly::default();
    let flowers = seed % 6 == 0;
    for i in 0..6 {
        let height = rng.range(4.0, 11.0) as i32;
        let (height, voxel) = if afar { ((height + 1) / 2, 0.09) } else { (height, 0.045) };
        let model = VoxelModel::from_fn(IVec3::new(1, height, 1), |p| {
            let tip = flowers && i < 2 && p.y == height - 1;
            Some(if tip { Mat::Flower } else { Mat::Grass })
        });
        let foot = around(rng.angle()) * rng.range(0.02, 0.24);
        let lean = (Vec3::Y + around(rng.angle()) * 0.4).normalize();
        let rotation = Quat::from_rotation_arc(Vec3::Y, lean);
        if !afar || i % 2 == 0 {
            tuft.push(Part::new(model, vec3(0.5, 0.5, 0.5), foot, rotation, voxel).rooted(0.06));
        }
    }
    tuft
}

/// A hanging gourd light, the only thing in the forest that shares the hero's red.
fn gourd(at: Vec3, drop: f32, size: f32) -> [Part; 2] {
    let model = VoxelModel::from_fn(IVec3::new(9, 15, 9), |p| {
        let (x, z) = (p.x as f32 - 4.0, p.z as f32 - 4.0);
        let y = p.y as f32;
        let belly = vec3(x, (y - 4.0) * 0.95, z).length() < 4.3;
        let neck = vec3(x, y - 10.0, z).length() < 2.5;
        let stem = p.y >= 12 && p.x == 4 && p.z == 4;
        if stem {
            Some(Mat::LeafDark)
        } else if belly || neck {
            // One opening on each side, cut like a leaf, and a cord around the waist.
            let half = [0.0, 0.0, 0.5, 1.5, 1.5, 0.5, 0.5].get(p.y as usize).copied().unwrap_or(0.0);
            let window = x.abs().min(z.abs()) < half && x.abs().max(z.abs()) > 2.0;
            Some(if window {
                Mat::Glow
            } else if p.y == 8 {
                Mat::CinnabarDark
            } else {
                Mat::Cinnabar
            })
        } else {
            None
        }
    });
    let cord = VoxelModel::from_fn(IVec3::new(1, (drop / 0.08) as i32, 1), |_| Some(Mat::BarkDark));
    let length = cord.size.y as f32;
    let hang = at - Vec3::Y * drop;
    [
        Part::new(cord, vec3(0.5, length, 0.5), at, Quat::IDENTITY, 0.08),
        Part::new(model, vec3(4.5, 14.0, 4.5), hang, Quat::from_rotation_y(at.x), size).swaying(0.07),
    ]
}

pub struct HeartTree {
    pub wood: Assembly,
    /// Apart, because a planted seed changes their light.
    pub gourds: Assembly,
    /// Gourd lights, in the tree's own space.
    pub lights: Vec<Vec3>,
}

/// Radius of the round opening under the heart-tree, and the height of its centre.
pub const GATE: (f32, f32) = (3.0, 2.7);

/// The heart of this forest: a tree that grew around a full circle, like a moon gate,
/// then twisted two trunks into one far above the canopy.
pub fn heart_tree(biome: Biome, region: RegionId, detail: Detail) -> HeartTree {
    // Each has its own shape. The first one was chosen.
    let salt = (region.x * 7 + region.y * 13).unsigned_abs();
    let mut rng = Rng::new(11 + salt);
    let mut gourds = Assembly::default();
    let side = if salt % 2 == 0 { 1.0 } else { -1.0 };
    let mut tree = Assembly::default();
    let mut lights = Vec::new();
    let (bark, leaf) = (detail.bark, detail);
    let (radius, centre) = GATE;

    for side in [-1.0, 1.0] {
        let ring: Vec<Vec3> = (0..=8)
            .map(|i| {
                let angle = lerp_angle(i as f32 / 8.0);
                let r = radius + 1.25;
                vec3(side * angle.sin() * r, centre - angle.cos() * r, 0.0)
            })
            .collect();
        limb(&mut tree, &ring, |t| detail.girth * (1.35 - t * 0.1), bark, 0.45);
        for i in 0..6 {
            let from = ring[1 + i % 3];
            let out = vec3(side * rng.range(0.3, 1.0), 0.0, rng.range(-1.0, 1.0)).normalize();
            let to = vec3(from.x, 0.0, 0.0) + out * rng.range(3.0, 6.0) - Vec3::Y * 0.7;
            let to = vec3(to.x.abs().max(radius + 1.0) * side, to.y, to.z);
            limb(&mut tree, &curve(from, to, out * 0.6 + Vec3::Y * 0.5, 6), |t| detail.girth * (0.75 - t * 0.5), bark, 0.6);
        }
    }

    let foot = centre + radius + 0.7;
    let over_clouds = biome == Biome::CloudSea;
    let in_canyon = biome == Biome::RedCanyon;
    let sway = |t: f32| {
        if in_canyon {
            // Wrung by the wind: it zigzags, lower and wider than the others.
            vec3(((t * 7.0).sin() * 2.4 + t * t * 4.5) * side, foot + t * 14.0 + (t * 9.0).sin() * 0.8, (t * 4.5).sin() * 1.2)
        } else if over_clouds {
            // It leans out over the clouds, far to one side, like a pine on a cliff.
            vec3(side * (t.powf(1.3) * 17.0 - (t * 3.0).sin() * 1.5), foot + (t * 2.0).sin() * 6.5 + t * 1.5, (t * 5.0).sin() * 1.6)
        } else {
            vec3((t * 3.4).sin() * 2.6 * side, foot + t * 19.0, (t * 2.2).sin() * -1.2)
        }
    };
    for strand in [0.0, PI] {
        let points: Vec<Vec3> = (0..=16)
            .map(|i| {
                let t = i as f32 / 16.0;
                sway(t) + around(strand + t * 7.5) * (1.25 * (1.0 - t * 0.55))
            })
            .collect();
        limb(&mut tree, &points, |t| detail.girth * (1.35 - t * 0.75), bark, 0.3);
    }

    for i in 0..15 {
        let t = 0.36 + i as f32 / 15.0 * 0.64;
        let from = sway(t);
        let reach = rng.range(5.0, 9.0) * (1.35 - t * 0.6) * if in_canyon { 1.3 } else { 1.0 };
        let to = from + around(i as f32 * 2.4 + 0.6) * reach + Vec3::Y * rng.range(0.8, 2.6);
        let mut branch = curve(from, to, Vec3::Y * -0.9, 6);
        if in_canyon {
            // Crooked limbs, that end bare and turn up.
            for (k, point) in branch.iter_mut().enumerate().take(6).skip(1) {
                *point += Vec3::Y * if k % 2 == 0 { 0.6 } else { -0.5 };
            }
            let out = (to - from).normalize_or(Vec3::X);
            limb(&mut tree, &[to, to + out * 1.8 + Vec3::Y * 0.6, to + out * 2.4 + Vec3::Y * 2.6], |t| detail.girth * (0.22 - t * 0.14), bark, 0.0);
        }
        limb(&mut tree, &branch, |t| detail.girth * (0.62 - t * 0.42), bark, 0.15);
        let size = rng.range(3.4, 4.6) * (1.2 - t * 0.3);
        let warm = if over_clouds || in_canyon { 0.0 } else { 0.3 };
        let size = if in_canyon { size * 0.62 } else { size };
        let mut pad = cloud(&mut rng, size, leaf, warm);
        if in_canyon {
            pad.transform = pad.transform * glam::Affine3A::from_scale(vec3(1.0, 0.55, 1.0));
        }
        if over_clouds {
            pad.transform = pad.transform * glam::Affine3A::from_scale(vec3(1.0, 0.7, 1.0));
        }
        tree.push(place(pad, to, &mut rng, 0.1));
        let small = cloud(&mut rng, size * 0.6, leaf, warm);
        let beside = to + around(rng.angle()) * size * 0.8 + Vec3::Y * rng.range(0.6, 1.5);
        tree.push(place(small, beside, &mut rng, 0.1));
        if i < 8 {
            let drop = rng.range(2.4, 4.8);
            // From the underside of the branch, before it enters the leaves.
            let at = branch[4] - Vec3::Y * 0.2;
            gourds.parts.extend(gourd(at, drop, 0.11));
            lights.push(at - Vec3::Y * (drop + 0.7));
        }
    }
    if over_clouds {
        // Ribbons of pale cloth, tied where the branches leave the trunk, all carried one way.
        for i in 0..16 {
            let t = 0.12 + i as f32 / 16.0 * 0.6;
            let at = sway(t) + around(i as f32 * 2.4) * (1.0 + i as f32 % 3.0);
            let long = (rng.range(1.4, 3.6) / 0.14) as i32;
            let mat = [Mat::Flower, Mat::ClothLight, Mat::Ochre][i % 3];
            let strip = VoxelModel::from_fn(IVec3::new(8, long, 1), |p| {
                let out = (long - 1 - p.y) / 5;
                (p.x >= out.min(5) && p.x < out.min(5) + 3 - (p.y < 3) as i32).then_some(mat)
            });
            tree.push(Part::new(strip, vec3(1.5, long as f32, 0.5), at, Quat::from_rotation_y(rng.range(-0.6, 0.6)), 0.14).swaying(0.12));
        }
    }
    let crown = cloud(&mut rng, if in_canyon { 2.6 } else { 4.2 }, leaf, if in_canyon { 0.0 } else { 0.3 });
    tree.push(place(crown, sway(1.0) + Vec3::Y * 0.6, &mut rng, 0.05));
    HeartTree { wood: tree, gourds, lights }
}

/// Angle around the gate, from just off the ground (the path stays open) to the top.
fn lerp_angle(t: f32) -> f32 {
    0.62 + t * (PI - 0.62)
}
