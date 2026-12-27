//! The hollow: a dead stump on roots, with a mask and an ember where its heart was. The elder is
//! the oldest of them, with a crown of branches that still bear leaves. The stalker burns
//! inside, and wears horns.

use crate::{camera::Orbit, effects::{Chip, Chips, Edge, ring, spark, streak}, hero::ramp, look::Ink, meshing::mesh_of, shatter::Crumbs};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, Place, Player, SimSystems,
    fight::{FLINCH, Fighter, Vitals},
    movement::ROLL_TIME,
    foe::Foe,
    arms::{Attack, Shape},
};
use sylva_worldgen::{Assembly, Dweller, Mat, Part, VoxelModel, noise::hash};

pub struct HollowPlugin;

impl Plugin for HollowPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, animate, land).chain().after(SimSystems));
    }
}

/// How much larger the elder is.
const ELDER: f32 = 1.9;
const STALKER: f32 = 1.4;
/// How high a stalker leaps, in metres.
const LEAP: f32 = 2.1;
/// And when it gets out of the way.
const HOP: f32 = 0.7;
pub const VOXEL: f32 = 0.05;
/// Heights from the feet, in metres.
const HIPS: f32 = 0.55;
const SHOULDERS: f32 = 0.86;
const UPPER_ARM: f32 = 0.5;
const FOREARM: f32 = 0.72;

#[derive(Component, Clone, Copy, Debug)]
enum Limb {
    Trunk,
    /// The elder's only.
    Crown,
    /// The stalker's only.
    Horns,
    Mask,
    Ember,
    LeftLeg,
    RightLeg,
    LeftArm,
    RightArm,
    LeftClaw,
    RightClaw,
}

/// What the animation remembers.
#[derive(Component, Default)]
struct Drawn {
    height: f32,
    stride: f32,
    pace: f32,
    /// How much of an attack shows, and its angles: around, up, twist, lean.
    armed: f32,
    swing: Vec4,
    size: f32,
    /// How much each arm takes part, and whether the left one leads.
    arms: [f32; 2],
    left: bool,
    /// Height of a leap.
    aloft: f32,
    /// Smokes even when it is calm.
    burning: bool,
    /// Embers that rise off who is angry or burning.
    smoke: f32,
}

pub fn joint(at: Vec3, turn: Quat) -> Transform {
    Transform::from_translation(at).with_rotation(turn)
}

#[derive(Resource)]
struct Shapes(Vec<(Limb, &'static [Dweller], Handle<Mesh>, Crumbs)>);

pub fn piece(size: [i32; 3], pivot: [f32; 3], rotation: Quat, f: impl FnMut(IVec3) -> Option<Mat>) -> Part {
    Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), Vec3::ZERO, rotation, VOXEL)
}

pub fn moved(mut part: Part, x: f32, y: f32, z: f32) -> Part {
    part.transform.translation += bevy::math::Vec3A::new(x, y, z);
    part
}

pub fn one(part: Part) -> Assembly {
    let mut out = Assembly::default();
    out.push(part);
    out
}

fn bark(p: IVec3, salt: i32) -> Mat {
    match hash(p.x + p.z * 3, p.y / 5, salt) {
        v if v > 0.78 => Mat::Bark,
        v if v < 0.16 => Mat::Earth,
        _ => Mat::BarkDark,
    }
}

/// `burning` shows the fire through cracks in the bark.
fn trunk(burning: bool) -> Assembly {
    let mut out = one(piece([19, 23, 17], [9.5, 0.0, 8.5], Quat::from_rotation_z(0.05), |p| {
        let (x, y, z) = (p.x as f32 - 9.0, p.y as f32, p.z as f32 - 8.0);
        let angle = z.atan2(x);
        // Ribs of old wood, wide at the shoulders, broken at the top.
        let ribs = (angle * 6.0 + (y * 0.2).sin()).cos() * 0.6;
        let wide = 5.6 + (y * 0.16).min(2.2) + ribs;
        let r = x.hypot(z * 1.12);
        let top = 15.0 + hash((angle * 3.0 + 12.0) as i32, 2, 8) * 7.0;
        if r > wide || y > top {
            return None;
        }
        let mouth = z < 0.0 && ((x / 4.2).powi(2) + ((y - 6.5) / 5.5).powi(2)) < 1.0;
        let inside = r < wide - 2.0;
        if (inside && y > 1.0) || mouth {
            return None;
        }
        Some(if r < wide - 1.1 || (inside && y <= 1.0) {
            Mat::Ink
        } else if y > top - 2.0 && z > -3.0 {
            Mat::MossDark
        } else {
            // Cracks climb between the ribs, crooked, and never all the way round.
            let crack = (angle * 2.5 + (y * 0.55).sin() * 0.45 + 0.8).sin().abs() < 0.13 && hash((angle * 1.2 + 9.0) as i32, p.y / 4, 21) > 0.3;
            if burning && crack && r > wide - 1.3 { Mat::Ember } else { bark(p, 1) }
        })
    }));
    // Two dead branches, one broken short.
    for (side, long, lean) in [(1.0f32, 15, 0.5f32), (-1.0, 9, 0.75)] {
        let branch = piece([9, long, 3], [4.5, 0.0, 1.5], Quat::from_rotation_z(-side * lean) * Quat::from_rotation_x(0.25), |p| {
            let y = p.y as f32;
            let x = p.x as f32 - 4.0;
            let main = (x - (y * 0.5).sin() * 0.8).abs() < 1.1 - y * 0.03 && (p.z == 1 || y < 4.0);
            let twig = y > 6.0 && (x + side * (y - 6.0) * 0.7).abs() < 0.8 && p.z == 1 && y < 11.0;
            (main || twig).then(|| bark(p, 5))
        });
        out.push(moved(branch, side * 0.25, 0.8, 0.12));
    }
    out
}

/// Antlers of old wood, with a few tufts of ochre leaves and moss hanging down.
fn crown() -> Assembly {
    let mut out = Assembly::default();
    for i in 0..6 {
        let side = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let lean = 0.3 + (i / 2) as f32 * 0.42;
        let long = 22 - (i / 2) * 4 + (hash(i, 1, 13) * 4.0) as i32;
        let turn = Quat::from_rotation_y((hash(i, 2, 13) - 0.5) * 1.6) * Quat::from_rotation_z(-side * lean);
        let bend = move |y: f32| (y * 0.28 + i as f32).sin() * 1.4;
        let branch = piece([13, long, 5], [6.5, 0.0, 2.5], turn, |p| {
            let (x, y, z) = (p.x as f32 - 6.0 - bend(p.y as f32), p.y as f32, p.z as f32 - 2.0);
            let main = x.hypot(z) < 2.1 - y * 0.06;
            let twig = [8.0, 13.0].iter().any(|from| y > *from && y < from + 6.0 && (x.abs() - (y - from) * 0.75).abs() < 0.8 && z.abs() < 0.6);
            (main || twig).then(|| bark(p, 15 + i))
        });
        out.push(moved(branch, side * 0.1, 0.0, 0.0));
        let tip = turn * Vec3::Y * long as f32 * VOXEL + Vec3::X * side * 0.1;
        let leaves = piece([13, 9, 13], [6.5, 4.5, 6.5], Quat::from_rotation_y(i as f32), |p| {
            let q = (p.as_vec3() - Vec3::new(6.0, 4.0, 6.0)) / Vec3::new(6.4, 4.2, 6.4);
            let torn = hash(p.x / 2, p.y / 2, p.z / 2 + i);
            (q.length() < 1.0 - torn * 0.45).then(|| if torn > 0.5 || p.y < 3 { Mat::LeafDark } else { Mat::Ochre })
        });
        out.push(moved(leaves, tip.x, tip.y, tip.z));
    }
    out
}

/// Two bare horns that sweep out, forwards and up, with tips as pale as the mask.
fn horns() -> Assembly {
    let mut out = Assembly::default();
    for side in [-1.0f32, 1.0] {
        for i in 0..11 {
            let t = i as f32 / 10.0;
            let turn = Quat::from_rotation_z(-side * (1.35 - t * 1.75)) * Quat::from_rotation_x(-0.55 * t);
            let thick = 2.5 - t * 1.9;
            let link = piece([5, 5, 5], [2.5; 3], turn, |p| {
                let q = p.as_vec3() - 2.0;
                (q.x.hypot(q.z) < thick).then_some(if t > 0.62 { Mat::Flower } else if (i + p.y / 3) % 3 == 0 { Mat::Bark } else { Mat::BarkDark })
            });
            // Out first, then up.
            let bend = t * 1.9;
            out.push(moved(link, side * (0.1 + bend.sin() * 0.5), 0.1 + (1.0 - bend.cos()) * 0.48, -0.1 - t * t * 0.3));
        }
    }
    out
}

/// Pale wood with two burnt eyes and a red stroke, tied to the stump.
fn mask() -> Assembly {
    one(piece([11, 13, 4], [5.5, 6.5, 2.0], Quat::IDENTITY, |p| {
        let (x, y) = (p.x as f32 - 5.0, p.y as f32 - 6.0);
        let wide = 4.9 - (-y - 1.0).max(0.0) * 0.75;
        let deep = (x.abs() * 0.45) as i32;
        if x.abs() > wide || y.abs() > 6.0 - x.abs() * 0.35 || (p.z != deep && p.z != deep + 1) {
            return None;
        }
        // Eyes slant down towards the middle.
        let eye = (1.0..4.0).contains(&x.abs()) && (y - x.abs() * 0.5).abs() < 1.1;
        let crack = p.x == 7 && p.y > 8;
        Some(if eye || crack {
            Mat::Ink
        } else if p.x == 5 && p.y != 4 && p.y < 10 {
            Mat::Cinnabar
        } else {
            Mat::Flower
        })
    }))
}

fn ember() -> Assembly {
    one(piece([5, 5, 5], [2.5; 3], Quat::from_euler(EulerRot::XYZ, 0.5, 0.4, 0.2), |p| {
        ((p - 2).as_vec3().length() < 2.4).then_some(Mat::Ember)
    }))
}

/// A bundle of roots that spreads into a foot.
fn leg() -> Assembly {
    one(piece([9, 13, 11], [4.5, 12.0, 6.0], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 4.0, p.y as f32, p.z as f32 - 5.5);
        let twist = (y * 0.4).sin() * 0.7;
        let shaft = (x - twist).hypot(z) < 2.3 - y * 0.02;
        let toes = y < 2.0 && x.hypot(z) < 4.8 && ((z.atan2(x) * 2.5).cos().abs() > 0.55);
        (shaft || toes).then(|| bark(p, 3))
    }))
}

fn arm() -> Assembly {
    let long = (UPPER_ARM / VOXEL) as i32 + 1;
    one(piece([5, long, 5], [2.5, long as f32 - 0.5, 2.5], Quat::IDENTITY, |p| {
        let y = (long - p.y) as f32;
        let r = Vec2::new(p.x as f32 - 2.0, p.z as f32 - 2.0).length();
        (r < 2.4 - y * 0.05).then(|| if y < 3.0 { Mat::MossDark } else { bark(p, 7) })
    }))
}

/// Forearm, longer than it should be, with three claws.
fn claw(burning: bool) -> Assembly {
    let long = (FOREARM / VOXEL) as i32 + 1;
    one(piece([9, long, 7], [4.5, long as f32 - 0.5, 3.5], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 4.0, p.y as f32, p.z as f32 - 3.0);
        if y < 6.0 {
            // Claws spread, then bend forwards.
            let finger = [-1.0f32, 0.0, 1.0].iter().any(|f| (x - f * (3.2 - y * 0.2)).abs() < 0.7 && (z + (4.0 - y).max(0.0) * 0.5).abs() < 0.8);
            return finger.then_some(if y >= 3.0 { Mat::BarkDark } else if burning { Mat::Ember } else { Mat::Flower });
        }
        (x.hypot(z) < 1.5 + (y - 6.0) * 0.09).then(|| bark(p, 9))
    }))
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    use Limb::*;
    const ALL: &[Dweller] = &[Dweller::Hollow, Dweller::Elder, Dweller::Stalker];
    const OLD: &[Dweller] = &[Dweller::Hollow, Dweller::Elder];
    const BURNING: &[Dweller] = &[Dweller::Stalker];
    let shapes = [
        (Trunk, OLD, trunk(false)), (Trunk, BURNING, trunk(true)), (Crown, &[Dweller::Elder], crown()), (Horns, BURNING, horns()),
        (Mask, ALL, mask()), (Ember, ALL, ember()), (LeftLeg, ALL, leg()), (RightLeg, ALL, leg()), (LeftArm, ALL, arm()), (RightArm, ALL, arm()),
        (LeftClaw, OLD, claw(false)), (RightClaw, OLD, claw(false)), (LeftClaw, BURNING, claw(true)), (RightClaw, BURNING, claw(true)),
    ];
    commands.insert_resource(Shapes(shapes.map(|(limb, who, shape)| (limb, who, meshes.add(mesh_of(&shape)), Crumbs::of(&shape))).into()));
}

fn dress(mut commands: Commands, new: Query<(Entity, &Foe, &Body), Added<Foe>>, shapes: Res<Shapes>, ink: Res<Ink>) {
    for (foe, Foe(kind), body) in &new {
        let size = match kind {
            Dweller::Hollow => 1.0,
            Dweller::Elder => ELDER,
            Dweller::Stalker => STALKER,
            _ => continue,
        };
        commands
            .entity(foe)
            .insert((
                Drawn { height: body.at.y, size, burning: *kind == Dweller::Stalker, ..default() },
                Edge::default(),
                Transform::from_translation(body.at),
                Visibility::default(),
            ))
            .with_children(|foe| {
                for (limb, _, mesh, crumbs) in shapes.0.iter().filter(|(_, who, ..)| who.contains(kind)) {
                    foe.spawn((*limb, crumbs.clone(), Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::default()));
                }
            });
    }
}

/// An arm hangs down: turns it to point around the body (0 ahead, positive to the left), and up.
fn aim(around: f32, up: f32) -> Quat {
    Quat::from_rotation_y(around) * Quat::from_rotation_x(PI / 2.0 + up)
}

fn animate(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut commands: Commands,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut foes: Query<(&Body, &Fighter, &Vitals, &mut Drawn, &mut Edge, &mut Transform, &Children)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Drawn>>,
) {
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for (body, fighter, vitals, mut drawn, mut edge, mut root, children) in &mut foes {
        let at = body.before.lerp(body.at, fixed.overstep_fraction());
        let gap = at.y - drawn.height;
        drawn.height += gap * if gap.abs() < 1.0 { ease(16.0) } else { 1.0 };

        let flat = body.velocity.xz();
        drawn.pace += (flat.length() - drawn.pace) * ease(8.0);
        let ahead = if flat.dot(body.forward()) < -0.2 { -1.0 } else { 1.0 };
        drawn.stride = (drawn.stride + ahead * (0.35 + drawn.pace * 0.26) / drawn.size * TAU * dt * drawn.pace.min(1.0)).rem_euclid(TAU);
        let moving = ramp(0.0, 1.5, drawn.pace) * (1.0 - drawn.armed * 0.8);
        let running = ramp(2.4, 4.8, drawn.pace);
        let (sin, cos) = drawn.stride.sin_cos();
        let t = time.elapsed_secs() + root.translation.x.fract();
        let breath = (t * 1.6).sin();

        // The whole body says when the blow comes: it rears up, waits, and lets go.
        let pounce = fighter.swing == Some(Attack::Pounce);
        let sweeps = matches!(fighter.swing, Some(Attack::Reap | Attack::Lash));
        let held = matches!(fighter.swing, Some(Attack::Fell | Attack::Crush | Attack::Maul));
        let wakes = fighter.swing == Some(Attack::Wake);
        let both = pounce || wakes || matches!(fighter.swing, Some(Attack::Quake | Attack::Fell | Attack::Crush)) || (fighter.swing.is_none() && drawn.swing.z == 0.0);
        if fighter.swing.is_some() {
            drawn.left = fighter.swing == Some(Attack::Rake);
        }
        let (ready, through) = if sweeps {
            // Bent to the ground with one arm far behind, then all the way round.
            (Vec4::new(-2.3, -0.65, -1.15, -0.7), Vec4::new(2.1, -0.65, 1.25, -0.75))
        } else if fighter.swing == Some(Attack::Maul) {
            // One claw high behind the head, the body turned away.
            (Vec4::new(-1.1, 1.45, -0.95, 0.4), Vec4::new(0.35, -1.1, 0.6, -0.95))
        } else if held {
            // Both arms straight up, on tiptoe.
            (Vec4::new(0.12, 1.55, 0.0, 0.5), Vec4::new(0.05, -1.25, 0.0, -1.05))
        } else if wakes {
            // Curled in on itself, then wide open to the sky.
            (Vec4::new(-0.2, -1.2, 0.0, -0.85), Vec4::new(-1.45, 1.05, 0.0, 0.5))
        } else if pounce {
            // Crouched with both claws behind, then thrown forwards.
            (Vec4::new(0.55, -2.5, 0.0, -0.62), Vec4::new(0.12, -0.75, 0.0, -0.8))
        } else if drawn.left {
            (Vec4::new(-0.75, 1.0, 0.75, 0.25), Vec4::new(1.0, -0.55, -0.85, -0.5))
        } else if both {
            // Both arms up to the sky, then into the ground.
            (Vec4::new(0.25, 1.3, 0.0, 0.4), Vec4::new(0.1, -1.05, 0.0, -0.75))
        } else {
            (Vec4::new(-0.75, 1.0, -0.75, 0.3), Vec4::new(1.0, -0.55, 0.85, -0.5))
        };
        let angry = fighter.is_angry(vitals) && !vitals.is_down();
        let mut heat = 0.0;
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            if fighter.since < blow.windup {
                let t = fighter.since / blow.windup;
                // A held blow is up early, and then nothing moves but a shiver.
                drawn.armed = drawn.armed.max(ramp(0.0, if held { 0.3 } else { 0.65 }, t));
                let wanted = if wakes { ready.lerp(through, ramp(0.4, 0.65, t)) } else { ready } + if wakes { Vec4::ZERO } else if held { Vec4::new(0.0, 0.1, 0.0, 0.06) * ramp(0.86, 1.0, t) } else if pounce { Vec4::new(0.0, -0.15, 0.0, -0.12) } else { Vec4::new(0.0, 0.12, if both { 0.0 } else { -0.12 }, 0.06) } * ramp(0.6, 1.0, t);
                // From one swipe to the next without a jump.
                let gap = wanted - drawn.swing;
                let quick = if fighter.since < 0.05 && drawn.armed < 0.35 { 1.0 } else { ease(18.0) };
                drawn.swing += gap * quick;
                heat = t;
            } else {
                let t = ((fighter.since - blow.windup) / blow.strike).min(1.0);
                drawn.swing = if pounce {
                    // Claws up on the way, and down as it lands.
                    ready.lerp(Vec4::new(0.35, 1.25, 0.0, 0.15), ramp(0.0, 0.45, t)).lerp(through, ramp(0.7, 1.0, t))
                } else if wakes {
                    through
                } else {
                    ready.lerp(through, 1.0 - (1.0 - t).powi(2))
                };
                let after = (fighter.since - blow.windup - blow.strike) / blow.recover;
                drawn.armed = 1.0 - ramp(0.45, 1.0, after);
                heat = 1.0 - ramp(0.0, 0.5, after);
            }
        } else {
            drawn.armed -= drawn.armed * ease(8.0);
        }
        let armed = drawn.armed;
        for (arm, leads) in [drawn.left || both, !drawn.left || both].into_iter().enumerate() {
            let wanted = if leads { armed } else { 0.0 };
            drawn.arms[arm] += (wanted - drawn.arms[arm]) * if leads && armed > drawn.arms[arm] { ease(30.0) } else { ease(14.0) };
        }
        // Up and over in one curve. Struck down on the way, it falls.
        let flight = fighter.lands(body).map_or(0.0, |(_, share)| share.max(0.0));
        // Aside, it only hops.
        let aside = if body.roll > 0.0 { 1.0 - body.roll / ROLL_TIME } else { 0.0 };
        let high = flight * (1.0 - flight) * 4.0 * LEAP + aside * (1.0 - aside) * 4.0 * HOP;
        drawn.aloft = if high > 0.0 { high } else { drawn.aloft - drawn.aloft * ease(22.0) };
        let crouch = if sweeps { armed * 0.24 } else if pounce && fighter.winding_up() { armed * 0.24 } else if held && fighter.winding_up() { -armed * 0.16 } else { 0.0 };
        let heat = if angry { heat.max(0.45) } else { heat };
        let mix = |rest: f32, blow: f32| rest + (blow - rest) * armed;
        let flinch = ramp(0.0, FLINCH * 0.8, fighter.flinch);

        let shiver = if held && fighter.winding_up() { (t * 45.0).sin() * 0.04 * heat } else { 0.0 };
        let twist = mix(sin * 0.14 * moving, drawn.swing.z) + flinch * 0.4 + shiver;
        let lean = mix(-0.1 - running * 0.22 + breath * 0.02, drawn.swing.w) + flinch * 0.45 - (aside * PI).sin() * 0.35;
        let sway = cos * 0.1 * moving;
        let upper = Quat::from_rotation_z(sway) * Quat::from_rotation_x(lean) * Quat::from_rotation_y(twist);
        let bounce = sin.abs() * 0.05 * moving - armed * 0.05 - crouch + breath * 0.008;
        let hips = Vec3::new(0.0, HIPS + bounce, 0.0);
        let on_trunk = |x: f32, y: f32, z: f32| hips + upper * Vec3::new(x, y, z);

        // Arms trail behind when it runs. The right one strikes.
        let swing = sin * 0.45 * moving;
        let trailing = -PI / 2.0 - running * 0.6;
        let arm_turns = [
            (upper * aim(-0.25, trailing - swing + armed * 0.5) * Quat::from_rotation_z(-0.22))
                .slerp(aim(-drawn.swing.x, drawn.swing.y), drawn.arms[0]),
            (upper * aim(0.25, trailing + swing) * Quat::from_rotation_z(0.22)).slerp(aim(drawn.swing.x, drawn.swing.y), drawn.arms[1]),
        ];
        let bend = 0.45 + running * 0.4;
        let claw_turns = [
            arm_turns[0] * Quat::from_rotation_x(bend + (0.25 + heat * 0.35 - bend) * drawn.arms[0]),
            arm_turns[1] * Quat::from_rotation_x(mix(bend, 0.25 + heat * 0.35)),
        ];
        let shoulders = [on_trunk(-0.42, SHOULDERS - 0.1, 0.0), on_trunk(0.42, SHOULDERS - 0.1, 0.0)];
        let elbows = [0, 1].map(|i| shoulders[i] + arm_turns[i] * Vec3::NEG_Y * UPPER_ARM);

        root.translation = at.with_y(drawn.height + drawn.aloft);
        root.rotation = Quat::from_rotation_y(body.yaw);
        let squash = flinch * 0.12;
        root.scale = Vec3::new(1.0 + squash, 1.0 - squash, 1.0 + squash) * drawn.size;

        let hand = if drawn.left { 0 } else { 1 };
        edge.at = root.transform_point(elbows[hand] + claw_turns[hand] * Vec3::NEG_Y * (FOREARM + 0.05));
        edge.inner = root.transform_point(elbows[hand] + claw_turns[hand] * Vec3::NEG_Y * FOREARM * 0.6);
        edge.cuts = fighter.striking() && fighter.swing.is_some_and(Attack::is_swing);

        drawn.smoke += if vitals.is_down() || vitals.arriving > 0.0 { 0.0 } else if angry { dt } else if drawn.burning { dt * 0.45 } else { 0.0 };
        if drawn.smoke > 0.07 {
            drawn.smoke = 0.0;
            let dice = |salt: i32| hash((t * 100.0) as i32, salt, 61);
            let from = root.transform_point(Vec3::new(dice(1) - 0.5, 0.9 + dice(2) * 0.8, dice(3) - 0.5));
            let size = Vec3::splat(0.05 + dice(4) * 0.07);
            commands.spawn((
                Chip { speed: Vec3::new(dice(5) - 0.5, 1.4 + dice(6), dice(7) - 0.5), weight: 0.2, life: 1.3, size, floor: f32::MIN, ..default() },
                chips.of(Mat::Ember),
                MeshMaterial3d(ink.0.clone()),
                Transform::from_translation(from).with_scale(size),
                NotShadowCaster,
            ));
        }

        let leg = |side: f32| {
            let lift = (cos * -side).max(0.0) * 0.35;
            let turn = Quat::from_rotation_z(side * 0.12) * Quat::from_rotation_x((sin * -side * 0.55 + lift) * moving - side * armed * 0.3);
            Transform::from_translation(Vec3::new(0.2 * side, HIPS + 0.04 + (cos * -side).max(0.0) * 0.06 * moving, 0.0)).with_rotation(turn)
        };
        for child in children.iter() {
            let Ok((limb, mut place)) = limbs.get_mut(child) else { continue };
            *place = match limb {
                Limb::Trunk => joint(hips, upper),
                Limb::Crown => joint(on_trunk(0.0, 0.95, 0.08), upper * Quat::from_rotation_z((t * 0.9).sin() * 0.03 - twist * 0.1)),
                Limb::Horns => joint(on_trunk(0.0, 1.0, -0.2), upper * Quat::from_rotation_z(-twist * 0.08)),
                Limb::Mask => {
                    // Tilts to the side, as if listening.
                    let tilt = Quat::from_rotation_z(0.12 + (t * 0.7).sin() * 0.08 + heat * 0.2) * Quat::from_rotation_x(0.1 - heat * 0.2);
                    joint(on_trunk(0.0, 0.84, -0.44), upper * tilt)
                }
                Limb::Ember => {
                    let beat = 1.0 + (t * 5.0).sin() * 0.08 + heat * (0.9 + (t * 40.0).sin() * 0.12);
                    joint(on_trunk(0.0, 0.3, -0.08), upper).with_scale(Vec3::splat(beat))
                }
                Limb::LeftLeg => leg(-1.0),
                Limb::RightLeg => leg(1.0),
                Limb::LeftArm => joint(shoulders[0], arm_turns[0]),
                Limb::RightArm => joint(shoulders[1], arm_turns[1]),
                Limb::LeftClaw => joint(elbows[0], claw_turns[0]),
                Limb::RightClaw => joint(elbows[1], claw_turns[1]),
            };
        }
    }
}

/// A ring of embers closes on the place where a leap comes down, then the ground bursts there.
#[allow(clippy::too_many_arguments)]
fn land(
    mut commands: Commands,
    time: Res<Time>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    place: Res<Place>,
    mut orbit: ResMut<Orbit>,
    heroes: Query<&Body, With<Player>>,
    foes: Query<(Entity, &Body, &Fighter), With<Foe>>,
    mut aloft: Local<Vec<(Entity, Vec3)>>,
    mut count: Local<i32>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    for (foe, body, fighter) in &foes {
        let coming = fighter.lands(body).zip(fighter.swing.map(Attack::blow));
        if let Some(((at, share), blow)) = coming {
            let Shape::Arc { reach, .. } = blow.shape else { continue };
            let at = at.with_y(place.0.floor(at.x, at.z, at.y + 0.5) + 0.08);
            aloft.retain(|(other, _)| *other != foe);
            if share > 0.0 {
                aloft.push((foe, at));
            }
            // Shown for as long as there is time to leave, and a second ring that closes says when.
            if (t * 14.0) as i32 != ((t - dt) * 14.0) as i32 {
                let left = 1.0 - ((fighter.since / (blow.windup + blow.strike)).min(1.0));
                for (far, wide, pieces) in [(reach, 0.09, 26), (reach * left, 0.06, 18)] {
                    for i in 0..pieces {
                        let point = |i: f32| at + Quat::from_rotation_y((i + t * 0.8) * TAU / pieces as f32) * Vec3::Z * far;
                        streak(&mut commands, &chips, &ink, Mat::Ember, point(i as f32), point(i as f32 + 0.55), wide, 0.12);
                    }
                }
            }
            continue;
        }
        let Some(which) = aloft.iter().position(|(other, _)| *other == foe) else { continue };
        let (_, at) = aloft.swap_remove(which);
        // Struck down in the air, it does not land.
        if !fighter.swing.is_some_and(Attack::leaps) {
            continue;
        }
        let near = heroes.iter().map(|hero| hero.at.distance(at)).fold(f32::MAX, f32::min);
        orbit.shake = orbit.shake.max(0.8 * (1.0 - ramp(3.0, 12.0, near)));
        ring(&mut commands, &chips, &ink, &[Mat::Ember, Mat::Flower], at + Vec3::Y * 0.1, Vec3::Y, 26, 9.0, 0.6, 0.3);
        for i in 0..30 {
            *count = (*count + 1) % 100_000;
            let dice = |salt: i32| hash(*count, salt, 77);
            let out = Quat::from_rotation_y(i as f32 * TAU / 30.0 + dice(1)) * Vec3::Z;
            let mat = [Mat::Earth, Mat::MossDark, Mat::Path, Mat::BarkDark][i % 4];
            spark(&mut commands, &chips, &ink, mat, at + out * (0.4 + dice(2)), out * (1.5 + dice(3) * 3.5) + Vec3::Y * (2.5 + dice(4) * 3.5), 12.0, 0.5 + dice(5) * 0.4, 0.07 + dice(6) * 0.1);
        }
    }
}
