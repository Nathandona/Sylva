//! What a room asks, shown where it is: the knots, the ring to hold, the far side to reach, and a
//! mark over the one that is hunted. All of it is drawn from what every window is told.

use crate::{
    firsttree::{limb, put},
    look::Ink,
    meshing::mesh_of,
    stream::Landmark,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Place,
    fight::Vitals,
    roots::{Delve, HOLD, HOLD_REACH, Knot, Prey, Task},
};
use sylva_worldgen::{Assembly, Mat, noise::hash, roots};

/// How many pieces the ring is in, which light one after the other.
const PIECES: usize = 24;

#[derive(Component)]
pub struct Tied;

/// The glowing heart of a knot.
#[derive(Component)]
pub struct Core(Entity);

#[derive(Component)]
pub struct Piece(usize, bool);

#[derive(Component)]
pub struct Beacon;

#[derive(Component)]
pub struct Sighted(Entity);

fn bark(p: IVec3, salt: i32) -> Mat {
    match hash(p.x / 2 + p.z, p.y / 4, salt) {
        v if v > 0.7 => Mat::Bark,
        _ => Mat::BarkDark,
    }
}

/// Roots wound into a fist around a light.
fn knot() -> Assembly {
    let mut out = Assembly::default();
    for i in 0..9 {
        let turn = i as f32 / 9.0 * TAU;
        let at = |angle: f32, out_of: f32, y: f32| Vec3::new(angle.cos() * out_of, y, angle.sin() * out_of);
        let lean = if i % 2 == 0 { 1.5 } else { -1.3 };
        limb(&mut out, at(turn, 1.15, -0.2), at(turn + lean * 0.6, 0.85, 0.9), 0.24, 0.18, 0.12, i, bark);
        limb(&mut out, at(turn + lean * 0.6, 0.85, 0.9), at(turn + lean, 0.25, 1.9), 0.18, 0.07, 0.12, i + 20, bark);
    }
    out
}

fn core() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [9, 11, 9], [4.5, 5.5, 4.5], Vec3::ZERO, Quat::from_rotation_y(0.7), 0.1, |p| {
        let q = p.as_vec3() + 0.5 - Vec3::new(4.5, 5.5, 4.5);
        (q.x.abs() + q.y.abs() * 0.8 + q.z.abs() < 5.2).then_some(if hash(p.x, p.y, p.z) > 0.75 { Mat::Flower } else { Mat::Glow })
    });
    out
}

fn piece(lit: bool) -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [5, 1, 2], [2.5, 0.0, 1.0], Vec3::ZERO, Quat::IDENTITY, 0.16, |_| Some(if lit { Mat::Glow } else { Mat::Rock }));
    out
}

/// A shaft of pale motes that stands where one has to get to.
fn beacon() -> Assembly {
    let mut out = Assembly::default();
    for i in 0..26 {
        let dice = |salt: i32| hash(i, salt, 53);
        let at = Vec3::new((dice(1) - 0.5) * 1.6, i as f32 * 0.22, (dice(2) - 0.5) * 1.6);
        put(&mut out, [1, 1, 1], [0.5; 3], at, Quat::from_rotation_y(dice(3) * TAU), 0.09 + 0.07 * dice(4), |_| Some(Mat::Glow));
    }
    out
}

/// A diamond of gold over the hunted one.
fn sighted() -> Assembly {
    let mut out = Assembly::default();
    put(&mut out, [5, 7, 5], [2.5, 3.5, 2.5], Vec3::ZERO, Quat::IDENTITY, 0.1, |p| {
        let q = p - IVec3::new(2, 3, 2);
        (q.x.abs() + q.y.abs() * 2 / 3 + q.z.abs() <= 2).then_some(Mat::Ochre)
    });
    out
}

#[derive(Default)]
pub struct Shapes(Option<[Handle<Mesh>; 6]>);

/// Hangs what is missing and takes down what has gone.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn hang(
    mut commands: Commands,
    delve: Res<Delve>,
    place: Res<Place>,
    ink: Res<Ink>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shapes: Local<Shapes>,
    knots: Query<(Entity, &Knot), Without<Tied>>,
    prey: Query<Entity, With<Prey>>,
    sighted_now: Query<(Entity, &Sighted)>,
    ring: Query<(Entity, &Piece)>,
    beacons: Query<Entity, With<Beacon>>,
) {
    let [bundle, heart, dull, lit, motes, mark] = shapes.0.get_or_insert_with(|| {
        [knot(), core(), piece(false), piece(true), beacon(), sighted()].map(|shape| meshes.add(mesh_of(&shape)))
    });
    let drawn = |mesh: &Handle<Mesh>| (Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), NotShadowCaster, Landmark);
    for (entity, knot) in &knots {
        commands.entity(entity).insert((Tied, Transform::from_translation(knot.at), Visibility::default())).with_children(|children| {
            children.spawn((drawn(bundle), Transform::default()));
            children.spawn((drawn(heart), Transform::from_translation(Vec3::Y * 1.0), Core(entity)));
        });
    }
    for entity in &prey {
        if !sighted_now.iter().any(|(_, sighted)| sighted.0 == entity) {
            commands.spawn((Sighted(entity), drawn(mark), Transform::from_scale(Vec3::ZERO)));
        }
    }
    for (drawing, sighted) in &sighted_now {
        if !prey.contains(sighted.0) {
            commands.entity(drawing).despawn();
        }
    }
    let room = place.0.room();
    let run = delve.run.as_ref().filter(|run| matches!(run.stage, sylva_sim::roots::Stage::Fight));
    let goal = room.map(|room| roots::at(room.goal(), room.floor(room.goal())));
    let held = run.and_then(|run| match run.task {
        Task::Hold { held } => Some((held / HOLD * PIECES as f32) as usize),
        _ => None,
    });
    match (held, goal) {
        (Some(lights), Some(goal)) => {
            if ring.is_empty() {
                for i in 0..PIECES {
                    let angle = i as f32 / PIECES as f32 * TAU;
                    let at = goal + Vec3::new(angle.sin(), 0.02, -angle.cos()) * Vec3::new(HOLD_REACH, 1.0, HOLD_REACH);
                    commands.spawn((Piece(i, false), drawn(dull), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(-angle))));
                }
            }
            for (entity, piece) in &ring {
                let on = piece.0 < lights;
                if on != piece.1 {
                    commands.entity(entity).insert((Piece(piece.0, on), Mesh3d(if on { lit.clone() } else { dull.clone() })));
                }
            }
        }
        _ => ring.iter().for_each(|(entity, _)| commands.entity(entity).despawn()),
    }
    match (run.filter(|run| run.task == Task::Cross), goal) {
        (Some(_), Some(goal)) if beacons.is_empty() => {
            commands.spawn((Beacon, drawn(motes), Transform::from_translation(goal)));
        }
        (None, _) => beacons.iter().for_each(|entity| commands.entity(entity).despawn()),
        _ => {}
    }
}

/// What moves: the hearts of the knots beat, smaller as they are hurt, the motes rise and the mark
/// turns over its head.
#[allow(clippy::type_complexity)]
pub fn turn(
    time: Res<Time>,
    knots: Query<&Vitals, With<Knot>>,
    bodies: Query<&Body>,
    mut cores: Query<(&Core, &mut Transform), (Without<Sighted>, Without<Beacon>, Without<Tied>)>,
    mut tied: Query<(&Vitals, &mut Visibility), With<Tied>>,
    mut marks: Query<(&Sighted, &mut Transform), (Without<Core>, Without<Beacon>)>,
    mut beacons: Query<&mut Transform, (With<Beacon>, Without<Core>, Without<Sighted>)>,
) {
    let t = time.elapsed_secs();
    for (core, mut drawn) in &mut cores {
        let share = knots.get(core.0).map_or(0.0, |vitals| (vitals.health / vitals.health_most).max(0.0));
        drawn.scale = Vec3::splat((0.45 + 0.75 * share) * (1.0 + 0.07 * (t * 4.0).sin()));
        drawn.rotation = Quat::from_rotation_y(t * 0.6);
    }
    for (vitals, mut shown) in &mut tied {
        shown.set_if_neq(if vitals.is_down() { Visibility::Hidden } else { Visibility::Inherited });
    }
    for (sighted, mut drawn) in &mut marks {
        let Ok(body) = bodies.get(sighted.0) else { continue };
        drawn.translation = body.at + Vec3::Y * (3.0 + 0.15 * (t * 3.0).sin());
        drawn.rotation = Quat::from_rotation_y(t * 2.0);
        drawn.scale = Vec3::splat(1.6);
    }
    for mut drawn in &mut beacons {
        drawn.rotation = Quat::from_rotation_y(t * 0.7);
        drawn.scale.y = 1.0 + 0.08 * (t * 2.0).sin();
    }
}
