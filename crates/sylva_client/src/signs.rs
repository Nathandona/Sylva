//! What an enemy says before a blow that asks something of the hero: a small sign over its head,
//! the same one for each kind of answer, and on the ground how far a low sweep or a ring reaches.

use crate::{
    camera::Orbit,
    effects::{Chips, streak},
    hollow::{one, piece},
    look::Ink,
    meshing::mesh_of,
};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::TAU;
use sylva_sim::{
    Body, SimSystems,
    arms::Shape,
    fight::{Fighter, Vitals},
    foe::Foe,
    forest::{Tell, safe_within, tell},
};
use sylva_worldgen::{Assembly, Dweller, Mat};

pub struct SignsPlugin;

impl Plugin for SignsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, carve).add_systems(Update, (hang, show, reach).after(SimSystems));
    }
}

/// The signs are drawn on a grid this wide and high, the top row first. `#` burns, the rest is
/// left out. Each gets a dark edge, so that it reads against the sky.
const WIDE: usize = 11;
const TALL: usize = 9;
#[rustfmt::skip]
const SIGNS: [(Tell, [&str; TALL]); 4] = [
    // An arrow up, over a line along the ground: jump.
    (Tell::Sweep, [
        ".....#.....",
        "....###....",
        "...##.##...",
        "..##...##..",
        "...........",
        "...........",
        "###########",
        "###########",
        "...........",
    ]),
    // An hourglass: wait.
    (Tell::Delayed, [
        "..#######..",
        "..#.....#..",
        "...#####...",
        "....###....",
        ".....#.....",
        "....#.#....",
        "...#...#...",
        "..#..#..#..",
        "..#######..",
    ]),
    // Two strokes: there is a second one.
    (Tell::Combo, [
        "....##...##",
        "....##...##",
        "...##...##.",
        "...##...##.",
        "..##...##..",
        ".##...##...",
        ".##...##...",
        "##...##....",
        "##...##....",
    ]),
    // A ring with a heart: the middle is safe.
    (Tell::Ring, [
        "...#####...",
        "..##...##..",
        ".##.....##.",
        "##..###..##",
        "#...###...#",
        "##..###..##",
        ".##.....##.",
        "..##...##..",
        "...#####...",
    ]),
];

fn shape(rows: &[&str; TALL]) -> Assembly {
    let lit = |x: i32, y: i32| (0..WIDE as i32).contains(&x) && (0..TALL as i32).contains(&y) && rows[TALL - 1 - y as usize].as_bytes()[x as usize] == b'#';
    let size = [WIDE as i32 + 2, TALL as i32 + 2, 2];
    one(piece(size, [size[0] as f32 / 2.0, 0.0, 1.0], Quat::IDENTITY, move |p| {
        let (x, y) = (p.x - 1, p.y - 1);
        if p.z == 1 {
            return lit(x, y).then_some(Mat::Ember);
        }
        (-1..=1).any(|i| (-1..=1).any(|j| lit(x + i, y + j))).then_some(Mat::Ink)
    }))
}

#[derive(Resource)]
pub struct Signs(Vec<(Tell, Handle<Mesh>)>);

impl Signs {
    /// The sign of a tell, for what warns of something other than a swing.
    pub fn of(&self, tell: Tell) -> Option<Handle<Mesh>> {
        self.0.iter().find(|(own, _)| *own == tell).map(|(_, mesh)| mesh.clone())
    }
}

fn carve(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Signs(SIGNS.iter().map(|(tell, rows)| (*tell, meshes.add(mesh_of(&shape(rows))))).collect()));
}

/// How high above the feet of each kind its sign hangs, in metres.
fn above(kind: Dweller) -> f32 {
    match kind {
        Dweller::Lizard => 1.9,
        Dweller::Thistle => 2.15,
        Dweller::Boulder | Dweller::Ram => 2.3,
        Dweller::Hollow | Dweller::Scorpion => 2.7,
        Dweller::Crane | Dweller::Bell => 2.75,
        Dweller::Whirl => 3.0,
        Dweller::Stalker | Dweller::Lion => 4.0,
        Dweller::Mantis => 4.8,
        Dweller::Puffball => 2.0,
        Dweller::Shellcap => 2.7,
        Dweller::Glimmer => 3.0,
        Dweller::Moth => 4.6,
        Dweller::Elder => 5.4,
        Dweller::Gardener => 6.9,
        Dweller::Strider => 4.2,
    }
}

#[derive(Component)]
struct Hangs {
    of: Entity,
    tell: Tell,
    age: f32,
}

/// The sign of what this one is winding up.
fn warns(fighter: &Fighter, vitals: &Vitals) -> Option<Tell> {
    fighter.swing.filter(|_| fighter.winding_up() && !vitals.is_down()).and_then(tell)
}

fn hang(
    mut commands: Commands,
    signs: Res<Signs>,
    ink: Res<Ink>,
    foes: Query<(Entity, &Fighter, &Vitals), With<Foe>>,
    hanging: Query<&Hangs>,
) {
    for (foe, fighter, vitals) in &foes {
        let Some(tell) = warns(fighter, vitals) else { continue };
        if hanging.iter().any(|sign| sign.of == foe && sign.tell == tell) {
            continue;
        }
        let Some((_, mesh)) = signs.0.iter().find(|(own, _)| *own == tell) else { continue };
        commands.spawn((
            Hangs { of: foe, tell, age: 0.0 },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(ink.0.clone()),
            Transform::from_scale(Vec3::ZERO),
            NotShadowCaster,
        ));
    }
}

fn show(
    mut commands: Commands,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    orbit: Res<Orbit>,
    foes: Query<(&Body, &Foe, &Fighter, &Vitals)>,
    mut hanging: Query<(Entity, &mut Hangs, &mut Transform)>,
) {
    for (entity, mut sign, mut place) in &mut hanging {
        let Ok((body, Foe(kind), fighter, vitals)) = foes.get(sign.of) else {
            commands.entity(entity).despawn();
            continue;
        };
        if warns(fighter, vitals) != Some(sign.tell) {
            commands.entity(entity).despawn();
            continue;
        }
        sign.age += time.delta_secs();
        // Pops in a little too large, then settles.
        let grown = (sign.age / 0.12).min(1.0) * (1.0 + 0.35 * (1.0 - (sign.age / 0.24).min(1.0)));
        let at = body.before.lerp(body.at, fixed.overstep_fraction()) + Vec3::Y * above(*kind);
        *place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(orbit.yaw)).with_scale(Vec3::splat(grown));
    }
}

/// A dashed ring on the ground, around whoever is about to sweep or to ring.
fn reach(
    mut commands: Commands,
    time: Res<Time>,
    chips: Res<Chips>,
    ink: Res<Ink>,
    foes: Query<(&Body, &Fighter, &Vitals), With<Foe>>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    if (t * 12.0) as i32 == ((t - dt) * 12.0) as i32 {
        return;
    }
    for (body, fighter, vitals) in &foes {
        let Some(attack) = fighter.swing else { continue };
        let Shape::Arc { reach, .. } = attack.blow().shape else { continue };
        let ring = match warns(fighter, vitals) {
            Some(Tell::Sweep | Tell::Ring) => true,
            _ => false,
        };
        if !ring {
            continue;
        }
        // Fills from the middle as the blow comes.
        let share = fighter.since / attack.blow().windup;
        let safe = safe_within(attack);
        let filled = safe + (reach - safe) * share;
        let mut circle = |far: f32, wide: f32, mat: Mat| {
            let pieces = ((far * 7.0) as i32).max(10);
            for i in 0..pieces {
                let point = |i: f32| body.at + Vec3::Y * 0.2 + Quat::from_rotation_y((i + t * 0.6) * TAU / pieces as f32) * Vec3::Z * far;
                streak(&mut commands, &chips, &ink, mat, point(i as f32), point(i as f32 + 0.5), wide, 0.1);
            }
        };
        circle(reach, 0.08, Mat::Ember);
        circle(filled, 0.045, Mat::Ember);
        if safe > 0.0 {
            circle(safe, 0.08, Mat::Flower);
        }
    }
}
