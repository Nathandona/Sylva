//! The strider of the night: a small hooded body high on three long legs, a crown of pale twigs and
//! a lantern that hangs under it. It claws with a front leg, leaps, and throws what burns in its
//! lantern. It is gone in a breath of pale light at dawn.

use crate::{
    effects::{Chips, spark},
    hero::ramp,
    hollow::{joint, moved, one, piece},
    look::Ink,
    meshing::mesh_of,
    shatter::Crumbs,
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use sylva_sim::{
    Body, SimSystems,
    arms::Attack,
    fight::{FLINCH, Fighter, Vitals},
    foe::Foe,
};
use sylva_worldgen::{Assembly, Dweller, Mat, noise::hash};

pub struct StriderPlugin;

impl Plugin for StriderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, animate, fade).chain().after(SimSystems));
    }
}

/// Height of the body, length of a leg, and how high it leaps.
const HIGH: f32 = 2.4;
const LEG: f32 = 2.6;
const LEAP: f32 = 2.4;

#[derive(Component, Clone, Copy)]
enum Limb {
    Body,
    Crown,
    Lantern,
    /// 0 and 1 in front, 2 behind.
    Leg(usize),
}

#[derive(Component, Default)]
struct Drawn {
    height: f32,
    stride: f32,
    pace: f32,
    drive: f32,
    aloft: f32,
    /// Where it was last seen, to leave something there when it goes.
    last: Vec3,
}

#[derive(Resource)]
struct Shapes(Vec<(Limb, Handle<Mesh>, Crumbs)>);

fn hood() -> Assembly {
    // A narrow cloak of dark bark, open where two cold eyes look out.
    one(piece([15, 20, 15], [7.5, 10.0, 7.5], Quat::IDENTITY, |p| {
        let q = p.as_vec3() - Vec3::new(7.0, 9.5, 7.0);
        let wide = 6.6 - (q.y.max(0.0) * 0.45) - ((-q.y - 4.0).max(0.0) * 0.7);
        let r = q.x.hypot(q.z);
        if r > wide {
            return None;
        }
        let mouth = q.z < -2.0 && q.x.abs() < 3.2 && (0.0..5.5).contains(&q.y);
        let eye = q.z < -2.0 && (1.0..3.0).contains(&q.x.abs()) && (2.0..3.5).contains(&q.y);
        match () {
            _ if eye && q.z < -3.0 => Some(Mat::Ice),
            _ if mouth => (q.z > -3.2).then_some(Mat::Ink),
            _ if r > wide - 1.0 && (p.x + p.y * 2) % 7 == 0 => Some(Mat::Flower),
            _ => Some(if hash(p.x, p.y / 3, p.z) > 0.7 { Mat::Bark } else { Mat::BarkDark }),
        }
    }))
}

/// Pale twigs that rise and fork, the mark of it from afar.
fn crown() -> Assembly {
    let mut out = Assembly::default();
    for (side, long, lean) in [(-1.0, 16, 0.75), (1.0, 16, 0.75), (-1.0, 9, 1.4), (1.0, 9, 1.4), (0.0, 12, 0.0)] {
        let way = Vec3::new(side * lean, 1.0, 0.15).normalize();
        let twig = piece([5, long, 3], [2.5, 0.0, 1.5], Quat::from_rotation_arc(Vec3::Y, way), |p| {
            let stem = p.x == 2 && p.z == 1;
            let fork = p.z == 1 && p.y > long / 2 && (p.x - 2).abs() == (p.y - long / 2) / 3;
            (stem || fork && long > 10).then_some(if p.y > long - 4 { Mat::Ice } else { Mat::Flower })
        });
        out.push(moved(twig, side * 0.1, 0.0, 0.0));
    }
    out
}

fn lantern() -> Assembly {
    let mut out = one(piece([1, 10, 1], [0.5, 10.0, 0.5], Quat::IDENTITY, |_| Some(Mat::BarkDark)));
    let light = piece([9, 11, 9], [4.5, 11.0, 4.5], Quat::IDENTITY, |p| {
        let q = p.as_vec3() - Vec3::new(4.0, 5.0, 4.0);
        let r = (q * Vec3::new(1.0, 0.8, 1.0)).length();
        let bars = (p.x == 4 || p.z == 4 || p.y == 5) && r > 3.0;
        (r < 4.4).then_some(if bars { Mat::BarkDark } else if r < 2.6 { Mat::Flame } else { Mat::Ember })
    });
    out.push(moved(light, 0.0, -0.5, 0.0));
    out
}

/// A thin jointed stilt that ends in a point, hung from its top.
fn leg(front: bool) -> Assembly {
    let long = (LEG / 0.05) as i32;
    one(piece([5, long, 5], [2.5, long as f32, 2.5], Quat::IDENTITY, |p| {
        let (x, z) = ((p.x - 2).abs(), (p.z - 2).abs());
        let knee = (p.y - long / 2).abs() < 3;
        let thick = if knee { 2 } else if p.y > long / 2 { 1 } else { (p.y > 8) as i32 };
        let claw = front && p.y < 12 && x == 0 && p.z <= 2;
        (x.max(z) <= thick || claw).then_some(match () {
            _ if p.y < 10 => Mat::Flower,
            _ if knee => Mat::Bark,
            _ => Mat::BarkDark,
        })
    }))
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let shapes = [(Limb::Body, hood()), (Limb::Crown, crown()), (Limb::Lantern, lantern()), (Limb::Leg(0), leg(true)), (Limb::Leg(1), leg(true)), (Limb::Leg(2), leg(false))];
    commands.insert_resource(Shapes(shapes.into_iter().map(|(limb, shape)| (limb, meshes.add(mesh_of(&shape)), Crumbs::of(&shape))).collect()));
}

fn dress(mut commands: Commands, new: Query<(Entity, &Foe, &Body), Added<Foe>>, shapes: Res<Shapes>, ink: Res<Ink>) {
    for (entity, _, body) in new.iter().filter(|(_, foe, _)| foe.0 == Dweller::Strider) {
        commands
            .entity(entity)
            .insert((Drawn { height: body.at.y, last: body.at, ..default() }, Transform::from_translation(body.at), Visibility::default()))
            .with_children(|foe| {
                for (limb, mesh, crumbs) in &shapes.0 {
                    foe.spawn((*limb, crumbs.clone(), Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), Transform::default()));
                }
            });
    }
}

fn animate(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut foes: Query<(&Body, &Fighter, &mut Drawn, &mut Transform, &Children)>,
    mut limbs: Query<(&Limb, &mut Transform), Without<Drawn>>,
) {
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    for (body, fighter, mut drawn, mut root, children) in &mut foes {
        let at = body.before.lerp(body.at, fixed.overstep_fraction());
        let gap = at.y - drawn.height;
        drawn.height += gap * if gap.abs() < 1.0 { ease(16.0) } else { 1.0 };
        drawn.last = at;
        drawn.pace += (body.velocity.xz().length() - drawn.pace) * ease(8.0);
        let moving = ramp(0.0, 1.2, drawn.pace);
        drawn.stride = (drawn.stride + dt * drawn.pace * 2.2).rem_euclid(TAU);

        // Drawn back for a blow is below 0, through it above.
        let (mut drive, mut quick) = (0.0, 9.0);
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            if fighter.since < blow.windup {
                (drive, quick) = (-ramp(0.0, 0.7, fighter.since / blow.windup), 12.0);
            } else {
                let after = (fighter.since - blow.windup - blow.strike) / blow.recover;
                (drive, quick) = (1.0 - ramp(0.2, 0.8, after), 28.0);
            }
        }
        drawn.drive += (drive - drawn.drive) * ease(quick);
        let (back, through) = ((-drawn.drive).max(0.0), drawn.drive.max(0.0));
        let leaps = fighter.swing == Some(Attack::Pounce);
        let throws = fighter.swing == Some(Attack::Coals);
        let claws = fighter.swing.is_some() && !leaps && !throws;
        let flight = fighter.lands(body).map_or(0.0, |(_, share)| share.max(0.0));
        let high = flight * (1.0 - flight) * 4.0 * LEAP;
        drawn.aloft = if high > 0.0 { high } else { drawn.aloft - drawn.aloft * ease(22.0) };

        let t = time.elapsed_secs() + root.translation.x.fract() * 7.0;
        let crouch = if leaps { back * 0.8 } else { 0.0 };
        let flinch = ramp(0.0, FLINCH * 0.8, fighter.flinch);
        root.translation = at.with_y(drawn.height + drawn.aloft);
        root.rotation = Quat::from_rotation_y(body.yaw);
        let middle = Vec3::new(0.0, HIGH + (t * 1.3).sin() * 0.05 + (drawn.stride * 3.0).sin() * 0.05 * moving - crouch, 0.0);
        let rears = if claws { back * 0.25 - through * 0.25 } else if throws { back * 0.35 - through * 0.3 } else { 0.0 };
        let turn = Quat::from_rotation_x(rears + flinch * 0.3 - moving * 0.08) * Quat::from_rotation_z((t * 0.7).sin() * 0.04);
        let on = |p: Vec3| middle + turn * p;
        for child in children.iter() {
            let Ok((limb, mut place)) = limbs.get_mut(child) else { continue };
            *place = match limb {
                Limb::Body => joint(middle, turn),
                Limb::Crown => joint(on(Vec3::new(0.0, 0.45, 0.0)), turn * Quat::from_rotation_z((t * 0.5).sin() * 0.05)),
                Limb::Lantern => {
                    // Swung back, then forward as it throws.
                    let swing = if throws { back * 1.3 - through * 1.6 } else { (t * 1.8).sin() * 0.2 + moving * 0.25 };
                    let size = 1.0 + if throws { back * 0.5 } else { 0.0 };
                    joint(on(Vec3::new(0.0, -0.45, -0.1)), turn * Quat::from_rotation_x(-swing)).with_scale(Vec3::splat(size))
                }
                Limb::Leg(i) => {
                    let i = *i;
                    let around = [-0.9, 0.9, PI][i];
                    let phase = drawn.stride + i as f32 * TAU / 3.0;
                    let lift = phase.sin().max(0.0) * moving;
                    // Spread from the hips, the foot ahead of or behind as it steps.
                    let out = Quat::from_rotation_y(-around);
                    let splay = 0.28 + crouch * 0.35 - lift * 0.06;
                    let mut pose = Quat::from_rotation_x(phase.cos() * 0.3 * moving) * out * Quat::from_rotation_x(splay);
                    // The right front leg is the one that strikes.
                    if claws && i == 1 {
                        let raised = Quat::from_rotation_y(-0.7) * Quat::from_rotation_x(2.1);
                        let swept = Quat::from_rotation_y(1.0) * Quat::from_rotation_x(1.25);
                        pose = pose.slerp(raised, back).slerp(swept, through);
                    } else if leaps {
                        pose = pose.slerp(out * Quat::from_rotation_x(1.1), through);
                    }
                    let hip = on(Vec3::new(-around.sin() * -0.2, -0.3, -around.cos() * 0.2));
                    joint(hip.with_y(hip.y + lift * 0.18), pose)
                }
            };
        }
    }
}

/// Gone at dawn, or beaten: a breath of pale light where it stood.
fn fade(mut commands: Commands, chips: Res<Chips>, ink: Res<Ink>, foes: Query<(Entity, &Drawn, &Vitals)>, mut seen: Local<Vec<(Entity, Vec3, bool)>>) {
    for (_, at, _) in seen.iter().filter(|(foe, _, down)| !*down && !foes.iter().any(|(other, ..)| other == *foe)) {
        for i in 0..50 {
            let dice = |salt: i32| hash(i, salt, 53) - 0.5;
            let from = *at + Vec3::new(dice(1) * 1.4, HIGH + dice(2) * 2.4, dice(3) * 1.4);
            spark(&mut commands, &chips, &ink, if i % 3 == 0 { Mat::Ice } else { Mat::Flower }, from, Vec3::new(dice(4), 0.8 + dice(5), dice(6)), -0.5, 1.2, 0.08);
        }
    }
    *seen = foes.iter().map(|(foe, drawn, vitals)| (foe, drawn.last, vitals.is_down())).collect();
}
