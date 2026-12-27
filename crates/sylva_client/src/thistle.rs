//! The thistle: a bulb of spines on roots that keeps its distance and spits thorns. The tuft on
//! its head swells and burns before each one.

use crate::{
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
    fight::{FLINCH, Fighter},
    foe::Foe,
};
use sylva_worldgen::{Assembly, Dweller, Mat, noise::hash};

pub struct ThistlePlugin;

impl Plugin for ThistlePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (dress, animate).chain().after(SimSystems));
    }
}

/// Middle of the bulb above the feet, and its radius, in metres.
const MIDDLE: f32 = 0.6;
const RADIUS: f32 = 0.4;
const FEET: i32 = 3;

#[derive(Component, Clone, Copy)]
enum Limb {
    Bulb,
    Mask,
    Tuft,
    Foot(i32),
}

#[derive(Component, Default)]
struct Drawn {
    height: f32,
    hop: f32,
    pace: f32,
    /// Leans back before it spits, then forward.
    lean: f32,
    heat: f32,
}

#[derive(Resource)]
struct Shapes(Vec<(Limb, Handle<Mesh>, Crumbs)>);

fn bulb() -> Assembly {
    let mut out = one(piece([17, 17, 17], [8.5; 3], Quat::IDENTITY, |p| {
        let q = p.as_vec3() - 8.0;
        let angle = q.z.atan2(q.x);
        // Scales laid like those of an artichoke, dark in between.
        let row = (q.y + 8.0) / 3.0;
        let scale = (angle * 5.0 + (row as i32 % 2) as f32 * PI).cos();
        let r = Vec3::new(q.x, q.y * 1.05, q.z).length();
        let wide = 7.2 + scale * 0.7 - row.fract() * 0.9;
        (r < wide && r > 4.0).then(|| match () {
            _ if scale < -0.35 => Mat::LeafDark,
            _ if row.fract() < 0.34 => Mat::LeafLight,
            _ => Mat::LeafMid,
        })
    }));
    // Spines all around, except where it looks.
    for i in 0..30 {
        let up = 0.85 - 1.5 * (i as f32 + 0.5) / 30.0;
        let around = i as f32 * 2.4;
        let flat = (1.0 - up * up).sqrt();
        let way = Vec3::new(around.cos() * flat, up, around.sin() * flat);
        if way.z < -0.55 && way.y.abs() < 0.6 {
            continue;
        }
        let long = 5 + (hash(i, 3, 5) * 4.0) as i32;
        let spine = piece([3, long, 3], [1.5, 0.0, 1.5], Quat::from_rotation_arc(Vec3::Y, way), |p| {
            let thick = p.y < 2 || (p.x == 1 && p.z == 1);
            (thick && (p.x == 1 || p.z == 1)).then_some(if p.y >= long - 2 { Mat::Flower } else { Mat::LeafDark })
        });
        let at = way * RADIUS * 0.85;
        out.push(moved(spine, at.x, at.y, at.z));
    }
    out
}

/// A chip of the same pale wood as the hollow's.
fn mask() -> Assembly {
    one(piece([9, 7, 3], [4.5, 3.5, 1.5], Quat::IDENTITY, |p| {
        let (x, y) = (p.x as f32 - 4.0, p.y as f32 - 3.0);
        let deep = (x.abs() * 0.4) as i32;
        if (x / 4.4).powi(2) + (y / 3.4).powi(2) > 1.0 || p.z != deep {
            return None;
        }
        let eye = (1.0..3.5).contains(&x.abs()) && (y - x.abs() * 0.4 + 0.3).abs() < 0.8;
        Some(if eye {
            Mat::Ink
        } else if p.x == 4 && p.y > 2 {
            Mat::Cinnabar
        } else {
            Mat::Flower
        })
    }))
}

fn tuft() -> Assembly {
    one(piece([11, 10, 11], [5.5, 0.0, 5.5], Quat::IDENTITY, |p| {
        let (x, z) = (p.x as f32 - 5.0, p.z as f32 - 5.0);
        let (r, y) = (x.hypot(z), p.y as f32);
        let hair = hash(p.x, p.z, 4);
        let wide = 1.8 + y * 0.42;
        (r < wide && y < 5.0 + hair * 5.0 && (y < 3.0 || hair > 0.35)).then(|| match () {
            _ if y < 2.0 => Mat::LeafDark,
            _ if r < 1.6 || y > 7.0 => Mat::Ember,
            _ if hair > 0.6 => Mat::CinnabarDark,
            _ => Mat::Cinnabar,
        })
    }))
}

fn foot() -> Assembly {
    one(piece([5, 9, 9], [2.5, 8.0, 3.0], Quat::IDENTITY, |p| {
        let (x, y, z) = (p.x as f32 - 2.0, p.y as f32, p.z as f32 - 2.5);
        let shaft = x.hypot(z - (8.0 - y) * 0.25) < 1.5;
        let toe = y < 2.0 && x.abs() < 1.6 && z < 5.5;
        (shaft || toe).then(|| if hash(p.x, p.y, p.z) > 0.7 { Mat::Earth } else { Mat::BarkDark })
    }))
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut shapes = vec![(Limb::Bulb, bulb()), (Limb::Mask, mask()), (Limb::Tuft, tuft())];
    shapes.extend((0..FEET).map(|i| (Limb::Foot(i), foot())));
    let ready = shapes.into_iter().map(|(limb, shape)| (limb, meshes.add(mesh_of(&shape)), Crumbs::of(&shape)));
    commands.insert_resource(Shapes(ready.collect()));
}

fn dress(mut commands: Commands, new: Query<(Entity, &Foe, &Body), Added<Foe>>, shapes: Res<Shapes>, ink: Res<Ink>) {
    for (entity, _, body) in new.iter().filter(|(_, foe, _)| foe.0 == Dweller::Thistle) {
        commands
            .entity(entity)
            .insert((Drawn { height: body.at.y, ..default() }, Transform::from_translation(body.at), Visibility::default()))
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
        drawn.pace += (body.velocity.xz().length() - drawn.pace) * ease(8.0);
        let moving = ramp(0.0, 1.2, drawn.pace);
        // Goes in hops: longer in the air when it hurries.
        drawn.hop = if moving > 0.05 { (drawn.hop + dt * (1.7 + drawn.pace * 0.22)).fract() } else { 0.0 };
        let air = (drawn.hop * PI).sin() * moving;
        let landed = (1.0 - air) * moving;

        let (mut lean, mut heat, mut quick) = (0.0, 0.0, 10.0);
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            let t = fighter.since / blow.windup;
            if t < 1.0 {
                (lean, heat) = (if attack == Attack::Bristle { 0.0 } else { 0.45 * ramp(0.0, 0.7, t) }, t);
            } else {
                let after = (fighter.since - blow.windup) / (blow.strike + blow.recover);
                (lean, heat, quick) = (if attack == Attack::Bristle { 0.0 } else { -0.55 * (1.0 - ramp(0.15, 0.7, after)) }, 0.0, 32.0);
            }
        }
        drawn.lean += (lean - drawn.lean) * ease(quick);
        drawn.heat += (heat - drawn.heat) * ease(if heat > drawn.heat { 20.0 } else { 9.0 });
        let heat = drawn.heat;
        let flinch = ramp(0.0, FLINCH * 0.8, fighter.flinch);
        // Twice: it tips to one side, then to the other. Before it shakes its spines out, it
        // flattens to the ground, then turns on itself.
        let (mut tip, mut flattened, mut spin) = (0.0, 0.0, 0.0);
        if let Some(attack) = fighter.swing {
            let blow = attack.blow();
            let pressed = ramp(0.0, 0.6, fighter.since / blow.windup);
            let struck = ((fighter.since - blow.windup) / (blow.strike * 2.0)).clamp(0.0, 1.0);
            match attack {
                Attack::Twin => tip = 0.5 * pressed * (1.0 - struck),
                Attack::Respit => tip = -0.5 * pressed * (1.0 - struck),
                Attack::Bristle => (flattened, spin) = (0.42 * pressed - 0.75 * struck * (1.0 - struck) * 4.0, struck * (2.0 - struck) * TAU),
                _ => {}
            }
            if attack == Attack::Bristle {
                flattened *= 1.0 - ramp(0.3, 0.8, (fighter.since - blow.windup) / blow.recover);
            }
        }
        let t = time.elapsed_secs() + root.translation.x.fract() * 7.0;
        let breath = (t * 2.1).sin() * 0.025;
        let shiver = (t * 47.0).sin() * 0.03 * heat * heat;

        root.translation = at.with_y(drawn.height + air * 0.24);
        root.rotation = Quat::from_rotation_y(body.yaw + spin);
        let flat = flattened + breath + landed * 0.1 + heat * 0.12 + flinch * 0.15 - air * 0.1;
        let squash = Vec3::new(1.0 + flat, 1.0 - flat, 1.0 + flat);
        let turn = Quat::from_rotation_x(drawn.lean + flinch * 0.5) * Quat::from_rotation_z(tip + shiver + (t * 0.8).sin() * 0.05);
        let middle = Vec3::Y * (MIDDLE - flat * 0.3);
        let on_bulb = |p: Vec3| middle + turn * (p * squash);
        for child in children.iter() {
            let Ok((limb, mut place)) = limbs.get_mut(child) else { continue };
            *place = match limb {
                Limb::Bulb => joint(middle, turn).with_scale(squash),
                Limb::Mask => joint(on_bulb(Vec3::new(0.0, 0.03, -RADIUS - 0.02)), turn),
                Limb::Tuft => {
                    // Points at its prey when it lets go.
                    let nod = Quat::from_rotation_x(drawn.lean * 1.1 - 0.15);
                    let swell = 1.0 + heat * 0.75 + (t * 38.0).sin() * 0.06 * heat;
                    joint(on_bulb(Vec3::Y * RADIUS * 0.85), turn * nod).with_scale(Vec3::splat(swell))
                }
                Limb::Foot(i) => {
                    let out = Quat::from_rotation_y((*i as f32 + 0.5) * TAU / FEET as f32);
                    let tuck = Quat::from_rotation_x(-0.25 - air * 0.7 - flattened.max(0.0) * 2.2);
                    joint(Vec3::Y * 0.36 + out * Vec3::Z * 0.16, out * tuck)
                }
            };
        }
    }
}
