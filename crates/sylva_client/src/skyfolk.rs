//! Those who live above the clouds: a crane of folded paper, a ram of cloud, a bronze bell that
//! floats, and the stone lion that guards their heart-trees.

use crate::{
    hero::ramp,
    hollow::{joint, moved, one, piece},
    canyonfolk::{lizard, lizard_pose, mantis, mantis_pose, scorpion, scorpion_pose, whirl, whirl_pose},
    look::Ink,
    meshing::mesh_of,
    shatter::Crumbs,
};
use crate::mushroomfolk::{glimmer, glimmer_pose, moth, moth_pose, puffball, puffball_pose, shellcap, shellcap_pose};
use bevy::prelude::*;
use sylva_sim::foe::{Brain, Mood};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, SimSystems,
    arms::Attack,
    fight::{FLINCH, Fighter, Vitals},
    foe::Foe,
    movement::ROLL_TIME,
};
use sylva_worldgen::{Assembly, Dweller, Mat, noise::hash};

pub struct SkyfolkPlugin;

impl Plugin for SkyfolkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, animate).chain().after(SimSystems));
    }
}

/// How high the crane and the bell float, in metres.
const HANGS: f32 = 0.55;
/// Height of a lion's leap, and of a hop aside.
const LEAP: f32 = 2.3;
/// Of the mantis, and how deep a lizard goes, in metres.
const STOOP: f32 = 3.2;
const DEEP: f32 = 1.4;
const HOP: f32 = 0.4;

#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum Limb {
    Trunk,
    Head,
    /// Burns before a blow.
    Fire,
    /// Left and right, as -1 and 1.
    Wing(f32),
    Tail,
    /// Side, then front (-1) or back (1).
    Leg(f32, f32),
    /// Those of the canyon have arms in two parts, a jaw, and tails in links.
    Blade(f32),
    Claw(f32),
    Jaw,
    Seg(u8),
}

#[derive(Component)]
struct Drawn {
    kind: Dweller,
    height: f32,
    pace: f32,
    stride: f32,
    /// From -1, drawn back for a blow, to 1, all the way through it.
    drive: f32,
    heat: f32,
    aloft: f32,
    /// How far under the ground, from 0 to 1.
    sunk: f32,
    angry: f32,
    /// Whether a glimmer still passes for lights, eased from 0 to 1.
    lurks: f32,
}

#[derive(Resource)]
struct Shapes(Vec<(Dweller, Limb, Handle<Mesh>, Crumbs)>);

/// Paper: pale, with a darker fold here and there and a red edge.
fn paper(fold: bool, edge: bool) -> Mat {
    if edge { Mat::Cinnabar } else if fold { Mat::ClothLight } else { Mat::Flower }
}

fn crane() -> Vec<(Limb, Assembly)> {
    // A boat of two sheets that meet in a keel.
    let trunk = one(piece([11, 11, 25], [5.5, 5.0, 12.5], Quat::IDENTITY, |p| {
        let (x, y, z) = ((p.x as f32 - 5.0).abs(), p.y as f32, p.z as f32 - 12.0);
        let long = 1.0 - (z.abs() / 12.5).powf(1.4);
        let wide = y * 0.5 * long;
        (y < 9.0 * long + 1.0 && (x - wide).abs() < 0.9).then(|| paper((z + y).rem_euclid(9.0) < 1.0, y > 9.0 * long))
    }));
    let mut head = Assembly::default();
    // The neck rises, then breaks forwards into the beak.
    head.push(piece([3, 17, 4], [1.5, 0.0, 2.0], Quat::from_rotation_x(-0.45), |p| {
        let y = p.y as f32;
        ((p.x as f32 - 1.0).abs() < 1.6 - y * 0.05 && (p.z as f32 - 1.5).abs() < 2.0 - y * 0.05).then(|| paper(p.x == 1 && p.z == 0, false))
    }));
    head.push(moved(piece([5, 5, 6], [2.5, 2.0, 5.0], Quat::from_rotation_x(-0.2), |p| {
        let eye = p.x.abs_diff(2) == 2 && p.y == 2 && p.z == 3;
        ((p.x - 2).abs() + (p.y - 2).abs() < 4).then_some(if eye { Mat::Ink } else if p.y >= 3 { Mat::Cinnabar } else { Mat::Flower })
    }), 0.0, 0.76, -0.34));
    head.push(moved(piece([3, 3, 11], [1.5, 1.5, 11.0], Quat::from_rotation_x(-0.25), |p| {
        let far = (11 - p.z) as f32 / 11.0;
        let (x, y) = ((p.x - 1).abs() as f32, (p.y - 1).abs() as f32);
        (x + y < 1.9 - far * 1.4).then_some(if far > 0.7 { Mat::Ink } else { Mat::Ochre })
    }), 0.0, 0.76, -0.58));
    let wing = |side: f32| one(piece([26, 3, 17], [if side < 0.0 { 26.0 } else { 0.0 }, 1.0, 7.0], Quat::IDENTITY, move |p| {
        let far = if side < 0.0 { 25 - p.x } else { p.x } as f32 / 25.0;
        let z = p.z as f32 - 7.0;
        // Swept back, and cut in three points behind.
        let (front, back) = (-6.0 + far * 8.0, 9.0 - far * 2.5 - (far * 9.0).fract() * 3.0);
        let bent = if (0.3..0.75).contains(&far) { 1 } else { 0 };
        (z > front && z < back && p.y == bent).then(|| paper((far * 9.0).fract() < 0.18, z < front + 1.4 || far > 0.94))
    }));
    let tail = one(piece([9, 3, 14], [4.5, 1.5, 0.0], Quat::from_rotation_x(0.55), |p| {
        let far = p.z as f32 / 13.0;
        ((p.x as f32 - 4.0).abs() < 4.4 * (1.0 - (far - 0.6).abs()) - 1.4 && p.y == 1).then(|| paper(p.x == 4, far > 0.88))
    }));
    vec![(Limb::Trunk, trunk), (Limb::Head, head), (Limb::Wing(-1.0), wing(-1.0)), (Limb::Wing(1.0), wing(1.0)), (Limb::Tail, tail), (Limb::Fire, ember(4))]
}

pub(crate) fn ember(size: i32) -> Assembly {
    let side = size * 2 + 1;
    one(piece([side; 3], [side as f32 / 2.0; 3], Quat::from_euler(EulerRot::XYZ, 0.5, 0.4, 0.2), move |p| {
        ((p - size).as_vec3().length() < size as f32 + 0.4).then_some(Mat::Ember)
    }))
}

/// Horns that curl once and a half beside the head.
fn curl(out: &mut Assembly, side: f32, at: Vec3, size: f32) {
    for i in 0..15 {
        let t = i as f32 / 14.0;
        let angle = -0.6 + t * 5.6;
        let far = size * (1.0 - t * 0.62);
        let thick = 3.0 - t * 1.9;
        let link = piece([6, 6, 6], [3.0; 3], Quat::from_rotation_x(-angle), move |p| {
            let q = p.as_vec3() - 2.5;
            (q.y.hypot(q.z) < thick && q.x.abs() < thick).then_some(if i % 3 == 0 { Mat::RockDark } else if t > 0.8 { Mat::Flower } else { Mat::Rock })
        });
        out.push(moved(link, at.x + side * (0.05 + t * 0.12), at.y + angle.cos() * far, at.z + angle.sin() * far));
    }
}

fn ram() -> Vec<(Limb, Assembly)> {
    // Fleece in lobes, like the clouds of old paintings.
    let lobes: Vec<(Vec3, f32)> = (0..13)
        .map(|i| {
            let around = i as f32 * 2.4;
            let up = 0.75 - 1.2 * i as f32 / 12.0;
            let flat = (1.0 - up * up).sqrt();
            (Vec3::new(around.cos() * flat * 6.5, up * 5.0, around.sin() * flat * 9.5), 4.4 + hash(i, 3, 41) * 1.6)
        })
        .chain([(Vec3::ZERO, 8.0)])
        .collect();
    let trunk = one(piece([25, 23, 31], [12.5, 11.5, 15.5], Quat::IDENTITY, |p| {
        let q = p.as_vec3() - Vec3::new(12.0, 11.0, 15.0);
        let deep = lobes.iter().map(|(at, r)| r - q.distance(*at)).fold(f32::MIN, f32::max);
        (deep > 0.0 && deep < 4.0).then(|| if q.y < -6.0 { Mat::ClothLight } else { Mat::Cloud })
    }));
    let mut head = one(piece([11, 12, 13], [5.5, 6.0, 9.0], Quat::from_rotation_x(-0.25), |p| {
        let (x, y, z) = ((p.x as f32 - 5.0).abs(), p.y as f32 - 6.0, p.z as f32);
        let wide = 2.6 + z * 0.2;
        if x > wide || y.abs() > wide + 0.8 || (x > wide - 1.0 && y.abs() > wide) {
            return None;
        }
        let eye = (3.0..5.5).contains(&z) && (0.0..2.2).contains(&(y - (z - 3.0) * 0.3)) && x > wide - 1.0;
        let face = z < 1.0;
        Some(if eye || face && y < -1.0 && x < 2.0 { Mat::Ink } else if p.x == 5 && y > 0.0 { Mat::Cinnabar } else if hash(p.x / 2, p.y / 3, p.z / 3) > 0.7 { Mat::RockDark } else { Mat::Rock })
    }));
    for side in [-1.0, 1.0] {
        curl(&mut head, side, Vec3::new(side * 0.3, 0.12, 0.05), 0.3);
    }
    let leg = || one(piece([6, 12, 6], [3.0, 11.0, 3.0], Quat::IDENTITY, |p| {
        let (x, z) = (p.x as f32 - 2.5, p.z as f32 - 2.5);
        (x.hypot(z) < 2.2 + (p.y < 3) as i32 as f32 * 0.6).then_some(if p.y < 3 { Mat::Ink } else { Mat::RockDark })
    }));
    let mut limbs = vec![(Limb::Trunk, trunk), (Limb::Head, head), (Limb::Fire, ember(3))];
    limbs.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(side, end)| (Limb::Leg(side, end), leg())));
    limbs
}

fn bell() -> Vec<(Limb, Assembly)> {
    let mut trunk = one(piece([23, 25, 23], [11.5, 25.0, 11.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 11.0, p.y as f32, p.z as f32 - 11.0);
        let r = x.hypot(z);
        let t = y / 24.0;
        // Shoulders, then straight, and a lip that flares, cut in waves.
        let wide = 10.8 - t * 2.4 - (t - 0.72).max(0.0) * 22.0 + (0.14 - t).max(0.0) * 6.0;
        let wave = ((z.atan2(x) * 4.0).cos() * 1.5 + 1.0).max(0.0);
        if r > wide || (r < wide - 2.4 && y < 20.0) || y < wave {
            return None;
        }
        // Bands, and studs in rows like on the bells of old temples.
        let band = (6.0..7.2).contains(&y) || (17.0..18.2).contains(&y);
        let stud = (9.0..16.0).contains(&y) && (y - 9.0).rem_euclid(3.0) < 1.4 && (z.atan2(x) * 7.0).cos() > 0.55;
        Some(if r < wide - 1.4 { Mat::Ink } else if band || stud { Mat::Ochre } else if hash(p.x / 3, p.y / 3, p.z / 3) > 0.6 { Mat::MossDark } else { Mat::BarkDark })
    }));
    // The ring it would hang from.
    trunk.push(piece([9, 7, 3], [4.5, 0.5, 1.5], Quat::IDENTITY, |p| {
        let r = (p.x as f32 - 4.0).hypot(p.y as f32 - 1.5);
        ((2.6..4.6).contains(&r)).then_some(Mat::Ochre)
    }));
    let mask = one(piece([11, 9, 3], [5.5, 4.5, 2.5], Quat::IDENTITY, |p| {
        let (x, y) = (p.x as f32 - 5.0, p.y as f32 - 4.0);
        if (x / 5.4).powi(2) + (y / 4.4).powi(2) > 1.0 || p.z != (x.abs() * 0.4) as i32 {
            return None;
        }
        let eye = (1.4..4.4).contains(&x.abs()) && (y - 0.8 - x.abs() * 0.3).abs() < 0.9;
        let mouth = x.abs() < 1.6 && (-3.2..-1.0).contains(&y);
        Some(if eye || mouth { Mat::Ink } else if p.x == 5 { Mat::Cinnabar } else { Mat::Flower })
    }));
    // A tassel that trails below.
    let tail = one(piece([7, 17, 7], [3.5, 17.0, 3.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 3.0, p.y as f32, p.z as f32 - 3.0);
        let r = x.hypot(z);
        let knot = (11.0..14.0).contains(&y) && r < 2.0;
        let cord = y >= 14.0 && r < 0.8;
        let thread = y < 11.0 && r < 1.4 + (11.0 - y) * 0.13 && y > hash(p.x, 5, p.z) * 5.0;
        (knot || cord || thread).then_some(if knot { Mat::Ochre } else if hash(p.x, 2, p.z) > 0.6 { Mat::CinnabarDark } else { Mat::Cinnabar })
    }));
    vec![(Limb::Trunk, trunk), (Limb::Head, mask), (Limb::Tail, tail), (Limb::Fire, ember(5))]
}

fn stone(p: IVec3, salt: i32) -> Mat {
    match hash(p.x / 3 + salt, p.y / 4, p.z / 3) {
        v if v > 0.86 => Mat::MossDark,
        v if v > 0.55 => Mat::RockDark,
        _ => Mat::Rock,
    }
}

/// A knob of the mane: a snail of stone.
fn knob(i: i32, at: Vec3, out: Vec3) -> sylva_worldgen::Part {
    let part = piece([11, 11, 8], [5.5, 5.5, 2.0], Quat::from_rotation_arc(Vec3::Z, out), move |p| {
        let (x, y) = (p.x as f32 - 5.0, p.y as f32 - 5.0);
        let r = x.hypot(y);
        let high = (5.6 - r) * 1.3;
        let groove = ((r * 1.3 - y.atan2(x) + i as f32).rem_euclid(TAU)) < 1.5;
        ((p.z as f32) < high && r < 5.4).then_some(if groove { Mat::RockDark } else if (p.z as f32) < 1.0 { Mat::MossDark } else { Mat::Rock })
    });
    moved(part, at.x, at.y, at.z)
}

fn lion() -> Vec<(Limb, Assembly)> {
    // Heavy in front, narrow behind.
    let trunk = one(piece([25, 25, 37], [12.5, 12.5, 18.5], Quat::IDENTITY, |p| {
        let q = p.as_vec3() - Vec3::new(12.0, 12.0, 18.0);
        let t = (q.z + 18.0) / 36.0;
        let r = 11.5 - t * 3.8 - (t - 0.5).abs().powi(3) * 24.0;
        let muscle = ((q.z * 0.35).sin() * 0.5).abs();
        (q.x.hypot(q.y * 0.92) < r + muscle && q.x.hypot(q.y) > r - 4.0).then(|| stone(p, 1))
    }));
    let mut head = Assembly::default();
    head.push(piece([21, 21, 19], [10.5, 10.0, 11.0], Quat::IDENTITY, |p| {
        let (x, y, z) = ((p.x as f32 - 10.0).abs(), p.y as f32 - 10.0, p.z as f32);
        // A square muzzle that opens on teeth, under a wide flat nose.
        let muzzle = z < 8.0 && x < 6.5 && (-7.5..2.5).contains(&y);
        let skull = z >= 5.0 && Vec3::new(x / 10.0, y / 9.6, (z - 12.0) / 8.0).length() < 1.0;
        if !(muzzle || skull) {
            return None;
        }
        let mouth = z < 7.0 && (-5.5..-1.2).contains(&y) && x < 5.6;
        if mouth {
            let tooth = z < 1.5 && (y > -2.4 || y < -4.6) && (p.x % 3 != 0 || x > 4.0);
            return tooth.then_some(Mat::Flower);
        }
        let eye = (5.0..7.0).contains(&z) && (2.4..6.4).contains(&x) && (3.0..5.6).contains(&y);
        let brow = z < 9.0 && y > 5.6 - x * 0.1 && y < 8.0;
        let nose = z < 1.5 && y > 0.6 && x < 2.6;
        Some(if eye { Mat::Ochre } else if nose { Mat::CinnabarDark } else if brow { Mat::RockDark } else if p.x == 10 && y > 2.0 { Mat::Cinnabar } else { stone(p, 5) })
    }));
    for i in 0..26 {
        let around = i as f32 * 2.4;
        let ring = i as f32 / 25.0;
        let back = 0.25 + ring * 0.42;
        let far = 0.5 + (ring * PI).sin() * 0.16;
        let out = Vec3::new(around.cos(), around.sin(), 0.15 + ring * 0.5).normalize();
        // Open in front, for the face, and under the chin a beard.
        head.push(knob(i, Vec3::new(around.cos() * far, around.sin() * far, back), out));
    }
    for side in [-1.0f32, 1.0] {
        head.push(moved(piece([7, 8, 4], [3.5, 0.0, 2.0], Quat::from_rotation_z(-side * 0.7), |p| {
            ((p.x as f32 - 3.0).abs() < 3.2 - p.y as f32 * 0.35).then(|| if p.z == 0 { Mat::CinnabarDark } else { Mat::Rock })
        }), side * 0.36, 0.42, 0.1));
    }
    let leg = |end: f32| {
        let mut leg = one(piece([13, 21, 15], [6.5, 20.0, 8.0], Quat::IDENTITY, move |p| {
            let (x, y, z) = (p.x as f32 - 6.0, p.y as f32, p.z as f32 - 8.0);
            let thigh = Vec3::new(x / 5.6, (y - 15.0) / 7.0, z / if end < 0.0 { 5.4 } else { 6.6 }).length() < 1.0;
            let shin = x.hypot(z) < 3.7 && y < 15.0;
            let paw = y < 5.0 && x.abs() < 5.6 && (-7.5..4.0).contains(&z) && !(z < -5.0 && y > 3.0);
            let claw = paw && z < -6.0 && y < 2.0 && (p.x % 4) != 2;
            (thigh || shin || paw).then(|| if claw { Mat::Flower } else if paw && z < -3.0 && (p.x % 4) == 2 { Mat::RockDark } else { stone(p, 9) })
        }));
        leg.push(knob(3, Vec3::new(0.0, -0.42, 0.24), Vec3::Z));
        leg
    };
    // A tail like a flame, in three curls.
    let mut tail = Assembly::default();
    for i in 0..5 {
        let side = i as f32 - 2.0;
        tail.push(knob(i + 40, Vec3::new(side * 0.13, 0.3 + (2.0 - side.abs()) * 0.2, 0.08), Vec3::new(side * 0.2, 0.2, 1.0).normalize()));
        tail.push(knob(i + 50, Vec3::new(side * 0.12, 0.26 + (2.0 - side.abs()) * 0.2, 0.0), Vec3::new(side * 0.2, 0.2, -1.0).normalize()));
    }
    let mut limbs = vec![(Limb::Trunk, trunk), (Limb::Head, head), (Limb::Tail, tail), (Limb::Fire, ember(5))];
    limbs.extend([(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(side, end)| (Limb::Leg(side, end), leg(end))));
    limbs
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let all = [(Dweller::Crane, crane()), (Dweller::Ram, ram()), (Dweller::Bell, bell()), (Dweller::Lion, lion()), (Dweller::Scorpion, scorpion()), (Dweller::Lizard, lizard()), (Dweller::Whirl, whirl()), (Dweller::Mantis, mantis()), (Dweller::Puffball, puffball()), (Dweller::Shellcap, shellcap()), (Dweller::Glimmer, glimmer()), (Dweller::Moth, moth())];
    let ready = all.into_iter().flat_map(|(kind, limbs)| limbs.into_iter().map(move |(limb, shape)| (kind, limb, shape)));
    commands.insert_resource(Shapes(ready.map(|(kind, limb, shape)| (kind, limb, meshes.add(mesh_of(&shape)), Crumbs::of(&shape))).collect()));
}

fn dress(mut commands: Commands, new: Query<(Entity, &Foe, &Body), Added<Foe>>, shapes: Res<Shapes>, ink: Res<Ink>) {
    for (entity, Foe(kind), body) in &new {
        let own: Vec<_> = shapes.0.iter().filter(|(who, ..)| who == kind).collect();
        if own.is_empty() {
            continue;
        }
        commands
            .entity(entity)
            .insert((
                Drawn { kind: *kind, height: body.at.y, pace: 0.0, stride: 0.0, drive: 0.0, heat: 0.0, aloft: 0.0, sunk: 0.0, angry: 0.0, lurks: 1.0 },
                Transform::from_translation(body.at),
                Visibility::default(),
            ))
            .with_children(|foe| {
                for (_, limb, mesh, crumbs) in own {
                    foe.spawn((*limb, crumbs.clone(), Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::default()));
                }
            });
    }
}

/// What the whole body does, from which each kind draws its own way of moving.
pub(crate) struct Pose {
    pub t: f32,
    pub moving: f32,
    pub sin: f32,
    pub cos: f32,
    /// Drawn back for a blow, and through it.
    pub back: f32,
    pub through: f32,
    pub heat: f32,
    pub flinch: f32,
    pub attack: Option<Attack>,
    /// How long ago anger came on, eased from 0 to 1.
    pub angry: f32,
    /// Before it is found out, for one that hides, eased from 0 to 1.
    pub lurks: f32,
    /// How far through the windup and through the strike, 0 to 1.
    pub ready: f32,
    pub swung: f32,
    /// How long after the strike, as a share of the time to recover.
    pub after: f32,
}

fn animate(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut foes: Query<(&Body, &Fighter, &Vitals, &mut Drawn, &mut Transform, &Children, Option<&Brain>)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Drawn>>,
) {
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for (body, fighter, vitals, mut drawn, mut root, children, brain) in &mut foes {
        let at = body.before.lerp(body.at, fixed.overstep_fraction());
        let gap = at.y - drawn.height;
        drawn.height += gap * if gap.abs() < 1.0 { ease(16.0) } else { 1.0 };
        drawn.pace += (body.velocity.xz().length() - drawn.pace) * ease(8.0);
        let moving = ramp(0.0, 1.5, drawn.pace);
        let long = if drawn.kind == Dweller::Lion { 2.1 } else { 1.2 };
        drawn.stride = (drawn.stride + dt * drawn.pace.min(7.0) / long * TAU * 0.8).rem_euclid(TAU);

        let (mut drive, mut heat, mut quick) = (0.0, 0.0, 8.0);
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            if fighter.since < blow.windup {
                let t = fighter.since / blow.windup;
                (drive, heat, quick) = (-ramp(0.0, 0.7, t), t, 12.0);
            } else {
                let after = (fighter.since - blow.windup - blow.strike) / blow.recover;
                (drive, heat, quick) = (1.0 - ramp(0.2, 0.8, after), 1.0 - ramp(0.0, 0.4, after), 26.0);
            }
        }
        drawn.drive += (drive - drawn.drive) * ease(quick);
        if fighter.is_angry(vitals) && !vitals.is_down() {
            heat = f32::max(heat, 0.45);
        }
        drawn.heat += (heat - drawn.heat) * ease(if heat > drawn.heat { 20.0 } else { 6.0 });
        // A lizard's leap goes under the ground, not over it.
        let flight = fighter.lands(body).filter(|_| fighter.swing != Some(Attack::Burrow)).map_or(0.0, |(_, share)| share.max(0.0));
        let aside = if body.roll > 0.0 { 1.0 - body.roll / ROLL_TIME } else { 0.0 };
        let high = flight * (1.0 - flight) * 4.0 * if drawn.kind == Dweller::Mantis { STOOP } else { LEAP } + aside * (1.0 - aside) * 4.0 * HOP;
        drawn.aloft = if high > 0.0 { high } else { drawn.aloft - drawn.aloft * ease(22.0) };

        let under = if fighter.under() { 1.0 } else { 0.0 };
        drawn.sunk += (under - drawn.sunk) * ease(if under > 0.0 { 9.0 } else { 30.0 });
        let angry = if fighter.is_angry(vitals) && !vitals.is_down() { 1.0 } else { 0.0 };
        drawn.angry += (angry - drawn.angry) * ease(3.0);
        // One that was never met shows nothing but its lights, until it moves.
        let lurks = if brain.is_some_and(|brain| brain.mood == Mood::Rest) && vitals.health >= vitals.health_most && fighter.swing.is_none() { 1.0 } else { 0.0 };
        drawn.lurks += (lurks - drawn.lurks) * ease(9.0);
        let (sin, cos) = drawn.stride.sin_cos();
        let (ready, swung, after) = fighter.swing.map_or((0.0, 0.0, 0.0), |attack| {
            let blow = attack.blow();
            let gone = fighter.since - blow.windup;
            ((fighter.since / blow.windup).min(1.0), (gone / blow.strike).clamp(0.0, 1.0), ((gone - blow.strike) / blow.recover).max(0.0))
        });
        let pose = Pose {
            ready,
            swung,
            after,
            t: time.elapsed_secs() + root.translation.x.fract() * 7.0,
            moving,
            sin,
            cos,
            back: (-drawn.drive).max(0.0),
            through: drawn.drive.max(0.0),
            heat: drawn.heat,
            flinch: ramp(0.0, FLINCH * 0.8, fighter.flinch),
            attack: fighter.swing,
            angry: drawn.angry,
            lurks: drawn.lurks,
        };
        root.translation = at.with_y(drawn.height + drawn.aloft - drawn.sunk * DEEP);
        // A low sweep winds back, then goes all the way round.
        let spin = match fighter.swing {
            Some(Attack::Wingsweep | Attack::Swat) => -0.9 * ramp(0.0, 0.7, ready) * (1.0 - swung) + TAU * swung * (2.0 - swung),
            _ => 0.0,
        };
        root.rotation = Quat::from_rotation_y(body.yaw + spin);
        root.scale = Vec3::splat(match drawn.kind {
            Dweller::Lion => 1.3,
            Dweller::Mantis => 1.25,
            Dweller::Moth => 1.3,
            Dweller::Scorpion => 1.15,
            _ => 1.0,
        }) * Vec3::new(1.0 + pose.flinch * 0.12, 1.0 - pose.flinch * 0.12, 1.0 + pose.flinch * 0.12);
        for child in children.iter() {
            let Ok((limb, mut place)) = limbs.get_mut(child) else { continue };
            *place = match drawn.kind {
                Dweller::Crane => crane_pose(*limb, &pose),
                Dweller::Ram => ram_pose(*limb, &pose),
                Dweller::Bell => bell_pose(*limb, &pose),
                Dweller::Scorpion => scorpion_pose(*limb, &pose),
                Dweller::Lizard => lizard_pose(*limb, &pose),
                Dweller::Whirl => whirl_pose(*limb, &pose),
                Dweller::Mantis => mantis_pose(*limb, &pose),
                Dweller::Puffball => puffball_pose(*limb, &pose),
                Dweller::Shellcap => shellcap_pose(*limb, &pose),
                Dweller::Glimmer => glimmer_pose(*limb, &pose),
                Dweller::Moth => moth_pose(*limb, &pose),
                _ => lion_pose(*limb, &pose),
            };
        }
    }
}

/// A fire that swells, and shivers just before the blow.
pub(crate) fn burns(pose: &Pose, rest: f32) -> Vec3 {
    Vec3::splat(rest + pose.heat * (1.0 - rest) + (pose.t * 40.0).sin() * 0.12 * pose.heat * pose.heat)
}

fn crane_pose(limb: Limb, pose: &Pose) -> Transform {
    let (beat, rate) = ((pose.t * (2.6 + pose.moving * 4.0)).sin(), 1.0 - pose.through);
    // It coils far longer and higher for the dart that comes late, and skims the ground to sweep.
    let coils = if pose.attack == Some(Attack::Redart) { 1.0 } else { 0.0 };
    let sweeps = pose.attack == Some(Attack::Wingsweep);
    let low = if sweeps { ramp(0.0, 0.6, pose.ready) * (1.0 - ramp(0.2, 0.7, pose.after)) } else { 0.0 };
    let float = HANGS + 0.35 + (pose.t * 1.7).sin() * 0.06 + pose.back * (0.35 + coils * 0.55) - pose.through * 0.1 - low * 0.75;
    let turn = Quat::from_rotation_x(pose.back * (0.55 + coils * 0.45) * (1.0 - low) - pose.through * 0.15 - pose.moving * 0.15 + pose.flinch * 0.5) * Quat::from_rotation_z((pose.t * 1.1).sin() * 0.06);
    let middle = Vec3::new(0.0, float, pose.back * 0.2);
    let on = |p: Vec3| middle + turn * p;
    match limb {
        Limb::Trunk => joint(middle, turn),
        // The neck coils, then stretches out with the beak in front.
        Limb::Head => joint(on(Vec3::new(0.0, 0.12, -0.42)), turn * Quat::from_rotation_x(pose.back * 0.7 - pose.through * 0.4 + (pose.t * 1.3).sin() * 0.05)),
        Limb::Wing(side) => {
            // Up and open before it darts, folded back during the dart.
            let up = (0.2 + beat * 0.42 * rate) * (1.0 - pose.back) + pose.back * 1.0 + pose.through * 0.25;
            if sweeps {
                // Both held out flat, and longer than one thought.
                let flat = up + (-0.08 - up) * low;
                return joint(on(Vec3::new(side * 0.12, 0.1, -0.05)), turn * Quat::from_rotation_z(side * flat)).with_scale(Vec3::splat(1.0 + low * 0.5));
            }
            joint(on(Vec3::new(side * 0.12, 0.2, -0.05)), turn * Quat::from_rotation_y(-side * pose.through * 1.0) * Quat::from_rotation_z(side * up))
        }
        Limb::Tail => joint(on(Vec3::new(0.0, 0.2, 0.42)), turn * Quat::from_rotation_x(beat * 0.08)),
        _ => joint(on(Vec3::new(0.0, 0.1, 0.0)), turn).with_scale(burns(pose, 0.55)),
    }
}

fn ram_pose(limb: Limb, pose: &Pose) -> Transform {
    // Up on its hind legs, where it waits, then down with all its weight.
    let rears = if pose.attack == Some(Attack::Trample) { ramp(0.0, 0.35, pose.ready) * (1.0 - ramp(0.0, 0.6, pose.swung)) } else { 0.0 };
    if rears > 0.0 {
        let plain = ram_pose(limb, &Pose { attack: None, back: 0.0, through: 0.0, ..*pose });
        let hinge = Vec3::new(0.0, 0.3, 0.42);
        let shake = (pose.t * 40.0).sin() * 0.02 * pose.ready;
        let turn = Quat::from_rotation_x((0.95 + shake) * rears);
        return match limb {
            Limb::Leg(_, end) if end > 0.0 => plain,
            Limb::Leg(..) => joint(hinge + turn * (plain.translation - hinge), turn * Quat::from_rotation_x(0.9 * rears)),
            _ => joint(hinge + turn * (plain.translation - hinge), turn * plain.rotation).with_scale(plain.scale),
        };
    }
    let bounce = pose.sin.abs() * 0.06 * pose.moving;
    let turn = Quat::from_rotation_x(pose.back * 0.16 - pose.through * 0.12 + pose.flinch * 0.3) * Quat::from_rotation_z(pose.cos * 0.05 * pose.moving);
    let middle = Vec3::new(0.0, 0.82 + bounce - pose.back * 0.08, pose.back * 0.22);
    let on = |p: Vec3| middle + turn * p;
    let nod = Quat::from_rotation_x(-pose.back * 0.75 - pose.through * 0.6 + (pose.t * 1.2).sin() * 0.05);
    match limb {
        Limb::Trunk => {
            let puff = 1.0 + (pose.t * 1.6).sin() * 0.015 + pose.heat * 0.05;
            joint(middle, turn).with_scale(Vec3::splat(puff))
        }
        Limb::Head => joint(on(Vec3::new(0.0, 0.18 - pose.back * 0.12, -0.72)), turn * nod),
        Limb::Leg(side, end) => {
            let phase = if side == end { pose.sin } else { -pose.sin };
            // Paws the ground before it charges.
            let paws = if side > 0.0 && end < 0.0 { (pose.t * 13.0).sin() * 0.6 * pose.back } else { 0.0 };
            joint(Vec3::new(side * 0.27, 0.55 + bounce, end * 0.36 + pose.back * 0.22), Quat::from_rotation_x(phase * 0.6 * pose.moving + paws - pose.back * 0.25))
        }
        _ => joint(on(Vec3::new(0.0, 0.16, -0.98)), turn * nod).with_scale(burns(pose, 0.1)),
    }
}

fn bell_pose(limb: Limb, pose: &Pose) -> Transform {
    // Swings back, further and further, then forwards: that is what rings it.
    let swing = pose.back * 0.75 - pose.through * 0.4 + (pose.t * 1.4).sin() * 0.07 - pose.moving * 0.18 + pose.flinch * 0.5;
    let shiver = (pose.t * 46.0).sin() * 0.03 * pose.heat;
    // Before it tolls it climbs, swells and hangs dead still, then drops and rings from side to side.
    let tolls = pose.attack == Some(Attack::Toll);
    let climbs = if tolls { ramp(0.0, 0.6, pose.ready) * (1.0 - ramp(0.0, 0.5, pose.swung)) } else { 0.0 };
    let rings = if tolls && pose.swung > 0.0 { (pose.after * 26.0).sin() * (1.0 - ramp(0.0, 0.8, pose.after)) } else { 0.0 };
    let swing = if tolls { 0.0 } else { swing };
    let turn = Quat::from_rotation_x(swing) * Quat::from_rotation_z(shiver + rings * 0.55 + (pose.t * 0.9).sin() * 0.05);
    let drops = if tolls { ramp(0.0, 1.0, pose.swung) * (1.0 - ramp(0.2, 0.8, pose.after)) } else { 0.0 };
    let top = Vec3::new(0.0, HANGS + 1.25 + (pose.t * 1.9).sin() * 0.06 + climbs * 0.8 - drops * 0.45, 0.0);
    let on = |p: Vec3| top + turn * p;
    if tolls && matches!(limb, Limb::Trunk) {
        return joint(top, turn).with_scale(Vec3::splat(1.0 + climbs * 0.3));
    }
    match limb {
        Limb::Trunk => joint(top, turn),
        Limb::Head => joint(on(Vec3::new(0.0, -0.6, -0.5)), turn * Quat::from_rotation_x(-0.1)),
        // Heavy things inside follow late.
        Limb::Tail => joint(on(Vec3::new(0.0, -0.95, 0.0)), Quat::from_rotation_x(swing * 0.35)),
        _ => joint(on(Vec3::new(0.0, -1.05, 0.0)), turn).with_scale(burns(pose, 0.6)),
    }
}

fn lion_pose(limb: Limb, pose: &Pose) -> Transform {
    match pose.attack {
        Some(Attack::Wake) => return lion_wakes(limb, pose),
        Some(Attack::Halo) => return lion_halo(limb, pose),
        Some(Attack::Swat) => return lion_swat(limb, pose),
        _ => {}
    }
    let roars = pose.attack == Some(Attack::Roar);
    let leaps = pose.attack == Some(Attack::Pounce);
    let paw = !roars && !leaps;
    let bounce = pose.sin.abs() * 0.05 * pose.moving + (pose.t * 1.5).sin() * 0.012;
    // Rears up to roar, sinks before a leap, leans away from the paw that strikes.
    let lean = if roars { pose.back * 0.3 - pose.through * 0.16 } else if leaps { -pose.back * 0.14 + pose.through * 0.2 } else { pose.back * 0.12 - pose.through * 0.1 };
    let roll = if paw { pose.back * 0.16 - pose.through * 0.1 } else { 0.0 };
    let turn = Quat::from_rotation_x(lean + pose.flinch * 0.15) * Quat::from_rotation_z(roll + pose.cos * 0.04 * pose.moving) * Quat::from_rotation_y(if paw { pose.back * -0.25 + pose.through * 0.3 } else { 0.0 });
    let middle = Vec3::new(0.0, 1.2 + bounce - if leaps { pose.back * 0.32 } else { 0.0 }, 0.1);
    let on = |p: Vec3| middle + turn * p;
    let nod = if roars { pose.back * 0.55 - pose.through * 0.35 } else { -0.05 - pose.back * 0.2 };
    let head = (on(Vec3::new(0.0, 0.42, -0.98)), turn * Quat::from_rotation_x(nod + (pose.t * 0.8).sin() * 0.04) * Quat::from_rotation_y((pose.t * 0.5).sin() * 0.1 * (1.0 - pose.heat)));
    match limb {
        Limb::Trunk => joint(middle, turn),
        Limb::Head => joint(head.0, head.1),
        Limb::Tail => joint(on(Vec3::new(0.0, 0.32, 0.86)), turn * Quat::from_rotation_z((pose.t * 1.3).sin() * 0.16)),
        Limb::Leg(side, end) => {
            let phase = if side == end { pose.sin } else { -pose.sin };
            let hip = on(Vec3::new(side * 0.42, -0.12, end * 0.62));
            let strikes = paw && side > 0.0 && end < 0.0;
            let swing = if strikes {
                Quat::from_rotation_y(-pose.back * 0.5 + pose.through * 0.9) * Quat::from_rotation_x(pose.back * 1.75 + pose.through * 1.0)
            } else if leaps {
                Quat::from_rotation_x(-end * (pose.back * 0.35 + pose.through * 0.9))
            } else {
                Quat::from_rotation_x(phase * 0.45 * pose.moving)
            };
            joint(hip.with_y(if strikes || leaps { hip.y } else { 1.08 + bounce + phase.max(0.0) * 0.05 * pose.moving }), swing)
        }
        _ => joint(head.0 + head.1 * Vec3::new(0.0, -0.16, -0.38), head.1).with_scale(burns(pose, 0.35)),
    }
}

/// Where the parts of a lion are when it only stands.
fn lion_stands(limb: Limb, pose: &Pose) -> Transform {
    lion_pose(limb, &Pose { attack: None, back: 0.0, through: 0.0, heat: 0.0, ..*pose })
}

/// Turns the whole lion about a point between its paws.
fn about(hinge: Vec3, turn: Quat, part: Transform) -> Transform {
    joint(hinge + turn * (part.translation - hinge), turn * part.rotation).with_scale(part.scale)
}

/// Its change: it rears on its hind legs with the head thrown back, and its mouth burns.
fn lion_wakes(limb: Limb, pose: &Pose) -> Transform {
    let up = ramp(0.15, 0.55, pose.ready) * (1.0 - ramp(0.2, 0.9, pose.after));
    let shake = (pose.t * 38.0).sin() * 0.025 * up;
    let plain = lion_stands(limb, pose);
    let hinge = Vec3::new(0.0, 0.4, 0.75);
    let turn = Quat::from_rotation_x((0.85 + shake) * up);
    match limb {
        Limb::Leg(_, end) if end > 0.0 => plain,
        Limb::Head => about(hinge, turn, plain.with_rotation(Quat::from_rotation_x(0.4 * up))).with_scale(Vec3::splat(1.0 + up * 0.25)),
        Limb::Fire => about(hinge, turn, plain).with_scale(Vec3::splat(0.35 + up * 1.4)),
        _ => about(hinge, turn, plain),
    }
}

/// Presses itself flat while its mane swells, then springs up on straight legs.
fn lion_halo(limb: Limb, pose: &Pose) -> Transform {
    let flat = ramp(0.0, 0.6, pose.ready) * (1.0 - ramp(0.0, 0.4, pose.swung));
    let spring = ramp(0.0, 0.6, pose.swung) * (1.0 - ramp(0.2, 0.8, pose.after));
    let mut part = lion_stands(limb, pose);
    let drop = Vec3::Y * (spring * 0.35 - flat * 0.62);
    match limb {
        Limb::Leg(side, end) => {
            part.translation += Vec3::new(side * flat * 0.3, spring * 0.35 - flat * 0.1, end * flat * 0.3);
            part.rotation = Quat::from_rotation_z(side * flat * 0.9) * Quat::from_rotation_x(-end * flat * 0.5);
        }
        Limb::Head => {
            part.translation += drop;
            part.scale = Vec3::splat(1.0 + flat * 0.35);
            part.rotation = Quat::from_rotation_x(spring * 0.6 - flat * 0.2);
        }
        Limb::Fire => {
            part.translation += drop;
            part.scale = Vec3::splat(0.35 + pose.heat * 1.1);
        }
        _ => part.translation += drop,
    }
    part
}

/// Low on its side, with a forepaw stretched out along the ground, and round it goes.
fn lion_swat(limb: Limb, pose: &Pose) -> Transform {
    let low = ramp(0.0, 0.65, pose.ready) * (1.0 - ramp(0.15, 0.7, pose.after));
    let mut part = lion_stands(limb, pose);
    let drop = Vec3::Y * -low * 0.4;
    match limb {
        Limb::Leg(side, end) if side > 0.0 && end < 0.0 => {
            part.translation += Vec3::new(low * 0.35, -low * 0.2, 0.0);
            part.rotation = Quat::from_rotation_z(low * 1.45);
            part.scale = Vec3::new(1.0, 1.0 + low * 0.45, 1.0);
        }
        Limb::Leg(side, end) => part.translation += Vec3::new(side * low * 0.15, 0.0, end * low * 0.15),
        Limb::Trunk => {
            part.translation += drop;
            part.rotation = part.rotation * Quat::from_rotation_z(-low * 0.3);
        }
        _ => part.translation += drop,
    }
    part
}
