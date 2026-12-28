//! What happens around the hero while magic is prepared and let go. A charge is told three times:
//! by the ring on the ground that closes, by the bud on the staff that opens, and by a pulse once
//! nothing more can be gained.

use crate::{
    camera::Orbit,
    effects::{Chips, Edge, ring, shades, spark, streak},
    hero::{Hero, ramp},
    look::Ink,
    magic::{Shapes, Shines},
    meshing::mesh_of,
    seeds::{Head, orb_shape, petal_shape},
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Place, Player, SimSystems,
    arms::{Arms, Attack, Seed},
    fight::{Fighter, Side},
    magic::{Roots, Shot},
};
use sylva_worldgen::{Mat, noise::hash};

pub struct CastPlugin;

impl Plugin for CastPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve)
            .add_systems(Update, (let_go, wake).after(SimSystems))
            .add_systems(PostUpdate, (gather, circle).before(crate::magic::light));
    }
}

const PETALS: usize = 6;
/// Marks around the ring, and roots that rise between them.
const MARKS: usize = 28;
const SPROUTS: usize = 9;
const RING: f32 = 1.15;

#[derive(Resource)]
struct Buds(Vec<[Handle<Mesh>; 2]>);

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Buds(Head::ALL.map(|head| [orb_shape(head), petal_shape(head)].map(|shape| meshes.add(mesh_of(&shape)))).into()));
}

/// The light held at the tip of a staff.
#[derive(Component)]
struct Orb {
    owner: Entity,
    full: bool,
    phase: f32,
    /// How far the threads have run up.
    risen: f32,
}

/// A petal of the bud, by its place around it. The light in the middle has none.
#[derive(Component)]
struct Petal(Option<usize>);

/// How far a heavy attack is on its way to its most, from 0 to 1.
fn progress(fighter: &Fighter, attack: Attack) -> f32 {
    let ready = (fighter.since / attack.blow().windup).min(1.0);
    if attack.blow().charge > 0.0 { ready * 0.25 + fighter.charge * 0.75 } else { ready * 0.3 }
}

fn gather(
    me: Res<crate::Me>,
    mut commands: Commands,
    time: Res<Time>,
    casters: Query<(Entity, &Fighter, &Edge, &Arms, &Transform, Option<&Player>), (With<Hero>, Without<Orb>)>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    buds: Res<Buds>,
    mut orbit: ResMut<Orbit>,
    mut orbs: Query<(Entity, &mut Orb, &mut Transform, &mut Shines, &Children)>,
    mut petals: Query<(&Petal, &mut Transform), (Without<Orb>, Without<Hero>)>,
    mut count: Local<i32>,
) {
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    for (id, orb, ..) in &orbs {
        if !casters.contains(orb.owner) { commands.entity(id).despawn(); }
    }
    for (caster, fighter, edge, arms, body, player) in &casters {
        let winding = fighter.winding_up().then_some(fighter.swing).flatten().filter(|attack| !attack.is_swing());
        let orb = orbs.iter_mut().find(|(_, orb, ..)| orb.owner == caster);
        let Some(attack) = winding else {
            if let Some((entity, ..)) = orb {
                commands.entity(entity).despawn();
            }
            continue;
        };
        let heavy = attack == Attack::Roots;
        let power = progress(fighter, attack);
        let shades = shades(arms.seeds);
        let Some((_, mut orb, mut drawn, mut shines, children)) = orb else {
            let [light, petal] = &buds.0[Head::of(arms.seeds) as usize];
            let part = |mesh: &Handle<Mesh>| (Mesh3d(mesh.clone()), MeshMaterial3d(ink.0.clone()), NotShadowCaster, Transform::from_scale(Vec3::ZERO));
            commands
                .spawn((Orb { owner: caster, full: false, phase: 0.0, risen: 0.0 }, Shines(2.0), Transform::from_translation(edge.at), Visibility::default()))
                .with_children(|orb| {
                    orb.spawn((Petal(None), part(light)));
                    if heavy {
                        (0..PETALS).for_each(|i| drop(orb.spawn((Petal(Some(i)), part(petal)))));
                    }
                });
            continue;
        };
        drawn.translation = edge.at;
        let full = fighter.charge >= 1.0;
        let trembles = (t * 46.0).sin() * 0.05 * fighter.charge;
        let size = if heavy { 0.16 + power * 0.26 } else { 0.1 + power * 0.45 } * (1.0 + trembles);
        shines.0 = 2.0 + power * 4.5;
        orb.phase += dt * (1.6 + power * 5.0);
        for child in children.iter() {
            let Ok((petal, mut place)) = petals.get_mut(child) else { continue };
            *place = match petal.0 {
                None => Transform::from_rotation(Quat::from_euler(EulerRot::YXZ, orb.phase * 1.4, 0.4, 0.0)).with_scale(Vec3::splat(size)),
                Some(i) => {
                    // Closed around the light at first. It opens as it fills.
                    let opens = 0.12 + ramp(0.15, 1.0, power) * 0.95 + trembles;
                    let turn = Quat::from_rotation_y(i as f32 * TAU / PETALS as f32 + orb.phase * 0.5) * Quat::from_rotation_x(opens);
                    let long = size * (1.05 + power * 0.35);
                    Transform::from_translation(turn * Vec3::Y * size * 0.18 - Vec3::Y * size * 0.35).with_rotation(turn).with_scale(Vec3::splat(long))
                }
            };
        }

        *count = (*count + 1) % 100_000;
        let dice = |salt: i32| hash(*count, salt, 37);
        if !heavy {
            // A light one only draws a few threads of light in.
            let out = (Vec3::new(dice(1), dice(2), dice(3)) - 0.5).normalize_or(Vec3::Y);
            streak(&mut commands, &chips, &ink, shades[*count as usize % shades.len()], edge.at + out * 0.5, edge.at + out * 0.2, 0.03, 0.12);
            continue;
        }
        // Threads of light run up from the ring to the staff, faster and thicker as it fills.
        let foot = body.translation;
        let on_thread = |s: f32, which: usize| {
            let wide = RING * (1.0 - s).powf(0.75);
            let angle = which as f32 * TAU / 3.0 + s * 4.6;
            let rise = s * s * (3.0 - 2.0 * s);
            foot.lerp(edge.at, rise).with_y(foot.y + 0.1 + (edge.at.y - foot.y) * rise) + Vec3::new(angle.cos(), 0.0, angle.sin()) * wide
        };
        let step = (1.3 + power * 1.7) * dt;
        orb.risen += step;
        for which in 0..3 {
            let head = (orb.risen + which as f32 * 0.37).fract();
            for k in 0..3 {
                let s = head - step * k as f32 / 3.0;
                if s - step / 3.0 > 0.0 {
                    let mat = if k == 0 { Mat::Flower } else { shades[which % shades.len()] };
                    streak(&mut commands, &chips, &ink, mat, on_thread(s - step / 3.0, which), on_thread(s, which), 0.035 + power * 0.045, 0.26);
                }
            }
        }
        // Bits of earth and leaf grow light.
        if *count % 3 == 0 {
            let around = Vec2::from_angle(dice(4) * TAU) * (0.4 + dice(5) * 0.9);
            let mat = [Mat::Earth, Mat::LeafLight, shades[0]][*count as usize / 3 % 3];
            let up = Vec3::Y * (0.7 + dice(6) * 1.2 + power * 1.6);
            spark(&mut commands, &chips, &ink, mat, foot + Vec3::new(around.x, 0.05, around.y), up, 0.0, 0.7, 0.035 + dice(7) * 0.045);
        }
        if full && !orb.full {
            orb.full = true;
            ring(&mut commands, &chips, &ink, &[Mat::Flower, shades[0]], edge.at, Vec3::Y, 16, 7.0, 0.42, 0.26);
            ring(&mut commands, &chips, &ink, &[shades[0], Mat::Flower], foot + Vec3::Y * 0.15, Vec3::Y, 24, 5.0, 0.5, 0.3);
            if player == Some(&me.0) {
                orbit.shake = orbit.shake.max(0.22);
            }
        }
    }
}

/// A piece of the ring on the ground.
#[derive(Component)]
struct Mark {
    owner: Entity,
    index: usize,
    root: bool,
    shown: f32,
}

fn circle(
    mut commands: Commands,
    time: Res<Time>,
    place: Res<Place>,
    casters: Query<(Entity, &Fighter, &Arms, &Transform), (With<Hero>, Without<Mark>)>,
    shapes: Res<Shapes>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut marks: Query<(Entity, &mut Mark, &mut Transform)>,
) {
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    for (caster, fighter, arms, _) in &casters {
        let charging = fighter.swing == Some(Attack::Roots) && fighter.winding_up();
        if !charging || marks.iter().any(|(_, mark, _)| mark.owner == caster) {
            continue;
        }
        let shades = shades(arms.seeds);
        for index in 0..MARKS {
            let mat = if index % 4 == 0 { Mat::Flower } else { shades[index / 4 % shades.len()] };
            commands.spawn((Mark { owner: caster, index, root: false, shown: 0.0 }, chips.of(mat), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::ZERO), NotShadowCaster));
        }
        let kinds = if arms.seeds.has(Seed::Frost) { &shapes.ice } else { &shapes.root };
        for index in 0..SPROUTS {
            commands.spawn((Mark { owner: caster, index, root: true, shown: 0.0 }, Mesh3d(kinds[index % kinds.len()].clone()), MeshMaterial3d(ink.0.clone()), Transform::from_scale(Vec3::ZERO)));
        }
    }
    for (entity, mut mark, mut drawn) in &mut marks {
        let Ok((_, fighter, _, body)) = casters.get(mark.owner) else {
            commands.entity(entity).despawn();
            continue;
        };
        let charging = fighter.swing == Some(Attack::Roots) && fighter.winding_up();
        let power = if charging { progress(fighter, Attack::Roots) } else { 0.0 };
        let count = if mark.root { SPROUTS } else { MARKS };
        // They come one after the other, so the ring closes when the charge is full.
        let wanted = if charging { ramp(0.0, 0.12, power * 1.12 - mark.index as f32 / count as f32) } else { 0.0 };
        mark.shown += (wanted - mark.shown) * (1.0 - (-dt * if charging { 18.0 } else { 11.0 }).exp());
        if !charging && mark.shown < 0.03 {
            commands.entity(entity).despawn();
            continue;
        }
        let around = mark.index as f32 * TAU / count as f32 + if mark.root { 0.2 } else { t * 0.5 };
        let out = Vec3::new(around.cos(), 0.0, around.sin());
        let flat = body.translation + out * if mark.root { RING * 1.12 } else { RING };
        let ground = place.0.floor(flat.x, flat.z, body.translation.y + 0.3);
        let turn = Quat::from_rotation_y(-around);
        let shown = mark.shown;
        if mark.root {
            // Curls in over the ring.
            let sway = (t * 5.0 + mark.index as f32 * 1.7).sin() * 0.07 * power;
            let tall = (0.34 + hash(mark.index as i32, 2, 5) * 0.2 + fighter.charge * 0.16) * shown;
            *drawn = Transform::from_translation(flat.with_y(ground - 0.06)).with_rotation(turn * Quat::from_rotation_z(0.42 + sway)).with_scale(Vec3::new(0.62, tall.max(0.001), 0.62) * Vec3::new(shown, 1.0, shown));
        } else {
            // Every fourth one is a ray that points outwards.
            let beat = 1.0 + (t * 9.0 - mark.index as f32 * 0.9).sin() * 0.2 * power;
            let size = if mark.index % 4 == 0 { Vec3::new(0.46, 0.09, 0.1) } else { Vec3::new(0.1, 0.08, 0.23) };
            *drawn = Transform::from_translation(flat.with_y(ground + 0.1)).with_rotation(turn).with_scale(size * shown * beat);
        }
    }
}

/// A light spell leaves the staff.
fn let_go(mut commands: Commands, shots: Query<&Shot, Added<Shot>>, chips: Res<Chips>, ink: Res<Ink>) {
    let mut last: Option<Vec3> = None;
    for shot in &shots {
        // Shots that split leave together: one flash is enough.
        if last.is_some_and(|at| at.distance(shot.before) < 0.4) {
            continue;
        }
        last = Some(shot.before);
        let great = shot.attack == Attack::GreatBolt;
        let shades = if shot.side == Side::Foes { vec![Mat::Ember, Mat::Cinnabar] } else { shades(shot.seeds) };
        let at = shot.before + shot.way * 0.15;
        ring(&mut commands, &chips, &ink, &[Mat::Flower, shades[0]], at, shot.way, if great { 14 } else { 9 }, if great { 4.6 } else { 3.0 }, if great { 0.34 } else { 0.22 }, 0.17);
        for i in 0..if great { 9 } else { 5 } {
            let dice = |salt: i32| hash(i, salt, (at.x * 91.0) as i32) - 0.5;
            let way = (shot.way + Vec3::new(dice(1), dice(2), dice(3)) * 0.9).normalize_or(shot.way);
            streak(&mut commands, &chips, &ink, Mat::Flower, at + way * 0.1, at + way * (0.5 + dice(4) * 0.4), 0.035, 0.1);
        }
    }
}

/// Roots are let go: the ring breaks outwards, and the ground jumps.
fn wake(
    me: Res<crate::Me>,
    mut commands: Commands,
    lines: Query<&Roots, Added<Roots>>,
    heroes: Query<(&Body, &Fighter, &Player), With<Hero>>,
    place: Res<Place>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
) {
    for line in lines.iter().filter(|line| line.side == Side::Heroes) {
        let Some((body, fighter, player)) = heroes.iter().min_by(|a, b| a.0.at.distance(line.from).total_cmp(&b.0.at.distance(line.from))) else { continue };
        // A frozen dash leaves roots too, but nobody drives a staff into the ground.
        if fighter.swing != Some(Attack::Roots) {
            continue;
        }
        let charge = fighter.charge;
        let shades = shades(line.seeds);
        let at = body.at + Vec3::Y * 0.14;
        ring(&mut commands, &chips, &ink, &[Mat::Flower, shades[0]], at, Vec3::Y, 26, 5.5 + charge * 5.0, 0.45 + charge * 0.3, 0.32);
        for i in 0..(14.0 + charge * 20.0) as i32 {
            let dice = |salt: i32| hash(i, salt, (at.z * 77.0) as i32);
            let around = Vec2::from_angle(dice(1) * TAU);
            let flat = body.at + Vec3::new(around.x, 0.0, around.y) * RING;
            let from = flat.with_y(place.0.floor(flat.x, flat.z, body.at.y) + 0.1);
            let speed = Vec3::new(around.x, 1.4 + dice(2) * 1.4, around.y) * (1.6 + dice(3) * 1.6 + charge);
            spark(&mut commands, &chips, &ink, [Mat::Earth, Mat::Moss, shades[0]][i as usize % 3], from, speed, 12.0, 0.6, 0.05 + dice(4) * 0.07);
        }
        if *player == me.0 {
            orbit.shake = orbit.shake.max(0.25 + charge * 0.45);
        }
    }
}
