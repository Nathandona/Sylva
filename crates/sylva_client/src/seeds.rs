//! Shapes of the seeds and of the light they turn into. Seeds must be told apart by their outline
//! alone: a snow crystal, a burr, a lotus, a flame, a curl of wind.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use sylva_sim::arms::{Seed, Seeds};
use sylva_worldgen::{Assembly, Mat, Part, VoxelModel};

/// Voxels across a seed.
pub const ACROSS: i32 = 21;
const MIDDLE: i32 = ACROSS / 2;

fn carved(size: IVec3, pivot: Vec3, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) -> Assembly {
    let mut out = Assembly::default();
    out.push(Part::new(VoxelModel::from_fn(size, f), pivot, Vec3::ZERO, Quat::IDENTITY, voxel));
    out
}

/// The same from the front (+z) and from behind. A thin dark rim keeps it readable over grass and light.
pub fn seed_shape(kind: Seed, voxel: f32) -> Assembly {
    let (paint, outline): (fn(Vec3) -> Option<Mat>, Mat) = match kind {
        Seed::Frost => (crystal, Mat::Cloth),
        Seed::Thorn => (burr, Mat::BarkDark),
        Seed::Bloom => (lotus, Mat::Cloth),
        Seed::Ember => (flame, Mat::BarkDark),
        Seed::Gale => (whirl, Mat::Cloth),
    };
    carved(IVec3::splat(ACROSS), Vec3::splat(ACROSS as f32 / 2.0), voxel, move |p| {
        let q = (p - MIDDLE).as_vec3();
        let near = |q: Vec3| (-3..=3).any(|z| paint(q.with_z(z as f32)).is_some());
        let edge = |q: Vec3| [Vec3::ZERO, Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y].iter().any(|d| near(q + *d));
        paint(q).or_else(|| (q.z == 0.0 && !near(q) && edge(q)).then_some(outline))
    })
}

/// Six arms with barbs, thicker in the middle.
fn crystal(q: Vec3) -> Option<Mat> {
    let flat = q.xy();
    if flat.length() < 1.9 && q.z.abs() < 2.6 {
        return Some(Mat::Flower);
    }
    let arm = (0..6).any(|i| {
        let way = Vec2::from_angle(i as f32 * PI / 3.0 + PI / 2.0);
        let (along, across) = (flat.dot(way), flat.perp_dot(way).abs());
        let barb = |from: f32, long: f32| (0.0..long).contains(&across) && (along - from - across * 0.6).abs() < 0.75;
        (0.0..9.2).contains(&along) && across < 0.8 || barb(5.0, 2.2)
    });
    (arm && q.z.abs() < 1.2).then_some(if flat.length() > 7.6 { Mat::Flower } else { Mat::Ice })
}

/// A dark ball with long pale thorns.
fn burr(q: Vec3) -> Option<Mat> {
    let r = q.length();
    if r < 4.3 {
        return Some(if (q.with_z(q.z.abs()) - Vec3::new(-1.6, 1.8, 3.0)).length() < 2.3 { Mat::LeafMid } else { Mat::LeafDark });
    }
    let thorn = (0..6).any(|i| {
        let way = Vec2::from_angle(i as f32 * TAU / 6.0 + 0.25);
        let long = 9.6;
        // They hook to one side.
        let along = q.xy().dot(way);
        let across = q.xy().perp_dot(way) - ((along - 4.0).max(0.0) * 0.24).powi(2);
        (3.0..long).contains(&along) && Vec2::new(across, q.z).length() < (long - along) * 0.33 + 0.3
    });
    thorn.then_some(if r > 6.8 { Mat::Flower } else { Mat::Sprout })
}

/// A fan of petals, the middle one in front, each with a rim of a stronger pink.
fn lotus(q: Vec3) -> Option<Mat> {
    let foot = Vec2::new(0.0, -6.5);
    let flat = q.xy() - foot;
    let petals = [(0.0f32, 13.5f32, 3.0f32), (0.55, 12.5, 2.0), (-0.55, 12.5, 2.0), (1.05, 11.0, 1.0), (-1.05, 11.0, 1.0), (0.28, 14.5, 0.0), (-0.28, 14.5, 0.0)];
    for (lean, long, z) in petals {
        if q.z.abs() != z {
            continue;
        }
        let way = Vec2::new(lean.sin(), lean.cos());
        let (t, across) = (flat.dot(way) / long, flat.perp_dot(way).abs());
        if !(0.0..1.0).contains(&t) {
            continue;
        }
        let wide = (t.powf(0.85) * PI).sin().max(0.0).powf(0.8) * 3.1;
        if across < wide {
            return Some(if wide - across < 1.05 || t > 0.86 { Mat::Petal } else { Mat::Flower });
        }
    }
    let heart = flat.length() < 2.4 && flat.y > -0.5 && q.z.abs() == 4.0;
    let leaf = (flat.x / 5.5).powi(2) + (flat.y / 1.4).powi(2) < 1.0 && q.z.abs() < 3.5;
    if heart { Some(Mat::Glow) } else { leaf.then_some(Mat::LeafMid) }
}

/// A round belly under a tip that curls, with a small tongue on each side, around a kernel.
fn flame(q: Vec3) -> Option<Mat> {
    let flat = q.xy();
    // Where it starts, how far up it goes, how wide it gets, and where its middle is on the way.
    let tongue = |foot: f32, tall: f32, wide: f32, middle: &dyn Fn(f32) -> f32| {
        let t = (flat.y - foot) / tall;
        if !(0.0..=1.0).contains(&t) {
            return 0.0;
        }
        let half = wide * (t.powf(0.5) * PI).sin().max(0.0).powf(0.8);
        1.0 - (flat.x - middle(t)).abs() / half.max(0.01)
    };
    let body = tongue(-9.5, 19.5, 6.2, &|t| (t * PI * 1.5).sin() * 1.9 - 0.4);
    let sides = tongue(-6.5, 11.5, 2.5, &|t| -4.6 - t * t * 2.6).max(tongue(-6.5, 9.0, 2.4, &|t| 5.0 + t * t * 2.2));
    let thick = if body > 0.0 { 1.4 + body * 1.6 } else { 1.2 };
    let deep = body.max(sides);
    (deep > 0.0 && q.z.abs() < thick).then(|| match () {
        _ if (flat - Vec2::new(0.4, -4.6)).length() < 2.3 => Mat::Flower,
        _ if body > 0.42 && flat.y < 3.0 => Mat::Glow,
        _ => Mat::Flame,
    })
}

/// A cloud as old painters drew the wind: a head that curls in, and a tail that trails.
fn whirl(q: Vec3) -> Option<Mat> {
    let flat = q.xy() - Vec2::new(1.4, 1.6);
    let (r, angle) = (flat.length(), flat.y.atan2(flat.x));
    // One arm that winds in, thinner as it goes.
    let along = (r / 6.6) * TAU + angle;
    let arm = r < 7.6 && (along.rem_euclid(TAU) - PI).abs() < 1.85;
    let tail = |from: Vec2, long: f32, low: f32| {
        let t = (from.x - q.x) / long;
        (0.0..1.0).contains(&t) && (q.y - from.y - (t * PI).sin() * low).abs() < 1.35 * (1.0 - t * 0.7)
    };
    let tails = tail(Vec2::new(3.0, -6.4), 12.5, 1.6) || tail(Vec2::new(-4.0, -1.8), 6.0, 0.9);
    let thick = if arm { 2.4 } else { 1.4 };
    ((arm || tails) && q.z.abs() < thick).then_some(if r < 1.9 || q.z.abs() > 1.4 && arm { Mat::Flower } else { Mat::Gale })
}

/// What a bolt looks like. With several seeds planted, one gives the shape and all give colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Light,
    Ice,
    Barb,
    Blossom,
    Fire,
    Wind,
    /// Thrown by an enemy.
    Burning,
}

impl Head {
    pub const ALL: [Head; 7] = [Head::Light, Head::Ice, Head::Barb, Head::Blossom, Head::Fire, Head::Wind, Head::Burning];

    pub fn of(seeds: Seeds) -> Self {
        match () {
            _ if seeds.has(Seed::Frost) => Head::Ice,
            _ if seeds.has(Seed::Ember) => Head::Fire,
            _ if seeds.has(Seed::Gale) => Head::Wind,
            _ if seeds.has(Seed::Bloom) => Head::Blossom,
            _ if seeds.has(Seed::Thorn) => Head::Barb,
            _ => Head::Light,
        }
    }

    fn colours(self) -> [Mat; 3] {
        match self {
            Head::Light => [Mat::Flower, Mat::Glow, Mat::Sprout],
            Head::Ice => [Mat::Flower, Mat::Ice, Mat::Ice],
            Head::Barb => [Mat::Flower, Mat::Sprout, Mat::LeafMid],
            Head::Blossom => [Mat::Flower, Mat::Petal, Mat::Glow],
            Head::Fire => [Mat::Flower, Mat::Flame, Mat::Flame],
            Head::Wind => [Mat::Flower, Mat::Gale, Mat::Gale],
            Head::Burning => [Mat::Ember, Mat::Cinnabar, Mat::CinnabarDark],
        }
    }

    /// Points towards -z: a drop with a sharp nose, and fins that turn around it.
    pub fn shape(self) -> Assembly {
        let [heart, shell, fin] = self.colours();
        let fins = if self == Head::Blossom { 5.0 } else { 3.0 };
        carved(IVec3::new(15, 15, 26), Vec3::new(7.5, 7.5, 10.0), 0.022, move |p| {
            let flat = Vec2::new(p.x as f32 - 7.0, p.y as f32 - 7.0);
            let (z, r) = (p.z as f32, flat.length());
            let t = z / 25.0;
            let wide = if self == Head::Ice {
                // Cut flat, like a splinter.
                return (flat.abs().element_sum() < 4.6 * (t * 2.6).min(1.0) * (1.0 - t).powf(0.6)).then_some(if r < 1.4 || t < 0.2 { heart } else { shell });
            } else {
                4.0 * (t * 3.0).min(1.0).powf(0.8) * (1.0 - t).powf(0.7)
            };
            if r < wide {
                return Some(if t < 0.45 { heart } else { shell });
            }
            let turned = flat.y.atan2(flat.x) + t * 3.2;
            let blade = ((turned * fins / 2.0).sin().abs() * r) < 1.1;
            let reach = 7.4 * ((t - 0.25) * 2.0).clamp(0.0, 1.0) * (1.25 - t * 0.55);
            (blade && r < reach).then_some(fin)
        })
    }
}

/// A round light, with its bright heart showing through.
pub fn orb_shape(head: Head) -> Assembly {
    let [heart, shell, fin] = head.colours();
    carved(IVec3::splat(13), Vec3::splat(6.5), 1.0 / 13.0, move |p| {
        let q = (p - 6).as_vec3();
        let swirl = (q.y * 0.75 + q.z.atan2(q.x) * 2.0).sin();
        (q.length() < 6.2).then_some(match () {
            _ if swirl > 0.45 => heart,
            _ if swirl < -0.8 => fin,
            _ => shell,
        })
    })
}

/// One petal of the bud around that light, or one splinter of ice. Grows along +y.
pub fn petal_shape(head: Head) -> Assembly {
    let [heart, shell, _] = head.colours();
    let sharp = head == Head::Ice;
    carved(IVec3::new(9, 20, 5), Vec3::new(4.5, 0.0, 2.5), 0.05, move |p| {
        let t = p.y as f32 / 19.0;
        let wide = if sharp { 2.4 * (1.0 - t) + 0.4 } else { (t.powf(0.6) * PI).sin().max(0.0) * 4.0 + 0.4 };
        let x = (p.x as f32 - 4.0).abs();
        // Hollow like a spoon.
        let deep = if sharp { 2.0 } else { 2.6 - (1.0 - (x / 4.5).powi(2)) * (t * PI).sin() * 2.0 };
        (x < wide && (p.z as f32 - deep).abs() < 0.8).then_some(if x < 0.6 || t > 0.85 { heart } else { shell })
    })
}
