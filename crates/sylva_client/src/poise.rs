//! What the balance of the tough ones looks like: a gold bar under the health bar, a burst as they
//! go down, the fall to their knees with sparks turning above them, and the size of the elites.

use crate::{
    gardenerfolk::Unbroken,
    camera::Orbit,
    effects::{Chips, ring, spark},
    hero::ramp,
    hud,
    look::{HudInk, Ink},
    meshing::mesh_of,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, Player, SimSystems,
    balance::{FALLEN, FULL},
    elites::{Elite, LARGE},
    fight::{Fighter, Side, Vitals},
    foe::Foe,
    gardener::Gardener,
};
use sylva_worldgen::{Assembly, Dweller, Mat, Part, VoxelModel, noise::hash};

pub struct PoisePlugin;

impl Plugin for PoisePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, carve)
            .add_systems(Update, (dress, topple).after(SimSystems))
            // Before the animations, which set the pose, and after them.
            .add_systems(PreUpdate, unsize)
            .add_systems(PostUpdate, (kneel, bars).before(TransformSystems::Propagate));
    }
}

/// Voxels between the middle of the health bar and that of the balance bar below it.
const UNDER: f32 = 4.5;

#[derive(Resource)]
struct Shapes {
    frame: Handle<Mesh>,
    fill: Handle<Mesh>,
}

#[derive(Component)]
struct Bar {
    foe: Entity,
    fill: bool,
}

/// How far down someone is on their knees, 0 to 1.
#[derive(Component, Default)]
struct Kneel {
    share: f32,
    was_down: bool,
    sparks: f32,
}

fn carved(size: [i32; 3], pivot: [f32; 3], f: impl FnMut(IVec3) -> Option<Mat>) -> Mesh {
    let mut out = Assembly::default();
    out.push(Part::new(VoxelModel::from_fn(size.into(), f), pivot.into(), Vec3::ZERO, Quat::IDENTITY, hud::FOE_VOXEL));
    mesh_of(&out)
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let wide = hud::FOE_WIDTH;
    let frame = carved([wide + 2, 4, 3], [(wide + 2) as f32 / 2.0, 2.0, 1.5], |p| {
        let rim = p.x == 0 || p.x == wide + 1 || p.y == 0 || p.y == 3;
        let corner = (p.x == 0 || p.x == wide + 1) && (p.y == 0 || p.y == 3);
        match () {
            _ if corner => None,
            _ if rim => Some(if hash(p.x / 4, p.y, 2) > 0.6 { Mat::Bark } else { Mat::BarkDark }),
            _ => (p.z == 0).then_some(Mat::Ink),
        }
    });
    let fill = carved([wide, 2, 1], [0.0, 1.0, 0.5], |p| Some(if p.y == 0 { Mat::Ochre } else { Mat::Glow }));
    commands.insert_resource(Shapes { frame: meshes.add(frame), fill: meshes.add(fill) });
}

fn dress(mut commands: Commands, new: Query<(Entity, &Fighter), (Added<Foe>, Without<Gardener>)>, shapes: Res<Shapes>, ink: Res<HudInk>) {
    for (foe, fighter) in &new {
        if fighter.side != Side::Foes {
            continue;
        }
        commands.entity(foe).try_insert(Kneel::default());
        for fill in [false, true] {
            commands.spawn((
                Bar { foe, fill },
                Mesh3d(if fill { shapes.fill.clone() } else { shapes.frame.clone() }),
                MeshMaterial3d(ink.0.clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
}

fn bars(
    mut commands: Commands,
    orbit: Res<Orbit>,
    foes: Query<(&Transform, &Fighter, &Vitals, &Foe, Has<Elite>), With<Body>>,
    mut bars: Query<(Entity, &Bar, &mut Transform, &mut Visibility), Without<Body>>,
) {
    let facing = Quat::from_rotation_y(orbit.yaw);
    for (entity, bar, mut drawn, mut shown) in &mut bars {
        let Ok((foe, fighter, vitals, kind, elite)) = foes.get(bar.foe) else {
            commands.entity(entity).despawn();
            continue;
        };
        let balance = fighter.balance;
        let full = if balance.down > 0.0 { balance.down / FALLEN } else { balance.fill / FULL };
        let there = full > 0.0 && !vitals.is_down() && vitals.arriving == 0.0;
        *shown = if there { Visibility::Inherited } else { Visibility::Hidden };
        let (high, large) = hud::over(kind.0, elite);
        // The fall lowers it with its owner.
        let low = facing * Vec3::NEG_Y * UNDER;
        let (shift, scale) = if bar.fill {
            (Vec3::X * hud::FOE_WIDTH as f32 / -2.0 + Vec3::Z * 0.6, Vec3::new(full.max(0.001), 1.0, 1.0))
        } else {
            (Vec3::ZERO, Vec3::ONE)
        };
        *drawn = Transform::from_translation(foe.translation + Vec3::Y * high + (low + facing * shift) * hud::FOE_VOXEL * large)
            .with_rotation(facing)
            .with_scale(scale * large);
    }
}

/// A burst as someone goes down.
fn topple(
    mut commands: Commands,
    time: Res<Time>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    mut orbit: ResMut<Orbit>,
    heroes: Query<&Body, With<Player>>,
    mut foes: Query<(&Body, &Fighter, &Foe, Has<Elite>, &mut Kneel)>,
    mut count: Local<i32>,
) {
    for (body, fighter, foe, elite, mut kneel) in &mut foes {
        let down = fighter.balance.down > 0.0;
        let (mut high, large) = hud::over(foe.0, elite);
        let mut head = body.at + Vec3::Y * high * 0.7;
        // The colossus falls on its face: the burst is where its mask lands.
        if foe.0 == Dweller::Gardener {
            let out = body.forward() * 4.2;
            (high, head) = (1.8, body.at + Vec3::new(out.x, 1.3, out.y));
        }
        if down && !kneel.was_down {
            ring(&mut commands, &chips, &ink, &[Mat::Glow, Mat::Ochre, Mat::Flower], head, Vec3::Y, 24, 8.0, 0.55 * large, 0.35);
            ring(&mut commands, &chips, &ink, &[Mat::Flower, Mat::Glow], body.at + Vec3::Y * 0.15, Vec3::Y, 20, 6.0, 0.4 * large, 0.4);
            for i in 0..18 {
                *count = (*count + 1) % 100_000;
                let dice = |salt: i32| hash(*count, salt, 91) - 0.5;
                let out = Quat::from_rotation_y(i as f32 * TAU / 18.0) * Vec3::Z;
                spark(&mut commands, &chips, &ink, Mat::Ochre, head, out * (2.0 + dice(1) * 2.0) + Vec3::Y * (3.0 + dice(2) * 2.0), 10.0, 0.8, 0.1);
            }
            let near = heroes.iter().map(|hero| hero.at.distance(body.at)).fold(f32::MAX, f32::min);
            orbit.shake = orbit.shake.max(0.5 * (1.0 - ramp(4.0, 14.0, near)));
        }
        kneel.was_down = down;
        // Sparks turn above their head for as long as they are down.
        kneel.sparks -= time.delta_secs();
        if down && kneel.sparks < 0.0 {
            kneel.sparks = 0.05;
            let around = time.elapsed_secs() * 5.0;
            for i in 0..3 {
                let turn = around + i as f32 * TAU / 3.0;
                let at = body.at + Vec3::new(turn.cos() * 0.45 * large, high * 0.82, turn.sin() * 0.45 * large);
                spark(&mut commands, &chips, &ink, Mat::Glow, at, Vec3::ZERO, 0.0, 0.14, 0.09 * large);
            }
        }
    }
}

/// How far the body sinks and tips forward on its knees, by shape.
fn knees(kind: Dweller) -> (f32, f32) {
    match kind {
        Dweller::Hollow => (0.45, 0.45),
        Dweller::Elder => (0.95, 0.5),
        Dweller::Stalker => (0.65, 0.5),
        Dweller::Lion => (0.62, 0.34),
        Dweller::Mantis => (0.7, 0.42),
        Dweller::Moth => (1.2, 0.35),
        Dweller::Puffball => (0.2, 0.35),
        Dweller::Shellcap => (0.3, 0.45),
        Dweller::Glimmer => (0.6, 0.45),
        Dweller::Strider => (1.5, 0.3),
        Dweller::Gardener => (0.9, 0.3),
        // Those who hang in the air come down.
        Dweller::Crane | Dweller::Bell => (1.0, 0.35),
        Dweller::Whirl => (0.85, 0.3),
        Dweller::Thistle => (0.2, 0.55),
        Dweller::Boulder => (0.2, 0.25),
        Dweller::Ram | Dweller::Scorpion | Dweller::Lizard => (0.25, 0.3),
    }
}

/// Elites are drawn at their usual size before the animations, which do not all set one.
fn unsize(mut elites: Query<&mut Transform, (With<Elite>, With<Kneel>)>) {
    for mut drawn in &mut elites {
        drawn.scale = Vec3::ONE;
    }
}

// The Gardener is left out: it brings its own mask to the ground.
fn kneel(time: Res<Time>, mut foes: Query<(&Fighter, &Foe, &mut Kneel, &mut Transform, Has<Elite>), Without<Unbroken>>) {
    let dt = time.delta_secs();
    for (fighter, foe, mut kneel, mut drawn, elite) in &mut foes {
        let down = fighter.balance.down > 0.0;
        // Down at once, up again more slowly.
        kneel.share += (down as i32 as f32 - kneel.share) * (1.0 - (-if down { 12.0 } else { 5.0 } * dt).exp());
        if elite {
            drawn.scale *= LARGE;
        }
        if kneel.share < 0.01 {
            continue;
        }
        let (sinks, tips) = knees(foe.0);
        let sway = (time.elapsed_secs() * 3.0).sin() * 0.05;
        drawn.translation.y -= sinks * kneel.share * if elite { LARGE } else { 1.0 };
        drawn.rotation *= Quat::from_rotation_x(-tips * kneel.share) * Quat::from_rotation_z(sway * kneel.share);
    }
}
