//! The Gardener as it is seen: tall, quiet, in a straight robe, a pruned tree growing from its
//! hat and great shears in its hands, all in clean shapes where the forest is ragged. And what its
//! spells put on the ground: always a red outline that fills before anything happens. The rules are
//! in `gardener.rs` of the simulation.

use crate::{
    hero::ramp,
    look::Ink,
    meshing::mesh_of,
    shatter::Crumbs,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, SimSystems,
    arms::Attack,
    fight::{Fighter, Vitals},
    foe::Foe,
    gardener::{BLOCK, FIRE, Gardener, Hex, HexKind, LOTUS, PRISON, THICK, WALL, WHIRL},
};
use sylva_worldgen::{Assembly, Dweller, Mat, Part, VoxelModel, noise::hash};

pub struct GardenerfolkPlugin;

impl Plugin for GardenerfolkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, animate, lay, spell).chain().after(SimSystems));
    }
}

/// Metres of a voxel of the Gardener.
const VOXEL: f32 = 0.08;
/// How high it leaps, in metres.
const LEAP: f32 = 2.6;

#[derive(Component, Clone, Copy, PartialEq)]
enum Limb {
    Robe,
    Head,
    /// Left and right, as -1 and 1.
    Sleeve(f32),
    /// The two blades of the shears, which open.
    Blade(f32),
    /// The red screw of the shears, which swells before a blow.
    Screw,
}

#[derive(Component)]
struct Drawn {
    drive: f32,
    heat: f32,
    ready: f32,
    kneel: f32,
    stride: f32,
}

#[derive(Resource)]
struct Figure(Vec<(Limb, Handle<Mesh>, Crumbs)>);

/// What one kind of spell is drawn with: its outline, what fills it, and its body once it happens.
#[derive(Resource)]
struct Spells(Vec<(HexKind, Handle<Mesh>, Handle<Mesh>, Handle<Mesh>)>);

#[derive(Component, Clone, Copy)]
enum Shown {
    Outline,
    Fill,
    Body,
}

fn block(size: [i32; 3], pivot: [f32; 3], turn: Quat, voxel: f32, f: impl FnMut(IVec3) -> Option<Mat>) -> Part {
    Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), Vec3::ZERO, turn, voxel)
}

fn at(mut part: Part, p: Vec3) -> Part {
    part.transform.translation += bevy::math::Vec3A::from(p);
    part
}

fn of(parts: Vec<Part>) -> Assembly {
    let mut out = Assembly::default();
    parts.into_iter().for_each(|part| out.push(part));
    out
}

/// A straight robe that widens to the ground, with a dark hem, a dark seam and a sash.
fn robe() -> Assembly {
    of(vec![block([27, 46, 27], [13.5, 0.0, 13.5], Quat::IDENTITY, VOXEL, |p| {
        let (x, y, z) = (p.x as f32 - 13.0, p.y as f32, p.z as f32 - 13.0);
        let wide = 12.0 - (y / 46.0) * 6.6 + if y > 36.0 { (y - 36.0) * 0.28 } else { 0.0 };
        // Square shoulders, a little flat from front to back.
        let r = (x.abs().powi(3) + (z * 1.35).abs().powi(3)).cbrt();
        if r > wide || (r < wide - 2.2 && y < 44.0 && y > 1.0) {
            return None;
        }
        Some(match () {
            _ if y < 3.0 => Mat::Ink,
            _ if (24.0..28.0).contains(&y) => Mat::Ochre,
            _ if z < 0.0 && x.abs() < 1.2 => Mat::Ink,
            _ if z < 0.0 && y > 33.0 && (x.abs() - (y - 33.0) * 0.55).abs() < 1.0 => Mat::Ink,
            _ => if hash(p.x / 9, p.y / 11, p.z / 9) > 0.8 { Mat::Cloud } else { Mat::ClothLight },
        })
    })])
}

/// A still face under a wide flat hat, and out of the hat a tree clipped into three exact rounds.
fn head() -> Assembly {
    let face = block([9, 11, 8], [4.5, 0.0, 4.0], Quat::IDENTITY, VOXEL, |p| {
        let q = p.as_vec3() + 0.5 - Vec3::new(4.5, 5.5, 4.0);
        ((q / Vec3::new(4.4, 5.8, 3.9)).length() < 1.0).then(|| {
            let eyes = p.z == 0 && p.y == 6 && (q.x.abs() - 2.0).abs() < 1.2;
            let mouth = p.z <= 1 && p.y == 2 && q.x.abs() < 1.0;
            if eyes || mouth { Mat::Ink } else { Mat::Flower }
        })
    });
    let hat = block([29, 6, 29], [14.5, 0.0, 14.5], Quat::IDENTITY, VOXEL, |p| {
        let r = Vec2::new(p.x as f32 - 14.0, p.z as f32 - 14.0).length();
        let wide = 14.2 - p.y as f32 * 2.3;
        (r < wide).then(|| if (r > wide - 1.2 && p.y == 0) || p.y == 3 { Mat::Ink } else if (r as i32) % 3 == 0 { Mat::Ochre } else { Mat::Path })
    });
    let mut parts = vec![face, at(hat, Vec3::Y * 9.0 * VOXEL)];
    // The stem bends once, exactly.
    for (from, to) in [(Vec3::new(0.0, 14.0, 0.0), Vec3::new(5.0, 22.0, 0.0)), (Vec3::new(5.0, 22.0, 0.0), Vec3::new(-2.0, 31.0, 0.0))] {
        let way = to - from;
        let long = way.length();
        parts.push(at(block([3, long as i32 + 1, 3], [1.5, 0.0, 1.5], Quat::from_rotation_arc(Vec3::Y, way / long), VOXEL, |_| Some(Mat::BarkDark)), from * VOXEL));
    }
    for (middle, wide) in [(Vec3::new(9.0, 22.0, 0.0), 6.5), (Vec3::new(-7.0, 27.0, 0.0), 5.5), (Vec3::new(-1.0, 33.0, 0.0), 8.0)] {
        let side = (wide * 2.0) as i32 + 1;
        parts.push(at(block([side, 5, side], [side as f32 / 2.0, 2.5, side as f32 / 2.0], Quat::IDENTITY, VOXEL, |p| {
            let r = Vec2::new(p.x as f32 - wide, p.z as f32 - wide).length();
            let y = p.y as f32 - 2.0;
            (r < wide - y.abs() * y.abs() * 0.55).then(|| if p.y >= 3 { Mat::LeafMid } else { Mat::LeafDark })
        }), middle * VOXEL));
    }
    of(parts)
}

/// A wide sleeve that hangs from the shoulder, with a dark cuff and a pale hand.
fn sleeve() -> Assembly {
    let arm = block([11, 22, 11], [5.5, 21.0, 5.5], Quat::IDENTITY, VOXEL, |p| {
        let (x, y, z) = (p.x as f32 - 5.0, p.y as f32, p.z as f32 - 5.0);
        let wide = 3.0 + (21.0 - y) * 0.13;
        (x.abs() < wide && z.abs() < wide * 0.8).then(|| if y < 3.0 { Mat::Ink } else { Mat::ClothLight })
    });
    let hand = block([4, 5, 4], [2.0, 4.0, 2.0], Quat::IDENTITY, VOXEL, |_| Some(Mat::Flower));
    of(vec![arm, at(hand, Vec3::Y * -20.5 * VOXEL)])
}

/// One blade, along -z from the screw, with a red edge on the side it closes; and its handle.
fn blade(side: f32) -> Assembly {
    let steel = block([7, 3, 32], [3.5, 1.5, 32.0], Quat::IDENTITY, VOXEL, |p| {
        let t = (31 - p.z) as f32 / 31.0;
        let x = (p.x as f32 - 3.0) * side;
        let wide = 2.6 * (1.0 - t * t) + 0.5;
        (x > -0.6 && x < wide && (p.y == 1 || x < 1.0)).then(|| if x < 0.6 { Mat::Cinnabar } else if t > 0.9 { Mat::Ink } else { Mat::RockDark })
    });
    let grip = block([3, 3, 16], [1.5, 1.5, 0.0], Quat::from_rotation_y(side * 0.22), VOXEL, |p| Some(if p.z > 11 { Mat::Ink } else { Mat::Bark }));
    of(vec![steel, grip])
}

fn screw() -> Assembly {
    of(vec![block([5, 5, 5], [2.5, 2.5, 2.5], Quat::from_rotation_y(PI / 4.0), VOXEL, |p| ((p - 2).as_vec3().length() < 2.6).then_some(Mat::Ember))])
}

/// A flat mark on the ground from a test of where it is, `wide` by `deep` metres.
fn mark(wide: f32, deep: f32, f: impl Fn(Vec2) -> Option<Mat>) -> Assembly {
    const GRAIN: f32 = 0.1;
    let (x, z) = ((wide / GRAIN).ceil() as i32 * 2, (deep / GRAIN).ceil() as i32 * 2);
    of(vec![block([x, 1, z], [x as f32 / 2.0, 0.0, z as f32 / 2.0], Quat::IDENTITY, GRAIN, |p| {
        f((Vec2::new(p.x as f32, p.z as f32) + 0.5 - Vec2::new(x as f32, z as f32) / 2.0) * GRAIN)
    })])
}

fn accent(kind: HexKind) -> Mat {
    match kind {
        HexKind::Prison | HexKind::Ice => Mat::Ice,
        HexKind::Wall => Mat::LeafDark,
        HexKind::Lotus => Mat::Petal,
        HexKind::Fire => Mat::Flame,
        HexKind::Whirl => Mat::Gale,
    }
}

fn radius(kind: HexKind) -> f32 {
    match kind {
        HexKind::Prison => PRISON,
        HexKind::Ice => BLOCK,
        HexKind::Wall => THICK,
        HexKind::Lotus => LOTUS,
        HexKind::Fire => FIRE,
        HexKind::Whirl => WHIRL,
    }
}

/// Red all round what it will reach, with marks in the colour of the seed just inside.
fn outline(kind: HexKind) -> Assembly {
    let r = radius(kind);
    if kind == HexKind::Wall {
        return mark(WALL + r, r, |p| {
            let off = (p.x.abs() - WALL).max(0.0).hypot(p.y);
            (off < r && off > r - 0.14).then_some(Mat::Ember).or(((p.y.abs() < 0.08) && (p.x * 2.0).rem_euclid(1.6) < 0.5 && p.x.abs() < WALL).then_some(accent(kind)))
        });
    }
    mark(r, r, |p| {
        let far = p.length();
        let dashed = (p.to_angle() * r * 1.6).rem_euclid(1.0) < 0.45;
        if far < r && far > r - 0.16 { Some(Mat::Ember) } else { (far < r - 0.3 && far > r - 0.46 && dashed).then_some(accent(kind)) }
    })
}

/// Grows from the middle as the moment comes.
fn fill(kind: HexKind) -> Assembly {
    let r = radius(kind);
    if kind == HexKind::Wall {
        return mark(WALL, r * 0.8, |p| (((p.x + p.y) * 3.0).rem_euclid(1.6) < 0.45).then_some(Mat::Ember));
    }
    mark(r, r, |p| (p.length() < r - 0.1 && (p.length() * 2.6).rem_euclid(1.3) < 0.35).then_some(Mat::Ember))
}

/// Upright shards in a row or a circle: `f` says how tall one stands and what it is made of.
fn shard(out: &mut Vec<Part>, foot: Vec3, lean: Quat, thick: f32, tall: f32, mat: Mat, tip: Mat) {
    const GRAIN: f32 = 0.09;
    let (w, h) = ((thick / GRAIN).ceil() as i32 * 2 + 1, (tall / GRAIN) as i32 + 1);
    let middle = w as f32 / 2.0;
    out.push(at(block([w, h, w], [middle, 0.0, middle], lean, GRAIN, move |p| {
        let t = p.y as f32 / h as f32;
        let off = (p.x as f32 + 0.5 - middle).abs() + (p.z as f32 + 0.5 - middle).abs();
        (off * GRAIN < thick * (1.0 - t * 0.85)).then_some(if t > 0.75 { tip } else { mat })
    }), foot));
}

fn body(kind: HexKind) -> Assembly {
    let mut out = Vec::new();
    let dice = |i: i32, n: i32| hash(i, n, kind as i32 + 5);
    let ring = |i: i32, count: i32, far: f32| {
        let angle = i as f32 / count as f32 * TAU;
        Vec3::new(angle.cos() * far, 0.0, angle.sin() * far)
    };
    let leaning = |out: Vec3, by: f32| Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out.normalize_or_zero() * by).normalize());
    match kind {
        HexKind::Prison => (0..22).for_each(|i| {
            let foot = ring(i, 22, PRISON - 0.25);
            shard(&mut out, foot, leaning(foot, -0.45), 0.2, 1.5 + dice(i, 1) * 0.7, Mat::Ice, Mat::Cinnabar);
        }),
        HexKind::Ice => (0..7).for_each(|i| {
            let foot = if i == 0 { Vec3::ZERO } else { ring(i, 6, BLOCK * 0.6) };
            shard(&mut out, foot, leaning(foot, 0.25), if i == 0 { 0.6 } else { 0.34 }, if i == 0 { 2.2 } else { 1.1 + dice(i, 2) * 0.5 }, Mat::Ice, Mat::Cloud);
        }),
        HexKind::Wall => (0..30).for_each(|i| {
            let x = -WALL + i as f32 / 29.0 * WALL * 2.0;
            let foot = Vec3::new(x, 0.0, (dice(i, 3) - 0.5) * THICK);
            let lean = Quat::from_rotation_z((dice(i, 4) - 0.5) * 1.3) * Quat::from_rotation_x((dice(i, 5) - 0.5) * 0.7);
            shard(&mut out, foot, lean, 0.17, 0.7 + dice(i, 6) * 0.9, Mat::LeafDark, Mat::Cinnabar);
        }),
        HexKind::Lotus => {
            for i in 0..12 {
                let foot = ring(i, 12, LOTUS * 0.35);
                shard(&mut out, foot, leaning(foot, 2.4), 0.3, LOTUS * 0.66, Mat::Petal, Mat::Cinnabar);
            }
            for i in 0..8 {
                let foot = ring(i, 8, 0.35);
                shard(&mut out, foot, leaning(foot, 0.6), 0.2, 0.9, Mat::Petal, Mat::Flower);
            }
            shard(&mut out, Vec3::ZERO, Quat::IDENTITY, 0.35, 0.7, Mat::Sprout, Mat::Cinnabar);
        }
        HexKind::Fire => (0..36).for_each(|i| {
            let far = FIRE * dice(i, 7).sqrt() * 0.92;
            let foot = ring(i, 36, far);
            shard(&mut out, foot, leaning(foot, 0.3), 0.3, 1.0 + (1.0 - far / FIRE) * 1.6 + dice(i, 8) * 0.5, Mat::Ember, Mat::Flame);
        }),
        HexKind::Whirl => {
            for level in 0..6 {
                let (high, far) = (0.15 + level as f32 * 0.34, WHIRL * (0.35 + level as f32 * 0.12));
                for i in 0..5 {
                    let angle = i as f32 / 5.0 * TAU + level as f32 * 0.9;
                    let foot = Vec3::new(angle.cos() * far, high, angle.sin() * far);
                    // Lying along the circle.
                    let along = Vec3::new(-angle.sin(), 0.18, angle.cos()).normalize();
                    shard(&mut out, foot, Quat::from_rotation_arc(Vec3::Y, along), 0.1, far, Mat::Gale, if level % 2 == 0 { Mat::Cinnabar } else { Mat::Cloud });
                }
            }
        }
    }
    of(out)
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let figure = [(Limb::Robe, robe()), (Limb::Head, head()), (Limb::Sleeve(-1.0), sleeve()), (Limb::Sleeve(1.0), sleeve()), (Limb::Blade(-1.0), blade(-1.0)), (Limb::Blade(1.0), blade(1.0)), (Limb::Screw, screw())];
    commands.insert_resource(Figure(figure.into_iter().map(|(limb, shape)| (limb, meshes.add(mesh_of(&shape)), Crumbs::of(&shape))).collect()));
    let kinds = [HexKind::Prison, HexKind::Ice, HexKind::Wall, HexKind::Lotus, HexKind::Fire, HexKind::Whirl];
    commands.insert_resource(Spells(kinds.map(|kind| (kind, meshes.add(mesh_of(&outline(kind))), meshes.add(mesh_of(&fill(kind))), meshes.add(mesh_of(&body(kind))))).into()));
}

fn dress(mut commands: Commands, new: Query<(Entity, &Foe, &Body), Added<Foe>>, figure: Res<Figure>, ink: Res<Ink>) {
    for (entity, Foe(kind), body) in &new {
        if *kind != Dweller::Gardener {
            continue;
        }
        commands
            .entity(entity)
            .insert((Drawn { drive: 0.0, heat: 0.0, ready: 0.0, kneel: 0.0, stride: 0.0 }, Transform::from_translation(body.at), Visibility::default()))
            .with_children(|own| {
                for (limb, mesh, crumbs) in &figure.0 {
                    own.spawn((*limb, crumbs.clone(), Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::default()));
                }
            });
    }
}

/// How the whole figure holds itself.
struct Pose {
    t: f32,
    attack: Option<Attack>,
    /// Drawn back for a blow, and through it.
    back: f32,
    through: f32,
    heat: f32,
    /// Bowed: between two phases, caught by its own garden, or beaten.
    kneel: f32,
    step: f32,
}

fn place(limb: Limb, pose: &Pose) -> Transform {
    let Pose { t, attack, back, through, kneel, .. } = *pose;
    let (snip, sweep, cleave, tend) = (attack == Some(Attack::Snip), attack == Some(Attack::Sweep), attack == Some(Attack::Cleave), attack == Some(Attack::Tend));
    let of = |which: bool| if which { 1.0 } else { 0.0 };
    // The whole upper body turns for the wide blow, bows when caught, and barely breathes.
    let twist = of(sweep) * (-1.5 * back + 1.7 * through);
    let lean = -kneel * 0.55 - of(snip) * through * 0.25 - of(cleave) * through * 0.5 + of(cleave) * back * 0.2;
    let turn = Quat::from_rotation_y(twist) * Quat::from_rotation_x(lean);
    let sink = Vec3::Y * (-kneel * 0.9 + (t * 1.1).sin() * 0.025 - of(cleave) * through * 0.45);
    let hips = Vec3::Y * 1.5 + sink;
    let on = |p: Vec3| hips + turn * (p - Vec3::Y * 1.5);
    // Where the screw of the shears is: held low and upright at rest.
    let rest = (Vec3::new(0.35, 2.1, -0.95), -1.25);
    let (held, pitch) = match attack {
        Some(Attack::Snip) => (Vec3::new(0.1, 2.3, -0.8 + back * 0.55 - through * 0.55), 0.0),
        Some(Attack::Sweep) => (Vec3::new(0.0, 1.7, -1.05), -0.08),
        Some(Attack::Cleave) => (Vec3::new(0.0, 2.3 + back * 2.3 - through * 1.4, -0.6 - through * 0.6), back * 1.45 - through * 1.2),
        _ => rest,
    };
    let how = if matches!(attack, Some(Attack::Snip | Attack::Sweep | Attack::Cleave)) { back.max(through).min(1.0) } else { 0.0 };
    let held = rest.0.lerp(held, ramp(0.0, 0.6, how)).lerp(Vec3::new(0.6, 1.2, -1.0), kneel);
    let pitch = rest.1 + (pitch - rest.1) * ramp(0.0, 0.6, how) - kneel * 0.3;
    let screw = on(held);
    // Open before they cut, shut at once.
    let open = 0.04 + of(snip) * back * 0.55 + of(sweep) * back * 0.3 + of(cleave) * back * 0.12;
    match limb {
        Limb::Robe => joint(hips - Vec3::Y * 1.5 - Vec3::Y * sink.y * 0.4 + Vec3::Y * 0.02, Quat::from_rotation_y(twist * 0.5) * Quat::from_rotation_x(lean * 0.45 + pose.step * 0.03)).with_scale(Vec3::new(1.0, 1.0 - kneel * 0.2, 1.0)),
        Limb::Head => joint(on(Vec3::new(0.0, 3.66, 0.0)), turn * Quat::from_rotation_x(-kneel * 0.4 - of(tend) * back * 0.25) * Quat::from_rotation_z((t * 0.7).sin() * 0.02)),
        Limb::Sleeve(side) => {
            let shoulder = on(Vec3::new(side * 0.62, 3.45, 0.0));
            // Each hand goes to its handle; in the gesture one rises alone.
            let to = if tend && side < 0.0 {
                shoulder + turn * Vec3::new(-0.7, -0.2 + back.max(through) * 1.3, -1.0)
            } else {
                screw + Quat::from_rotation_x(pitch) * Vec3::new(side * 0.22, 0.0, 0.8)
            };
            let way = (to - shoulder).normalize_or(Vec3::NEG_Y);
            let long = shoulder.distance(to).clamp(1.2, 2.3) / 1.68;
            joint(shoulder, Quat::from_rotation_arc(Vec3::NEG_Y, way)).with_scale(Vec3::new(1.0, long, 1.0))
        }
        Limb::Blade(side) => joint(screw, turn * Quat::from_rotation_x(pitch) * Quat::from_rotation_y(-side * open)),
        Limb::Screw => joint(screw, turn).with_scale(Vec3::splat(0.55 + pose.heat * 0.9 + (t * 40.0).sin() * 0.1 * pose.heat * pose.heat)),
    }
}

fn joint(at: Vec3, turn: Quat) -> Transform {
    Transform::from_translation(at).with_rotation(turn)
}

fn animate(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut keepers: Query<(&Body, &Fighter, &Vitals, &Gardener, &mut Drawn, &mut Transform, &Children)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Drawn>>,
) {
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for (body, fighter, vitals, keeper, mut drawn, mut root, children) in &mut keepers {
        let (mut drive, mut heat, mut quick) = (0.0, 0.0, 7.0);
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            if fighter.since < blow.windup {
                let share = fighter.since / blow.windup;
                (drive, heat, quick) = (-ramp(0.0, 0.7, share), share, 11.0);
            } else {
                let after = (fighter.since - blow.windup - blow.strike) / blow.recover;
                (drive, heat, quick) = (1.0 - ramp(0.3, 0.9, after), 1.0 - ramp(0.0, 0.4, after), 24.0);
            }
        }
        drawn.drive += (drive - drawn.drive) * ease(quick);
        drawn.heat += (heat - drawn.heat) * ease(if heat > drawn.heat { 20.0 } else { 6.0 });
        let bowed = vitals.is_down() || keeper.pause > 0.0 || fighter.flinch > 0.2;
        drawn.kneel += (if bowed { 1.0 } else { 0.0 } - drawn.kneel) * ease(if bowed { 6.0 } else { 3.0 });
        drawn.ready = drawn.heat;
        let pace = body.velocity.xz().length();
        drawn.stride = (drawn.stride + dt * pace * 2.2).rem_euclid(TAU);
        let pose = Pose {
            t: time.elapsed_secs(),
            attack: fighter.swing,
            back: (-drawn.drive).max(0.0),
            through: drawn.drive.max(0.0),
            heat: drawn.heat,
            kneel: drawn.kneel,
            step: drawn.stride.sin() * (pace / 3.0).min(1.0),
        };
        let flight = fighter.lands(body).map_or(0.0, |(_, share)| share.max(0.0));
        root.translation = body.before.lerp(body.at, fixed.overstep_fraction()) + Vec3::Y * flight * (1.0 - flight) * 4.0 * LEAP;
        root.rotation = Quat::from_rotation_y(body.yaw);
        for child in children.iter() {
            if let Ok((limb, mut at)) = limbs.get_mut(child) {
                *at = place(*limb, &pose);
            }
        }
    }
}

/// Gives each new spell its three shapes.
fn lay(mut commands: Commands, new: Query<(Entity, &Hex), Added<Hex>>, spells: Res<Spells>, ink: Res<Ink>) {
    for (entity, hex) in &new {
        let Some((_, outline, fill, body)) = spells.0.iter().find(|(kind, ..)| *kind == hex.kind) else { continue };
        let turn = Quat::from_rotation_y((-hex.way.y).atan2(hex.way.x));
        commands.entity(entity).insert((Transform::from_translation(hex.at).with_rotation(turn), Visibility::default())).with_children(|own| {
            for (shown, mesh, high) in [(Shown::Outline, outline, 0.07), (Shown::Fill, fill, 0.05), (Shown::Body, body, 0.0)] {
                own.spawn((shown, Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::from_xyz(0.0, high, 0.0).with_scale(Vec3::ZERO), NotShadowCaster));
            }
        });
    }
}

fn spell(mut hexes: Query<(&Hex, &mut Transform, &Children), Without<Shown>>, mut parts: Query<(&Shown, &mut Transform)>) {
    for (hex, mut root, children) in &mut hexes {
        root.translation = hex.at;
        let warned = if hex.warns > 0.0 { (hex.age / hex.warns).clamp(0.0, 1.0) } else { 1.0 };
        let live = hex.age - hex.warns;
        for child in children.iter() {
            let Ok((shown, mut drawn)) = parts.get_mut(child) else { continue };
            let size = match shown {
                // The mark stays while the thing can still catch someone.
                Shown::Outline => Vec3::splat(if hex.kind == HexKind::Ice { 0.0 } else { 1.0 }),
                Shown::Fill if !hex.warning() => Vec3::ZERO,
                Shown::Fill if hex.kind == HexKind::Wall => Vec3::new(warned, 1.0, 1.0),
                Shown::Fill => Vec3::new(warned, 1.0, warned),
                Shown::Body if hex.warning() => Vec3::ZERO,
                Shown::Body => {
                    // Comes up fast, goes down as it ends.
                    let up = ramp(0.0, 0.12, live) * (1.0 - ramp(hex.lasts - 0.25, hex.lasts, live));
                    Vec3::new(1.0, up.max(0.01), 1.0)
                }
            };
            drawn.scale = size;
            if matches!(shown, Shown::Body) && hex.kind == HexKind::Whirl {
                drawn.rotation = Quat::from_rotation_y(hex.age * 7.0);
            }
        }
    }
}
